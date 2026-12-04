use std::ops::Range;
use std::rc::Rc;

use gpui::{
    Animation, AnimationExt, Bounds, Context, ElementInputHandler, Entity, EntityInputHandler,
    FocusHandle, FontWeight, KeyDownEvent, Pixels, Render, SharedString, Subscription,
    UTF16Selection, Window, WindowAppearance, canvas, div, prelude::*, px, rgba,
};

use crate::cell::monogram;
use crate::field::{self, Key, Open};
use crate::layout::{Rect, Surface};
use crate::model::{self, AgentState, Snapshot};
use crate::site_controls::{self, Security};
use crate::tokens::{Theme, motion, radius, size, space, text};
use crate::view::{WovenShell, frosted};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Blank,
    Loading,
    Secure,
    NotSecure,
    Local,
}

impl Cue {
    fn glyph(self) -> &'static str {
        match self {
            Cue::Blank => "⌕",
            Cue::Loading => "◌",
            Cue::Secure => "◈",
            Cue::NotSecure => "!",
            Cue::Local => "⊙",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capsule {
    pub host: String,
    pub title: String,
    pub cue: Cue,
}

impl Capsule {
    pub fn of(snapshot: &Snapshot, loading: bool) -> Capsule {
        let tab = (snapshot.tabs.iter()).find(|tab| tab.id == snapshot.selected);
        let Some(tab) = tab.filter(|tab| !tab.url.is_empty()) else {
            return Capsule {
                host: String::new(),
                title: String::new(),
                cue: Cue::Blank,
            };
        };
        let cue = match (loading, Security::of(&tab.url)) {
            (true, _) => Cue::Loading,
            (false, Security::Secure) => Cue::Secure,
            (false, Security::NotSecure) => Cue::NotSecure,
            (false, Security::Local) => Cue::Local,
        };
        let host = match model::host(&tab.url) {
            "" => tab.url.to_string(),
            host => host.to_string(),
        };
        Capsule {
            host,
            title: tab.title.to_string(),
            cue,
        }
    }
}

pub fn centred(viewport_width: f32, width: f32, height: f32, radius: f32) -> Surface {
    Surface {
        rect: Rect {
            x: ((viewport_width - width) / 2.).max(0.),
            y: space::CAPSULE_TOP,
            width,
            height,
        },
        radius,
        tabs: 0,
    }
}

pub fn surface(shell: &WovenShell, viewport_width: f32) -> Surface {
    let Some(field) = shell.field() else {
        return centred(
            viewport_width,
            size::CAPSULE_WIDTH,
            size::CAPSULE_HEIGHT,
            radius::CAPSULE,
        );
    };
    let agents = (shell.snapshot().agents.iter())
        .filter(|agent| agent.state != AgentState::Idle)
        .count();
    let frame = field.frame(site_controls::strip_height(shell.site()), agents);
    centred(viewport_width, frame.width, frame.height, frame.radius)
}

pub struct Top {
    shell: Entity<WovenShell>,
    focus: FocusHandle,
    _observe: Subscription,
}

impl Top {
    pub fn new(shell: Entity<WovenShell>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe_in(&shell, window, |top: &mut Top, shell, window, cx| {
            if shell.read(cx).field().is_some() && !top.focus.is_focused(window) {
                window.focus(&top.focus, cx);
            }
            cx.notify();
        });
        Self {
            shell,
            focus: cx.focus_handle(),
            _observe: observe,
        }
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let modifiers = stroke.modifiers;
        let key = match stroke.key.as_str() {
            "up" => Key::Up,
            "down" => Key::Down,
            "enter" if modifiers.shift => Key::ShiftEnter,
            "enter" => Key::Enter,
            "escape" => Key::Escape,
            "tab" => Key::Tab,
            "backspace" => Key::Backspace,
            "g" if modifiers.platform && modifiers.shift => Key::ShiftEnter,
            "g" if modifiers.platform => Key::Enter,
            _ => return,
        };
        cx.stop_propagation();
        self.shell.update(cx, |shell, cx| shell.field_key(key, cx));
    }

    fn capsule(
        &self,
        theme: &'static Theme,
        shown: &Surface,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let shell = self.shell.read(cx);
        let capsule = Capsule::of(shell.snapshot(), shell.loading());
        let open = self.shell.downgrade();
        let blank = capsule.cue == Cue::Blank;
        frosted("capsule", theme, shown)
            .px(px(space::CELL_PAD))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(7.))
            .text_size(px(text::HOST))
            .text_color(rgba(theme.ink))
            .child(monogram(theme, size::ICON, capsule.cue.glyph()))
            .when(blank, |bar| {
                bar.child(
                    div()
                        .text_color(rgba(theme.ink3))
                        .child("Search, go, or ask"),
                )
            })
            .when(!blank, |bar| {
                bar.child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .child(SharedString::from(capsule.host)),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(rgba(theme.ink3))
                        .child(SharedString::from(capsule.title)),
                )
            })
            .on_click(move |_, _, cx| {
                let to = match blank {
                    true => Open::New,
                    false => Open::Location,
                };
                open.update(cx, |shell, cx| shell.open_field(to, cx)).ok();
            })
            .into_any_element()
    }

