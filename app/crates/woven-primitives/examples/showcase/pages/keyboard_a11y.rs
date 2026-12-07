use std::ops::Range;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, Global, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, div, px,
};
use woven_primitives::controls::{
    Button, ButtonVariant, Checkbox, ControlSize, RadioGroup, Slider, Switch, TextField,
};
use woven_primitives::foundation::focus::FocusScope;
use woven_primitives::foundation::modality::{Modality, focus_ring, modality};
use woven_primitives::foundation::probe::{self, Mark};
use woven_primitives::foundation::roving::RovingFocus;
use woven_primitives::foundation::window_ui::WindowUi;
use woven_primitives::navigation::{Meter, Progress, Tabs};
use woven_primitives::prelude::*;
use woven_primitives::text::{TextEvent, TextInput};

use crate::story::{Category, Rows, Story, row};

pub const EVENT_LOG: usize = 12;
pub const AUDIT_PREFIX: &str = "audit-";
const ROVING: [(&str, &str, bool); 5] = [
    ("cut", "Cut", false),
    ("copy", "Copy", false),
    ("paste", "Paste", true),
    ("share", "Share", false),
    ("delete", "Delete", false),
];

pub struct FocusLab {
    pub scope: FocusScope,
    pub trap: bool,
    pub roving: Entity<RovingFocus>,
}

pub struct ImeLab {
    pub input: Entity<TextInput>,
    pub events: Vec<TextEvent>,
    _events: Subscription,
}

#[derive(Default)]
pub struct Audit {
    pub primed: bool,
}

#[derive(Clone)]
pub struct Labs {
    pub focus: Entity<FocusLab>,
    pub ime: Entity<ImeLab>,
    pub audit: Entity<Audit>,
}

impl Global for Labs {}

pub fn labs(window: &mut Window, cx: &mut App) -> Labs {
    if let Some(labs) = cx.try_global::<Labs>() {
        return labs.clone();
    }
    let roving = cx.new(|_| {
        let mut roving = RovingFocus::new();
        roving.set_items(ROVING.map(|(key, _, off)| (Key::from(key), off)));
        roving
    });
    let focus = cx.new(|cx| FocusLab {
        scope: FocusScope::new(cx),
        trap: true,
        roving,
    });
    let ime = cx.new(|cx: &mut Context<ImeLab>| {
        let input = cx.new(|cx| TextInput::new(window, cx));
        let events = cx.subscribe(&input, |lab, _, event: &TextEvent, cx| {
            lab.events.push(event.clone());
            let extra = lab.events.len().saturating_sub(EVENT_LOG);
            lab.events.drain(..extra);
            cx.notify();
        });
        ImeLab {
            input,
            events: Vec::new(),
            _events: events,
        }
    });
    let audit = cx.new(|_| Audit::default());
    let labs = Labs { focus, ime, audit };
    cx.set_global(labs.clone());
    labs
}

fn caption(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .text_size(theme.text.sm)
        .text_color(theme.color.text_muted)
        .child(text.into())
}

fn heading(text: &'static str, theme: &Theme) -> Div {
    div()
        .text_size(theme.text.xs)
        .font_weight(theme.text.medium)
        .text_color(theme.color.text_muted)
        .child(text)
}

fn column(theme: &Theme) -> Div {
    div().flex().flex_col().gap(theme.space.lg)
}

fn card(theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(theme.space.md)
        .p(theme.space.lg)
        .rounded(theme.radius.lg)
        .border_1()
        .border_color(theme.color.border)
        .bg(theme.color.surface)
}

fn readout(key: impl Into<SharedString>, value: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .flex()
        .gap(theme.space.md)
        .child(
            div()
                .w(px(150.))
                .text_color(theme.color.text_muted)
                .child(key.into()),
        )
        .child(value.into())
}

fn modality_pills(now: Modality, theme: &Theme) -> Div {
    let pills = [Modality::Keyboard, Modality::Pointer, Modality::Touch].map(|kind| {
        let on = kind == now;
        div()
            .px(theme.space.md)
            .py(theme.space.xxs)
            .rounded(theme.radius.full)
            .border_1()
            .border_color(match on {
                true => theme.color.accent,
                false => theme.color.border,
            })
            .when(on, |el| {
                el.bg(theme.color.accent).text_color(theme.color.on_accent)
            })
            .child(format!("{kind:?}"))
    });
    div().flex().gap(theme.space.xs).children(pills)
}

