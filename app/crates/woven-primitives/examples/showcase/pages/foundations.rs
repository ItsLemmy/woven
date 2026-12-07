use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Bounds, Div, ElementId, Entity, Hsla, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, PathBuilder, Pixels, Point, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, canvas, div, point, px, size,
};
use woven_primitives::foundation::corridor::HoverCorridor;
use woven_primitives::foundation::drag::{DragSession, scrub};
use woven_primitives::foundation::hover::{Hovering, hoverable};
use woven_primitives::foundation::hover_intent::{HoverGroup, Intent};
use woven_primitives::foundation::modality::{focus_ring, modality};
use woven_primitives::foundation::placement::{PlaceInput, place};
use woven_primitives::foundation::press::{HoldRepeat, OnPress, OnStep, hold_to_repeat, pressable};
use woven_primitives::foundation::roving::RovingFocus;
use woven_primitives::foundation::settling::Settling;
use woven_primitives::prelude::*;

use crate::story::{Category, Story};

fn swatch(name: &'static str, color: Hsla, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(theme.space.md)
        .child(
            div()
                .size(px(28.))
                .rounded(theme.radius.md)
                .border_1()
                .border_color(theme.color.border)
                .bg(color),
        )
        .child(div().text_size(theme.text.ui).child(name))
}

fn state<S: 'static>(
    story: &'static str,
    slot: &'static str,
    window: &mut Window,
    cx: &mut App,
    init: impl FnOnce(&mut Window, &mut App) -> S,
) -> Entity<S> {
    keyed(&ElementId::from(story), slot, window, cx, |window, cx| {
        init(window, cx)
    })
}

fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    theme: &Theme,
) -> Stateful<Div> {
    focus_ring(
        node(id, Role::Button)
            .flex()
            .items_center()
            .justify_center()
            .h(theme.size.control)
            .px(theme.space.lg)
            .rounded(theme.radius.md)
            .border_1()
            .border_color(theme.color.border)
            .bg(theme.color.surface_raised)
            .hover(|el| el.bg(theme.color.hover))
            .active(|el| el.bg(theme.color.pressed))
            .child(label.into()),
        theme,
    )
}

fn caption(text: impl Into<SharedString>, theme: &Theme) -> impl IntoElement {
    div()
        .text_size(theme.text.sm)
        .text_color(theme.color.text_muted)
        .child(text.into())
}

fn column(theme: &Theme) -> Div {
    div().flex().flex_col().gap(theme.space.lg)
}

fn row(theme: &Theme) -> Div {
    div().flex().items_center().gap(theme.space.md)
}

fn modality_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let handles = state("modality-demo", "handles", window, cx, |_, cx| {
        [cx.focus_handle(), cx.focus_handle(), cx.focus_handle()].map(|h| h.tab_stop(true))
    });
    let handles = handles.read(cx).clone();
    let now = format!("Last input: {:?}", modality(window));
    let buttons = ["One", "Two", "Three"]
        .into_iter()
        .zip(handles)
        .enumerate()
        .map(|(ix, (label, handle))| {
            button(("modality-button", ix), label, &theme)
                .track_focus(&handle)
                .on_click(|_, window, _| window.refresh())
        });
    column(&theme)
        .child(caption(
            "Click a button, then press Tab: the ring shows only for keyboard focus.",
            &theme,
        ))
        .child(
            row(&theme)
                .id("modality-row")
                .on_key_down(|event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "tab" {
                        match event.keystroke.modifiers.shift {
                            true => window.focus_prev(cx),
                            false => window.focus_next(cx),
                        }
                        cx.stop_propagation();
                    }
                    window.refresh();
                })
                .children(buttons),
        )
        .child(div().child(now))
        .into_any_element()
}

const ROVING: [(&str, bool); 5] = [
    ("bold", false),
    ("italic", false),
    ("strike", true),
    ("code", false),
    ("link", false),
];

