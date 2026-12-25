use std::path::Path;
use std::time::Duration;

use crossbeam_channel::never;

use crate::git::{GitProblem, GitWork};

const PATIENCE: Duration = Duration::from_secs(30);

pub fn small_work(folder: &Path, arguments: &[&str]) -> Result<(), GitProblem> {
    let work = GitWork {
        folder,
        arguments: arguments.iter().map(Into::into).collect(),
        search_path: None,
        patience: Some(PATIENCE),
        stop: &never(),
    };
    work.run()
}
