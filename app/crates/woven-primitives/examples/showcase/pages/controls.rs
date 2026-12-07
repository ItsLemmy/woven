use gpui::prelude::FluentBuilder;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, ElementId, Entity, Hsla, IntoElement, ParentElement,
    SharedString, Styled, Toggled, Window, div, px, rgb,
};
use woven_primitives::controls::{
    Button, ButtonVariant, Channel, Checkbox, CheckboxGroup, ColorPicker, ControlSize, Field,
    IconButton, KeyChord, Link, NumberField, PasswordInput, RadioGroup, RangeSlider, Reveal,
    SearchField, SelectableText, ShortcutRecorder, Slider, Swatch, Switch, TextField, Toggle,
    ToggleGroup, to_hex,
};
use woven_primitives::foundation::collection::Key;
use woven_primitives::foundation::motion::PRESS_SCALE;
use woven_primitives::foundation::settling::Settling;
use woven_primitives::prelude::*;
use woven_primitives::text::TextInput;

use crate::story::{Category, Story};

type Rows = Vec<(SharedString, SharedString)>;

fn slot<S: 'static>(
    story: &'static str,
    name: &'static str,
    window: &mut Window,
    cx: &mut App,
    init: impl FnOnce(&mut Window, &mut Context<S>) -> S,
) -> Entity<S> {
    keyed(&ElementId::from(story), name, window, cx, init)
}

fn input(
    story: &'static str,
    name: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<TextInput> {
    slot(story, name, window, cx, TextInput::new)
}

fn write<S: 'static>(entity: &Entity<S>, cx: &mut App, f: impl FnOnce(&mut S)) {
    entity.update(cx, |state, cx| {
        f(state);
        cx.notify();
    });
}

fn row(key: &str, value: impl ToString) -> (SharedString, SharedString) {
    (key.to_string().into(), value.to_string().into())
}

fn keys(keys: &[Key]) -> String {
    match keys.is_empty() {
        true => "none".into(),
        false => keys.join(", "),
    }
}

fn toggled(value: Toggled) -> &'static str {
    match value {
        Toggled::True => "checked",
        Toggled::False => "unchecked",
        Toggled::Mixed => "mixed",
    }
}

fn column(theme: &Theme) -> Div {
    div().flex().flex_col().gap(theme.space.xl).w(px(440.))
}

fn line(theme: &Theme) -> Div {
    div().flex().flex_wrap().items_center().gap(theme.space.md)
}

fn heading(text: &'static str, theme: &Theme) -> impl IntoElement {
    div()
        .text_size(theme.text.sm)
        .font_weight(theme.text.strong)
        .text_color(theme.color.text_muted)
        .child(text)
}

#[derive(Default)]
struct Presses {
    count: usize,
    last: SharedString,
    by: SharedString,
    loading: bool,
}

const BUTTONS: &str = "controls-buttons";