fn roving_group(
    roving: Entity<RovingFocus>,
    window: &mut Window,
    cx: &mut App,
    theme: &Theme,
) -> Div {
    roving.update(cx, |roving, _| roving.sync_focus(window));
    let items: Vec<AnyElement> = (ROVING.iter())
        .map(|(key, label, off)| {
            let key = Key::from(*key);
            let (go, target) = (roving.clone(), key.clone());
            let stop = roving.read(cx).is_stop(&key);
            let el = focus_ring(
                node(SharedString::from(format!("rove-{key}")), Role::Button)
                    .flex()
                    .items_center()
                    .h(theme.size.control)
                    .px(theme.space.md)
                    .rounded(theme.radius.md)
                    .border_1()
                    .border_color(match stop {
                        true => theme.color.accent,
                        false => theme.color.border,
                    })
                    .bg(theme.color.surface_raised)
                    .when(*off, |el| el.text_color(theme.color.text_disabled))
                    .child(*label),
                theme,
            )
            .when(!*off, |el| {
                el.hover(|el| el.bg(theme.color.hover))
                    .on_click(move |_, window, cx| {
                        go.update(cx, |roving, cx| {
                            roving.go(&target, window, cx);
                            cx.notify();
                        })
                    })
            });
            roving
                .update(cx, |roving, cx| roving.item(&key, el, cx))
                .into_any_element()
        })
        .collect();
    let keys = roving.clone();
    div().child(
        node("rove-bar", Role::Toolbar)
            .flex()
            .gap(theme.space.xs)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let next = keys.read_with(cx, |roving, _| match event.keystroke.key.as_str() {
                    "right" => roving.step(1, true),
                    "left" => roving.step(-1, true),
                    "home" => roving.first(),
                    "end" => roving.last(),
                    _ => None,
                });
                if let Some(next) = next {
                    keys.update(cx, |roving, cx| {
                        roving.go(&next, window, cx);
                        cx.notify();
                    });
                    cx.stop_propagation();
                }
            })
            .children(items),
    )
}

fn focus_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let labs = labs(window, cx);
    let (scope, trap) = {
        let lab = labs.focus.read(cx);
        (lab.scope.clone(), lab.trap)
    };
    let now = modality(window);
    let inside = scope.contains_focused(window, cx);
    let flip = labs.focus.clone();
    let entered = scope.clone();
    let sandbox = scope.wrap(
        trap,
        node("focus-sandbox", Role::Group)
            .aria_label("Focus sandbox")
            .flex()
            .flex_wrap()
            .items_center()
            .gap(theme.space.md)
            .p(theme.space.lg)
            .rounded(theme.radius.lg)
            .border_1()
            .border_color(match (trap, inside) {
                (true, true) => theme.color.accent,
                _ => theme.color.border,
            })
            .child(Button::new("trap-first").label("First"))
            .child(
                Button::new("trap-second")
                    .label("Second")
                    .variant(ButtonVariant::Outline),
            )
            .child(
                div()
                    .w(px(180.))
                    .child(TextField::new("trap-field").placeholder("Type inside")),
            )
            .child(
                Button::new("trap-last")
                    .label("Last")
                    .variant(ButtonVariant::Ghost),
            ),
    );
    let roving = labs.focus.read(cx).roving.clone();
    let stop = roving.read(cx).stop().cloned().unwrap_or_default();
    let roving = roving_group(roving, window, cx, &theme);
    column(&theme)
        .child(caption(
            "Press Tab, click or touch: the modality follows the last input. Trap focus to keep Tab inside the sandbox; arrows rove the toolbar with one tab stop.",
            &theme,
        ))
        .child(
            card(&theme)
                .child(heading("MODALITY", &theme))
                .child(modality_pills(now, &theme)),
        )
        .child(
            card(&theme)
                .child(heading("FOCUS SCOPE", &theme))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(theme.space.lg)
                        .child(
                            Switch::new("trap-switch")
                                .label("Trap focus")
                                .checked(trap)
                                .on_change(move |on, _, cx| {
                                    flip.update(cx, |lab, cx| {
                                        lab.trap = *on;
                                        cx.notify();
                                    })
                                }),
                        )
                        .child(caption("Trap focus", &theme))
                        .child(
                            Button::new("trap-enter")
                                .label("Focus first")
                                .variant(ButtonVariant::Soft)
                                .size(ControlSize::Sm)
                                .on_press(move |_, window, cx| entered.focus_first(window, cx)),
                        ),
                )
                .child(sandbox)
                .child(caption(
                    match inside {
                        true => "Focus is inside the sandbox",
                        false => "Focus is outside the sandbox",
                    },
                    &theme,
                )),
        )
        .child(
            card(&theme)
                .child(heading("ROVING FOCUS", &theme))
                .child(roving)
                .child(caption(format!("Tab stop: {stop}"), &theme)),
        )
        .into_any_element()
}

