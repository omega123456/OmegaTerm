use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

const NEW_APP: &str = "new.app";
const OLD_APP: &str = "old.app";
const SCRIPT_PROGRAM: &str = "/usr/bin/osascript";

pub const MOVES_WITH_PUTTING_BACK: &str =
    r#"mv "$1" "$3" && { mv "$2" "$1" || { mv "$3" "$1"; false; }; }"#;

const ASK_FOR_RIGHTS_AND_MOVE: &str = r#"on run {moves, installedApp, newApp, oldApp}
    set places to quoted form of installedApp & " " & quoted form of newApp & " " & quoted form of oldApp
    do shell script "/bin/sh -c " & quoted form of moves & " moves " & places with administrator privileges
end run"#;

pub struct AppReplacement {
    installed_app: PathBuf,
    working_folder: TempDir,
}

impl AppReplacement {
    pub fn of(installed_app: &Path) -> io::Result<Self> {
        Ok(Self {
            installed_app: installed_app.into(),
            working_folder: TempDir::new()?,
        })
    }

    pub fn new_app(&self) -> PathBuf {
        self.working_folder.path().join(NEW_APP)
    }

    fn old_app(&self) -> PathBuf {
        self.working_folder.path().join(OLD_APP)
    }

    pub fn finish(self) -> io::Result<()> {
        let outcome = self.exchange_apps();
        if !self.installed_app.exists() {
            let kept_folder = self.working_folder.keep();
            log::error!("The old version is in {}", kept_folder.display());
        }
        outcome
    }

    fn exchange_apps(&self) -> io::Result<()> {
        match fs::rename(&self.installed_app, self.old_app()) {
            Ok(()) => self.move_new_app_in(),
            Err(problem) if problem.kind() == ErrorKind::PermissionDenied => {
                self.exchange_apps_with_more_rights()
            }
            Err(problem) => Err(problem),
        }
    }

    fn move_new_app_in(&self) -> io::Result<()> {
        fs::rename(self.new_app(), &self.installed_app).or_else(|problem| {
            fs::rename(self.old_app(), &self.installed_app)?;
            Err(problem)
        })
    }

    fn exchange_apps_with_more_rights(&self) -> io::Result<()> {
        let status = Command::new(SCRIPT_PROGRAM)
            .arg("-e")
            .arg(ASK_FOR_RIGHTS_AND_MOVE)
            .arg(MOVES_WITH_PUTTING_BACK)
            .arg(&self.installed_app)
            .arg(self.new_app())
            .arg(self.old_app())
            .status()?;
        if status.success() {
            return Ok(());
        }
        Err(ErrorKind::PermissionDenied.into())
    }
}