fn buttons_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let presses = slot(BUTTONS, "presses", window, cx, |_, _| Presses::default());
    let settling = slot(BUTTONS, "settling", window, cx, |_, _| Settling::default());
    let loading = presses.read(cx).loading;
    let guard = settling.read(cx).clone();
    let pressed = |name: &'static str| {
        let presses = presses.clone();
        move |click: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            let by = format!("{:?}", By::of(click));
            write(&presses, cx, |p| {
                p.count += 1;
                p.last = name.into();
                p.by = by.into();
            });
        }
    };
    let variants = [
        ("solid", "Solid", ButtonVariant::Solid),
        ("soft", "Soft", ButtonVariant::Soft),
        ("outline", "Outline", ButtonVariant::Outline),
        ("ghost", "Ghost", ButtonVariant::Ghost),
    ]
    .map(|(id, label, variant)| {
        Button::new(id)
            .label(label)
            .press_scale(PRESS_SCALE)
            .variant(variant)
            .on_press(pressed(label))
    });
    let sizes = [
        ("small", "Small", ControlSize::Sm),
        ("medium", "Medium", ControlSize::Md),
        ("large", "Large", ControlSize::Lg),
    ]
    .map(|(id, label, size)| {
        Button::new(id)
            .label(label)
            .press_scale(PRESS_SCALE)
            .variant(ButtonVariant::Outline)
            .size(size)
            .on_press(pressed(label))
    });
    let toggle_loading = presses.clone();
    let start_settling = settling.clone();
    column(&theme)
        .child(heading("Variants", &theme))
        .child(line(&theme).children(variants))
        .child(heading("Sizes", &theme))
        .child(line(&theme).children(sizes))
        .child(heading("States", &theme))
        .child(
            line(&theme)
                .child(Button::new("disabled").label("Disabled").disabled(true))
                .child(
                    Button::new("loading")
                        .label("Save")
                        .loading(loading)
                        .on_press(pressed("Save")),
                )
                .child(
                    Button::new("toggle-loading")
                        .label(if loading {
                            "Stop loading"
                        } else {
                            "Start loading"
                        })
                        .variant(ButtonVariant::Ghost)
                        .on_press(move |_, _, cx| {
                            write(&toggle_loading, cx, |p| p.loading = !p.loading)
                        }),
                )
                .child(
                    Button::new("settling")
                        .label("Confirm (settles 500 ms)")
                        .variant(ButtonVariant::Soft)
                        .settling(&guard)
                        .on_press({
                            let press = pressed("Confirm");
                            move |click, window, cx| {
                                press(click, window, cx);
                                start_settling.update(cx, |s, cx| {
                                    s.start(cx);
                                    cx.notify();
                                });
                                window.refresh();
                            }
                        }),
                ),
        )
        .child(heading("Icon buttons and links", &theme))
        .child(
            line(&theme)
                .child(
                    IconButton::new("add")
                        .aria_label("Add")
                        .hit_slop(px(8.))
                        .icon(div().child("+"))
                        .on_press(pressed("Add")),
                )
                .child(
                    IconButton::new("close")
                        .aria_label("Close")
                        .variant(ButtonVariant::Outline)
                        .icon(div().child("×"))
                        .on_press(pressed("Close")),
                )
                .child(IconButton::new("busy").aria_label("Busy").loading(true))
                .child(
                    Link::new("docs")
                        .label("Read the docs")
                        .href("https://example.com/docs")
                        .on_press(pressed("Docs link")),
                )
                .child(
                    Link::new("underlined")
                        .label("Underlined")
                        .underline(true)
                        .on_press(pressed("Underlined link")),
                )
                .child(Link::new("off-link").label("Disabled link").disabled(true)),
        )
        .into_any_element()
}

fn buttons_state(window: &mut Window, cx: &mut App) -> Rows {
    let presses = slot(BUTTONS, "presses", window, cx, |_, _| Presses::default());
    let settling = slot(BUTTONS, "settling", window, cx, |_, _| Settling::default());
    let p = presses.read(cx);
    vec![
        row("presses", p.count),
        row(
            "last",
            if p.last.is_empty() {
                "none"
            } else {
                p.last.as_ref()
            },
        ),
        row(
            "by",
            if p.by.is_empty() {
                "none"
            } else {
                p.by.as_ref()
            },
        ),
        row("loading", p.loading),
        row("settled", settling.read(cx).settled(cx)),
    ]
}

#[derive(Default)]
struct Toggles {
    bold: bool,
    align: Vec<Key>,
    style: Vec<Key>,
    view: Vec<Key>,
}

const TOGGLES: &str = "controls-toggles";

fn toggles_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let state = slot(TOGGLES, "state", window, cx, |_, _| Toggles {
        align: vec!["left".into()],
        view: vec!["list".into()],
        ..Toggles::default()
    });
    let (bold, align, style, view) = {
        let s = state.read(cx);
        (s.bold, s.align.clone(), s.style.clone(), s.view.clone())
    };
    let (a, b, c, d) = (state.clone(), state.clone(), state.clone(), state.clone());
    column(&theme)
        .child(heading("Toggle", &theme))
        .child(
            line(&theme)
                .child(
                    Toggle::new("bold")
                        .label("Bold")
                        .pressed(bold)
                        .on_change(move |on, _, cx| write(&a, cx, |s| s.bold = *on)),
                )
                .child(
                    Toggle::new("pin")
                        .label("Uncontrolled pin")
                        .default_pressed(true),
                )
                .child(Toggle::new("off-toggle").label("Disabled").disabled(true)),
        )
        .child(heading(
            "Single selection (arrows rove, Home/End jump)",
            &theme,
        ))
        .child(
            ToggleGroup::new("align")
                .label("Alignment")
                .item("left", "Left")
                .item("center", "Center")
                .item("right", "Right")
                .item_disabled("justify", "Justify")
                .values(align)
                .on_change(move |keys, _, cx| write(&b, cx, |s| s.align = keys.clone())),
        )
        .child(heading("Multiple selection", &theme))
        .child(
            ToggleGroup::new("style")
                .label("Text style")
                .multiple()
                .item("bold", "B")
                .item("italic", "I")
                .item("underline", "U")
                .item("strike", "S")
                .values(style)
                .on_change(move |keys, _, cx| write(&c, cx, |s| s.style = keys.clone())),
        )
        .child(heading("Vertical (up and down rove)", &theme))
        .child(
            ToggleGroup::new("view")
                .label("View")
                .vertical(true)
                .size(ControlSize::Sm)
                .item("list", "List")
                .item("grid", "Grid")
                .item("columns", "Columns")
                .values(view)
                .on_change(move |keys, _, cx| write(&d, cx, |s| s.view = keys.clone())),
        )
        .into_any_element()
}