fn focus_state(window: &mut Window, cx: &mut App) -> Rows {
    let labs = labs(window, cx);
    let lab = labs.focus.read(cx);
    let roving = lab.roving.read(cx);
    vec![
        row("modality", format!("{:?}", modality(window))),
        row("trap", lab.trap),
        row("focus inside", lab.scope.contains_focused(window, cx)),
        row(
            "roving stop",
            roving.stop().cloned().unwrap_or_default().to_string(),
        ),
        row(
            "roving focused",
            (roving.focused(window).cloned())
                .map(|key| key.to_string())
                .unwrap_or_else(|| "none".into()),
        ),
    ]
}

pub struct ImeReadout {
    pub text: String,
    pub bytes: usize,
    pub utf16: usize,
    pub selection: Range<usize>,
    pub composing: bool,
    pub window_composing: bool,
    pub focused: bool,
    pub events: Vec<TextEvent>,
}

pub fn ime_readout(window: &mut Window, cx: &mut App) -> ImeReadout {
    let labs = labs(window, cx);
    let window_composing = WindowUi::of(window, cx).read(cx).composing();
    let lab = labs.ime.read(cx);
    let input = lab.input.read(cx);
    let text = input.text().to_string();
    ImeReadout {
        bytes: text.len(),
        utf16: text.encode_utf16().count(),
        selection: input.selection(),
        composing: input.composing(),
        window_composing,
        focused: input.is_focused(window),
        events: lab.events.clone(),
        text,
    }
}

fn ime_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let labs = labs(window, cx);
    let input = labs.ime.read(cx).input.clone();
    let shown = ime_readout(window, cx);
    let flag = |on: bool| match on {
        true => "yes",
        false => "no",
    };
    let events = match shown.events.is_empty() {
        true => vec![caption("No events yet", &theme)],
        false => (shown.events.iter().rev())
            .map(|event| div().child(format!("{event:?}")))
            .collect(),
    };
    column(&theme)
        .child(caption(
            "Type with an input method (Japanese, Chinese, dead keys). While composing, Enter and Escape belong to the IME and every layer above leaves them alone.",
            &theme,
        ))
        .child(
            div().w(px(360.)).child(
                TextField::new("ime-field")
                    .state(&input)
                    .label("Compose here")
                    .placeholder("にほんご / 中文 / é"),
            ),
        )
        .child(
            card(&theme)
                .child(heading("BUFFER", &theme))
                .child(readout("text", format!("{:?}", shown.text), &theme))
                .child(readout("bytes (UTF-8)", shown.bytes.to_string(), &theme))
                .child(readout("UTF-16 units", shown.utf16.to_string(), &theme))
                .child(readout(
                    "selection",
                    format!("{}..{}", shown.selection.start, shown.selection.end),
                    &theme,
                ))
                .child(readout("field composing", flag(shown.composing), &theme))
                .child(readout(
                    "WindowUi composing",
                    flag(shown.window_composing),
                    &theme,
                ))
                .child(readout("focused", flag(shown.focused), &theme)),
        )
        .child(
            card(&theme)
                .child(heading("TEXT EVENTS (NEWEST FIRST)", &theme))
                .children(events),
        )
        .into_any_element()
}

fn ime_state(window: &mut Window, cx: &mut App) -> Rows {
    let shown = ime_readout(window, cx);
    vec![
        row("text", &shown.text),
        row("bytes", shown.bytes),
        row("utf16", shown.utf16),
        row(
            "selection",
            format!("{}..{}", shown.selection.start, shown.selection.end),
        ),
        row("composing", shown.composing),
        row("window composing", shown.window_composing),
        row("events", shown.events.len()),
        row(
            "last event",
            (shown.events.last())
                .map(|event| format!("{event:?}"))
                .unwrap_or_else(|| "none".into()),
        ),
    ]
}

pub fn audit_marks() -> Vec<Mark> {
    (probe::marks().into_iter())
        .filter(|mark| mark.id.starts_with(AUDIT_PREFIX))
        .collect()
}

