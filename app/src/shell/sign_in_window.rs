//! An assistant's sign-in window (#4497): the shape of Chrome's pop-up window for a page's
//! window.open() with features, as Chrome and Arc open a sign-in's. One page, no sidebar and no
//! buttons: the header's row with the window buttons and the window's title, then the page's whole
//! address after its lock, which the user can select to check the site but not edit, then the
//! page. It's a Little ilo window's shell, which has one page and no sidebar already, less what
//! Little ilo adds: its bar, its Space's look, ⌘O and its command bar.
//!
//! The window is the user's alone: no agent opens one or sees it in a list of tabs, its page is in
//! the user's own profile, and no log line names its address (`agents::sign_in::quiet`).

use gpui::{Context, FontWeight, SharedString, div, point, prelude::*, px, size, svg};

use super::{
    Command, HAIRLINE, NAV, PLATE_INSET, PLATE_RADIUS, SECONDARY, Shell, TITLE, URL_BUTTON_GLYPH,
    URL_FIELD, URL_FIELD_HEIGHT, URL_FIELD_TEXT_X, URL_FIELD_TOP,
};
use crate::elevation::Level;
use crate::palette::Ground;
use crate::selectable::Selection;
use crate::tokens::shell::{NAV_SIZE, NAV_TOP, SIDEBAR_BUTTON_X, SIGN_IN_BAR};
use crate::tokens::text;

/// The gap between the lock and the address (ours, the URL field's buttons' inset each side).
const LOCK_GAP: f32 = 6.;

/// What a sign-in window has of its own, in its Little ilo shell.
pub(super) struct SignIn {
    /// The window's title, whatever its page calls itself (SI3).
    pub(super) title: SharedString,
    /// The address's selection, and its ⌘C.
    pub(super) selection: Selection,
}

impl Shell {
    /// A sign-in window's shell: it shows `space`, the window's own, holding its page in
    /// `profile`, the user's. It hears nothing of the other Spaces' tabs, the favorites or the
    /// Library, and takes no Space's look.
    pub fn sign_in_window(
        browser: std::rc::Rc<dyn super::browser::Browser>,
        space: u64,
        profile: u64,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut shell = Self::little_window(browser, space, 0, profile, None, cx);
        // A press in the address takes the keyboard from the page, for ⌘C.
        let selection = Selection::new(cx);
        let keys = cx.weak_entity();
        selection.on_press(move |_, cx| {
            if let Some(shell) = keys.upgrade() {
                shell.update(cx, |shell, cx| shell.take_keyboard(cx));
            }
        });
        if let Some(little) = shell.little.as_mut() {
            little.sign_in = Some(SignIn {
                title: SharedString::default(),
                selection,
            });
        }
        shell
    }

    /// The sign-in window's title, or None for any other window.
    pub fn sign_in_title(&self) -> Option<SharedString> {
        let little = self.little.as_ref()?;
        little.sign_in.as_ref().map(|sign_in| sign_in.title.clone())
    }

    /// Whether this is a sign-in window.
    pub(super) fn is_sign_in(&self) -> bool {
        (self.little.as_ref()).is_some_and(|little| little.sign_in.is_some())
    }

    /// Titles the sign-in window, its row and the window's own title, which the platform lists.
    pub fn set_sign_in_title(&mut self, title: SharedString, cx: &mut Context<Self>) {
        let Some(sign_in) = (self.little.as_mut()).and_then(|little| little.sign_in.as_mut())
        else {
            return;
        };
        sign_in.title = title;
        self.update_title(cx);
        cx.notify();
    }

    /// The window's row and its address, over the window's material. None while the page is full
    /// screen.
    pub(super) fn sign_in_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let sign_in = self.little.as_ref()?.sign_in.as_ref()?;
        if self.page_fullscreen {
            return None;
        }
        let url = self.url(self.selected);
        // The title in the row's middle, as a title bar's is, clear of the window buttons.
        let title = div()
            .id("sign-in-title")
            .absolute()
            .top(px(NAV_TOP))
            .left(px(SIDEBAR_BUTTON_X))
            .right(px(SIDEBAR_BUTTON_X))
            .h(px(NAV_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(text::BODY))
            .font_weight(FontWeight::MEDIUM)
            .text_color(self.palette.text(TITLE))
            .child(div().min_w(px(0.)).truncate().child(sign_in.title.clone()));
        // A page served without TLS, as a CLI's own callback on this computer is, has the lock
        // open, as Chrome's address says it isn't private.
        let lock = match url.starts_with("https://") {
            true => "icons/lock.svg",
            false => "icons/lock-open.svg",
        };
        sign_in.selection.begin_frame(self.palette.selection());
        let width = self.viewport.width - px(2. * PLATE_INSET);
        let bounds = gpui::Bounds::new(
            point(px(PLATE_INSET), px(URL_FIELD_TOP)),
            size(width, px(URL_FIELD_HEIGHT)),
        );
        // The URL field's plate and line, which takes no click: nothing here edits the address.
        let address = div()
            .id("sign-in-address")
            .absolute()
            .left(bounds.left())
            .top(bounds.top())
            .w(bounds.size.width)
            .h(bounds.size.height)
            .flex()
            .items_center()
            .gap(px(LOCK_GAP))
            .px(px(URL_FIELD_TEXT_X - PLATE_INSET))
            .rounded(px(PLATE_RADIUS))
            .block_mouse_except_scroll()
            .bg(self.palette.ground_plate(Ground::Field, URL_FIELD))
            .text_size(px(text::BODY))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(PLATE_RADIUS))
                    .border(px(HAIRLINE))
                    .border_color(Level::Resting.rim_in(&self.palette)),
            )
            .child(
                svg()
                    .flex_none()
                    .path(lock)
                    .size(px(URL_BUTTON_GLYPH))
                    .text_color(self.palette.glyph(NAV)),
            )
            .child(
                div()
                    .min_w(px(0.))
                    .flex_1()
                    .truncate()
                    .text_color(self.palette.text(SECONDARY))
                    .child(sign_in.selection.text(0, 0, url)),
            );
        let address = sign_in.selection.keys(address);
        let _ = cx;
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(SIGN_IN_BAR))
                .child(title)
                .child(address),
        )
    }
}

/// Whether a sign-in window runs `command`: it has one page whose address can't be edited, so of
/// a Little ilo window's commands only those on the page itself and the windows, as Chrome's pop-up
/// window has. ⌘W closes it, which cancels the sign-in.
pub(super) fn sign_in_runs(command: Command) -> bool {
    matches!(
        command,
        Command::NewWindow
            | Command::NewPrivateWindow
            | Command::CloseWindow
            | Command::CloseTab
            | Command::Undo
            | Command::Redo
            | Command::Find
            | Command::FindNext
            | Command::FindPrevious
            | Command::JumpToSelection
            | Command::Back
            | Command::Forward
            | Command::Reload
            | Command::ForceReload
            | Command::Stop
            | Command::ActualSize
            | Command::ZoomIn
            | Command::ZoomOut
            | Command::ToggleFullScreen
            | Command::Exit
    )
}