fn toggles_state(window: &mut Window, cx: &mut App) -> Rows {
    let state = slot(TOGGLES, "state", window, cx, |_, _| Toggles::default());
    let s = state.read(cx);
    vec![
        row("bold", s.bold),
        row("align", keys(&s.align)),
        row("style", keys(&s.style)),
        row("view", keys(&s.view)),
    ]
}

struct Checks {
    terms: Toggled,
    toppings: Vec<Key>,
    news: Toggled,
}

const CHECKBOXES: &str = "controls-checkboxes";

fn checks(window: &mut Window, cx: &mut App) -> Entity<Checks> {
    slot(CHECKBOXES, "state", window, cx, |_, _| Checks {
        terms: Toggled::False,
        toppings: vec!["basil".into()],
        news: Toggled::Mixed,
    })
}

fn checkboxes_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let state = checks(window, cx);
    let (terms, toppings, news) = {
        let s = state.read(cx);
        (s.terms, s.toppings.clone(), s.news)
    };
    let (a, b, c) = (state.clone(), state.clone(), state.clone());
    column(&theme)
        .child(heading("Checkbox (Space toggles, Enter does not)", &theme))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme.space.md)
                .child(
                    Checkbox::new("terms")
                        .label("Accept the terms")
                        .description("Required to continue")
                        .checked(terms)
                        .on_change(move |value, _, cx| write(&a, cx, |s| s.terms = *value)),
                )
                .child(
                    Checkbox::new("news")
                        .label("Newsletter (starts mixed)")
                        .checked(news)
                        .on_change(move |value, _, cx| write(&c, cx, |s| s.news = *value)),
                )
                .child(
                    Checkbox::new("remember")
                        .label("Uncontrolled")
                        .default_checked(true),
                )
                .child(
                    Checkbox::new("locked")
                        .label("Disabled")
                        .default_checked(true)
                        .disabled(true),
                ),
        )
        .child(heading("Group with a tri-state parent", &theme))
        .child(
            CheckboxGroup::new("toppings")
                .label("Toppings")
                .parent("All toppings")
                .item("cheese", "Cheese")
                .item("olives", "Olives")
                .item("basil", "Basil")
                .item_disabled("anchovies", "Anchovies (sold out)")
                .values(toppings)
                .on_change(move |keys, _, cx| write(&b, cx, |s| s.toppings = keys.clone())),
        )
        .into_any_element()
}

fn checkboxes_state(window: &mut Window, cx: &mut App) -> Rows {
    let state = checks(window, cx);
    let s = state.read(cx);
    vec![
        row("terms", toggled(s.terms)),
        row("newsletter", toggled(s.news)),
        row("toppings", keys(&s.toppings)),
        row(
            "parent",
            toggled(CheckboxGroup::parent_state(3, s.toppings.len())),
        ),
    ]
}

struct Choices {
    wifi: bool,
    dark: bool,
    size: Option<Key>,
    speed: Option<Key>,
}

const SWITCHES: &str = "controls-switches-radios";

fn choices(window: &mut Window, cx: &mut App) -> Entity<Choices> {
    slot(SWITCHES, "state", window, cx, |_, _| Choices {
        wifi: true,
        dark: false,
        size: Some("m".into()),
        speed: None,
    })
}

