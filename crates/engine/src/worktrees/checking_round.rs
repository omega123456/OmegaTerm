use std::sync::Arc;
use std::thread;

use crossbeam_channel::{Receiver, Sender, TryRecvError, select_biased, unbounded};

use super::checking::{MainWork, worktrees_to_check};
use crate::contract::worktrees::{CheckedWorktree, RepositoryPlace, WorktreeEntry, WorktreeEvent};

const CHECKS_AT_ONCE: usize = 4;

pub(crate) fn read_lists(
    places: Vec<RepositoryPlace>,
    stop: &Receiver<()>,
    send: impl Fn(WorktreeEvent) + Sync,
) {
    thread::scope(|scope| {
        let (pending, worktrees) = unbounded();
        let send = &send;
        for _ in 0..CHECKS_AT_ONCE {
            let worktrees = worktrees.clone();
            scope.spawn(move || check_worktrees(&worktrees, stop, send));
        }
        for place in places {
            let reading = ProjectReading {
                pending: pending.clone(),
                stop,
            };
            scope.spawn(move || reading.read(place, send));
        }
    });
}

fn check_worktrees(
    worktrees: &Receiver<PendingCheck>,
    stop: &Receiver<()>,
    send: &impl Fn(WorktreeEvent),
) {
    check_pending_worktrees(worktrees, stop, |check| {
        send(WorktreeEvent::Checked(check.answer()));
    });
}

pub fn check_pending_worktrees<Worktree>(
    worktrees: &Receiver<Worktree>,
    stop: &Receiver<()>,
    mut check: impl FnMut(Worktree),
) {
    while let Some(worktree) = next_worktree(worktrees, stop) {
        check(worktree);
    }
}

fn next_worktree<Worktree>(
    worktrees: &Receiver<Worktree>,
    stop: &Receiver<()>,
) -> Option<Worktree> {
    select_biased! {
        recv(stop) -> _ => None,
        recv(worktrees) -> worktree => worktree.ok(),
    }
}

struct PendingCheck {
    main: Arc<MainWork>,
    worktree: WorktreeEntry,
}

impl PendingCheck {
    fn answer(self) -> CheckedWorktree {
        let state = self.main.state_of(&self.worktree);
        CheckedWorktree {
            worktree: self.worktree,
            state,
        }
    }
}

struct ProjectReading<'round> {
    pending: Sender<PendingCheck>,
    stop: &'round Receiver<()>,
}

impl ProjectReading<'_> {
    fn read(&self, place: RepositoryPlace, send: &impl Fn(WorktreeEvent)) {
        if self.is_stopped() {
            return;
        }
        let listed = worktrees_to_check(&place.main_folder);
        if self.is_stopped() {
            return;
        }
        let worktrees = match listed {
            Ok(worktrees) => worktrees,
            Err(problem) => {
                let problem = problem.into();
                return send(WorktreeEvent::ListNotRead { place, problem });
            }
        };
        let main_folder = place.main_folder.clone();
        let main_entry = worktrees.first().cloned();
        let linked_worktrees = worktrees
            .iter()
            .filter(|worktree| !worktree.is_main)
            .cloned()
            .collect();
        send(WorktreeEvent::ListRead { place, worktrees });
        if self.is_stopped() {
            return;
        }
        let main = MainWork::read(&main_folder, main_entry.as_ref());
        self.queue_checks(main, linked_worktrees);
    }

    fn queue_checks(&self, main: MainWork, worktrees: Vec<WorktreeEntry>) {
        let main = Arc::new(main);
        let mut checks = worktrees.into_iter().map(|worktree| PendingCheck {
            main: Arc::clone(&main),
            worktree,
        });
        let _ = checks.try_for_each(|check| self.queue(check));
    }

    fn queue(&self, check: PendingCheck) -> Option<()> {
        select_biased! {
            recv(self.stop) -> _ => None,
            send(self.pending, check) -> sent => sent.ok(),
        }
    }

    fn is_stopped(&self) -> bool {
        !matches!(self.stop.try_recv(), Err(TryRecvError::Empty))
    }
}
