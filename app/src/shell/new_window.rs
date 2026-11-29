//! ⌘N's and ⇧⌘N's window opens with the caret in the field its empty page rests on, as ⌘T's there
//! does, so typing goes straight to a page: once the window's first frame is on screen, and with
//! the window it came from full screen, once it's full screen too, and if the user has gone to
//! another window by then, once they come back (docs/ux-spec.md › Window › New window). A window
//! with no field, as the first run's welcome or a Little ilo window, opens ⌘T's bar instead.

use std::time::Instant;

use gpui::{Context, Window};

use crate::shell::{Command, Shell};

mod life;

use life::{Actions, Event, Life};

/// A window ⌘N or ⇧⌘N opened, until its command bar opens.
#[derive(Clone, Copy)]
pub(crate) struct Opening {
    /// When the key was pressed, for the first frame's time.
    asked: Instant,
    life: Life,
}

impl Shell {
    /// Whether the window is full screen of its own, not for a page: a window ⌘N opens from it
    /// goes full screen too. As the window has it, which the shell hears a frame or more later: a
    /// ⌘N between opened a window that went full screen without waiting for its desktop (#2553).
    pub fn in_window_full_screen(&self) -> bool {
        (self.full_screen || self.browser.full_screen_now()) && !self.page_fullscreen
    }

    /// The window was opened by ⌘N or ⇧⌘N at `asked`: it opens the command bar once it's on
    /// screen, going full screen first if `full_screen`. `drawn` if it came on screen with its
    /// first frame, whose time is told then.
    pub fn open_bar_when_shown(&mut self, asked: Instant, full_screen: bool, drawn: bool) {
        self.opening = Some(Opening {
            asked,
            life: life::start(full_screen, drawn),
        });
    }

    /// Before the frame's drawn: once the window is on screen, the command bar, or first full
    /// screen and the window's desktop (`life.rs`).
    pub(super) fn step_opening(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Opening { asked, mut life }) = self.opening else {
            return;
        };
        if !window.is_visible() {
            return;
        }
        if life == Life::Open {
            // The bar waited for the user to come back to the window. A page shown here by then
            // is what they came back to, so the bar isn't put over it.
            if self.window_main {
                self.opening = None;
                if self.selected() == 0 {
                    open_bar(window, cx);
                }
            }
            return;
        }
        loop {
            let frame = Event::Frame {
                full_screen: self.full_screen,
                on_space: self.browser.on_active_space(),
            };
            let (next, mut actions) = life::step(life, frame);
            life = next;
            if actions.has(Actions::ASK) {
                let already = self.browser.enter_full_screen(cx);
                log!(
                    "browser: new window asked for full screen, already {}",
                    already as u8
                );
                let (next, answer) = life::step(life, Event::Asked { already });
                life = next;
                actions = actions | answer;
            }
            // Kept before what follows, as taking the full screen steps it again.
            self.opening = (life != Life::Open).then_some(Opening { asked, life });
            if actions.has(Actions::FIRST_FRAME) {
                // check.sh reads this line, the new window's time from the key to its first frame.
                let ms = asked.elapsed().as_secs_f64() * 1000.;
                log!("browser: new window first frame at {ms:.1} ms");
            }
            if actions.has(Actions::TAKE) {
                // AppKit tells of the full screen it gave the window as it opened before the window
                // can hear it, so the shell takes it from here: its layout and the note follow.
                self.set_full_screen(true, cx);
                life = self.opening.map_or(Life::Open, |opening| opening.life);
            }
            if actions.has(Actions::WENT) {
                // check.sh reads this line.
                log!("browser: new window went full screen");
            }
            if actions.has(Actions::OPEN_BAR) {
                if self.window_main {
                    open_bar(window, cx);
                } else {
                    // The user went back to another window before this one came: a bar opened now
                    // would take their keys from it (#3879), so it waits for them to come back.
                    self.opening = Some(Opening { asked, life });
                    log!("browser: new window bar waits for the user to come back");
                }
            }
            if actions.has(Actions::NEXT_FRAME) {
                window.request_animation_frame();
            }
            if !actions.has(Actions::AGAIN) {
                return;
            }
        }
    }

    /// The host said the window went full screen or left it: a new window waiting for that steps
    /// at its next frame.
    pub(super) fn opening_heard(&mut self, full_screen: bool, cx: &mut Context<Self>) {
        let Some(opening) = self.opening.as_mut() else {
            return;
        };
        let (life, actions) = life::step(opening.life, Event::Heard { full_screen });
        opening.life = life;
        if actions.has(Actions::NEXT_FRAME) {
            cx.notify();
        }
    }
}

/// What ⌘T does, after this frame, as running it updates the shell: the field the page rests on,
/// or the bar where there's none.
fn open_bar(window: &mut Window, cx: &mut Context<Shell>) {
    cx.defer_in(window, |shell, _, cx| {
        shell.run(Command::NewTab, "new window", cx)
    });
}

