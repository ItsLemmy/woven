use std::fmt;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement, Keystroke,
    KeystrokeEvent, Modifiers, OperatingSystem, ParentElement, RenderOnce, Role, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Subscription, WeakEntity, Window, WindowId,
};

use crate::controls::support::{RenderFn, focusable, render_fn};
use crate::foundation::a11y::{labelled, node, toggled};
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::focus::focus_handle;
use crate::foundation::modality::focus_ring;
use crate::foundation::press::{OnPress, pressable};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::foundation::window_ui::{KeyCapture, WindowUi};
use crate::impl_primitive;

pub const RECORDING: &str = "Recording. Press a shortcut, or Escape to cancel.";

const PLACEHOLDER: &str = "Record shortcut";
const PROMPT: &str = "Press keys";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyChord {
    pub modifiers: Modifiers,
    pub key: SharedString,
}

impl KeyChord {
    pub fn from_keystroke(k: &Keystroke) -> Self {
        Self {
            modifiers: k.modifiers,
            key: k.key.to_ascii_lowercase().into(),
        }
    }

    pub fn parse(source: &str) -> Option<Self> {
        let source = source.trim();
        if source.is_empty() {
            return None;
        }
        let spelled = match source.contains('+') && source.len() > 1 {
            true => standard_spelling(source)?,
            false => mac_spelling(source).unwrap_or_else(|| source.to_string()),
        };
        let os = match cfg!(target_os = "macos") {
            true => OperatingSystem::Mac,
            false => OperatingSystem::Linux,
        };
        let stroke = Keystroke::parse_with_os(&spelled, os).ok()?;
        if stroke.key.is_empty() || is_modifier_key(&stroke.key) {
            return None;
        }
        Some(Self::from_keystroke(&stroke))
    }

    pub fn labels(&self, mac: bool) -> Vec<SharedString> {
        let mut labels = modifier_labels(&self.modifiers, mac);
        labels.push(key_label(&self.key, mac));
        labels
    }

    pub fn format_mac(&self) -> SharedString {
        self.labels(true).concat().into()
    }

    pub fn format_standard(&self) -> SharedString {
        self.labels(false).join("+").into()
    }

    pub fn format_platform(&self) -> SharedString {
        match cfg!(target_os = "macos") {
            true => self.format_mac(),
            false => self.format_standard(),
        }
    }
}

impl fmt::Display for KeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let m = &self.modifiers;
        let names = [
            (m.control, "ctrl-"),
            (m.alt, "alt-"),
            (m.shift, "shift-"),
            (m.platform, "cmd-"),
            (m.function, "fn-"),
        ];
        for (on, name) in names {
            if on {
                f.write_str(name)?;
            }
        }
        f.write_str(&self.key)
    }
}

fn standard_spelling(source: &str) -> Option<String> {
    let parts: Vec<String> = (source.split('+'))
        .map(|part| match part.trim().to_ascii_lowercase().as_str() {
            "control" => "ctrl".to_string(),
            "option" | "opt" => "alt".to_string(),
            "command" | "meta" => "cmd".to_string(),
            "esc" => "escape".to_string(),
            "return" => "enter".to_string(),
            other => other.to_string(),
        })
        .collect();
    (parts.iter().all(|part| !part.is_empty())).then(|| parts.join("-"))
}

fn mac_spelling(source: &str) -> Option<String> {
    let mut parts = Vec::new();
    let mut rest = source;
    while let Some(first) = rest.chars().next() {
        let name = match first {
            '⌃' => "ctrl",
            '⌥' => "alt",
            '⇧' => "shift",
            '⌘' => "cmd",
            _ => break,
        };
        parts.push(name.to_string());
        rest = &rest[first.len_utf8()..];
    }
    if parts.is_empty() || rest.is_empty() {
        return None;
    }
    let key = match rest {
        "↑" => "up".to_string(),
        "↓" => "down".to_string(),
        "←" => "left".to_string(),
        "→" => "right".to_string(),
        "⌫" => "backspace".to_string(),
        "⌦" => "delete".to_string(),
        "⏎" | "↩" => "enter".to_string(),
        "⇥" => "tab".to_string(),
        "⎋" | "Esc" => "escape".to_string(),
        other => other.to_ascii_lowercase(),
    };
    parts.push(key);
    Some(parts.join("-"))
}

