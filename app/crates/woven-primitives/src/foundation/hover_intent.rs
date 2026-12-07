use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Open,
    Wait(Duration),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    Waiting(Instant),
    Open,
}

#[derive(Clone, Debug)]
pub struct Intent {
    delay: Duration,
    grace: Duration,
    phase: Phase,
    closed: Option<Instant>,
}

impl Intent {
    pub const fn new(delay: Duration) -> Self {
        Self {
            delay,
            grace: Duration::ZERO,
            phase: Phase::Idle,
            closed: None,
        }
    }

    pub const fn with_grace(self, grace: Duration) -> Self {
        Self { grace, ..self }
    }

    pub fn enter(&mut self, now: Instant) -> Next {
        let soon = self
            .closed
            .is_some_and(|closed| now.duration_since(closed) < self.grace);
        if self.phase == Phase::Open || soon {
            self.phase = Phase::Open;
            return Next::Open;
        }
        self.phase = Phase::Waiting(now);
        Next::Wait(self.delay)
    }

    pub fn restart(&mut self, now: Instant) -> Option<Duration> {
        matches!(self.phase, Phase::Waiting(_)).then(|| {
            self.phase = Phase::Waiting(now);
            self.delay
        })
    }

    pub fn due(&mut self, now: Instant) -> bool {
        let due =
            matches!(self.phase, Phase::Waiting(since) if now.duration_since(since) >= self.delay);
        if due {
            self.phase = Phase::Open;
        }
        due
    }

    pub fn early(&self, now: Instant) -> Option<Duration> {
        self.wake().map(|at| at.saturating_duration_since(now))
    }

    pub fn leave(&mut self) {
        self.phase = Phase::Idle;
    }

    pub fn close(&mut self, now: Instant) {
        if self.phase == Phase::Open {
            self.closed = Some(now);
        }
        self.phase = Phase::Idle;
    }

    pub fn is_open(&self) -> bool {
        self.phase == Phase::Open
    }

    pub fn is_waiting(&self) -> bool {
        matches!(self.phase, Phase::Waiting(_))
    }

