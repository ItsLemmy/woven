//! The knot: the product's mark at its small form as the sign of a thread at work or waiting on
//! the user (spec-thread-stage.md, "A wait on the user: the mark moves, the work doesn't"), one
//! element wherever a thread's state is drawn with it. Whether it moves is read from the thread's
//! own state as the app holds it, never from what an assistant says, and it moves only where it
//! can be seen to, on the frames something already asks for. It moves by breathing its ink, never
//! its outline.
use std::time::Instant;

use gpui::{App, Hsla, Styled as _, Svg, Window};

use crate::agents::task::Live;
use crate::palette::Palette;
use crate::tokens::mark::INK;
use crate::tokens::shell::FAVICON_DRAWN;

/// What the knot says of its thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Knot {
    /// A step, or the turn, is under way.
    Working,
    /// The thread waits on the user, exactly where its card does (`Live::waits`): a step handed
    /// to them, a step ilo refused that they took over, or its own question. A refusal alone, or a
    /// page they took over with nothing refused there, leaves it at work (#4410).
    Waiting,
}

impl Knot {
    /// The knot of a thread `live` says this of, none once it can't be stopped: it has ended, or
    /// it is a kept log read back, which never draws it moving.
    pub fn of(stoppable: bool, live: &Live) -> Option<Self> {
        stoppable.then_some(match live.waits() {
            false => Self::Working,
            true => Self::Waiting,
        })
    }
}

/// When a knot came to say what it says, which its breath runs from.
#[derive(Default)]
pub(crate) struct Timed(Option<(Knot, Instant)>);

impl Timed {
    /// How strongly `knot` is inked at `now`, on a breath timed from when it came to be that
    /// knot, or none while it stands still at full strength: with no knot, or where it can't be
    /// seen to move (`moves`).
    pub fn strength(&mut self, knot: Option<Knot>, now: Instant, moves: bool) -> Option<f32> {
        if self.0.map(|(was, _)| was) != knot {
            self.0 = knot.map(|knot| (knot, now));
        }
        let (_, since) = self.0.filter(|_| moves)?;
        Some(strength(now.duration_since(since).as_secs_f32()))
    }

    /// Moves when it came to say what it says `by` earlier, as if that long had passed, for a
    /// test of something drawn on the wall clock.
    #[cfg(test)]
    pub fn rewind(&mut self, by: std::time::Duration) {
        if let Some((_, since)) = &mut self.0 {
            *since -= by;
        }
    }
}

/// Whether a knot drawn now in `window` can be seen to move: the system shows the window and
/// motion isn't reduced. Where it can't, it stands still and asks for no frame.
pub(crate) fn moves(window: &Window, cx: &App) -> bool {
    window.is_visible() && !crate::motion::still(cx)
}

/// The knot `size` across, saying `says`: in the mark's ink, or amber while its thread waits on
/// the user (#4402), at `strength` of it while it breathes, or full.
pub(crate) fn knot(size: f32, palette: &Palette, says: Option<Knot>, strength: Option<f32>) -> Svg {
    let ink = match says {
        Some(Knot::Waiting) => Hsla::from(palette.needs_you),
        _ => palette.text(INK),
    };
    inked(size, palette, ink, strength)
}

/// A thread's mark wherever threads are listed, in a tab's favicon's place: the knot at the
/// favicon's drawn size, centred where a favicon is, in `ink`, its line's text colour. It's
/// monotone whatever it says, so needs-you is the amber dot's to say, motion or none.
pub(crate) fn listed(palette: &Palette, ink: Hsla, strength: Option<f32>) -> Svg {
    inked(FAVICON_DRAWN, palette, ink, strength)
}

/// The mark in `ink` at `strength` of it. Its drawing is the mark's own in every frame: at 16
/// points an outline that changed would read as another glyph each frame, not one knot moving.
fn inked(size: f32, palette: &Palette, ink: Hsla, strength: Option<f32>) -> Svg {
    let strength = strength.unwrap_or(1.);
    #[cfg(test)]
    DRAWN.with_borrow_mut(|drawn| {
        drawn.push((crate::product::mark_path(size).to_owned(), strength));
    });
    crate::product::mark(size, palette).text_color(ink.opacity(strength))
}

#[cfg(test)]
thread_local! {
    /// Each knot drawn since this was last taken: the drawing its outline is, and how strongly
    /// it's inked.
    pub(crate) static DRAWN: std::cell::RefCell<Vec<(String, f32)>> = std::cell::RefCell::default();
}

/// How strongly a moving knot is inked `gone` seconds into its state: a loading dot's breath, half
/// a breath on, so it starts at full strength, eases down to the breath's low and back, once a
/// breath, at work and waiting alike.
pub(crate) fn strength(gone: f32) -> f32 {
    let phase = gone / super::BREATH.as_secs_f32();
    super::rows::breath_strength((phase + 0.5).fract())
}