fn rect(mark: &Mark) -> String {
    let b = mark.bounds;
    let (x, y, w, h): (f32, f32, f32, f32) = (
        b.origin.x.into(),
        b.origin.y.into(),
        b.size.width.into(),
        b.size.height.into(),
    );
    format!("{x:.0},{y:.0} {w:.0}×{h:.0}")
}

fn audit_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let labs = labs(window, cx);
    let marks = audit_marks();
    if probe::enabled() && marks.is_empty() && !labs.audit.read(cx).primed {
        labs.audit.update(cx, |audit, _| audit.primed = true);
        window.on_next_frame(|window, _| window.refresh());
    }
    let controls = card(&theme)
        .child(heading("CONTROLS", &theme))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(theme.space.lg)
                .child(Button::new("audit-button").label("Save"))
                .child(Checkbox::new("audit-checkbox").label("Remember me"))
                .child(Switch::new("audit-switch").label("Wi-Fi"))
                .child(
                    div().w(px(200.)).child(
                        Slider::new("audit-slider")
                            .label("Volume")
                            .default_value(40.),
                    ),
                ),
        )
        .child(
            RadioGroup::new("audit-radio")
                .label("Density")
                .horizontal(true)
                .item("compact", "Compact")
                .item("comfortable", "Comfortable")
                .default_value(Some(Key::from("compact"))),
        )
        .child(
            Tabs::new("audit-tabs")
                .aria_label("Sections")
                .tab("one", "One")
                .tab("two", "Two")
                .panel("one", |_, _| div().child("First panel"))
                .panel("two", |_, _| div().child("Second panel")),
        )
        .child(
            div()
                .flex()
                .gap(theme.space.lg)
                .child(
                    div().w(px(200.)).child(
                        Progress::new("audit-progress")
                            .value(60.)
                            .aria_label("Upload"),
                    ),
                )
                .child(
                    div().w(px(200.)).child(
                        Meter::new("audit-meter")
                            .max(100.)
                            .value(72.)
                            .aria_label("Disk"),
                    ),
                ),
        );
    let table = match probe::enabled() {
        false => vec![
            caption(
                "The probe is off. Turn it on to measure every control.",
                &theme,
            )
            .into_any_element(),
            Button::new("audit-enable")
                .label("Enable probe")
                .variant(ButtonVariant::Soft)
                .on_press(|_, window, _| {
                    probe::enable();
                    window.refresh();
                })
                .into_any_element(),
        ],
        true => (marks.iter())
            .map(|mark| {
                div()
                    .flex()
                    .gap(theme.space.md)
                    .child(div().w(px(200.)).child(mark.id.clone()))
                    .child(
                        div()
                            .w(px(140.))
                            .text_color(theme.color.text_muted)
                            .child(mark.label.clone()),
                    )
                    .child(rect(mark))
                    .into_any_element()
            })
            .collect(),
    };
    column(&theme)
        .child(caption(
            "Every major role, as the accessibility tree and the probe see it. Rectangles are window coordinates from the last painted frame.",
            &theme,
        ))
        .child(controls)
        .child(
            card(&theme)
                .child(heading("PROBE MARKS", &theme))
                .child(readout("measured", marks.len().to_string(), &theme))
                .children(table),
        )
        .into_any_element()
}

fn audit_state(_: &mut Window, _: &mut App) -> Rows {
    let marks = audit_marks();
    let mut rows = vec![row("marks", marks.len())];
    rows.extend(
        (marks.iter()).map(|mark| row(mark.id.clone(), format!("{} {}", mark.label, rect(mark)))),
    );
    rows
}

pub fn stories() -> Vec<Story> {
    vec![
        Story::new(
            "focus-lab",
            "Focus trap & modality lab",
            Category::KeyboardA11y,
            focus_story,
        )
        .state(focus_state),
        Story::new(
            "ime-lab",
            "IME & composition diagnostics",
            Category::KeyboardA11y,
            ime_story,
        )
        .state(ime_state),
        Story::new(
            "a11y-audit",
            "Accessibility tree & probe audit",
            Category::KeyboardA11y,
            audit_story,
        )
        .state(audit_state),
    ]
}