fn switches_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let state = choices(window, cx);
    let (wifi, dark, size, speed) = {
        let s = state.read(cx);
        (s.wifi, s.dark, s.size.clone(), s.speed.clone())
    };
    let (a, b, c, d) = (state.clone(), state.clone(), state.clone(), state.clone());
    column(&theme)
        .child(heading("Switch (Space and Enter flip)", &theme))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme.space.md)
                .child(
                    Switch::new("wifi")
                        .label("Wi-Fi")
                        .checked(wifi)
                        .on_change(move |on, _, cx| write(&a, cx, |s| s.wifi = *on)),
                )
                .child(
                    Switch::new("dark")
                        .label("Dark mode")
                        .description("Applies to this window")
                        .checked(dark)
                        .on_change(move |on, _, cx| write(&b, cx, |s| s.dark = *on)),
                )
                .child(
                    Switch::new("bluetooth")
                        .label("Bluetooth (disabled)")
                        .disabled(true),
                ),
        )
        .child(heading("Radio group (selection follows focus)", &theme))
        .child(
            RadioGroup::new("size")
                .label("Size")
                .item("s", "Small")
                .item("m", "Medium")
                .item_disabled("l", "Large (out of stock)")
                .item("xl", "Extra large")
                .value(size)
                .on_change(move |key, _, cx| write(&c, cx, |s| s.size = key.clone())),
        )
        .child(heading("Horizontal, nothing chosen yet", &theme))
        .child(
            RadioGroup::new("speed")
                .label("Speed")
                .horizontal(true)
                .item("slow", "Slow")
                .item("normal", "Normal")
                .item("fast", "Fast")
                .value(speed)
                .on_change(move |key, _, cx| write(&d, cx, |s| s.speed = key.clone())),
        )
        .into_any_element()
}

fn switches_state(window: &mut Window, cx: &mut App) -> Rows {
    let state = choices(window, cx);
    let s = state.read(cx);
    let pick = |key: &Option<Key>| key.clone().unwrap_or_else(|| "none".into());
    vec![
        row("wifi", s.wifi),
        row("dark", s.dark),
        row("size", pick(&s.size)),
        row("speed", pick(&s.speed)),
    ]
}

struct Segments {
    view: Option<Key>,
    align: Option<Key>,
}

const SEGMENTED: &str = "controls-segmented";

fn segments(window: &mut Window, cx: &mut App) -> Entity<Segments> {
    slot(SEGMENTED, "state", window, cx, |_, _| Segments {
        view: Some("list".into()),
        align: Some("top".into()),
    })
}

fn segmented_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let state = segments(window, cx);
    let (view, align) = {
        let s = state.read(cx);
        (s.view.clone(), s.align.clone())
    };
    let (a, b) = (state.clone(), state.clone());
    column(&theme)
        .child(heading(
            "Segmented control (arrows select, indicator glides)",
            &theme,
        ))
        .child(
            SegmentedControl::new("view")
                .label("View")
                .item("list", "List")
                .item("grid", "Grid")
                .item_disabled("board", "Board")
                .item("gallery", "Gallery")
                .value(view)
                .on_change(move |key, _, cx| write(&a, cx, |s| s.view = Some(key.clone()))),
        )
        .child(heading("Vertical, small", &theme))
        .child(
            SegmentedControl::new("align")
                .label("Align")
                .vertical(true)
                .size(ControlSize::Sm)
                .item("top", "Top")
                .item("middle", "Middle")
                .item("bottom", "Bottom")
                .value(align)
                .on_change(move |key, _, cx| write(&b, cx, |s| s.align = Some(key.clone()))),
        )
        .child(heading("Right to left, no glide", &theme))
        .child(
            SegmentedControl::new("dir")
                .label("Direction")
                .rtl(true)
                .gliding(false)
                .item("one", "One")
                .item("two", "Two")
                .item("three", "Three")
                .default_value(Some("one".into())),
        )
        .child(heading("Disabled", &theme))
        .child(
            SegmentedControl::new("off")
                .disabled(true)
                .item("on", "On")
                .item("off", "Off")
                .default_value(Some("on".into())),
        )
        .into_any_element()
}

fn segmented_state(window: &mut Window, cx: &mut App) -> Rows {
    let state = segments(window, cx);
    let s = state.read(cx);
    let pick = |key: &Option<Key>| key.clone().unwrap_or_else(|| "none".into());
    vec![row("view", pick(&s.view)), row("align", pick(&s.align))]
}

struct Levels {
    volume: f32,
    committed: f32,
    level: f32,
    balance: f32,
    price: (f32, f32),
    price_committed: (f32, f32),
}

const SLIDERS: &str = "controls-sliders";

fn levels(window: &mut Window, cx: &mut App) -> Entity<Levels> {
    slot(SLIDERS, "state", window, cx, |_, _| Levels {
        volume: 40.,
        committed: 40.,
        level: 3.,
        balance: 50.,
        price: (20., 70.),
        price_committed: (20., 70.),
    })
}

