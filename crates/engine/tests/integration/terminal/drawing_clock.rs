use std::time::{Duration, Instant};

use omegaterm_engine::terminal::drawing_clock::DrawingClock;

const SHORT_WAIT: Duration = Duration::from_millis(2);
const HALF_A_WINDOWS_TICK: Duration = Duration::from_millis(8);
const LONGEST_WAIT: Duration = Duration::from_secs(1);
const WAITS: usize = 21;

fn time_until_ring(clock: &mut DrawingClock) -> Duration {
    let start = Instant::now();
    clock.ring_at(Some(start + SHORT_WAIT));
    let ring = clock.rings().recv_timeout(LONGEST_WAIT);
    clock.note_ring();
    ring.expect("the clock rings") - start
}

#[test]
fn a_short_wait_does_not_last_until_the_next_tick_of_windows() {
    let mut clock = DrawingClock::start();
    let mut waits: Vec<Duration> = (0..WAITS).map(|_| time_until_ring(&mut clock)).collect();
    waits.sort_unstable();

    assert!(waits[0] >= SHORT_WAIT);
    let median = waits[WAITS / 2];
    assert!(median < HALF_A_WINDOWS_TICK, "{median:?}");
}

#[test]
fn a_running_clock_rings_once() {
    let mut clock = DrawingClock::start();
    let soon = Instant::now() + SHORT_WAIT;
    clock.ring_at(Some(soon));
    clock.ring_at(Some(soon));
    let rings = clock.rings();

    assert!(rings.recv_timeout(LONGEST_WAIT).is_ok());
    clock.note_ring();
    clock.ring_at(None);

    let later = Instant::now() + SHORT_WAIT;
    clock.ring_at(Some(later));
    let next_ring = rings.recv_timeout(LONGEST_WAIT);
    assert!(next_ring.is_ok_and(|ring| ring >= later));
}
