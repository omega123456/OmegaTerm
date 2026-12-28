use std::fs;
use std::path::{Path, PathBuf};

pub struct SampleCheckout {
    pub main: PathBuf,
    places: PathBuf,
}

impl SampleCheckout {
    pub fn named(name: &str, places: &Path) -> Self {
        let main = places.join(name);
        let git = main.join(".git");
        fs::create_dir_all(&git).unwrap();
        fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        Self {
            main,
            places: places.into(),
        }
    }

    pub fn worktree(&self, name: &str) -> PathBuf {
        let folder = self.places.join(name);
        let git = self.main.join(".git/worktrees").join(name);
        fs::create_dir(&folder).unwrap();
        fs::create_dir_all(&git).unwrap();
        fs::write(git.join("HEAD"), format!("ref: refs/heads/{name}\n")).unwrap();
        fs::write(git.join("commondir"), "../..\n").unwrap();
        fs::write(folder.join(".git"), format!("gitdir: {}\n", git.display())).unwrap();
        folder
    }
}