fn sliders_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let state = levels(window, cx);
    let (volume, level, balance, price) = {
        let s = state.read(cx);
        (s.volume, s.level, s.balance, s.price)
    };
    let [a, b, c, d, e, f] = [(); 6].map(|_| state.clone());
    column(&theme)
        .child(heading(
            "Arrows step, Shift or Page keys take large steps, Home/End jump",
            &theme,
        ))
        .child(
            Slider::new("volume")
                .label("Volume")
                .value(volume)
                .marks(vec![0., 25., 50., 75., 100.])
                .on_change(move |v, _, cx| write(&a, cx, |s| s.volume = *v))
                .on_commit(move |v, _, cx| write(&b, cx, |s| s.committed = *v)),
        )
        .child(heading("Right to left (arrows and pointer mirror)", &theme))
        .child(
            Slider::new("balance")
                .label("Balance")
                .rtl(true)
                .value(balance)
                .on_change(move |v, _, cx| write(&c, cx, |s| s.balance = *v)),
        )
        .child(heading("Range with a minimum gap of 10", &theme))
        .child(
            RangeSlider::new("price")
                .label("Price")
                .thumb_labels("Lowest price", "Highest price")
                .values(price)
                .step(5.)
                .min_gap(10.)
                .on_change(move |v, _, cx| write(&d, cx, |s| s.price = *v))
                .on_commit(move |v, _, cx| write(&e, cx, |s| s.price_committed = *v)),
        )
        .child(heading("Vertical and disabled", &theme))
        .child(
            line(&theme)
                .gap(theme.space.xxl)
                .child(
                    Slider::new("level")
                        .label("Level")
                        .vertical(true)
                        .range(0.0..=10.)
                        .value(level)
                        .on_change(move |v, _, cx| write(&f, cx, |s| s.level = *v)),
                )
                .child(
                    Slider::new("frozen")
                        .label("Frozen")
                        .default_value(60.)
                        .disabled(true)
                        .w(px(200.)),
                ),
        )
        .into_any_element()
}

fn sliders_state(window: &mut Window, cx: &mut App) -> Rows {
    let state = levels(window, cx);
    let s = state.read(cx);
    vec![
        row("volume", s.volume),
        row("committed", s.committed),
        row("balance", s.balance),
        row("level", s.level),
        row("price", format!("{} – {}", s.price.0, s.price.1)),
        row(
            "price committed",
            format!("{} – {}", s.price_committed.0, s.price_committed.1),
        ),
    ]
}

struct Numbers {
    quantity: f64,
    size: f64,
    opacity: f64,
}

const NUMBERS: &str = "controls-number-field";

fn numbers(window: &mut Window, cx: &mut App) -> Entity<Numbers> {
    slot(NUMBERS, "state", window, cx, |_, _| Numbers {
        quantity: 3.,
        size: 14.,
        opacity: 0.8,
    })
}

fn numbers_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let state = numbers(window, cx);
    let (quantity, size, opacity) = {
        let s = state.read(cx);
        (s.quantity, s.size, s.opacity)
    };
    let (a, b, c) = (state.clone(), state.clone(), state.clone());
    column(&theme)
        .child(heading(
            "Drag the label to scrub, hold a stepper to repeat, type and press Enter",
            &theme,
        ))
        .child(
            NumberField::new("quantity")
                .label("Quantity")
                .scrub(true)
                .min(0.)
                .max(99.)
                .value(quantity)
                .on_change(move |v, _, cx| write(&a, cx, |s| s.quantity = *v)),
        )
        .child(
            NumberField::new("font-size")
                .label("Font size")
                .scrub(true)
                .min(6.)
                .max(96.)
                .step(0.5)
                .format(|v| format!("{v:.1} px").into())
                .value(size)
                .on_change(move |v, _, cx| write(&b, cx, |s| s.size = *v)),
        )
        .child(
            NumberField::new("opacity")
                .label("Opacity")
                .min(0.)
                .max(1.)
                .step(0.05)
                .precision(2)
                .steppers(false)
                .value(opacity)
                .on_change(move |v, _, cx| write(&c, cx, |s| s.opacity = *v)),
        )
        .child(
            NumberField::new("locked-number")
                .label("Disabled")
                .default_value(42.)
                .disabled(true),
        )
        .into_any_element()
}

fn numbers_state(window: &mut Window, cx: &mut App) -> Rows {
    let state = numbers(window, cx);
    let s = state.read(cx);
    vec![
        row("quantity", s.quantity),
        row("font size", s.size),
        row("opacity", s.opacity),
    ]
}

#[derive(Default)]
struct Forms {
    submitted: SharedString,
    searched: SharedString,
    cleared: usize,
    agree: bool,
}

const FIELDS: &str = "controls-text-fields";