#[cfg(test)]
mod tests {
    use std::{rc::Rc, time::Instant};

    use gpui::{Entity, TestAppContext, VisualTestContext};

    use crate::shell::{Folders, Shell, recorder::Recorder};

    /// A key window on an empty Space, whose field has spent the keyboard it takes for being
    /// shown, so only the new window's ask gives it the caret.
    fn window(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Folders::default(),
                cx,
            );
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.update(|window, cx| window.blur(cx));
        host.take();
        (shell, cx, host)
    }

    /// Whether the caret is in the field the window's empty page rests on, and no floating bar
    /// opened over it (#4542).
    fn in_field(shell: &Entity<Shell>, cx: &mut VisualTestContext, host: &Recorder) -> bool {
        assert!(
            host.command_bars.take().is_empty(),
            "the new window opened the floating bar over its field"
        );
        cx.update(|window, cx| {
            let resting = shell.read(cx).resting.as_ref().expect("no field");
            resting.bar.read(cx).field_focus(cx).is_focused(window)
        })
    }

    /// The caret leaves the field, as at a click elsewhere, to tell whether it's given again.
    fn leave(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.blur(cx));
    }

    fn frame(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }

    /// ⌘N's window puts the caret in its field once it's drawn on screen, once, and gives the
    /// sidebar's New Tab no plate, as no bar is open.
    #[gpui::test]
    fn a_new_window_puts_the_caret_in_its_field_once_its_drawn(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, _| {
            shell.open_bar_when_shown(Instant::now(), false, false)
        });
        frame(cx);
        assert!(in_field(&shell, cx, &host), "the caret isn't in the field");
        assert!(
            shell.read_with(cx, |shell, _| !shell.new_tab),
            "New Tab took the bar's plate"
        );
        leave(cx);
        frame(cx);
        assert!(
            !in_field(&shell, cx, &host),
            "the field took the caret again on the next frame"
        );
    }

    /// A window the user left before its field took the caret, as by clicking back into the window
    /// ⌘N came from while the new one was slow to come on screen, doesn't take their keys there
    /// (#3879). The field waits for them, and has the caret when they come back to the window.
    #[gpui::test]
    fn a_new_window_left_before_its_field_takes_the_caret_on_coming_back(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| {
            shell.open_bar_when_shown(Instant::now(), false, false);
            shell.set_window_main(false, cx);
        });
        for _ in 0..2 {
            frame(cx);
        }
        assert!(
            !in_field(&shell, cx, &host),
            "the field took the keys of a window the user had left"
        );
        shell.update(cx, |shell, cx| shell.set_window_main(true, cx));
        frame(cx);
        assert!(
            in_field(&shell, cx, &host),
            "the caret wasn't in the field as the user came back"
        );
        leave(cx);
        shell.update(cx, |shell, cx| shell.set_window_main(false, cx));
        frame(cx);
        shell.update(cx, |shell, cx| shell.set_window_main(true, cx));
        frame(cx);
        assert!(
            !in_field(&shell, cx, &host),
            "the field took the caret again on another return"
        );
    }

    /// A page shown in the window the user left before its field took the caret, as one a link
    /// from another app opens there, is what they come back to: no bar is put over it.
    #[gpui::test]
    fn a_new_window_left_before_its_field_keeps_a_page_shown_since(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| {
            shell.open_bar_when_shown(Instant::now(), false, false);
            shell.set_window_main(false, cx);
        });
        frame(cx);
        shell.update(cx, |shell, cx| shell.set_selected(7, cx));
        cx.run_until_parked();
        shell.update(cx, |shell, cx| shell.set_window_main(true, cx));
        cx.run_until_parked();
        assert!(
            host.command_bars.take().is_empty(),
            "the bar opened over the page shown since"
        );
        assert!(
            shell.read_with(cx, |shell, _| shell.opening.is_none()),
            "the window still owes the caret"
        );
    }

    /// A window that came on screen with its first frame drawn, as on the Mac (#2141), still puts
    /// the caret in its field.
    #[gpui::test]
    fn a_new_window_drawn_as_it_came_on_screen_puts_the_caret_in_its_field(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, _| {
            shell.open_bar_when_shown(Instant::now(), false, true)
        });
        for _ in 0..2 {
            frame(cx);
        }
        assert!(
            in_field(&shell, cx, &host),
            "the drawn window's caret isn't in its field"
        );
    }

    /// A window that has gone full screen is, for ⌘N, before the shell has heard so, and isn't while
    /// a page has it full screen (#2553).
    #[gpui::test]
    fn a_window_is_full_screen_for_cmd_n_before_the_shell_hears(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        host.full_screen.set(true);
        assert!(
            shell.read_with(cx, |shell, _| shell.in_window_full_screen()),
            "the window full screen wasn't, until the shell heard"
        );
        shell.update(cx, |shell, _| shell.page_fullscreen = true);
        assert!(
            shell.read_with(cx, |shell, _| !shell.in_window_full_screen()),
            "the window full screen for a page was full screen of its own"
        );
    }

    /// From a full-screen window, it goes full screen first, and the field waits for that.
    #[gpui::test]
    fn a_new_window_from_full_screen_goes_full_screen_before_its_field(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, _| {
            shell.open_bar_when_shown(Instant::now(), true, false)
        });
        frame(cx);
        assert!(
            !in_field(&shell, cx, &host),
            "the field took the caret before the window went full screen"
        );
        assert_eq!(
            host.take()
                .iter()
                .filter(|call| *call == "enter full screen")
                .count(),
            1,
            "the window didn't ask once to go full screen"
        );
        frame(cx);
        assert!(
            !host.take().iter().any(|call| call == "enter full screen"),
            "it asked again"
        );
        shell.update(cx, |shell, cx| shell.set_full_screen(true, cx));
        frame(cx);
        assert!(
            in_field(&shell, cx, &host),
            "the caret wasn't in the field once it was full screen"
        );
    }

    /// A window AppKit took full screen itself, as it does one opened from a full-screen window,
    /// isn't asked again, which would take it out, and puts the caret in its field at once.
    #[gpui::test]
    fn a_new_window_already_full_screen_puts_the_caret_in_its_field_at_once(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx, host) = window(cx);
        host.full_screen.set(true);
        shell.update(cx, |shell, _| {
            shell.open_bar_when_shown(Instant::now(), true, false)
        });
        frame(cx);
        assert!(
            in_field(&shell, cx, &host),
            "the field waited for a full screen the window had"
        );
        assert!(
            shell.read_with(cx, |shell, _| shell.full_screen),
            "the shell didn't take the full screen the window had"
        );
        assert_eq!(
            (host.take().iter())
                .filter(|call| *call == "enter full screen")
                .count(),
            1,
            "it didn't ask once whether the window was full screen"
        );
    }

    /// A window the shell heard was full screen before its first frame, as from the window's
    /// bounds when AppKit took it there as it opened, puts the caret in its field at once, never
    /// asking, which would take it out (#2482).
    #[gpui::test]
    fn a_new_window_heard_full_screen_before_its_frame_puts_the_caret_in_its_field_at_once(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| {
            shell.open_bar_when_shown(Instant::now(), true, false);
            shell.set_full_screen(true, cx);
        });
        frame(cx);
        assert!(
            in_field(&shell, cx, &host),
            "the field waited for a full screen the shell had"
        );
        assert!(
            !host.take().iter().any(|call| call == "enter full screen"),
            "it asked for a full screen it had"
        );
        assert!(
            shell.read_with(cx, |shell, _| shell.full_screen && shell.opening.is_none()),
            "the shell lost the full screen or kept waiting"
        );
    }

    /// While the command bar is open over the empty card, the card draws nothing, as its one offer
    /// is the bar; Esc brings it back, fading in as when the card first showed (#669). Only a card
    /// with no field to rest on has the bar over it, as the first run's welcome (#4140, #4542).
    #[gpui::test]
    fn the_empty_card_draws_nothing_under_the_bar(cx: &mut TestAppContext) {
        use crate::shell::{Command, empty::FADE};
        use std::time::Duration;
        let (shell, cx, _) = window(cx);
        shell.update(cx, |shell, cx| shell.set_welcome(cx));
        // The fade's clock is the executor's, which only the test moves on.
        let later = |cx: &mut VisualTestContext| cx.executor().now() + Duration::from_secs(1);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let shown = |cx: &mut VisualTestContext| {
            let at = later(cx);
            shell.read_with(cx, |shell, _| shell.card_opacity(at))
        };
        assert!(shown(cx) > 0.99, "the empty card didn't show");
        for opens in [Command::NewTab, Command::EditUrl] {
            shell.update(cx, |shell, cx| shell.run(opens, "sidebar", cx));
            assert_eq!(
                shown(cx),
                0.,
                "{opens:?}'s bar left the card's content under it"
            );
            let at = later(cx);
            assert!(
                shell.read_with(cx, |shell, _| shell.empty_opacity(at)) > 0.99,
                "the URL field's words went with the card under {opens:?}'s bar"
            );
            shell.update(cx, |shell, cx| shell.command_bar_dismissed(cx));
            let now = cx.executor().now();
            let back = shell.read_with(cx, |shell, _| shell.card_opacity(now));
            assert!(
                back < 0.5,
                "the card came back at once, not fading in: {back}"
            );
            let after = now + Duration::from_secs_f32(FADE * 2.);
            let faded = shell.read_with(cx, |shell, _| shell.card_opacity(after));
            assert!(
                faded > 0.99,
                "the card didn't come back once the bar had gone"
            );
        }
    }
}
