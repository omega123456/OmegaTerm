use std::env;
use std::fs::{self, DirBuilder};
use std::io;
use std::path::{Path, PathBuf};

use crate::contract::identifiers::PaneId;
use crate::contract::shells::Platform;

const INSTALLED_APP_FOLDER_NAME: &str = ".omegaterm";
const DEVELOPMENT_APP_FOLDER_NAME: &str = ".omegaterm-dev";
const REPOSITORY_MARKER: &str = "packaging/runtime/manifest.toml";
const MAC_PROGRAM_FOLDER: &str = "Contents/MacOS";
const MAC_RESOURCES_FOLDER_NAME: &str = "Resources";
const RUNTIME_FOLDER_NAME: &str = "runtime";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppCopy {
    Installed,
    Development,
}

impl AppCopy {
    pub fn of_program(program: &Path) -> Self {
        let is_development = !is_packaged(program) && repository_around(program).is_some();
        if is_development {
            return Self::Development;
        }
        Self::Installed
    }

    const fn personal_folder_name(self) -> &'static str {
        match self {
            Self::Installed => INSTALLED_APP_FOLDER_NAME,
            Self::Development => DEVELOPMENT_APP_FOLDER_NAME,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PersonalFolders {
    root: PathBuf,
}

impl PersonalFolders {
    pub fn for_program(program: &Path, home: &Path) -> Self {
        Self::of_copy(AppCopy::of_program(program), home)
    }

    pub fn in_home(home: &Path) -> Self {
        Self::of_copy(AppCopy::Installed, home)
    }

    pub fn of_copy(copy: AppCopy, home: &Path) -> Self {
        Self {
            root: home.join(copy.personal_folder_name()),
        }
    }

    pub fn create(&self) -> io::Result<()> {
        let folders = [
            self.root.clone(),
            self.own_agent_rules(),
            self.saved_layouts(),
            self.daily_snapshots(),
            self.manual_snapshots(),
            self.data(),
            self.fish_configuration(),
            self.fish_cache(),
            self.fish_data(),
            self.downloaded_agent_rules(),
            self.downloaded_update(),
            self.logs(),
            self.all_pane_messages(),
            self.conversations(),
        ];
        folders
            .iter()
            .try_for_each(|folder| create_private_folder(folder))
    }

    pub fn create_pane_messages(&self, pane: PaneId) -> io::Result<PathBuf> {
        let folder = self.pane_messages(pane);
        create_private_folder(&folder)?;
        Ok(folder)
    }

    pub fn remove_pane_messages(&self, pane: PaneId) -> io::Result<()> {
        fs::remove_dir_all(self.pane_messages(pane))
    }

    pub fn remove_all_pane_messages(&self) -> io::Result<()> {
        remove_folder(&self.all_pane_messages())
    }

    pub fn remove_all_conversations(&self) -> io::Result<()> {
        remove_folder(&self.conversations())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn home(&self) -> PathBuf {
        self.root
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default()
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.toml")
    }

    pub fn layout_file(&self) -> PathBuf {
        self.root.join("layout.toml")
    }

    pub fn saved_layouts(&self) -> PathBuf {
        self.root.join("layouts")
    }

    pub fn daily_snapshots(&self) -> PathBuf {
        self.snapshots().join("daily")
    }

    pub fn manual_snapshots(&self) -> PathBuf {
        self.snapshots().join("manual")
    }

    pub fn way_back_file(&self) -> PathBuf {
        self.snapshots().join("before-last-change.toml")
    }

    fn snapshots(&self) -> PathBuf {
        self.root.join("snapshots")
    }

    pub fn input_fish_file(&self) -> PathBuf {
        self.root.join("input.fish")
    }

    pub fn own_agent_rules(&self) -> PathBuf {
        self.root.join("agents")
    }

    pub fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    pub fn state_file(&self) -> PathBuf {
        self.data().join("state.toml")
    }

    pub fn fish_configuration(&self) -> PathBuf {
        self.data().join("fish/configuration")
    }

    pub fn fish_cache(&self) -> PathBuf {
        self.data().join("fish/cache")
    }

    pub fn fish_data(&self) -> PathBuf {
        self.data().join("fish/data")
    }

    pub fn downloaded_agent_rules(&self) -> PathBuf {
        self.data().join("agent-rules")
    }

    pub fn downloaded_update(&self) -> PathBuf {
        self.data().join("update")
    }

    pub fn logs(&self) -> PathBuf {
        self.data().join("logs")
    }

    pub fn pane_messages(&self, pane: PaneId) -> PathBuf {
        self.all_pane_messages().join(pane.to_string())
    }

    pub fn conversations(&self) -> PathBuf {
        self.data().join("conversations")
    }

    fn all_pane_messages(&self) -> PathBuf {
        self.data().join("panes")
    }
}

fn remove_folder(folder: &Path) -> io::Result<()> {
    if !folder.exists() {
        return Ok(());
    }
    fs::remove_dir_all(folder)
}

pub fn create_private_folder(folder: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    allow_only_the_owner(&mut builder);
    builder.create(folder)
}

#[cfg(unix)]
fn allow_only_the_owner(builder: &mut DirBuilder) {
    use std::os::unix::fs::DirBuilderExt;

    const OWNER_ONLY: u32 = 0o700;
    builder.mode(OWNER_ONLY);
}

#[cfg(windows)]
const fn allow_only_the_owner(_builder: &mut DirBuilder) {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BundledFolders {
    root: PathBuf,
}

impl BundledFolders {
    pub fn of_current_program() -> Option<Self> {
        let program = env::current_exe().ok()?;
        Self::for_program(&program)
    }

    pub fn for_program(program: &Path) -> Option<Self> {
        packaged_files_of(program)
            .or_else(|| repository_around(program))
            .map(|root| Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn shell_scripts(&self) -> PathBuf {
        self.root.join("shell")
    }

    pub fn agents(&self) -> PathBuf {
        self.root.join("agents")
    }

    pub fn agent_hooks(&self) -> PathBuf {
        self.agents().join("hooks")
    }

    pub fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }

    pub fn runtime(&self) -> PathBuf {
        self.root
            .join(RUNTIME_FOLDER_NAME)
            .join(Platform::current().name())
    }

    pub fn fish_program(&self) -> PathBuf {
        self.runtime().join(fish_program_in_runtime())
    }

    pub fn make_runtime_libraries_findable(&self) -> io::Result<()> {
        search_libraries_in(&self.runtime())
    }
}

const fn fish_program_in_runtime() -> &'static str {
    match Platform::current() {
        Platform::Mac => "fish",
        Platform::Windows => "fish/usr/bin/fish.exe",
    }
}

fn is_packaged(program: &Path) -> bool {
    packaged_files_of(program).is_some()
}

fn packaged_files_of(program: &Path) -> Option<PathBuf> {
    mac_resources_of(program).or_else(|| folder_with_runtime_beside(program))
}

fn mac_resources_of(program: &Path) -> Option<PathBuf> {
    let program_folder = program.parent()?;
    if !program_folder.ends_with(MAC_PROGRAM_FOLDER) {
        return None;
    }
    Some(program_folder.with_file_name(MAC_RESOURCES_FOLDER_NAME))
}

fn folder_with_runtime_beside(program: &Path) -> Option<PathBuf> {
    program
        .parent()
        .filter(|folder| folder.join(RUNTIME_FOLDER_NAME).is_dir())
        .map(Path::to_path_buf)
}

fn repository_around(program: &Path) -> Option<PathBuf> {
    program
        .ancestors()
        .find(|folder| folder.join(REPOSITORY_MARKER).is_file())
        .map(Path::to_path_buf)
}

#[cfg(windows)]
fn search_libraries_in(folder: &Path) -> io::Result<()> {
    use windows::Win32::System::LibraryLoader::SetDllDirectoryW;
    use windows::core::HSTRING;

    unsafe { SetDllDirectoryW(&HSTRING::from(folder)) }.map_err(io::Error::from)
}

#[cfg(unix)]
const fn search_libraries_in(_folder: &Path) -> io::Result<()> {
    Ok(())
}