fn fields_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let forms = slot(FIELDS, "forms", window, cx, |_, _| Forms::default());
    let name = input(FIELDS, "name", window, cx);
    let password = input(FIELDS, "password", window, cx);
    let search = input(FIELDS, "search", window, cx);
    let name_text = name.read(cx).text().to_string();
    let invalid = !name_text.is_empty() && name_text.chars().count() < 3;
    let agree = forms.read(cx).agree;
    let (a, b, c, d) = (forms.clone(), forms.clone(), forms.clone(), forms.clone());
    column(&theme)
        .child(
            TextField::new("name")
                .state(&name)
                .label("Display name")
                .placeholder("Ada Lovelace")
                .description("Shown on your profile")
                .required(true)
                .when(invalid, |field| {
                    field.error("Use at least three characters")
                })
                .on_submit(move |text, _, cx| write(&a, cx, |f| f.submitted = text.clone())),
        )
        .child(
            TextField::new("password")
                .state(&password)
                .label("Password")
                .mask('•')
                .max_len(32)
                .placeholder("Secret"),
        )
        .child(
            TextField::new("price-field")
                .label("Price")
                .prefix("$")
                .suffix("USD")
                .placeholder("0.00"),
        )
        .child(
            TextField::new("notes")
                .label("Notes")
                .rows(3)
                .placeholder("Enter adds a line"),
        )
        .child(
            TextField::new("readonly")
                .label("Read only")
                .read_only(true)
                .placeholder("Nothing to edit"),
        )
        .child(
            SearchField::new("search")
                .state(&search)
                .label("Search the docs")
                .placeholder("Search (Escape clears)")
                .on_submit(move |text, _, cx| write(&b, cx, |f| f.searched = text.clone()))
                .on_clear(move |_, _, cx| write(&c, cx, |f| f.cleared += 1)),
        )
        .child(
            Field::new("agree")
                .label("Agreement")
                .description("Field passes its label and description to any control")
                .control(move |props, _, _| {
                    let d = d.clone();
                    Checkbox::new("agree-box")
                        .label(props.aria_label().unwrap_or_default())
                        .checked(if agree { Toggled::True } else { Toggled::False })
                        .on_change(move |value, _, cx| {
                            write(&d, cx, |f| f.agree = *value == Toggled::True)
                        })
                }),
        )
        .into_any_element()
}

fn fields_state(window: &mut Window, cx: &mut App) -> Rows {
    let forms = slot(FIELDS, "forms", window, cx, |_, _| Forms::default());
    let name = input(FIELDS, "name", window, cx);
    let password = input(FIELDS, "password", window, cx);
    let search = input(FIELDS, "search", window, cx);
    let f = forms.read(cx);
    let shown = |text: &str| match text.is_empty() {
        true => "empty".to_string(),
        false => text.to_string(),
    };
    vec![
        row("name", shown(name.read(cx).text())),
        row("password length", password.read(cx).text().chars().count()),
        row("query", shown(search.read(cx).text())),
        row("submitted", shown(&f.submitted)),
        row("searched", shown(&f.searched)),
        row("clears", f.cleared),
        row("agreed", f.agree),
    ]
}

#[derive(Default)]
struct Secrets {
    revealed: bool,
    reveals: usize,
    submitted: usize,
    wrong: u64,
}

const PASSWORDS: &str = "controls-password-input";

fn secrets(window: &mut Window, cx: &mut App) -> Entity<Secrets> {
    slot(PASSWORDS, "state", window, cx, |_, _| Secrets::default())
}

fn passwords_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let state = secrets(window, cx);
    let toggled = input(PASSWORDS, "toggled", window, cx);
    let held = input(PASSWORDS, "held", window, cx);
    let revealed = state.read(cx).revealed;
    let wrong = state.read(cx).wrong;
    let (a, b, c) = (state.clone(), state.clone(), state.clone());
    column(&theme)
        .child(heading(
            "Toggle reveal (click keeps the caret, Space/Enter on the toggle)",
            &theme,
        ))
        .child(
            PasswordInput::new("password-toggle")
                .state(&toggled)
                .label("Password")
                .description("Copy is blocked while masked")
                .placeholder("Secret")
                .required(true)
                .revealed(revealed)
                .on_reveal_change(move |on, _, cx| {
                    write(&a, cx, |s| {
                        s.revealed = *on;
                        s.reveals += 1;
                    })
                })
                .shake_on_error(true)
                .shake_nonce(wrong)
                .when(wrong > 0, |field| field.error("Wrong password"))
                .on_submit(move |_, _, cx| {
                    write(&b, cx, |s| {
                        s.submitted += 1;
                        s.wrong += 1;
                    })
                }),
        )
        .child(
            Button::new("password-wrong")
                .label("Wrong password")
                .variant(ButtonVariant::Outline)
                .on_press(move |_, _, cx| write(&c, cx, |s| s.wrong += 1)),
        )
        .child(heading("Press and hold to peek", &theme))
        .child(
            PasswordInput::new("password-hold")
                .state(&held)
                .label("Recovery key")
                .reveal(Reveal::Hold)
                .mask('*')
                .max_len(24),
        )
        .child(heading("Read only and disabled", &theme))
        .child(
            PasswordInput::new("password-read-only")
                .label("Saved password")
                .read_only(true),
        )
        .child(
            PasswordInput::new("password-disabled")
                .label("Locked")
                .disabled(true)
                .error("Sign in again to change it"),
        )
        .into_any_element()
}