    pub fn wake(&self) -> Option<Instant> {
        match self.phase {
            Phase::Waiting(since) => Some(since + self.delay),
            Phase::Idle | Phase::Open => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct HoverGroup {
    delay: Duration,
    grace: Duration,
    closed: Option<Instant>,
    open: bool,
}

impl HoverGroup {
    pub const fn new(delay: Duration, grace: Duration) -> Self {
        Self {
            delay,
            grace,
            closed: None,
            open: false,
        }
    }

    pub fn enter(&mut self, now: Instant) -> Next {
        if self.warm(now) {
            self.open = true;
            return Next::Open;
        }
        Next::Wait(self.delay)
    }

    pub fn opened(&mut self) {
        self.open = true;
    }

    pub fn closed(&mut self, now: Instant) {
        if self.warm(now) {
            self.closed = Some(now);
        }
        self.open = false;
    }

    pub fn warm(&self, now: Instant) -> bool {
        self.open
            || self
                .closed
                .is_some_and(|closed| now.saturating_duration_since(closed) < self.grace)
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn delay(&self) -> Duration {
        self.delay
    }

    pub fn grace(&self) -> Duration {
        self.grace
    }
}

impl Default for HoverGroup {
    fn default() -> Self {
        Self::new(Duration::from_millis(500), Duration::from_millis(400))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DELAY: Duration = Duration::from_millis(500);
    const GRACE: Duration = Duration::from_millis(400);
    const MS: Duration = Duration::from_millis(1);

    fn intent() -> (Intent, Instant) {
        (Intent::new(DELAY).with_grace(GRACE), Instant::now())
    }

    #[test]
    fn an_early_wake_waits_out_what_is_left() {
        let (mut intent, at) = intent();
        intent.enter(at);
        assert!(!intent.due(at + DELAY - 3 * MS));
        assert_eq!(intent.early(at + DELAY - 3 * MS), Some(3 * MS));
        assert!(intent.due(at + DELAY));
        assert_eq!(intent.early(at + DELAY), None, "an open one waits on");
        intent.close(at + DELAY);
        intent.enter(at + DELAY + GRACE);
        intent.leave();
        assert_eq!(
            intent.early(at + DELAY + GRACE),
            None,
            "a left one waits on"
        );
    }

    #[test]
    fn it_opens_after_its_delay_and_not_before() {
        let (mut intent, at) = intent();
        assert_eq!(intent.enter(at), Next::Wait(DELAY));
        assert_eq!(intent.wake(), Some(at + DELAY));
        assert!(!intent.due(at + DELAY - MS), "it opened before its delay");
        assert!(intent.due(at + DELAY));
        assert!(intent.is_open());
    }

    #[test]
    fn a_move_waits_the_delay_again() {
        let (mut intent, at) = intent();
        intent.enter(at);
        assert_eq!(intent.restart(at + DELAY / 2), Some(DELAY));
        assert!(
            !intent.due(at + DELAY),
            "it opened a delay after the pointer came, not rested"
        );
        assert!(intent.due(at + DELAY / 2 + DELAY));
        assert_eq!(
            intent.restart(at + 2 * DELAY),
            None,
            "an open one waited again"
        );
    }

    #[test]
    fn right_after_another_closed_it_opens_at_once_within_its_grace_and_not_after() {
        let (mut intent, at) = intent();
        intent.enter(at);
        intent.due(at + DELAY);
        let closed = at + 2 * DELAY;
        intent.close(closed);
        assert_eq!(intent.enter(closed + GRACE - MS), Next::Open);
        intent.close(closed + GRACE);
        let later = closed + GRACE + GRACE;
        assert_eq!(
            intent.enter(later),
            Next::Wait(DELAY),
            "it opened at once past its grace"
        );
    }

    #[test]
    fn without_a_grace_only_an_open_one_opens_the_next_at_once() {
        let at = Instant::now();
        let mut intent = Intent::new(DELAY);
        intent.enter(at);
        intent.due(at + DELAY);
        intent.close(at + DELAY);
        assert_eq!(intent.enter(at + DELAY), Next::Wait(DELAY));
    }

    #[test]
    fn a_second_thing_takes_the_firsts_place() {
        let (mut intent, at) = intent();
        intent.enter(at);
        intent.due(at + DELAY);
        assert_eq!(intent.enter(at + DELAY + MS), Next::Open);
        assert!(intent.is_open());
        assert_eq!(intent.wake(), None);
    }

    #[test]
    fn leaving_before_the_delay_opens_nothing() {
        let (mut intent, at) = intent();
        intent.enter(at);
        intent.leave();
        assert!(!intent.due(at + DELAY), "it opened after the pointer left");
        assert!(!intent.is_open());
        assert_eq!(
            intent.enter(at + DELAY),
            Next::Wait(DELAY),
            "a leave counted as a close for the grace"
        );
    }

    #[test]
    fn no_wake_up_while_nothing_is_hovered() {
        let (mut intent, at) = intent();
        assert_eq!(intent.wake(), None);
        intent.enter(at);
        intent.leave();
        assert_eq!(intent.wake(), None);
        intent.enter(at);
        intent.close(at);
        assert_eq!(intent.wake(), None);
        intent.enter(at);
        intent.due(at + DELAY);
        assert_eq!(intent.wake(), None);
        intent.close(at + DELAY);
        assert_eq!(intent.wake(), None);
        assert_eq!(intent.restart(at + DELAY), None);
    }

    fn group() -> (HoverGroup, Instant) {
        (HoverGroup::new(DELAY, GRACE), Instant::now())
    }

    #[test]
    fn a_cold_group_makes_the_first_trigger_wait_its_delay() {
        let (mut group, at) = group();
        assert!(!group.warm(at));
        assert_eq!(group.enter(at), Next::Wait(DELAY));
        assert!(!group.is_open());
    }

    #[test]
    fn a_sibling_opens_at_once_while_another_is_open() {
        let (mut group, at) = group();
        group.enter(at);
        group.opened();
        assert_eq!(group.enter(at + DELAY), Next::Open);
        assert!(group.is_open());
    }

    #[test]
    fn a_sibling_opens_at_once_within_the_grace_after_one_closes() {
        let (mut group, at) = group();
        group.opened();
        group.closed(at);
        assert!(!group.is_open());
        assert_eq!(group.enter(at + GRACE - MS), Next::Open);
        assert!(group.is_open());
    }

    #[test]
    fn the_group_cools_down_after_its_grace() {
        let (mut group, at) = group();
        group.opened();
        group.closed(at);
        assert_eq!(group.enter(at + GRACE), Next::Wait(DELAY));
        assert!(!group.warm(at + GRACE));
    }

    #[test]
    fn a_trigger_left_before_it_opened_does_not_warm_the_group() {
        let (mut group, at) = group();
        assert_eq!(group.enter(at), Next::Wait(DELAY));
        group.closed(at + DELAY / 2);
        assert_eq!(group.enter(at + DELAY / 2 + MS), Next::Wait(DELAY));
    }

    #[test]
    fn hopping_across_siblings_keeps_the_group_warm() {
        let (mut group, at) = group();
        group.opened();
        let mut now = at;
        for _ in 0..5 {
            group.closed(now);
            now += GRACE - MS;
            assert_eq!(group.enter(now), Next::Open);
        }
        group.closed(now);
        assert_eq!(group.enter(now + GRACE), Next::Wait(DELAY));
    }

    #[test]
    fn a_late_close_from_the_previous_trigger_keeps_the_grace_running() {
        let (mut group, at) = group();
        group.opened();
        assert_eq!(group.enter(at), Next::Open);
        group.closed(at);
        group.closed(at + GRACE / 2);
        assert_eq!(group.enter(at + GRACE / 2 + GRACE - MS), Next::Open);
    }

    #[test]
    fn the_default_group_uses_wovens_hover_timings() {
        let group = HoverGroup::default();
        assert_eq!(group.delay(), Duration::from_millis(500));
        assert_eq!(group.grace(), Duration::from_millis(400));
    }
}