#[cfg(test)]
mod tests {
    use gpui::{EntityInputHandler, Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::pages;
    use crate::shell::Shell;

    fn open<'a>(cx: &'a mut TestAppContext, id: &'static str) -> &'a mut VisualTestContext {
        probe::enable();
        cx.update(woven_primitives::init);
        let (_, cx) = cx.add_window_view(move |window, cx| {
            Shell::new(pages::all(), Some(id), None, window, cx)
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx
    }

    fn mark(id: &str) -> Mark {
        probe::find(id).unwrap_or_else(|| panic!("{id} was not drawn"))
    }

    fn press(cx: &mut VisualTestContext, id: &str) {
        cx.simulate_click(mark(id).center(), Modifiers::none());
        cx.run_until_parked();
    }

    fn lab(cx: &mut VisualTestContext) -> Labs {
        cx.update(|window, cx| labs(window, cx))
    }

    #[test]
    fn the_keyboard_page_has_three_stories_in_its_category() {
        let stories = stories();
        assert!(stories.len() >= 3);
        assert!((stories.iter()).all(|story| story.category == Category::KeyboardA11y));
    }

    #[gpui::test]
    fn the_modality_follows_the_last_input(cx: &mut TestAppContext) {
        let cx = open(cx, "focus-lab");
        press(cx, "trap-first");
        assert_eq!(cx.update(|window, _| modality(window)), Modality::Pointer);
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
        assert_eq!(cx.update(|window, _| modality(window)), Modality::Keyboard);
    }

    #[gpui::test]
    fn a_trapped_scope_keeps_tab_inside_the_sandbox(cx: &mut TestAppContext) {
        let cx = open(cx, "focus-lab");
        press(cx, "trap-enter");
        let scope = lab(cx).focus.read_with(cx, |lab, _| lab.scope.clone());
        assert!(cx.update(|window, cx| scope.contains_focused(window, cx)));
        for _ in 0..8 {
            cx.simulate_keystrokes("tab");
            cx.run_until_parked();
            assert!(
                cx.update(|window, cx| scope.contains_focused(window, cx)),
                "tab escaped the trap"
            );
        }
        press(cx, "trap-switch");
        assert!(!lab(cx).focus.read_with(cx, |lab, _| lab.trap));
    }

    #[gpui::test]
    fn arrows_rove_the_toolbar_and_skip_disabled_items(cx: &mut TestAppContext) {
        let cx = open(cx, "focus-lab");
        press(cx, "rove-copy");
        cx.simulate_keystrokes("right");
        cx.run_until_parked();
        let roving = lab(cx).focus.read_with(cx, |lab, _| lab.roving.clone());
        let stop = roving.read_with(cx, |roving, _| roving.stop().cloned());
        assert_eq!(stop, Some(Key::from("share")));
    }

    #[gpui::test]
    fn composing_shows_in_the_field_and_the_window_and_logs_events(cx: &mut TestAppContext) {
        let cx = open(cx, "ime-lab");
        press(cx, "ime-field");
        let input = lab(cx).ime.read_with(cx, |lab, _| lab.input.clone());
        cx.update(|window, cx| {
            input.update(cx, |input, cx| {
                input.replace_and_mark_text_in_range(None, "にほ", None, window, cx)
            })
        });
        cx.run_until_parked();
        let shown = cx.update(ime_readout);
        assert!(shown.composing);
        assert!(shown.window_composing);
        assert!(shown.focused);
        cx.update(|window, cx| {
            input.update(cx, |input, cx| {
                input.replace_text_in_range(None, "日本", window, cx)
            })
        });
        cx.run_until_parked();
        let shown = cx.update(ime_readout);
        assert!(!shown.composing);
        assert!(!shown.window_composing);
        assert_eq!(shown.text, "日本");
        assert_eq!(shown.bytes, 6);
        assert_eq!(shown.utf16, 2);
        assert!(shown.events.contains(&TextEvent::Focused));
        assert!(shown.events.contains(&TextEvent::Changed));
    }

    #[gpui::test]
    fn the_audit_measures_every_major_role(cx: &mut TestAppContext) {
        let cx = open(cx, "a11y-audit");
        let labels: Vec<String> = (audit_marks().into_iter())
            .map(|mark| mark.label.to_string())
            .collect();
        for role in [
            "Button",
            "CheckBox",
            "Switch",
            "Slider",
            "RadioGroup",
            "Meter",
        ] {
            assert!(
                labels.iter().any(|label| label == role),
                "{role} missing from {labels:?}"
            );
        }
        assert!(
            labels.iter().any(|label| label.contains("Tab")),
            "{labels:?}"
        );
        assert!(
            labels.iter().any(|label| label.contains("Progress")),
            "{labels:?}"
        );
        let rows = cx.update(audit_state);
        assert_eq!(rows[0].1.as_ref(), audit_marks().len().to_string());
    }
}