fn modifier_labels(m: &Modifiers, mac: bool) -> Vec<SharedString> {
    let names: [(bool, &'static str, &'static str); 5] = [
        (m.function, "fn", "Fn"),
        (m.control, "⌃", "Ctrl"),
        (m.alt, "⌥", "Alt"),
        (m.shift, "⇧", "Shift"),
        (m.platform, "⌘", "Super"),
    ];
    (names.into_iter())
        .filter(|(on, _, _)| *on)
        .map(|(_, glyph, word)| SharedString::new_static(if mac { glyph } else { word }))
        .collect()
}

fn key_label(key: &str, mac: bool) -> SharedString {
    let fixed = match (key, mac) {
        ("up", true) => "↑",
        ("down", true) => "↓",
        ("left", true) => "←",
        ("right", true) => "→",
        ("backspace", true) => "⌫",
        ("delete", true) => "⌦",
        ("enter", true) => "⏎",
        ("tab", true) => "⇥",
        ("up", false) => "Up",
        ("down", false) => "Down",
        ("left", false) => "Left",
        ("right", false) => "Right",
        ("backspace", false) => "Backspace",
        ("delete", false) => "Delete",
        ("enter", false) => "Enter",
        ("tab", false) => "Tab",
        ("escape", _) => "Esc",
        ("space", _) => "Space",
        ("pageup", _) => "PgUp",
        ("pagedown", _) => "PgDn",
        _ => "",
    };
    if !fixed.is_empty() {
        return SharedString::new_static(fixed);
    }
    if f_key(key) {
        return key.to_ascii_uppercase().into();
    }
    let mut chars = key.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()).into(),
        None => SharedString::default(),
    }
}

fn is_modifier_key(key: &str) -> bool {
    matches!(key, "shift" | "control" | "alt" | "platform" | "function")
}

fn f_key(key: &str) -> bool {
    (key.strip_prefix('f'))
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=35).contains(&n))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Capture {
    Pass,
    Swallow,
    Cancel,
    Clear,
    Record(KeyChord),
}

