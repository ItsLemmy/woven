use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Gone,
    Entering,
    Present,
    Exiting,
}

#[derive(Clone, Debug)]
pub struct Presence {
    phase: Phase,
    since: Option<Instant>,
    enter: Duration,
    exit: Duration,
    generation: u32,
}

impl Presence {
    pub const fn new(enter: Duration, exit: Duration) -> Self {
        Self {
            phase: Phase::Gone,
            since: None,
            enter,
            exit,
            generation: 0,
        }
    }

    pub fn set(&mut self, open: bool, now: Instant, still: bool) -> Option<Duration> {
        if open == self.open() {
            return None;
        }
        let shown = self.progress(now);
        self.generation = self.generation.wrapping_add(1);
        let (moving, rest, length, done) = match open {
            true => (Phase::Entering, Phase::Present, self.enter, shown),
            false => (Phase::Exiting, Phase::Gone, self.exit, 1. - shown),
        };
        if still || length.is_zero() {
            self.phase = rest;
            self.since = None;
            return None;
        }
        let elapsed = length.mul_f32(done.clamp(0., 1.));
        self.phase = moving;
        self.since = Some(now.checked_sub(elapsed).unwrap_or(now));
        Some(length - elapsed)
    }

    pub fn finish(&mut self, now: Instant) {
        if self.remaining(now).is_some_and(|left| left.is_zero()) {
            self.settle();
        }
    }

