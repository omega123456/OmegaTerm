use std::path::Path;

use crate::contract::shells::Platform;

const SLASHES: [char; 2] = ['\\', '/'];
const START_OF_SYSTEM_PATHS: &str = "??";
const SERVER_NAMES_OF_DEVICES: [&str; 2] = [".", "?"];

#[derive(Clone, Copy, Debug)]
pub struct PathFromOutput<'path> {
    pub path: &'path Path,
    pub current_folder: Option<&'path Path>,
}

impl PathFromOutput<'_> {
    pub fn may_be_looked_up(self, platform: Platform) -> bool {
        match platform {
            Platform::Mac => true,
            Platform::Windows => {
                !is_network_path(self.path) || self.is_on_share_of_current_folder()
            }
        }
    }

    fn is_on_share_of_current_folder(self) -> bool {
        let share = Share::of(self.path);
        share.is_some() && share == self.current_folder.and_then(Share::of)
    }
}

fn is_network_path(path: &Path) -> bool {
    let path = path.to_string_lossy();
    after_two_slashes(&path).is_some() || is_system_path(&path)
}

fn is_system_path(path: &str) -> bool {
    path.strip_prefix(SLASHES)
        .is_some_and(|after_slash| after_slash.starts_with(START_OF_SYSTEM_PATHS))
}

fn after_two_slashes(path: &str) -> Option<&str> {
    path.strip_prefix(SLASHES)?.strip_prefix(SLASHES)
}

#[derive(Eq, PartialEq)]
struct Share {
    server: String,
    name: String,
}

impl Share {
    fn of(path: &Path) -> Option<Self> {
        let path = path.to_string_lossy().to_lowercase();
        let mut parts = after_two_slashes(&path)?.split(SLASHES);
        let share = Self {
            server: parts.next()?.into(),
            name: parts.next()?.into(),
        };
        share.is_ordinary().then_some(share)
    }

    fn is_ordinary(&self) -> bool {
        let is_complete = !self.server.is_empty() && !self.name.is_empty();
        let is_device = SERVER_NAMES_OF_DEVICES.contains(&self.server.as_str());
        is_complete && !is_device
    }
}