fn roving_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let roving = state("roving-demo", "roving", window, cx, |_, _| {
        let mut roving = RovingFocus::new();
        roving.set_items(ROVING.map(|(key, off)| (Key::from(key), off)));
        roving
    });
    roving.update(cx, |roving, _| roving.sync_focus(window));
    let items: Vec<AnyElement> = ROVING
        .iter()
        .enumerate()
        .map(|(ix, (name, off))| {
            let key = Key::from(*name);
            let go = roving.clone();
            let target = key.clone();
            let current = roving.read(cx).is_stop(&key);
            let el = button(("roving", ix), *name, &theme)
                .when(*off, |el| el.text_color(theme.color.text_disabled))
                .when(current, |el| el.border_color(theme.color.accent))
                .when(!*off, |el| {
                    el.on_click(move |_, window, cx| {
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
    let stop = roving.read(cx).stop().cloned().unwrap_or_default();
    column(&theme)
        .child(caption(
            "One tab stop for the whole bar. Arrows move, Home/End jump, disabled items are skipped.",
            &theme,
        ))
        .child(
            node("roving-bar", Role::Toolbar)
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
        .child(div().child(format!("Tab stop: {stop}")))
        .into_any_element()
}

fn press_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let settling = state("press-demo", "settling", window, cx, |_, _| {
        Settling::default()
    });
    let count = state("press-demo", "count", window, cx, |_, _| 0usize);
    let value = state("press-demo", "value", window, cx, |_, _| 10i32);
    let minus = state("press-demo", "minus", window, cx, |_, _| HoldRepeat::new());
    let plus = state("press-demo", "plus", window, cx, |_, _| HoldRepeat::new());
    let arm = {
        let settling = settling.clone();
        button("press-arm", "Open (starts settling)", &theme).on_click(move |_, _, cx| {
            settling.update(cx, |settling, cx| {
                settling.start(cx);
                cx.notify();
            })
        })
    };
    let bump = count.clone();
    let on_press: OnPress = Rc::new(move |_, _, cx| {
        bump.update(cx, |count, cx| {
            *count += 1;
            cx.notify();
        })
    });
    let guard = settling.read(cx).clone();
    let confirm = pressable(
        button("press-confirm", "Confirm", &theme),
        false,
        Some(&guard),
        on_press,
        cx,
    );
    let stepper = |delta: i32| -> OnStep {
        let value = value.clone();
        Rc::new(move |_, cx| {
            value.update(cx, |value, cx| {
                *value = (*value + delta).clamp(0, 999);
                cx.notify();
            })
        })
    };
    let dec = hold_to_repeat(button("press-dec", "−", &theme), &minus, false, stepper(-1));
    let inc = hold_to_repeat(button("press-inc", "+", &theme), &plus, false, stepper(1));
    column(&theme)
        .child(caption(
            "Confirm ignores presses for 500 ms after Open. Hold − or + to repeat (400 ms, then every 60 ms).",
            &theme,
        ))
        .child(
            row(&theme)
                .child(arm)
                .child(confirm)
                .child(div().child(format!("Confirmed {} times", count.read(cx)))),
        )
        .child(
            row(&theme)
                .child(dec)
                .child(
                    div()
                        .w(px(48.))
                        .text_center()
                        .child(format!("{}", value.read(cx))),
                )
                .child(inc),
        )
        .into_any_element()
}

fn drag_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let session = state("drag-demo", "session", window, cx, |_, _| {
        DragSession::new()
    });
    let value = state("drag-demo", "value", window, cx, |_, _| 50f32);
    let moved = value.clone();
    let level = *value.read(cx);
    let active = session.read(cx).active();
    let pad = scrub(
        node("drag-pad", Role::Slider)
            .w(px(320.))
            .h(theme.size.control_lg)
            .rounded(theme.radius.md)
            .border_1()
            .border_color(match active {
                true => theme.color.accent,
                false => theme.color.border,
            })
            .bg(theme.color.surface)
            .cursor_ew_resize()
            .overflow_hidden()
            .child(
                div()
                    .h_full()
                    .w(px(320. * level / 100.))
                    .bg(theme.color.accent_soft),
            ),
        session,
        Rc::new(move |delta, _, cx| {
            moved.update(cx, |value, cx| {
                *value = (*value + delta.x.as_f32() / 3.2).clamp(0., 100.);
                cx.notify();
            })
        }),
    );
    column(&theme)
        .child(caption(
            "Press and drag past 3 px to scrub. The pointer may leave the pad; release anywhere ends it.",
            &theme,
        ))
        .child(pad)
        .child(div().child(format!("{level:.0}%{}", if active { " (dragging)" } else { "" })))
        .into_any_element()
}

fn hover_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let group = state("hover-demo", "group", window, cx, |_, _| {
        HoverGroup::default()
    });
    let labels = ["Back", "Forward", "Reload", "Share"];
    let triggers: Vec<_> = (labels.into_iter().enumerate())
        .map(|(ix, label)| {
            let group = group.clone();
            let hovering = keyed(
                &ElementId::from(("hover-demo", ix)),
                "hover",
                window,
                cx,
                |_, _| Hovering::new(Intent::new(Duration::from_millis(500))).group(group),
            );
            let open = hovering.read(cx).is_open();
            div()
                .relative()
                .child(hoverable(
                    button(("hover-trigger", ix), label, &theme),
                    &hovering,
                    Rc::new(|_, _, _| {}),
                ))
                .when(open, |el| {
                    el.child(
                        node(("hover-tip", ix), Role::Tooltip)
                            .absolute()
                            .top(theme.size.control + theme.space.xs)
                            .left_0()
                            .px(theme.space.sm)
                            .py(theme.space.xxs)
                            .rounded(theme.radius.sm)
                            .bg(theme.color.overlay)
                            .shadow(theme.shadow.popup.clone())
                            .text_size(theme.text.sm)
                            .child(label),
                    )
                })
        })
        .collect();
    let warm = group.read(cx).warm(cx.background_executor().now());
    column(&theme)
        .child(caption(
            "The first tooltip waits 500 ms. Within 400 ms of one closing, the next opens at once.",
            &theme,
        ))
        .child(row(&theme).children(triggers))
        .child(
            div()
                .mt(theme.space.xl)
                .child(format!("Group warm: {warm}")),
        )
        .into_any_element()
}

struct PlaceDemo {
    anchor: Point<Pixels>,
    selected: usize,
    flip: bool,
    shift: bool,
}

const STAGE: gpui::Size<Pixels> = size(px(560.), px(340.));
const ANCHOR: gpui::Size<Pixels> = size(px(72.), px(32.));
const FLOAT: gpui::Size<Pixels> = size(px(140.), px(56.));

fn outline(bounds: Bounds<Pixels>, color: Hsla, fill: Option<Hsla>, theme: &Theme) -> Div {
    div()
        .absolute()
        .left(bounds.origin.x)
        .top(bounds.origin.y)
        .w(bounds.size.width)
        .h(bounds.size.height)
        .rounded(theme.radius.sm)
        .border_1()
        .border_color(color)
        .when_some(fill, |el, fill| el.bg(fill))
}

fn toggle(
    id: &'static str,
    label: &'static str,
    on: bool,
    demo: &Entity<PlaceDemo>,
    flip: fn(&mut PlaceDemo),
    theme: &Theme,
) -> Stateful<Div> {
    let demo = demo.clone();
    button(
        id,
        format!("{label}: {}", if on { "on" } else { "off" }),
        theme,
    )
    .on_click(move |_, _, cx| {
        demo.update(cx, |demo, cx| {
            flip(demo);
            cx.notify();
        })
    })
}

fn placement_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let demo = state("placement-demo", "demo", window, cx, |_, _| PlaceDemo {
        anchor: point(px(244.), px(154.)),
        selected: 7,
        flip: true,
        shift: true,
    });
    let session = state("placement-demo", "drag", window, cx, |_, _| {
        DragSession::new()
    });
    let (anchor_at, selected, flip, shift) = {
        let demo = demo.read(cx);
        (demo.anchor, demo.selected, demo.flip, demo.shift)
    };
    let boundary = Bounds::new(point(px(0.), px(0.)), STAGE);
    let anchor = Bounds::new(anchor_at, ANCHOR);
    let placed: Vec<_> = (Placement::ALL.iter())
        .map(|placement| {
            let mut input = PlaceInput::new(anchor, FLOAT, boundary);
            input.placement = *placement;
            input.side_offset = px(6.);
            input.collision.flip = flip;
            input.collision.shift = shift;
            place(&input)
        })
        .collect();
    let ghosts = (placed.iter().enumerate())
        .filter(|(ix, _)| *ix != selected)
        .map(|(_, placed)| outline(placed.bounds, theme.color.border, None, &theme));
    let chosen = &placed[selected];
    let chosen_box = node("placement-float", Role::Group)
        .absolute()
        .left(chosen.bounds.origin.x)
        .top(chosen.bounds.origin.y)
        .w(chosen.bounds.size.width)
        .h(chosen.bounds.size.height)
        .rounded(theme.radius.sm)
        .border_1()
        .border_color(theme.color.accent)
        .bg(theme.color.accent_soft)
        .p(theme.space.xs)
        .text_size(theme.text.xs)
        .child(format!("{:?}", chosen.placement));
    let moved = demo.clone();
    let handle = scrub(
        node("placement-anchor", Role::Button)
            .absolute()
            .left(anchor.origin.x)
            .top(anchor.origin.y)
            .w(anchor.size.width)
            .h(anchor.size.height)
            .rounded(theme.radius.sm)
            .border_1()
            .border_color(theme.color.text)
            .bg(theme.color.surface_raised)
            .cursor_grab()
            .flex()
            .items_center()
            .justify_center()
            .text_size(theme.text.xs)
            .child("drag me"),
        session,
        Rc::new(move |delta, _, cx| {
            moved.update(cx, |demo, cx| {
                let x = (demo.anchor.x + delta.x).clamp(px(0.), STAGE.width - ANCHOR.width);
                let y = (demo.anchor.y + delta.y).clamp(px(0.), STAGE.height - ANCHOR.height);
                demo.anchor = point(x, y);
                cx.notify();
            })
        }),
    );
    let chips = (Placement::ALL.iter().enumerate()).map(|(ix, placement)| {
        let pick = demo.clone();
        button(
            ("placement-chip", ix),
            format!("{:?} {:?}", placement.side, placement.align),
            &theme,
        )
        .h(theme.size.control_sm)
        .px(theme.space.sm)
        .text_size(theme.text.xs)
        .when(ix == selected, |el| el.border_color(theme.color.accent))
        .on_click(move |_, _, cx| {
            pick.update(cx, |demo, cx| {
                demo.selected = ix;
                cx.notify();
            })
        })
    });
    let flipped = chosen.placement != Placement::ALL[selected];
    column(&theme)
        .child(caption(
            "place() runs live for all 12 placements. Drag the anchor toward an edge to watch flip and shift.",
            &theme,
        ))
        .child(div().flex().flex_wrap().gap(theme.space.xs).children(chips))
        .child(
            row(&theme)
                .child(toggle("placement-flip", "Flip", flip, &demo, |d| d.flip = !d.flip, &theme))
                .child(toggle("placement-shift", "Shift", shift, &demo, |d| d.shift = !d.shift, &theme))
                .child(div().child(match flipped {
                    true => "flipped",
                    false => "as asked",
                })),
        )
        .child(
            div()
                .relative()
                .w(STAGE.width)
                .h(STAGE.height)
                .rounded(theme.radius.md)
                .border_1()
                .border_color(theme.color.border_strong)
                .bg(theme.color.surface)
                .overflow_hidden()
                .children(ghosts)
                .child(chosen_box)
                .child(handle),
        )
        .into_any_element()
}

struct CorridorDemo {
    pointer: Option<Point<Pixels>>,
}

const TARGET: Bounds<Pixels> = Bounds {
    origin: point(px(220.), px(200.)),
    size: size(px(240.), px(100.)),
};
const APEX: Point<Pixels> = point(px(120.), px(60.));

fn corridor_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let demo = state("corridor-demo", "demo", window, cx, |_, _| CorridorDemo {
        pointer: None,
    });
    let stage = state("corridor-demo", "stage", window, cx, |_, _| {
        AnchorHandle::default()
    });
    let stage = stage.read(cx).clone();
    let now = Instant::now();
    let corridor = HoverCorridor::new(APEX, TARGET, Duration::from_secs(3600), now);
    let pointer = demo.read(cx).pointer;
    let holds = pointer.map(|at| corridor.holds(at, now));
    let tint = match holds {
        Some(true) => theme.color.success,
        Some(false) => theme.color.danger,
        None => theme.color.text_muted,
    };
    let fill = Hsla { a: 0.18, ..tint };
    let triangle = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let origin = bounds.origin;
            let at = |p: Point<Pixels>| point(origin.x + p.x, origin.y + p.y);
            let mut path = PathBuilder::fill();
            path.move_to(at(APEX));
            path.line_to(at(point(TARGET.left(), TARGET.top())));
            path.line_to(at(point(TARGET.right(), TARGET.top())));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, fill);
            }
        },
    )
    .absolute()
    .size_full();
    let (tracked, origin) = (demo.clone(), stage.clone());
    let dot = pointer.map(|at| {
        div()
            .absolute()
            .left(at.x - px(5.))
            .top(at.y - px(5.))
            .size(px(10.))
            .rounded_full()
            .bg(tint)
    });
    column(&theme)
        .child(caption(
            "Move inside the stage. Green: the safe triangle from the trigger to the content holds the hover open.",
            &theme,
        ))
        .child(
            div()
                .id("corridor-stage")
                .relative()
                .w(STAGE.width)
                .h(STAGE.height)
                .rounded(theme.radius.md)
                .border_1()
                .border_color(theme.color.border_strong)
                .bg(theme.color.surface)
                .overflow_hidden()
                .child(stage.track())
                .child(triangle)
                .child(
                    outline(
                        Bounds::new(APEX - point(px(30.), px(14.)), size(px(60.), px(28.))),
                        theme.color.text,
                        Some(theme.color.surface_raised),
                        &theme,
                    )
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(theme.text.xs)
                    .child("trigger"),
                )
                .child(
                    outline(TARGET, theme.color.accent, Some(theme.color.accent_soft), &theme)
                        .p(theme.space.sm)
                        .text_size(theme.text.xs)
                        .child("content"),
                )
                .children(dot)
                .on_mouse_move(move |event, _, cx| {
                    let Some(stage) = origin.bounds() else {
                        return;
                    };
                    let local = event.position - stage.origin;
                    tracked.update(cx, |demo, cx| {
                        demo.pointer = Some(local);
                        cx.notify();
                    });
                }),
        )
        .child(div().child(match holds {
            Some(true) => "corridor holds",
            Some(false) => "left the corridor",
            None => "move the pointer",
        }))
        .into_any_element()
}

