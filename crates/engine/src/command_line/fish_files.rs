use std::fmt::Write as _;
use std::fs::OpenOptions;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use super::session::levels::LevelNumber;
use crate::contract::colour_roles::ColourRole;
use crate::folders::create_private_folder;
use crate::shells::remote::questions::SHELL_PROMPT_MARKER;
use crate::terminal::colour_marks::mark_of;

const FISH_ROLE_PREFIX: &str = "fish_";
const VALUE_END: char = '\0';
const LEVEL_FOLDER_PREFIX: &str = "level-";

#[derive(Clone, Debug)]
pub struct FishFiles {
    folder: PathBuf,
}

impl FishFiles {
    pub fn of_folder(folder: &Path) -> Self {
        Self {
            folder: folder.into(),
        }
    }

    pub fn folder_of_level(pane_folder: &Path, level: LevelNumber) -> PathBuf {
        if level == LevelNumber::FIRST {
            return pane_folder.into();
        }
        pane_folder.join(format!("{LEVEL_FOLDER_PREFIX}{level}"))
    }

    pub fn in_folder(folder: &Path) -> io::Result<Self> {
        create_private_folder(folder)?;
        let files = Self::of_folder(folder);
        write_private(&files.colours(), &colour_script())?;
        write_private(&files.message(), "")?;
        write_private(&files.names_script(), "")?;
        write_private(&files.names(), "")?;
        write_private(&files.command(), "")?;
        create_private_folder(&files.no_programs())?;
        Ok(files)
    }

    pub fn write_message(&self, values: &[String]) -> io::Result<()> {
        let message = values.iter().fold(String::new(), |mut message, value| {
            message.push_str(value);
            message.push(VALUE_END);
            message
        });
        write_private(&self.message(), &message)
    }

    pub fn write_names_script(&self, script: &str) -> io::Result<()> {
        write_private(&self.names_script(), script)
    }

    pub fn names(&self) -> PathBuf {
        self.folder.join("names")
    }

    pub fn shell_prompt_marker(&self) -> PathBuf {
        self.folder.join(SHELL_PROMPT_MARKER)
    }

    pub fn no_programs(&self) -> PathBuf {
        self.folder.join("no-programs")
    }

    fn command(&self) -> PathBuf {
        self.folder.join("command")
    }

    fn colours(&self) -> PathBuf {
        self.folder.join("colours.fish")
    }

    fn message(&self) -> PathBuf {
        self.folder.join("message")
    }

    fn names_script(&self) -> PathBuf {
        self.folder.join("names.fish")
    }
}

pub fn write_private(file: &Path, text: &str) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    allow_only_the_owner(&mut options);
    options.open(file)?.write_all(text.as_bytes())
}

#[cfg(unix)]
fn allow_only_the_owner(options: &mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;

    const OWNER_ONLY: u32 = 0o600;
    options.mode(OWNER_ONLY);
}

#[cfg(windows)]
const fn allow_only_the_owner(_options: &mut OpenOptions) {}

pub fn colour_script() -> String {
    let fish_roles = ColourRole::ALL
        .iter()
        .filter(|role| role.name().starts_with(FISH_ROLE_PREFIX));
    let mut script = String::from("set -g fish_term24bit 1\n");
    for role in fish_roles {
        let colour = format!("{:06x}", mark_of(*role).to_hex());
        let option = colour_option(*role);
        let _ = writeln!(script, "set -g {} {option}{colour}", role.name());
    }
    script
}

const fn colour_option(role: ColourRole) -> &'static str {
    if is_background(role) {
        return "--background=";
    }
    ""
}

const fn is_background(role: ColourRole) -> bool {
    matches!(
        role,
        ColourRole::FishColorSelection
            | ColourRole::FishColorSearchMatch
            | ColourRole::FishPagerColorBackground
            | ColourRole::FishPagerColorSecondaryBackground
            | ColourRole::FishPagerColorSelectedBackground
    )
}