    fn field(
        &self,
        theme: &'static Theme,
        shown: &Surface,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let weak = self.shell.downgrade();
        let on_key: field::OnKey = Rc::new({
            let weak = weak.clone();
            move |key, _, cx| {
                weak.update(cx, |shell, cx| shell.field_key(key, cx)).ok();
            }
        });
        let on_pick: field::OnPick = Rc::new({
            let weak = weak.clone();
            move |row, _, cx| {
                weak.update(cx, |shell, cx| shell.field_pick(row, cx)).ok();
            }
        });
        let on_change: site_controls::OnChange = Rc::new(move |change, _, cx| {
            weak.update(cx, |shell, cx| shell.site_change(change, cx))
                .ok();
        });
        let shell = self.shell.read(cx);
        let Some(field) = shell.field() else {
            return div().into_any_element();
        };
        let width = size::FIELD - 2. * space::FIELD_PAD;
        let agents = (shell.snapshot().agents.iter())
            .filter(|agent| agent.state != AgentState::Idle)
            .enumerate()
            .map(|(at, agent)| {
                crate::cell::Cell::new(
                    ("field-agent", at),
                    theme,
                    width,
                    "✦",
                    SharedString::from(agent.name.to_string()),
                )
                .cue(
                    match agent.state {
                        AgentState::NeedsYou => "needs you",
                        _ => "working",
                    },
                    match agent.state {
                        AgentState::NeedsYou => theme.signal,
                        _ => theme.ink3,
                    },
                )
                .into_any_element()
            })
            .collect();
        let parts = field::Parts {
            controls: site_controls::strip(shell.site(), theme, width, &on_change),
            agents,
        };
        let shape = field.shape();
        let body = field::view(field, theme, &on_key, &on_pick, parts);
        let entity = cx.entity();
        let focus = self.focus.clone();
        frosted("field", theme, shown)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        window.handle_input(&focus, ElementInputHandler::new(bounds, entity), cx);
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(body)
            .with_animation(
                ("field-open", shape as usize),
                Animation::new(motion::FADE).with_easing(motion::ease),
                |field, t| field.opacity(t),
            )
            .into_any_element()
    }
}

impl Render for Top {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let theme = Theme::of(dark);
        let width: f32 = window.viewport_size().width.into();
        let shown = surface(self.shell.read(cx), width);
        let layer = match self.shell.read(cx).field().is_some() {
            true => self.field(theme, &shown, cx),
            false => self.capsule(theme, &shown, cx),
        };
        div().id("top").size_full().relative().child(layer)
    }
}

impl EntityInputHandler for Top {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let shell = self.shell.read(cx);
        let text: Vec<u16> = shell.field()?.query().text().encode_utf16().collect();
        let range = range.start.min(text.len())..range.end.min(text.len());
        *adjusted = Some(range.clone());
        Some(String::from_utf16_lossy(&text[range]))
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let range = self.shell.read(cx).field()?.query().selected16();
        Some(UTF16Selection {
            range,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Range<usize>> {
        self.shell.read(cx).field()?.query().marked16()
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.shell.update(cx, |shell, cx| shell.field_unmark(cx));
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.shell
            .update(cx, |shell, cx| shell.field_replace(range, text, cx));
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.shell
            .update(cx, |shell, cx| shell.field_mark(range, text, cx));
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        element: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(element)
    }

    fn character_index_for_point(
        &mut self,
        _: gpui::Point<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.shell.read(cx).field()?.query().len16())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TabInfo;

    fn tab(id: u64, title: &str, url: &str) -> TabInfo {
        TabInfo {
            id,
            title: title.into(),
            url: url.into(),
            pinned: false,
        }
    }

    fn snapshot(selected: u64) -> Snapshot {
        Snapshot {
            tabs: vec![
                tab(1, "Pull request", "https://www.github.com/woven/pull/1"),
                tab(2, "Blank", ""),
                tab(3, "Plain", "http://example.com/"),
            ],
            selected,
            ..Default::default()
        }
    }

    #[test]
    fn the_capsule_shows_host_title_and_a_security_cue() {
        assert_eq!(
            Capsule::of(&snapshot(1), false),
            Capsule {
                host: "github.com".into(),
                title: "Pull request".into(),
                cue: Cue::Secure
            }
        );
        assert_eq!(Capsule::of(&snapshot(3), false).cue, Cue::NotSecure);
    }

    #[test]
    fn loading_overrides_the_security_cue_and_a_blank_tab_has_none() {
        assert_eq!(Capsule::of(&snapshot(1), true).cue, Cue::Loading);
        assert_eq!(Capsule::of(&snapshot(2), true).cue, Cue::Blank);
        assert_eq!(Capsule::of(&snapshot(9), false).cue, Cue::Blank);
    }

    #[test]
    fn the_capsule_floats_centred_at_the_top() {
        let shown = centred(
            1440.,
            size::CAPSULE_WIDTH,
            size::CAPSULE_HEIGHT,
            radius::CAPSULE,
        );
        assert_eq!(
            shown.rect,
            Rect {
                x: 550.,
                y: 7.,
                width: 340.,
                height: 30.
            }
        );
        assert_eq!(centred(200., 340., 30., 15.).rect.x, 0.);
    }
}