pub fn stories() -> Vec<Story> {
    vec![
        Story::new(
            "theme-colors",
            "Theme colors",
            Category::Foundations,
            |window, cx| {
                let theme = Theme::of(window, cx);
                let c = &theme.color;
                let swatches = [
                    ("background", c.background),
                    ("surface", c.surface),
                    ("surface_raised", c.surface_raised),
                    ("overlay", c.overlay),
                    ("text", c.text),
                    ("text_muted", c.text_muted),
                    ("border", c.border),
                    ("accent", c.accent),
                    ("accent_soft", c.accent_soft),
                    ("ring", c.ring),
                    ("danger", c.danger),
                    ("success", c.success),
                    ("warning", c.warning),
                    ("selection", c.selection),
                ];
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.space.md)
                    .children(swatches.map(|(name, color)| swatch(name, color, &theme)))
            },
        )
        .state(|window, cx| {
            let theme = Theme::of(window, cx);
            let mode: SharedString = format!("{:?}", theme.mode).into();
            vec![("mode".into(), mode)]
        }),
        Story::new(
            "modality",
            "Modality & focus ring",
            Category::Foundations,
            modality_story,
        )
        .state(|window, _| vec![("modality".into(), format!("{:?}", modality(window)).into())]),
        Story::new(
            "roving-focus",
            "Roving focus",
            Category::Foundations,
            roving_story,
        ),
        Story::new(
            "press",
            "Press, settling & hold",
            Category::Foundations,
            press_story,
        ),
        Story::new(
            "drag-scrub",
            "Drag scrub",
            Category::Foundations,
            drag_story,
        ),
        Story::new(
            "hover-intent",
            "Hover intent & group",
            Category::Foundations,
            hover_story,
        ),
        Story::new(
            "placement",
            "Placement geometry",
            Category::Foundations,
            placement_story,
        ),
        Story::new(
            "hover-corridor",
            "Hover corridor",
            Category::Foundations,
            corridor_story,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, Modifiers, MouseButton, Render, TestAppContext, VisualTestContext, Window,
    };
    use woven_primitives::foundation::probe;

    use super::*;

    struct Page(Story);

    impl Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .children(probe::frame())
                .child((self.0.render)(window, cx))
        }
    }

    fn open<'a>(cx: &'a mut TestAppContext, id: &str) -> &'a mut VisualTestContext {
        probe::enable();
        cx.update(woven_primitives::init);
        let story = (stories().into_iter())
            .find(|story| story.id == id)
            .expect("a foundations story");
        let (_, cx) = cx.add_window_view(move |_, _| Page(story));
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx
    }

    fn mark(id: &str) -> probe::Mark {
        probe::find(id).unwrap_or_else(|| panic!("{id} was not drawn"))
    }

    #[gpui::test]
    fn every_foundation_story_draws_its_controls(cx: &mut TestAppContext) {
        let expected = [
            ("modality", "modality-button-0"),
            ("roving-focus", "roving-bar"),
            ("press", "press-confirm"),
            ("drag-scrub", "drag-pad"),
            ("hover-intent", "hover-trigger-0"),
        ];
        for (story, id) in expected {
            let cx = open(cx, story);
            assert!(probe::find(id).is_some(), "{story} drew {id}");
            cx.update(|window, _| window.remove_window());
        }
    }

    fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn dragging_the_placement_anchor_moves_it_and_replaces_the_float(cx: &mut TestAppContext) {
        let cx = open(cx, "placement");
        let before = mark("placement-anchor").bounds;
        let float = mark("placement-float").bounds;
        assert!(
            float.top() >= before.bottom(),
            "bottom placement sits below the anchor"
        );
        let from = before.center();
        drag(cx, from, point(from.x + px(100.), from.y + px(300.)));
        let after = mark("placement-anchor").bounds;
        assert_eq!(after.origin.x - before.origin.x, px(100.));
        let flipped = mark("placement-float").bounds;
        assert!(
            flipped.bottom() <= after.top(),
            "at the stage floor the float flips above"
        );
    }

    #[gpui::test]
    fn the_hover_story_warms_the_group_for_the_next_trigger(cx: &mut TestAppContext) {
        let cx = open(cx, "hover-intent");
        let none = Modifiers::none();
        cx.simulate_mouse_move(mark("hover-trigger-0").center(), None, none);
        cx.executor().advance_clock(Duration::from_millis(499));
        cx.run_until_parked();
        assert!(probe::find("hover-tip-0").is_none());
        cx.executor().advance_clock(Duration::from_millis(1));
        cx.run_until_parked();
        assert!(probe::find("hover-tip-0").is_some());
        cx.simulate_mouse_move(mark("hover-trigger-1").center(), None, none);
        cx.run_until_parked();
        assert!(probe::find("hover-tip-0").is_none());
        assert!(
            probe::find("hover-tip-1").is_some(),
            "the warm group opened it at once"
        );
    }
}