    pub fn settle(&mut self) {
        self.phase = match self.phase {
            Phase::Entering | Phase::Present => Phase::Present,
            Phase::Exiting | Phase::Gone => Phase::Gone,
        };
        self.since = None;
    }

    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        let length = match self.phase {
            Phase::Entering => self.enter,
            Phase::Exiting => self.exit,
            Phase::Gone | Phase::Present => return None,
        };
        let since = self.since?;
        Some(length.saturating_sub(now.saturating_duration_since(since)))
    }

    pub fn progress(&self, now: Instant) -> f32 {
        let part = |length: Duration| match (self.since, length.is_zero()) {
            (Some(since), false) => (now.saturating_duration_since(since).as_secs_f32()
                / length.as_secs_f32())
            .clamp(0., 1.),
            _ => 1.,
        };
        match self.phase {
            Phase::Gone => 0.,
            Phase::Present => 1.,
            Phase::Entering => part(self.enter),
            Phase::Exiting => 1. - part(self.exit),
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn open(&self) -> bool {
        matches!(self.phase, Phase::Entering | Phase::Present)
    }

    pub fn moving(&self) -> bool {
        matches!(self.phase, Phase::Entering | Phase::Exiting)
    }

    pub fn mounted(&self) -> bool {
        self.phase != Phase::Gone
    }

    pub fn generation(&self) -> u32 {
        self.generation
    }
}

impl Default for Presence {
    fn default() -> Self {
        Self::new(Duration::from_millis(110), Duration::from_millis(110))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTER: Duration = Duration::from_millis(100);
    const EXIT: Duration = Duration::from_millis(200);
    const MS: Duration = Duration::from_millis(1);

    fn presence() -> (Presence, Instant) {
        (Presence::new(ENTER, EXIT), Instant::now())
    }

    #[test]
    fn a_new_presence_is_gone_and_unmounted() {
        let (presence, at) = presence();
        assert_eq!(presence.phase(), Phase::Gone);
        assert!(!presence.mounted());
        assert!(!presence.open());
        assert_eq!(presence.progress(at), 0.);
        assert_eq!(presence.generation(), 0);
        assert_eq!(presence.remaining(at), None);
    }

    #[test]
    fn opening_enters_for_its_duration_then_is_present() {
        let (mut presence, at) = presence();
        assert_eq!(presence.set(true, at, false), Some(ENTER));
        assert_eq!(presence.phase(), Phase::Entering);
        assert!(presence.mounted() && presence.open() && presence.moving());
        assert_eq!(presence.progress(at), 0.);
        assert!((presence.progress(at + ENTER / 2) - 0.5).abs() < 0.001);
        presence.finish(at + ENTER - MS);
        assert_eq!(presence.phase(), Phase::Entering, "it finished early");
        presence.finish(at + ENTER);
        assert_eq!(presence.phase(), Phase::Present);
        assert_eq!(presence.progress(at + ENTER), 1.);
        assert!(!presence.moving());
    }

    #[test]
    fn closing_exits_for_its_duration_and_stays_mounted_until_gone() {
        let (mut presence, at) = presence();
        presence.set(true, at, true);
        assert_eq!(presence.set(false, at, false), Some(EXIT));
        assert_eq!(presence.phase(), Phase::Exiting);
        assert!(presence.mounted() && !presence.open());
        assert_eq!(presence.progress(at), 1.);
        assert!((presence.progress(at + EXIT / 4) - 0.75).abs() < 0.001);
        presence.finish(at + EXIT);
        assert_eq!(presence.phase(), Phase::Gone);
        assert!(!presence.mounted());
        assert_eq!(presence.progress(at + EXIT), 0.);
    }

    #[test]
    fn still_motion_jumps_straight_to_the_resting_phase() {
        let (mut presence, at) = presence();
        assert_eq!(presence.set(true, at, true), None);
        assert_eq!(presence.phase(), Phase::Present);
        assert_eq!(presence.progress(at), 1.);
        assert_eq!(presence.set(false, at, true), None);
        assert_eq!(presence.phase(), Phase::Gone);
        assert_eq!(presence.generation(), 2);
    }

    #[test]
    fn a_zero_duration_behaves_like_still_motion() {
        let at = Instant::now();
        let mut presence = Presence::new(Duration::ZERO, Duration::ZERO);
        assert_eq!(presence.set(true, at, false), None);
        assert_eq!(presence.phase(), Phase::Present);
        assert_eq!(presence.set(false, at, false), None);
        assert_eq!(presence.phase(), Phase::Gone);
    }

    #[test]
    fn setting_the_same_state_again_changes_nothing() {
        let (mut presence, at) = presence();
        presence.set(true, at, false);
        let generation = presence.generation();
        assert_eq!(presence.set(true, at + MS, false), None);
        assert_eq!(presence.generation(), generation);
        assert_eq!(presence.phase(), Phase::Entering);
        assert!(presence.set(false, at, false).is_some());
        assert_eq!(presence.set(false, at + MS, false), None);
        let mut gone = Presence::new(ENTER, EXIT);
        assert_eq!(gone.set(false, at, false), None);
        assert_eq!(gone.generation(), 0);
    }

    #[test]
    fn reopening_mid_exit_reverses_from_where_it_was() {
        let (mut presence, at) = presence();
        presence.set(true, at, true);
        presence.set(false, at, false);
        let midway = at + EXIT / 4;
        let shown = presence.progress(midway);
        let left = presence.set(true, midway, false).unwrap();
        assert_eq!(presence.phase(), Phase::Entering);
        assert!(
            (presence.progress(midway) - shown).abs() < 0.001,
            "it jumped"
        );
        assert!((left.as_secs_f32() - ENTER.as_secs_f32() * 0.25).abs() < 0.001);
        presence.finish(midway + left);
        assert_eq!(presence.phase(), Phase::Present);
    }

    #[test]
    fn closing_mid_entry_reverses_from_where_it_was() {
        let (mut presence, at) = presence();
        presence.set(true, at, false);
        let midway = at + ENTER * 3 / 10;
        let left = presence.set(false, midway, false).unwrap();
        assert_eq!(presence.phase(), Phase::Exiting);
        assert!((presence.progress(midway) - 0.3).abs() < 0.001, "it jumped");
        assert!((left.as_secs_f32() - EXIT.as_secs_f32() * 0.3).abs() < 0.001);
        presence.finish(midway + left);
        assert_eq!(presence.phase(), Phase::Gone);
    }

    #[test]
    fn a_stale_finish_from_an_earlier_transition_is_ignored() {
        let (mut presence, at) = presence();
        presence.set(true, at, false);
        presence.set(false, at + ENTER / 2, false);
        presence.finish(at + ENTER);
        assert_eq!(
            presence.phase(),
            Phase::Exiting,
            "the entry's timer ended the exit"
        );
    }

    #[test]
    fn every_edge_bumps_the_generation() {
        let (mut presence, at) = presence();
        presence.set(true, at, false);
        presence.set(false, at, false);
        presence.set(true, at, false);
        assert_eq!(presence.generation(), 3);
        presence.finish(at + ENTER);
        assert_eq!(presence.generation(), 3, "finishing is not an edge");
    }

    #[test]
    fn settling_forces_the_resting_phase() {
        let (mut presence, at) = presence();
        presence.set(true, at, false);
        presence.settle();
        assert_eq!(presence.phase(), Phase::Present);
        presence.set(false, at, false);
        presence.settle();
        assert_eq!(presence.phase(), Phase::Gone);
    }

    #[test]
    fn remaining_counts_down_while_moving() {
        let (mut presence, at) = presence();
        presence.set(true, at, false);
        assert_eq!(presence.remaining(at + ENTER / 4), Some(ENTER * 3 / 4));
        assert_eq!(presence.remaining(at + ENTER * 2), Some(Duration::ZERO));
        presence.finish(at + ENTER * 2);
        assert_eq!(presence.remaining(at + ENTER * 2), None);
    }
}
