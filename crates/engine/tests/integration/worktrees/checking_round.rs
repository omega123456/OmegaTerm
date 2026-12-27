use crossbeam_channel::{bounded, unbounded};
use omegaterm_engine::worktrees::checking_round::check_pending_worktrees;

#[test]
fn a_check_can_stop_the_workers_before_they_take_more_queued_work() {
    let (queued, worktrees) = unbounded();
    let first = "first";
    let next = "next";
    queued.send(first).unwrap();
    queued.send(next).unwrap();
    drop(queued);
    let (stop_sender, stop) = bounded(1);
    let mut stop_sender = Some(stop_sender);
    let mut checked = Vec::new();

    check_pending_worktrees(&worktrees, &stop, |worktree| {
        checked.push(worktree);
        drop(stop_sender.take());
    });

    assert_eq!(checked, [first]);
    assert_eq!(worktrees.try_recv().unwrap(), next);
}