fn passwords_state(window: &mut Window, cx: &mut App) -> Rows {
    let state = secrets(window, cx);
    let toggled = input(PASSWORDS, "toggled", window, cx);
    let held = input(PASSWORDS, "held", window, cx);
    let s = state.read(cx);
    vec![
        row("revealed", s.revealed),
        row("reveal changes", s.reveals),
        row("submits", s.submitted),
        row("wrong passwords", s.wrong),
        row("password length", toggled.read(cx).text().chars().count()),
        row("recovery length", held.read(cx).text().chars().count()),
    ]
}

struct Tints {
    color: Hsla,
    committed: Hsla,
    changes: usize,
}

const COLORS: &str = "controls-color-picker";

const SPACE_SWATCHES: [(&str, u32, &str); 9] = [
    ("linen", 0xf0eae5, "Linen"),
    ("rose", 0xe59eba, "Rose"),
    ("plum", 0x9e749b, "Plum"),
    ("coral", 0xe1676f, "Coral"),
    ("apricot", 0xef8c63, "Apricot"),
    ("butter", 0xf2d46c, "Butter"),
    ("mint", 0x73e49b, "Mint"),
    ("sky", 0x7eb6d5, "Sky"),
    ("dusk", 0x656786, "Dusk"),
];

fn space_swatches() -> Rc<[Swatch]> {
    SPACE_SWATCHES
        .iter()
        .map(|(key, hex, label)| Swatch::new(*key, rgb(*hex).into(), *label))
        .collect()
}

fn tints(window: &mut Window, cx: &mut App) -> Entity<Tints> {
    slot(COLORS, "state", window, cx, |_, _| {
        let color: Hsla = rgb(0x7eb6d5).into();
        Tints {
            color,
            committed: color,
            changes: 0,
        }
    })
}

fn colors_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let state = tints(window, cx);
    let color = state.read(cx).color;
    let (a, b) = (state.clone(), state.clone());
    column(&theme)
        .child(heading(
            "Space color (arrows move focus, Space/Enter or click choose)",
            &theme,
        ))
        .child(
            ColorPicker::new("space-color")
                .label("Space color")
                .swatches(space_swatches())
                .columns(9)
                .hex(true)
                .channels(&[Channel::Hue, Channel::Saturation, Channel::Lightness])
                .value(color)
                .on_change(move |color, _, cx| {
                    write(&a, cx, |s| {
                        s.color = *color;
                        s.changes += 1;
                    })
                })
                .on_commit(move |color, _, cx| write(&b, cx, |s| s.committed = *color)),
        )
        .child(heading("With alpha, uncontrolled", &theme))
        .child(
            ColorPicker::new("overlay-color")
                .hex(true)
                .channels(&[Channel::Hue, Channel::Alpha])
                .default_value(gpui::hsla(0.75, 0.6, 0.5, 0.5)),
        )
        .child(heading("Disabled", &theme))
        .child(
            ColorPicker::new("locked-color")
                .swatches(space_swatches())
                .columns(9)
                .disabled(true),
        )
        .into_any_element()
}

fn colors_state(window: &mut Window, cx: &mut App) -> Rows {
    let state = tints(window, cx);
    let s = state.read(cx);
    vec![
        row("color", to_hex(s.color, false)),
        row("committed", to_hex(s.committed, false)),
        row("changes", s.changes),
    ]
}

#[derive(Default)]
struct Copied(SharedString, usize);

const SELECTABLE: &str = "controls-selectable-text";

fn selectable_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let copied = slot(SELECTABLE, "copied", window, cx, |_, _| Copied::default());
    column(&theme)
        .child(heading(
            "Drag across paragraphs, double-click a word, triple-click a paragraph, then copy",
            &theme,
        ))
        .child(
            SelectableText::new("passage")
                .span("Static text you can select without making it editable.")
                .span("Selection runs across spans, and copy joins them with a newline.")
                .span("Select all takes every span; a press outside clears the selection.")
                .on_copy(move |text, _, cx| {
                    write(&copied, cx, |c| {
                        c.0 = text.clone();
                        c.1 += 1;
                    })
                }),
        )
        .into_any_element()
}

