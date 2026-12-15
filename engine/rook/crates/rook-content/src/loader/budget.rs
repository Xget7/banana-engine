//! Charge only loader work. Simulation, script execution and packet creation
//! between polls must not eat the allowance of a different loader.
use std::cell::Cell;
use std::time::{Duration, Instant};

thread_local! {
    static REMAINING: Cell<Option<Duration>> = const { Cell::new(None) };
}

/// A host that doesn't pace frames retains the per-poll slice.
pub(super) fn begin_load_frame(micros: u32) {
    REMAINING.set((micros != 0).then(|| Duration::from_micros(u64::from(micros))));
}

pub(super) fn poll(work: impl FnOnce(Duration)) {
    let budget = REMAINING.get();
    let left = budget.unwrap_or(Duration::from_millis(4));
    if left.is_zero() {
        return;
    }
    let start = Instant::now();
    work(left);
    if budget.is_some() {
        REMAINING.set(Some(left.saturating_sub(start.elapsed())));
    }
}

#[test]
fn exhaustion_persists_across_polls_until_next_frame() {
    begin_load_frame(100);
    poll(|left| {
        assert_eq!(left, Duration::from_micros(100));
        let start = Instant::now();
        while start.elapsed() < left {
            std::hint::spin_loop();
        }
    });
    poll(|_| panic!("snapshot got a fresh allowance"));
    begin_load_frame(1200);
    let mut ran = false;
    poll(|left| ran = left == Duration::from_micros(1200));
    assert!(ran);
    begin_load_frame(0);
    poll(|left| assert_eq!(left, Duration::from_millis(4)));
}