pub fn capture(k: &Keystroke, require_modifier: bool, clearable: bool) -> Capture {
    let m = &k.modifiers;
    let key = k.key.as_str();
    if is_modifier_key(key) || k.is_ime_in_progress() {
        return Capture::Pass;
    }
    if key == "escape" && !m.modified() {
        return Capture::Cancel;
    }
    if matches!(key, "backspace" | "delete") && !m.modified() {
        return match clearable {
            true => Capture::Clear,
            false => Capture::Swallow,
        };
    }
    if key == "tab" && !(m.control || m.alt || m.platform || m.function) {
        return Capture::Pass;
    }
    if !require_modifier || m.control || m.alt || m.platform || f_key(key) {
        return Capture::Record(KeyChord::from_keystroke(k));
    }
    Capture::Swallow
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShortcutRecorderPart {
    Keys,
    Conflict,
}

#[derive(Clone, Debug)]
pub struct ShortcutRecorderSnapshot {
    pub chord: Option<KeyChord>,
    pub recording: bool,
    pub held: Modifiers,
    pub pending: Option<KeyChord>,
    pub conflict: Option<SharedString>,
    pub disabled: bool,
}

type ConflictFn = Rc<dyn Fn(&KeyChord) -> Option<SharedString>>;

struct Armed {
    held: Modifiers,
    pending: Option<KeyChord>,
    conflict: Option<SharedString>,
    _capture: KeyCapture,
    _subscriptions: [Subscription; 3],
}

#[derive(Default)]
struct Recording {
    armed: Option<Armed>,
}

struct Wiring {
    state: WeakEntity<Recording>,
    bound: Bound<Option<KeyChord>>,
    conflict: Option<ConflictFn>,
    focus: FocusHandle,
    require_modifier: bool,
    clearable: bool,
}

#[derive(IntoElement)]
pub struct ShortcutRecorder {
    id: ElementId,
    value: Controlled<Option<KeyChord>>,
    conflict: Option<ConflictFn>,
    require_modifier: bool,
    clearable: bool,
    placeholder: SharedString,
    aria_label: Option<SharedString>,
    disabled: bool,
    render: Option<RenderFn<ShortcutRecorderSnapshot>>,
    styling: Styling<ShortcutRecorderSnapshot, ShortcutRecorderPart>,
}

impl_primitive!(ShortcutRecorder {
    snapshot: ShortcutRecorderSnapshot,
    part: ShortcutRecorderPart
});

impl ShortcutRecorder {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: Controlled::new(None),
            conflict: None,
            require_modifier: true,
            clearable: true,
            placeholder: PLACEHOLDER.into(),
            aria_label: None,
            disabled: false,
            render: None,
            styling: Styling::new(),
        }
    }

    pub fn value(mut self, value: Option<KeyChord>) -> Self {
        self.value = self.value.value(value);
        self
    }

    pub fn default_value(mut self, value: Option<KeyChord>) -> Self {
        self.value = self.value.default_value(value);
        self
    }

    pub fn on_change(
        mut self,
        f: impl Fn(&Option<KeyChord>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    pub fn conflict(mut self, f: impl Fn(&KeyChord) -> Option<SharedString> + 'static) -> Self {
        self.conflict = Some(Rc::new(f));
        self
    }

    pub fn require_modifier(mut self, require: bool) -> Self {
        self.require_modifier = require;
        self
    }

    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn render<E: IntoElement>(
        mut self,
        f: impl Fn(&ShortcutRecorderSnapshot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render = Some(render_fn(f));
        self
    }
}

fn disarm(wiring: &Wiring, commit: Option<Option<KeyChord>>, window: &mut Window, cx: &mut App) {
    let (state, bound) = (wiring.state.clone(), wiring.bound.clone());
    window.defer(cx, move |window, cx| {
        let armed = (state.update(cx, |state, cx| {
            cx.notify();
            state.armed.take()
        }))
        .ok()
        .flatten();
        let Some(armed) = armed else {
            return;
        };
        drop(armed);
        if let Some(value) = commit {
            bound.set(value, window, cx);
        }
    });
}

fn hold_conflict(
    wiring: &Wiring,
    chord: KeyChord,
    reason: SharedString,
    window: &mut Window,
    cx: &mut App,
) {
    let state = wiring.state.clone();
    window.defer(cx, move |_, cx| {
        state
            .update(cx, |state, cx| {
                if let Some(armed) = state.armed.as_mut() {
                    armed.held = Modifiers::none();
                    armed.pending = Some(chord);
                    armed.conflict = Some(reason);
                    cx.notify();
                }
            })
            .ok();
    });
}

fn on_key(
    wiring: &Wiring,
    owner: WindowId,
    event: &KeystrokeEvent,
    window: &mut Window,
    cx: &mut App,
) {
    if window.window_handle().window_id() != owner || !wiring.focus.is_focused(window) {
        return;
    }
    if WindowUi::try_of(window, cx).is_some_and(|ui| ui.read(cx).composing()) {
        return;
    }
    let armed = (wiring.state.upgrade()).is_some_and(|state| state.read(cx).armed.is_some());
    if !armed {
        return;
    }
    match capture(&event.keystroke, wiring.require_modifier, wiring.clearable) {
        Capture::Pass => return,
        Capture::Swallow => {}
        Capture::Cancel => disarm(wiring, None, window, cx),
        Capture::Clear => disarm(wiring, Some(None), window, cx),
        Capture::Record(chord) => match wiring.conflict.as_ref().and_then(|check| check(&chord)) {
            Some(reason) => hold_conflict(wiring, chord, reason, window, cx),
            None => disarm(wiring, Some(Some(chord)), window, cx),
        },
    }
    cx.stop_propagation();
}

fn arm(wiring: Rc<Wiring>, state: &Entity<Recording>, window: &mut Window, cx: &mut App) {
    let capture = WindowUi::of(window, cx).update(cx, |ui, _| ui.capture_keys());
    window.focus(&wiring.focus, cx);
    let owner = window.window_handle().window_id();
    let keyed = wiring.clone();
    let keys =
        cx.intercept_keystrokes(move |event, window, cx| on_key(&keyed, owner, event, window, cx));
    let blurred = wiring.clone();
    let blur = window.on_focus_out(&wiring.focus, cx, move |_, window, cx| {
        disarm(&blurred, None, window, cx)
    });
    let left = wiring.clone();
    let activation = state.update(cx, |_, cx| {
        cx.observe_window_activation(window, move |_, window, cx| {
            if !window.is_window_active() {
                disarm(&left, None, window, cx);
            }
        })
    });
    state.update(cx, |state, cx| {
        state.armed = Some(Armed {
            held: Modifiers::none(),
            pending: None,
            conflict: None,
            _capture: capture,
            _subscriptions: [keys, blur, activation],
        });
        cx.notify();
    });
}

impl RenderOnce for ShortcutRecorder {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bound = self.value.bind(&self.id, window, cx);
        let state = keyed(&self.id, "recording", window, cx, |_, _| {
            Recording::default()
        });
        let focus = focus_handle(&self.id, window, cx);
        let (held, pending, conflict, recording) = match &state.read(cx).armed {
            Some(armed) => (
                armed.held,
                armed.pending.clone(),
                armed.conflict.clone(),
                true,
            ),
            None => (Modifiers::none(), None, None, false),
        };
        let snap = ShortcutRecorderSnapshot {
            chord: bound.get().clone(),
            recording,
            held,
            pending,
            conflict,
            disabled: self.disabled,
        };
        let wiring = Rc::new(Wiring {
            state: state.downgrade(),
            bound,
            conflict: self.conflict.clone(),
            focus: focus.clone(),
            require_modifier: self.require_modifier,
            clearable: self.clearable,
        });
        if self.disabled && recording {
            disarm(&wiring, None, window, cx);
        }
        let toggle_state = state.clone();
        let toggle: OnPress =
            Rc::new(
                move |_, window, cx| match toggle_state.read(cx).armed.is_some() {
                    true => disarm(&wiring, None, window, cx),
                    false => arm(wiring.clone(), &toggle_state, window, cx),
                },
            );
        let value = snap.chord.as_ref().map(KeyChord::format_platform);
        let description = match (&snap.conflict, recording) {
            (Some(reason), _) => Some(reason.clone()),
            (None, true) => Some(SharedString::new_static(RECORDING)),
            (None, false) => None,
        };
        let name = self.aria_label.unwrap_or_else(|| self.placeholder.clone());
        let root = node(self.id.clone(), Role::Button)
            .aria_toggled(toggled(Some(recording)))
            .when_some(value, |el, value| el.aria_value(value));
        let root = labelled(root, Some(name), description);
        let root = focusable(root, &focus, self.disabled);
        let root = pressable(root, self.disabled, None, toggle, cx);
        let modifiers_state = state.clone();
        let root = root.when(recording, |el| {
            el.on_modifiers_changed(move |event, _, cx| {
                modifiers_state.update(cx, |state, cx| {
                    if let Some(armed) = state.armed.as_mut()
                        && armed.held != event.modifiers
                    {
                        armed.held = event.modifiers;
                        cx.notify();
                    }
                })
            })
        });
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        if let Some(render) = self.render {
            return root.child(render(&snap, window, cx));
        }
        let keys = self
            .styling
            .part(
                ShortcutRecorderPart::Keys,
                node(part_id(&self.id, "keys"), Role::Label),
                &snap,
                themed_keys,
                window,
                cx,
            )
            .child(shown_text(&snap, &self.placeholder));
        let reason = snap.conflict.clone().map(|reason| {
            self.styling
                .part(
                    ShortcutRecorderPart::Conflict,
                    node(part_id(&self.id, "conflict"), Role::Label),
                    &snap,
                    themed_conflict,
                    window,
                    cx,
                )
                .child(reason)
        });
        root.child(keys).children(reason)
    }
}

fn shown_text(snap: &ShortcutRecorderSnapshot, placeholder: &SharedString) -> SharedString {
    if !snap.recording {
        return match &snap.chord {
            Some(chord) => chord.format_platform(),
            None => placeholder.clone(),
        };
    }
    if let Some(pending) = &snap.pending {
        return pending.format_platform();
    }
    if !snap.held.modified() {
        return PROMPT.into();
    }
    let mac = cfg!(target_os = "macos");
    let held = modifier_labels(&snap.held, mac);
    match mac {
        true => format!("{}…", held.concat()).into(),
        false => format!("{}+…", held.join("+")).into(),
    }
}

fn themed_root(el: Stateful<Div>, snap: &ShortcutRecorderSnapshot, theme: &Theme) -> Stateful<Div> {
    let hover = theme.color.hover;
    let edge = match (&snap.conflict, snap.recording) {
        (Some(_), _) => theme.color.danger,
        (None, true) => theme.color.accent,
        (None, false) => theme.color.border,
    };
    focus_ring(el, theme)
        .flex()
        .flex_none()
        .items_center()
        .gap(theme.space.sm)
        .h(theme.size.control)
        .min_w(theme.size.popup_min_width)
        .px(theme.space.md)
        .rounded(theme.radius.md)
        .border(theme.size.hairline)
        .border_color(edge)
        .bg(theme.color.surface)
        .text_size(theme.text.ui)
        .text_color(theme.color.text)
        .when(snap.recording, |el| el.bg(theme.color.accent_soft))
        .when(snap.disabled, |el| el.opacity(0.45))
        .when(!snap.disabled && !snap.recording, |el| {
            el.cursor_pointer().hover(move |el| el.bg(hover))
        })
}

fn themed_keys(el: Stateful<Div>, snap: &ShortcutRecorderSnapshot, theme: &Theme) -> Stateful<Div> {
    let quiet = snap.chord.is_none() && !snap.recording;
    el.flex_1()
        .truncate()
        .font_weight(theme.text.medium)
        .when(quiet || (snap.recording && snap.pending.is_none()), |el| {
            el.text_color(theme.color.text_muted)
        })
}

fn themed_conflict(
    el: Stateful<Div>,
    _: &ShortcutRecorderSnapshot,
    theme: &Theme,
) -> Stateful<Div> {
    el.flex_none()
        .text_size(theme.text.sm)
        .text_color(theme.color.danger)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{EntityId, KeyBinding, ParentElement, TestAppContext, VisualTestContext, div};

    use super::*;
    use crate::controls::tests::{Log, foreground, log, record, seen, tab};
    use crate::foundation::styling::Primitive;
    use crate::test_support::{advance, keys, mark, mount, press, shown, tap};

    gpui::actions!(shortcut_recorder_test, [Fire]);

    fn stroke(source: &'static str) -> Keystroke {
        Keystroke::parse(source).unwrap()
    }

    fn chord(source: &str) -> KeyChord {
        KeyChord::parse(source).unwrap()
    }

    #[test]
    fn a_chord_round_trips_through_storage_and_reads_on_both_platforms() {
        let k = KeyChord::from_keystroke(&stroke("cmd-shift-k"));
        assert_eq!(k.to_string(), "shift-cmd-k");
        assert_eq!(KeyChord::parse(&k.to_string()), Some(k.clone()));
        assert_eq!(k.format_mac(), "⇧⌘K");
        assert_eq!(k.format_standard(), "Shift+Super+K");
        let all = chord("ctrl-alt-shift-cmd-k");
        assert_eq!(all.to_string(), "ctrl-alt-shift-cmd-k");
        assert_eq!(all.format_mac(), "⌃⌥⇧⌘K");
        assert_eq!(all.format_standard(), "Ctrl+Alt+Shift+Super+K");
        assert_eq!(chord("ctrl-alt-cmd-t").format_mac(), "⌃⌥⌘T");
        assert_eq!(chord("ctrl-shift-k").format_standard(), "Ctrl+Shift+K");
    }

    #[test]
    fn named_keys_read_as_symbols_on_mac_and_words_elsewhere() {
        let cases = [
            ("cmd-up", "⌘↑", "Super+Up"),
            ("cmd-down", "⌘↓", "Super+Down"),
            ("alt-left", "⌥←", "Alt+Left"),
            ("alt-right", "⌥→", "Alt+Right"),
            ("cmd-backspace", "⌘⌫", "Super+Backspace"),
            ("ctrl-enter", "⌃⏎", "Ctrl+Enter"),
            ("ctrl-tab", "⌃⇥", "Ctrl+Tab"),
            ("ctrl-space", "⌃Space", "Ctrl+Space"),
            ("f5", "F5", "F5"),
        ];
        for (source, mac, standard) in cases {
            let k = chord(source);
            assert_eq!(k.format_mac(), mac, "{source}");
            assert_eq!(k.format_standard(), standard, "{source}");
        }
    }

    #[test]
    fn parse_reads_storage_standard_and_mac_spellings() {
        let want = chord("ctrl-shift-k");
        assert_eq!(KeyChord::parse("Ctrl+Shift+K"), Some(want.clone()));
        assert_eq!(KeyChord::parse(" ctrl-shift-k "), Some(want));
        assert_eq!(KeyChord::parse("⇧⌘K"), Some(chord("shift-cmd-k")));
        assert_eq!(KeyChord::parse("⌥⌘↑"), Some(chord("alt-cmd-up")));
        assert_eq!(KeyChord::parse("Super+T"), Some(chord("cmd-t")));
        assert_eq!(KeyChord::parse(""), None);
        assert_eq!(KeyChord::parse("ctrl+"), None);
        assert_eq!(KeyChord::parse("ctrl-shift-k-x"), None);
    }

    #[test]
    fn format_platform_follows_the_build_target() {
        let k = chord("cmd-t");
        let want = match cfg!(target_os = "macos") {
            true => k.format_mac(),
            false => k.format_standard(),
        };
        assert_eq!(k.format_platform(), want);
    }

    #[test]
    fn capture_passes_lone_modifiers_ime_and_tab() {
        for key in ["shift", "control", "alt", "platform", "function"] {
            let k = Keystroke {
                modifiers: Modifiers::none(),
                key: key.into(),
                key_char: None,
            };
            assert_eq!(capture(&k, true, true), Capture::Pass, "{key}");
        }
        let composing = Keystroke {
            modifiers: Modifiers::none(),
            key: "a".into(),
            key_char: None,
        };
        assert_eq!(capture(&composing, false, true), Capture::Pass);
        assert_eq!(capture(&stroke("tab"), false, true), Capture::Pass);
        assert_eq!(capture(&stroke("shift-tab"), false, true), Capture::Pass);
        assert_eq!(
            capture(&stroke("ctrl-tab"), true, true),
            Capture::Record(chord("ctrl-tab"))
        );
    }

    #[test]
    fn capture_cancels_on_escape_and_clears_on_backspace_or_delete() {
        assert_eq!(capture(&stroke("escape"), true, true), Capture::Cancel);
        assert_eq!(capture(&stroke("backspace"), true, true), Capture::Clear);
        assert_eq!(capture(&stroke("delete"), true, true), Capture::Clear);
        assert_eq!(capture(&stroke("backspace"), true, false), Capture::Swallow);
        assert_eq!(
            capture(&stroke("cmd-backspace"), true, true),
            Capture::Record(chord("cmd-backspace"))
        );
        assert_eq!(
            capture(&stroke("cmd-escape"), true, true),
            Capture::Record(chord("cmd-escape"))
        );
    }

    #[test]
    fn capture_requires_a_modifier_unless_told_otherwise_or_given_a_function_key() {
        let k = stroke("k").with_simulated_ime();
        let shifted = stroke("shift-k").with_simulated_ime();
        assert_eq!(capture(&k, true, true), Capture::Swallow);
        assert_eq!(capture(&shifted, true, true), Capture::Swallow);
        assert_eq!(capture(&k, false, true), Capture::Record(chord("k")));
        assert_eq!(
            capture(&stroke("f5"), true, true),
            Capture::Record(chord("f5"))
        );
        assert_eq!(
            capture(&stroke("f35"), true, true),
            Capture::Record(chord("f35"))
        );
        assert_eq!(
            capture(&stroke("alt-k"), true, true),
            Capture::Record(chord("alt-k"))
        );
    }

    struct Props {
        value: Option<Option<KeyChord>>,
        changes: Log<Option<KeyChord>>,
        disabled: bool,
        unstyled: bool,
        conflict: bool,
    }

    impl Default for Props {
        fn default() -> Self {
            Self {
                value: None,
                changes: log(),
                disabled: false,
                unstyled: false,
                conflict: false,
            }
        }
    }

    fn recorder(props: &Props) -> ShortcutRecorder {
        let r = ShortcutRecorder::new("rec")
            .default_value(Some(chord("cmd-k")))
            .disabled(props.disabled)
            .on_change(record(&props.changes));
        let r = match props.value.clone() {
            Some(value) => r.value(value),
            None => r,
        };
        let r = match props.conflict {
            true => r.conflict(|k| (*k == chord("cmd-t")).then(|| "New tab uses this".into())),
            false => r,
        };
        match props.unstyled {
            true => r.unstyled(),
            false => r,
        }
    }

    fn open(
        cx: &mut TestAppContext,
        props: Props,
    ) -> (Log<Option<KeyChord>>, &mut VisualTestContext) {
        let changes = props.changes.clone();
        let props = Rc::new(props);
        let (_, cx) = mount(cx, move |_, _| div().size_full().child(recorder(&props)));
        foreground(cx);
        (changes, cx)
    }

    fn recording(cx: &mut VisualTestContext) -> bool {
        shown("rec") && cx.update(|window, cx| WindowUi::of(window, cx).read(cx).keys_captured())
    }

    #[gpui::test]
    fn clicking_arms_and_a_modified_chord_commits(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, Props::default());
        assert!(!recording(cx));
        press(cx, "rec");
        assert!(recording(cx));
        keys(cx, "cmd-shift-k");
        assert!(!recording(cx));
        assert_eq!(seen(&changes), [Some(chord("cmd-shift-k"))]);
        assert_eq!(mark("rec").label, "Button");
    }

    #[gpui::test]
    fn enter_arms_from_the_keyboard(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, Props::default());
        press(cx, "rec");
        keys(cx, "escape");
        assert!(!recording(cx));
        tap(cx, "enter");
        assert!(recording(cx));
        keys(cx, "k enter space");
        assert!(recording(cx), "plain keys are swallowed while recording");
        keys(cx, "ctrl-alt-t");
        assert_eq!(seen(&changes), [Some(chord("ctrl-alt-t"))]);
    }

    #[gpui::test]
    fn escape_cancels_and_keeps_the_previous_chord(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, Props::default());
        press(cx, "rec");
        keys(cx, "escape");
        assert!(!recording(cx));
        assert!(seen(&changes).is_empty());
        press(cx, "rec");
        press(cx, "rec");
        assert!(!recording(cx), "a second press cancels too");
        assert!(seen(&changes).is_empty());
    }

    #[gpui::test]
    fn backspace_clears_and_disarms(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, Props::default());
        press(cx, "rec");
        keys(cx, "backspace");
        assert!(!recording(cx));
        assert_eq!(seen(&changes), [None]);
    }

    #[gpui::test]
    fn moving_focus_away_cancels_recording(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, Props::default());
        press(cx, "rec");
        let other = cx.update(|_, cx| cx.focus_handle());
        cx.update(|window, cx| window.focus(&other, cx));
        cx.run_until_parked();
        assert!(!recording(cx));
        keys(cx, "cmd-shift-k");
        assert!(seen(&changes).is_empty());
    }

    #[gpui::test]
    fn tab_moves_focus_out_instead_of_being_recorded(cx: &mut TestAppContext) {
        let changes = log();
        let recorded = changes.clone();
        let tabs = Rc::new(Cell::new(0));
        let counted = tabs.clone();
        let (_, cx) = mount(cx, move |_, _| {
            let counted = counted.clone();
            div()
                .size_full()
                .on_action(move |_: &Fire, _, _| counted.set(counted.get() + 1))
                .child(ShortcutRecorder::new("rec").on_change(record(&recorded)))
                .child(crate::controls::Button::new("after").label("After"))
        });
        cx.update(|_, cx| {
            cx.bind_keys([
                KeyBinding::new("tab", Fire, None),
                KeyBinding::new("shift-tab", Fire, None),
            ])
        });
        foreground(cx);
        press(cx, "rec");
        keys(cx, "tab shift-tab");
        assert_eq!(tabs.get(), 2, "tab reaches the window's bindings");
        assert!(recording(cx));
        tab(cx);
        assert!(!recording(cx));
        keys(cx, "cmd-shift-k");
        assert!(seen(&changes).is_empty());
    }

    #[gpui::test]
    fn keys_typed_while_composing_are_left_alone(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, Props::default());
        press(cx, "rec");
        let ui = cx.update(|window, cx| WindowUi::of(window, cx));
        let input = EntityId::from(9_999u64);
        cx.update(|_, cx| ui.update(cx, |ui, _| ui.set_composing(input, true)));
        keys(cx, "cmd-shift-k");
        assert!(recording(cx));
        assert!(seen(&changes).is_empty());
        cx.update(|_, cx| ui.update(cx, |ui, _| ui.set_composing(input, false)));
        keys(cx, "cmd-shift-k");
        assert_eq!(seen(&changes), [Some(chord("cmd-shift-k"))]);
    }

    #[gpui::test]
    fn a_conflict_holds_the_chord_until_a_free_one_is_pressed(cx: &mut TestAppContext) {
        let props = Props {
            conflict: true,
            ..Props::default()
        };
        let (changes, cx) = open(cx, props);
        press(cx, "rec");
        keys(cx, "cmd-t");
        assert!(recording(cx));
        assert!(shown("rec-conflict"));
        assert!(seen(&changes).is_empty());
        keys(cx, "cmd-y");
        assert!(!recording(cx));
        assert!(!shown("rec-conflict"));
        assert_eq!(seen(&changes), [Some(chord("cmd-y"))]);
    }

    #[gpui::test]
    fn a_controlled_value_reports_but_waits_for_its_owner(cx: &mut TestAppContext) {
        let props = Props {
            value: Some(Some(chord("cmd-k"))),
            ..Props::default()
        };
        let (changes, cx) = open(cx, props);
        press(cx, "rec");
        keys(cx, "cmd-j");
        press(cx, "rec");
        keys(cx, "cmd-j");
        assert_eq!(
            seen(&changes),
            [Some(chord("cmd-j")), Some(chord("cmd-j"))],
            "the controlled value stayed cmd-k, so each commit reports"
        );
    }

    #[gpui::test]
    fn an_uncontrolled_value_keeps_what_was_recorded(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, Props::default());
        press(cx, "rec");
        keys(cx, "cmd-j");
        press(cx, "rec");
        keys(cx, "cmd-j");
        assert_eq!(seen(&changes), [Some(chord("cmd-j"))]);
    }

    #[gpui::test]
    fn a_disabled_recorder_is_a_button_that_never_arms(cx: &mut TestAppContext) {
        let props = Props {
            disabled: true,
            ..Props::default()
        };
        let (changes, cx) = open(cx, props);
        assert_eq!(mark("rec").label, "Button");
        press(cx, "rec");
        assert!(!recording(cx));
        keys(cx, "cmd-shift-k");
        assert!(seen(&changes).is_empty());
    }

    #[gpui::test]
    fn an_unstyled_recorder_still_records(cx: &mut TestAppContext) {
        let props = Props {
            unstyled: true,
            ..Props::default()
        };
        let (changes, cx) = open(cx, props);
        assert!(shown("rec-keys"));
        press(cx, "rec");
        keys(cx, "cmd-shift-k");
        assert_eq!(seen(&changes), [Some(chord("cmd-shift-k"))]);
    }

    #[gpui::test]
    fn a_root_binding_is_held_back_while_armed(cx: &mut TestAppContext) {
        let fired = Rc::new(Cell::new(0));
        let counted = fired.clone();
        let changes = log();
        let recorded = changes.clone();
        let (_, cx) = mount(cx, move |_, _| {
            let counted = counted.clone();
            div()
                .size_full()
                .on_action(move |_: &Fire, _, _| counted.set(counted.get() + 1))
                .child(ShortcutRecorder::new("rec").on_change(record(&recorded)))
        });
        cx.update(|_, cx| cx.bind_keys([KeyBinding::new("cmd-shift-k", Fire, None)]));
        foreground(cx);
        press(cx, "rec");
        keys(cx, "cmd-shift-k");
        assert_eq!(fired.get(), 0);
        assert_eq!(seen(&changes), [Some(chord("cmd-shift-k"))]);
        keys(cx, "cmd-shift-k");
        assert_eq!(fired.get(), 1);
    }

    #[gpui::test]
    fn an_idle_or_armed_recorder_never_renders_again(cx: &mut TestAppContext) {
        let props = Rc::new(Props::default());
        let (view, cx) = mount(cx, move |_, _| div().size_full().child(recorder(&props)));
        foreground(cx);
        let before = cx.read(|cx| view.read(cx).renders().count());
        advance(cx, 60 * 60 * 1000);
        assert_eq!(cx.read(|cx| view.read(cx).renders().count()), before);
        press(cx, "rec");
        let armed = cx.read(|cx| view.read(cx).renders().count());
        advance(cx, 60 * 60 * 1000);
        assert_eq!(cx.read(|cx| view.read(cx).renders().count()), armed);
        assert!(!cx.executor().tick(), "no task was left running");
    }

    #[gpui::test]
    fn a_dropped_recorder_releases_its_key_capture(cx: &mut TestAppContext) {
        let visible = Rc::new(Cell::new(true));
        let show = visible.clone();
        let (view, cx) = mount(cx, move |_, _| {
            div()
                .size_full()
                .when(show.get(), |el| el.child(ShortcutRecorder::new("rec")))
        });
        foreground(cx);
        press(cx, "rec");
        assert!(recording(cx));
        visible.set(false);
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert!(!cx.update(|window, cx| WindowUi::of(window, cx).read(cx).keys_captured()));
    }
}
