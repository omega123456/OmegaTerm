use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Command;

use semver::Version;

use crate::application::own_folders::INSTALLED_APP;

const SIGNING_CERTIFICATE: &str = include_str!("../../../../packaging/mac/certificate-sha1.txt");
const EXCHANGE_APPS: &str = include_str!("exchange_apps.sh");
const NAME_IN_MESSAGES: &str = "exchange-apps";
const SCRIPT_PROGRAM: &str = "/usr/bin/osascript";
const SHARED_TEMPORARY_FOLDER: &str = "/private/tmp";

pub const RUN_AS_ADMINISTRATOR: &str = include_str!("run_as_administrator.applescript");

#[derive(Clone, Debug)]
pub struct PrivilegedExchange {
    pub installed_app: PathBuf,
    pub new_app: PathBuf,
    pub needed_signature: String,
    pub temporary_folder: PathBuf,
}

impl PrivilegedExchange {
    pub fn with_release(installed_app: &Path, new_app: &Path, version: &Version) -> Self {
        Self {
            installed_app: installed_app.into(),
            new_app: new_app.into(),
            needed_signature: signature_of_release(version),
            temporary_folder: SHARED_TEMPORARY_FOLDER.into(),
        }
    }

    pub fn shell_arguments(self) -> [OsString; 6] {
        [
            EXCHANGE_APPS.into(),
            NAME_IN_MESSAGES.into(),
            self.installed_app.into(),
            self.new_app.into(),
            self.needed_signature.into(),
            self.temporary_folder.into(),
        ]
    }

    pub fn ask_and_carry_out(self) -> io::Result<()> {
        let answer = Command::new(SCRIPT_PROGRAM)
            .env_clear()
            .arg("-e")
            .arg(RUN_AS_ADMINISTRATOR)
            .args(self.shell_arguments())
            .output()?;
        if answer.status.success() {
            return Ok(());
        }
        let reason = String::from_utf8_lossy(&answer.stderr);
        log::error!(
            "The apps were not exchanged as administrator: {}",
            reason.trim()
        );
        Err(ErrorKind::PermissionDenied.into())
    }
}

pub fn identity_of_release(version: &Version) -> String {
    let identifier = INSTALLED_APP.identifier;
    format!(r#"identifier "{identifier}" and info[CFBundleShortVersionString] = "{version}""#)
}

pub fn signature_of_release(version: &Version) -> String {
    let identity = identity_of_release(version);
    let certificate: String = SIGNING_CERTIFICATE
        .chars()
        .filter(char::is_ascii_hexdigit)
        .collect();
    format!(r#"{identity} and certificate leaf = H"{certificate}""#)
}
