use std::time::{Duration, Instant};

use gpui::App;

pub const SETTLING: Duration = Duration::from_millis(500);

#[derive(Clone, Debug)]
pub struct Settling {
    started: Option<Instant>,
    hold: Duration,
}

impl Settling {
    pub const fn new(hold: Duration) -> Self {
        Self {
            started: None,
            hold,
        }
    }

    pub fn start(&mut self, cx: &App) {
        self.start_at(cx.background_executor().now());
    }

    pub fn start_at(&mut self, now: Instant) {
        self.started = Some(now);
    }

    pub fn settled(&self, cx: &App) -> bool {
        self.settled_at(cx.background_executor().now())
    }

    pub fn settled_at(&self, now: Instant) -> bool {
        self.remaining_at(now).is_none()
    }

    pub fn remaining(&self, cx: &App) -> Option<Duration> {
        self.remaining_at(cx.background_executor().now())
    }

    pub fn remaining_at(&self, now: Instant) -> Option<Duration> {
        let started = self.started?;
        let until = started + self.hold;
        (now < until).then(|| until - now)
    }

    pub fn hold(&self) -> Duration {
        self.hold
    }

    pub fn reset(&mut self) {
        self.started = None;
    }
}

impl Default for Settling {
    fn default() -> Self {
        Self::new(SETTLING)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn a_guard_never_started_admits_at_once() {
        let settling = Settling::default();
        assert!(settling.settled_at(Instant::now()));
        assert_eq!(settling.hold(), SETTLING);
    }

    #[test]
    fn a_started_guard_blocks_for_its_hold_and_counts_down() {
        let at = Instant::now();
        let mut settling = Settling::default();
        settling.start_at(at);
        assert!(!settling.settled_at(at));
        assert_eq!(settling.remaining_at(at + 200 * MS), Some(300 * MS));
        assert!(!settling.settled_at(at + SETTLING - MS));
        assert!(settling.settled_at(at + SETTLING));
        assert_eq!(settling.remaining_at(at + SETTLING), None);
    }

    #[test]
    fn restarting_a_guard_blocks_again_from_the_restart() {
        let at = Instant::now();
        let mut settling = Settling::default();
        settling.start_at(at);
        settling.start_at(at + SETTLING);
        assert!(!settling.settled_at(at + SETTLING + MS));
        settling.reset();
        assert!(settling.settled_at(at + SETTLING + MS));
    }

    #[gpui::test]
    fn a_settling_guard_blocks_before_half_a_second_and_admits_from_then_on(
        cx: &mut TestAppContext,
    ) {
        let mut settling = Settling::default();
        cx.update(|cx| {
            assert!(settling.settled(cx));
            settling.start(cx);
            assert!(!settling.settled(cx));
        });
        cx.executor().advance_clock(SETTLING - MS);
        cx.update(|cx| {
            assert!(!settling.settled(cx));
            assert_eq!(settling.remaining(cx), Some(MS));
        });
        cx.executor().advance_clock(MS);
        cx.update(|cx| assert!(settling.settled(cx)));
        cx.executor().advance_clock(SETTLING);
        cx.update(|cx| assert!(settling.settled(cx)));
    }

    #[gpui::test]
    fn a_settling_guard_leaves_no_task_behind(cx: &mut TestAppContext) {
        let mut settling = Settling::default();
        cx.update(|cx| settling.start(cx));
        assert!(!cx.executor().tick(), "starting the guard spawned work");
        cx.executor().advance_clock(SETTLING);
        cx.run_until_parked();
        cx.update(|cx| assert!(settling.settled(cx)));
    }
}