fn selectable_state(window: &mut Window, cx: &mut App) -> Rows {
    let copied = slot(SELECTABLE, "copied", window, cx, |_, _| Copied::default());
    let c = copied.read(cx);
    let preview: String = c.0.chars().take(24).collect();
    vec![
        row("copies", c.1),
        row(
            "last copy",
            if preview.is_empty() {
                "none".into()
            } else {
                preview
            },
        ),
    ]
}

struct Shortcuts {
    palette: Option<KeyChord>,
    changes: usize,
}

const SHORTCUTS: &str = "controls-shortcut-recorder";

fn shortcuts(window: &mut Window, cx: &mut App) -> Entity<Shortcuts> {
    slot(SHORTCUTS, "state", window, cx, |_, _| Shortcuts {
        palette: KeyChord::parse("secondary-shift-p"),
        changes: 0,
    })
}

fn taken(chord: &KeyChord) -> Option<SharedString> {
    let new_tab = KeyChord::parse("secondary-t")?;
    (*chord == new_tab).then(|| format!("{} opens a new tab", new_tab.format_platform()).into())
}

fn shortcuts_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let state = shortcuts(window, cx);
    let palette = state.read(cx).palette.clone();
    column(&theme)
        .child(heading(
            "Click or press Enter, then a chord; Esc cancels, Backspace clears",
            &theme,
        ))
        .child(
            ShortcutRecorder::new("palette-shortcut")
                .aria_label("Command palette shortcut")
                .value(palette)
                .conflict(taken)
                .on_change(move |chord, _, cx| {
                    write(&state, cx, |s| {
                        s.palette = chord.clone();
                        s.changes += 1;
                    })
                }),
        )
        .child(heading("Any key, not clearable, uncontrolled", &theme))
        .child(
            ShortcutRecorder::new("push-to-talk")
                .placeholder("Push to talk")
                .require_modifier(false)
                .clearable(false)
                .default_value(KeyChord::parse("f5")),
        )
        .child(heading("Disabled", &theme))
        .child(
            ShortcutRecorder::new("locked-shortcut")
                .default_value(KeyChord::parse("secondary-l"))
                .disabled(true),
        )
        .into_any_element()
}

fn shortcuts_state(window: &mut Window, cx: &mut App) -> Rows {
    let state = shortcuts(window, cx);
    let s = state.read(cx);
    vec![
        row(
            "palette",
            s.palette
                .as_ref()
                .map_or_else(|| "none".to_string(), ToString::to_string),
        ),
        row("changes", s.changes),
    ]
}

pub fn stories() -> Vec<Story> {
    vec![
        Story::new(
            BUTTONS,
            "Buttons & links",
            Category::Controls,
            buttons_story,
        )
        .state(buttons_state),
        Story::new(
            TOGGLES,
            "Toggles & toggle group",
            Category::Controls,
            toggles_story,
        )
        .state(toggles_state),
        Story::new(
            CHECKBOXES,
            "Checkboxes & tri-state group",
            Category::Controls,
            checkboxes_story,
        )
        .state(checkboxes_state),
        Story::new(
            SWITCHES,
            "Switches & radio group",
            Category::Controls,
            switches_story,
        )
        .state(switches_state),
        Story::new(
            SEGMENTED,
            "Segmented control",
            Category::Controls,
            segmented_story,
        )
        .state(segmented_state),
        Story::new(
            SLIDERS,
            "Sliders & range slider",
            Category::Controls,
            sliders_story,
        )
        .state(sliders_state),
        Story::new(NUMBERS, "Number field", Category::Controls, numbers_story).state(numbers_state),
        Story::new(
            FIELDS,
            "Field, text, search & password",
            Category::Controls,
            fields_story,
        )
        .state(fields_state),
        Story::new(
            PASSWORDS,
            "Password input",
            Category::Controls,
            passwords_story,
        )
        .state(passwords_state),
        Story::new(COLORS, "Color picker", Category::Controls, colors_story).state(colors_state),
        Story::new(
            SELECTABLE,
            "Selectable text",
            Category::Controls,
            selectable_story,
        )
        .state(selectable_state),
        Story::new(
            SHORTCUTS,
            "Shortcut recorder",
            Category::Controls,
            shortcuts_story,
        )
        .state(shortcuts_state),
    ]
}
