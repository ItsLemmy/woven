//! Reduce Motion, in one place. Under it nothing moves or scales, and fades stay (ux-spec ›
//! Motion). Every motion goes through here, in one of two ways:
//!
//! - What changes in place, such as rows making room, a folder opening, the Library pushing the
//!   page aside or a Space's pages settling, starts its clock with `start`, which under Reduce
//!   Motion is long past, so the change shows where it ends from its first frame. A fade that comes
//!   with it keeps `Instant::now()`.
//! - What comes and goes, such as a toast, a dialog or Peek, keeps its own clock for its fade and
//!   is drawn where it rests: `scale` and `offset` take its motion away, and `shell::scaled`
//!   draws every scaled thing through `scale`.
//!
//! What the fingers hold, such as a swipe, follows them all the same: that's the hand, not
//! motion. What they let go settles through `start`.
//!
//! The family's timings are here too, from `[motion]` in the token file (#4413): a small floating
//! surface comes and goes over `SMALL` on `small`, a large one moves over `LARGE` on `large`, and
//! every mark at work loops once a `LOOP`. Under Reduce Motion each surface fades over its own
//! length. GPUI's `with_animation` reads the same Reduce Motion as `still`: a repeating one stands
//! at its start, a one-off at its end.

use std::time::Duration;
use std::time::Instant;

use gpui::App;

pub use crate::tokens::motion::{LARGE, LARGE_OPAQUE, LOOP, SMALL, SMALL_EASE};

/// How far a small surface has come, or gone, `seconds` into its `SMALL`, from 0 to 1: the same
/// curve both ways, so a close starts at speed and settles as an open does.
pub fn small(seconds: f32) -> f32 {
    let [x1, y1, x2, y2] = SMALL_EASE;
    crate::shell::cubic_bezier(x1, y1, x2, y2, (seconds / SMALL).clamp(0., 1.))
}

/// How far a large surface has moved `seconds` into its `LARGE`, from 0 to 1, on its curve.
pub fn large(seconds: f32) -> f32 {
    let [x1, y1, x2, y2] = crate::tokens::motion::LARGE_EASE;
    crate::shell::cubic_bezier(x1, y1, x2, y2, (seconds / LARGE).clamp(0., 1.))
}

/// How opaque a large surface is `seconds` after it started coming: opaque after `LARGE_OPAQUE`.
pub fn large_opacity(seconds: f32) -> f32 {
    (seconds / LARGE_OPAQUE).clamp(0., 1.)
}

/// One `LOOP`, the period of every mark at work.
pub const LOOP_PERIOD: Duration = ms(LOOP);

/// Long past the end of any motion here.
const LONG_AGO: Duration = Duration::from_secs(10);

/// A token's seconds as a `Duration`, to the millisecond, so a time from the token file can be a
/// constant: `Duration::from_secs_f32` isn't const, and 0.27 as an f32 is a little over 270 ms.
pub const fn ms(seconds: f32) -> Duration {
    Duration::from_millis((seconds * 1000. + 0.5) as u64)
}

/// Whether things are to keep still: the system's Reduce Motion (`App::reduce_motion`). Every
/// motion asks here rather than read that itself; only main.rs's `set_reduce_motion` writes it.
pub fn still(cx: &App) -> bool {
    cx.reduce_motion()
}

/// When a change in place starts moving: now, or long enough ago under Reduce Motion that its
/// motion is over by its first frame.
pub fn start(cx: &App) -> Instant {
    start_at(Instant::now(), cx)
}

/// `start` on the clock `now` is read from, such as the executor's, which a test moves on itself.
pub fn start_at(now: Instant, cx: &App) -> Instant {
    match still(cx) {
        true => now.checked_sub(LONG_AGO).unwrap_or(now),
        false => now,
    }
}

/// The size something growing or shrinking is drawn at, `scale` of its own as its motion has it:
/// its own under Reduce Motion.
pub fn scale(scale: f32, cx: &App) -> f32 {
    if still(cx) { 1. } else { scale }
}

/// How far from its place something coming or going is drawn, `offset` as its motion has it:
/// in its place under Reduce Motion.
pub fn offset(offset: f32, cx: &App) -> f32 {
    if still(cx) { 0. } else { offset }
}

#[cfg(test)]
pub(crate) mod tests {
    use gpui::TestAppContext;

    use super::*;

    #[test]
    fn a_tokens_seconds_are_whole_milliseconds() {
        assert_eq!(ms(0.27), Duration::from_millis(270));
        assert_eq!(ms(1.6), Duration::from_millis(1600));
        assert_eq!(ms(0.04), Duration::from_millis(40));
        assert_eq!(ms(0.), Duration::ZERO);
    }

    /// Ease-out cubic, 1 − (1 − t)³: how far a small surface is, coming or going.
    pub(crate) fn ease_out_cubic(t: f32) -> f32 {
        1. - (1. - t.clamp(0., 1.)).powi(3)
    }

    /// A small surface comes and goes in 110 ms on ease-out cubic.
    #[test]
    fn a_small_surface_moves_on_ease_out_cubic_over_110_ms() {
        assert_eq!(ms(SMALL), Duration::from_millis(110));
        for step in 0..=11 {
            let seconds = step as f32 * 0.01;
            let (got, want) = (small(seconds), ease_out_cubic(seconds / 0.11));
            assert!(
                (got - want).abs() < 0.01,
                "{seconds} s in: {got}, not {want}"
            );
        }
        assert_eq!(small(0.2), 1.);
    }

    #[gpui::test]
    fn under_reduce_motion_a_change_starts_at_its_end_and_what_comes_rests(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            assert!(start(cx).elapsed() < LONG_AGO / 2);
            assert_eq!((scale(0.7, cx), offset(32., cx)), (0.7, 32.));
            cx.set_reduce_motion(true);
            assert!(start(cx).elapsed() >= LONG_AGO);
            assert_eq!((scale(0.7, cx), offset(32., cx)), (1., 0.));
        });
    }
}
