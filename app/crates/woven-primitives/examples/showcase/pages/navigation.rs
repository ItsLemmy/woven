use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    App, AppContext, Axis, Context, Div, ElementId, InteractiveElement, IntoElement, ParentElement,
    Render, Role, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Window,
    div, px,
};
use woven_primitives::foundation::modality::focus_ring;
use woven_primitives::navigation::scroll_area::ScrollAxes;
use woven_primitives::navigation::{
    Accordion, AccordionItem, Activation, AspectRatio, Avatar, AvatarShape, AvatarSize,
    Breadcrumbs, Collapsible, DropZone, Meter, NavItem, NavigationMenu, Panel, Progress, Resizable,
    ScrollArea, ScrollbarVisibility, Separator, Sortable, Tab, Tabs, Toolbar, ToolbarItem,
};
use woven_primitives::prelude::*;

use crate::story::{Category, Story};

#[derive(Clone, Default)]
struct Inspect(Rc<RefCell<Vec<(SharedString, SharedString)>>>);

impl Inspect {
    fn new(rows: &[(&'static str, &'static str)]) -> Self {
        let rows = rows
            .iter()
            .map(|(k, v)| (SharedString::from(*k), SharedString::from(*v)));
        Self(Rc::new(RefCell::new(rows.collect())))
    }

    fn set(&self, key: &'static str, value: impl Into<SharedString>) {
        let mut rows = self.0.borrow_mut();
        let value = value.into();
        match rows.iter_mut().find(|(k, _)| k.as_ref() == key) {
            Some(row) => row.1 = value,
            None => rows.push((key.into(), value)),
        }
    }

    fn rows(&self) -> Vec<(SharedString, SharedString)> {
        self.0.borrow().clone()
    }
}

fn caption(text: impl Into<SharedString>, theme: &Theme) -> impl IntoElement {
    div()
        .text_size(theme.text.sm)
        .text_color(theme.color.text_muted)
        .child(text.into())
}

fn heading(text: &'static str, theme: &Theme) -> impl IntoElement {
    div()
        .text_size(theme.text.ui)
        .font_weight(theme.text.strong)
        .text_color(theme.color.text)
        .child(text)
}

fn column(theme: &Theme) -> Div {
    div().flex().flex_col().gap(theme.space.xl)
}

fn row(theme: &Theme) -> Div {
    div().flex().items_center().gap(theme.space.lg)
}

fn card(theme: &Theme) -> Div {
    div()
        .p(theme.space.lg)
        .rounded(theme.radius.lg)
        .border_1()
        .border_color(theme.color.border)
        .bg(theme.color.surface)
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
            .text_size(theme.text.ui)
            .cursor_pointer()
            .hover(|el| el.bg(theme.color.hover))
            .active(|el| el.bg(theme.color.pressed))
            .child(label.into()),
        theme,
    )
}

fn prose(text: &'static str) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    move |window, cx| {
        let theme = Theme::of(window, cx);
        div()
            .pt(theme.space.md)
            .text_size(theme.text.ui)
            .text_color(theme.color.text_muted)
            .child(text)
    }
}

fn demo_tabs(id: &'static str, activation: Activation, vertical: bool, inspect: &Inspect) -> Tabs {
    let inspect = inspect.clone();
    let tabs = Tabs::new(id)
        .activation(activation)
        .vertical(vertical)
        .aria_label("Project sections");
    let tabs = match vertical {
        true => tabs.slot(div().px(px(12.)).text_xs().child("PROJECT")),
        false => tabs,
    };
    tabs.tab("overview", "Overview")
        .tab("activity", "Activity")
        .item(Tab::new("billing", "Billing").disabled(true))
        .tab("settings", "Settings")
        .panel(
            "overview",
            prose("Everything about the project at a glance."),
        )
        .panel("activity", prose("Recent pushes, reviews and comments."))
        .panel("billing", prose("Billing is disabled for this workspace."))
        .panel("settings", prose("Names, members and danger zone."))
        .on_change(move |key, window, _| {
            inspect.set(id, key.clone());
            window.refresh();
        })
}

fn tabs_story() -> Story {
    let inspect = Inspect::new(&[
        ("tabs-auto", "overview"),
        ("tabs-manual", "overview"),
        ("tabs-vertical", "overview"),
    ]);
    let shown = inspect.clone();
    Story::new("tabs", "Tabs", Category::Navigation, move |window, cx| {
        let theme = Theme::of(window, cx);
        column(&theme)
            .child(caption(
                "Automatic tabs select as arrows move. Manual tabs move focus and select on Enter or Space. Billing is disabled and skipped. The vertical list opens with a slotted heading that arrows step over.",
                &theme,
            ))
            .child(heading("Automatic", &theme))
            .child(demo_tabs("tabs-auto", Activation::Automatic, false, &shown))
            .child(heading("Manual", &theme))
            .child(demo_tabs("tabs-manual", Activation::Manual, false, &shown))
            .child(heading("Vertical", &theme))
            .child(div().h(px(150.)).child(demo_tabs("tabs-vertical", Activation::Automatic, true, &shown)))
    })
    .state(move |_, _| inspect.rows())
}

fn disclosure_story() -> Story {
    let inspect = Inspect::new(&[
        ("faq", "[]"),
        ("filters", "[\"price\"]"),
        ("details", "closed"),
    ]);
    let shown = inspect.clone();
    Story::new("accordion", "Accordion & Collapsible", Category::Navigation, move |window, cx| {
        let theme = Theme::of(window, cx);
        let (faq, filters, details) = (shown.clone(), shown.clone(), shown.clone());
        column(&theme)
            .child(caption(
                "Headers rove with Up/Down/Home/End. Sections grow to their measured height; reduce motion reveals instantly.",
                &theme,
            ))
            .child(heading("Single, collapsible", &theme))
            .child(
                card(&theme).w(px(460.)).child(
                    Accordion::new("faq")
                        .item("ship", "How long does shipping take?", prose("Two to four working days inside the EU, a week elsewhere."))
                        .item("returns", "Can I return an order?", prose("Yes, within 30 days. Print the label from your order page."))
                        .entry(AccordionItem::new("wholesale", "Wholesale pricing").disabled(true))
                        .item("pay", "Which payment methods work?", prose("Cards, SEPA transfers and invoices for teams."))
                        .on_change(move |keys, window, _| {
                            faq.set("faq", format!("{keys:?}"));
                            window.refresh();
                        }),
                ),
            )
            .child(heading("Multiple", &theme))
            .child(
                card(&theme).w(px(460.)).child(
                    Accordion::new("filters")
                        .multiple(true)
                        .default_values(vec!["price".into()])
                        .item("price", "Price", prose("Under 50, 50 to 200, over 200."))
                        .item("brand", "Brand", prose("Every brand in stock this week."))
                        .item("rating", "Rating", prose("Four stars and up."))
                        .on_change(move |keys, window, _| {
                            filters.set("filters", format!("{keys:?}"));
                            window.refresh();
                        }),
                ),
            )
            .child(heading("Collapsible", &theme))
            .child(
                Collapsible::new("details")
                    .label("Advanced options")
                    .content(prose("Proxy, cache size and experimental flags live here."))
                    .on_open_change(move |open, window, _| {
                        details.set("details", if *open { "open" } else { "closed" });
                        window.refresh();
                    }),
            )
            .child(Collapsible::new("details-off").label("Locked section").disabled(true))
    })
    .state(move |_, _| inspect.rows())
}

fn toolbar_story() -> Story {
    let inspect = Inspect::new(&[
        ("pressed", "bold"),
        ("path", "Home / Docs / Guides / Toolbar"),
    ]);
    let marks: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(vec!["bold"]));
    let path: Rc<RefCell<Vec<(&'static str, &'static str)>>> = Rc::new(RefCell::new(vec![
        ("home", "Home"),
        ("docs", "Docs"),
        ("guides", "Guides"),
        ("toolbar", "Toolbar"),
    ]));
    let shown = inspect.clone();
    Story::new("toolbar", "Toolbar & Breadcrumbs", Category::Navigation, move |window, cx| {
        let theme = Theme::of(window, cx);
        let toggle = |key: &'static str, label: &'static str| {
            let (marks, inspect) = (marks.clone(), shown.clone());
            let on = marks.borrow().contains(&key);
            ToolbarItem::button(key, label).pressed(on).on_press(move |_, window, _| {
                let mut marks = marks.borrow_mut();
                match marks.iter().position(|m| *m == key) {
                    Some(at) => {
                        marks.remove(at);
                    }
                    None => marks.push(key),
                }
                inspect.set("pressed", marks.join(", "));
                window.refresh();
            })
        };
        let zoom = node("toolbar-zoom", Role::Button)
            .px(theme.space.md)
            .h(theme.size.control_sm)
            .flex()
            .items_center()
            .rounded(theme.radius.sm)
            .text_size(theme.text.sm)
            .text_color(theme.color.text_muted)
            .child("100%");
        let crumbs = path.borrow().clone();
        let (trail, inspect) = (path.clone(), shown.clone());
        let breadcrumbs = crumbs
            .iter()
            .fold(Breadcrumbs::new("crumbs").separator("›"), |crumbs, (key, label)| crumbs.item(*key, *label))
            .on_navigate(move |key, window, _| {
                let mut trail = trail.borrow_mut();
                if let Some(at) = trail.iter().position(|(k, _)| key.as_ref() == *k) {
                    trail.truncate(at + 1);
                }
                inspect.set("path", trail.iter().map(|(_, label)| *label).collect::<Vec<_>>().join(" / "));
                window.refresh();
            });
        let reset_path = path.clone();
        let reset_inspect = shown.clone();
        column(&theme)
            .child(caption(
                "The toolbar is one tab stop: arrows rove across buttons and the custom zoom item, skipping Strike.",
                &theme,
            ))
            .child(
                Toolbar::new("format")
                    .aria_label("Formatting")
                    .item(toggle("bold", "B"))
                    .item(toggle("italic", "I"))
                    .item(ToolbarItem::button("strike", "S").disabled(true))
                    .separator()
                    .item(ToolbarItem::button("left", "Left"))
                    .item(ToolbarItem::button("center", "Center"))
                    .separator()
                    .item(ToolbarItem::new("zoom", zoom)),
            )
            .child(
                Toolbar::new("tools")
                    .vertical(true)
                    .aria_label("Tools")
                    .item(ToolbarItem::button("select", "Select"))
                    .item(ToolbarItem::button("pen", "Pen"))
                    .separator()
                    .item(ToolbarItem::button("erase", "Erase")),
            )
            .child(caption("Breadcrumbs: press an ancestor to navigate up. The last crumb is the current page.", &theme))
            .child(
                row(&theme).child(breadcrumbs).child(button("crumbs-reset", "Reset", &theme).on_click(move |_, window, _| {
                    *reset_path.borrow_mut() = vec![("home", "Home"), ("docs", "Docs"), ("guides", "Guides"), ("toolbar", "Toolbar")];
                    reset_inspect.set("path", "Home / Docs / Guides / Toolbar");
                    window.refresh();
                })),
            )
    })
    .state(move |_, _| inspect.rows())
}

fn menu_panel(
    title: &'static str,
    links: &'static [&'static str],
) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    move |window, cx| {
        let theme = Theme::of(window, cx);
        div()
            .w(px(320.))
            .flex()
            .flex_col()
            .gap(theme.space.sm)
            .child(heading(title, &theme))
            .children(links.iter().map(|link| {
                div()
                    .px(theme.space.sm)
                    .py(theme.space.xs)
                    .rounded(theme.radius.sm)
                    .text_size(theme.text.ui)
                    .text_color(theme.color.text_muted)
                    .hover(|el| el.bg(theme.color.hover).text_color(theme.color.text))
                    .child(*link)
            }))
    }
}

fn menu_story() -> Story {
    let inspect = Inspect::new(&[("open", "None"), ("navigated", "-")]);
    let shown = inspect.clone();
    Story::new("navigation-menu", "Navigation menu", Category::Navigation, move |window, cx| {
        let theme = Theme::of(window, cx);
        let (open, went) = (shown.clone(), shown.clone());
        column(&theme)
            .child(caption(
                "Hover a trigger to open after 200 ms; once open, siblings switch instantly inside one shared viewport. Move diagonally into the panel: the corridor keeps it open. Down or Enter opens from the keyboard, Escape returns to the trigger.",
                &theme,
            ))
            .child(
                NavigationMenu::new("site-nav")
                    .aria_label("Site")
                    .item(NavItem::new("products", "Products").content(menu_panel("Products", &["Browser", "Sync", "Agents", "Extensions"])))
                    .item(NavItem::new("learn", "Learn").content(menu_panel("Learn", &["Guides", "Keyboard shortcuts", "Release notes"])))
                    .item(NavItem::new("company", "Company").content(menu_panel("Company", &["About", "Privacy", "Press kit"])))
                    .item(NavItem::new("pricing", "Pricing"))
                    .on_change(move |value, window, _| {
                        open.set("open", format!("{value:?}"));
                        window.refresh();
                    })
                    .on_navigate(move |key, window, _| {
                        went.set("navigated", key.clone());
                        window.refresh();
                    }),
            )
            .child(div().h(px(220.)))
    })
    .state(move |_, _| inspect.rows())
}

fn scroll_story() -> Story {
    let inspect = Inspect::new(&[("jump", "-")]);
    let handle = ScrollHandle::new();
    let (shown, offset) = (inspect.clone(), handle.clone());
    Story::new("scroll-area", "Scroll area", Category::Navigation, move |window, cx| {
        let theme = Theme::of(window, cx);
        let area = |id: &'static str, mode: ScrollbarVisibility, label: &'static str, handle: Option<&ScrollHandle>| {
            let area = ScrollArea::new(id)
                .visibility(mode)
                .w(px(180.))
                .h(px(220.))
                .rounded(theme.radius.md)
                .border_1()
                .border_color(theme.color.border)
                .bg(theme.color.surface)
                .children((0..40).map(|ix| {
                    div()
                        .px(theme.space.md)
                        .py(theme.space.xs)
                        .text_size(theme.text.ui)
                        .child(format!("Row {}", ix + 1))
                }));
            let area = match handle {
                Some(handle) => area.handle(handle),
                None => area,
            };
            div().flex().flex_col().gap(theme.space.xs).child(caption(label, &theme)).child(area)
        };
        let (jump, inspect) = (handle.clone(), shown.clone());
        column(&theme)
            .child(caption(
                "Overlay thumbs drag-scrub the content. Scroll and Hover modes fade out after 600 ms with a single one-shot timer and then cost nothing.",
                &theme,
            ))
            .child(
                row(&theme)
                    .items_start()
                    .child(area("scroll-auto", ScrollbarVisibility::Auto, "Auto", Some(&handle)))
                    .child(area("scroll-always", ScrollbarVisibility::Always, "Always", None))
                    .child(area("scroll-hover", ScrollbarVisibility::Hover, "Hover", None))
                    .child(area("scroll-scroll", ScrollbarVisibility::Scroll, "Scroll", None)),
            )
            .child(
                row(&theme)
                    .child(button("scroll-jump", "Jump to row 30", &theme).on_click(move |_, window, _| {
                        jump.scroll_to_item(29);
                        inspect.set("jump", "row 30");
                        window.refresh();
                    }))
                    .child(
                        ScrollArea::new("scroll-both")
                            .axes(ScrollAxes::Both)
                            .visibility(ScrollbarVisibility::Always)
                            .w(px(260.))
                            .h(px(90.))
                            .border_1()
                            .border_color(theme.color.border)
                            .rounded(theme.radius.md)
                            .child(div().w(px(640.)).p(theme.space.md).text_size(theme.text.ui).child(
                                "Both axes scroll here: this line is far wider than its box, and the box is short.",
                            ))
                            .child(div().h(px(160.))),
                    ),
            )
    })
    .state(move |_, _| {
        let mut rows = inspect.rows();
        rows.push(("auto offset".into(), format!("{:.0}", -offset.offset().y.as_f32()).into()));
        rows
    })
}

fn pane(label: &'static str, theme: &Theme) -> Div {
    div()
        .size_full()
        .p(theme.space.md)
        .bg(theme.color.surface)
        .text_size(theme.text.ui)
        .text_color(theme.color.text_muted)
        .child(label)
}

fn resizable_story() -> Story {
    let inspect = Inspect::new(&[("outer", "[0.25, 0.75]"), ("inner", "[0.7, 0.3]")]);
    let shown = inspect.clone();
    Story::new("resizable", "Resizable split", Category::Navigation, move |window, cx| {
        let theme = Theme::of(window, cx);
        let (outer, inner) = (shown.clone(), shown.clone());
        let editor = Resizable::new("split-inner")
            .axis(Axis::Vertical)
            .panel(Panel::new("editor").min(px(60.)).default(0.7), pane("Editor", &theme))
            .panel(Panel::new("terminal").min(px(48.)).collapsible(true), pane("Terminal (collapsible)", &theme))
            .on_sizes_change(move |sizes, window, _| {
                inner.set("inner", format!("{sizes:.2?}"));
                window.refresh();
            });
        column(&theme)
            .child(caption(
                "Drag a handle, or focus it and use arrows (Shift for big steps), Home/End for the limits and Enter to collapse. Double-click a handle to reset.",
                &theme,
            ))
            .child(
                div()
                    .w(px(720.))
                    .h(px(360.))
                    .rounded(theme.radius.lg)
                    .border_1()
                    .border_color(theme.color.border)
                    .overflow_hidden()
                    .child(
                        Resizable::new("split-outer")
                            .panel(
                                Panel::new("sidebar").min(px(120.)).max(px(320.)).default(0.25).collapsible(true),
                                pane("Sidebar: 120 to 320 px", &theme),
                            )
                            .panel(Panel::new("main").min(px(240.)), editor)
                            .on_sizes_change(move |sizes, window, _| {
                                outer.set("outer", format!("{sizes:.2?}"));
                                window.refresh();
                            }),
                    ),
            )
    })
    .state(move |_, _| inspect.rows())
}

fn indicators_story() -> Story {
    let value = Rc::new(Cell::new(40.0_f32));
    let read = value.clone();
    Story::new("indicators", "Progress, meter & media", Category::Navigation, move |window, cx| {
        let theme = Theme::of(window, cx);
        let now = value.get();
        let step = |delta: f32| {
            let value = value.clone();
            move |_: &gpui::ClickEvent, window: &mut Window, _: &mut App| {
                value.set((value.get() + delta).clamp(0., 100.));
                window.refresh();
            }
        };
        let meter = |id: &'static str, label: &'static str, level: f32, optimum: f32| {
            div()
                .flex()
                .flex_col()
                .gap(theme.space.xs)
                .w(px(220.))
                .child(caption(format!("{label}: {level:.0}"), &theme))
                .child(Meter::new(id).max(100.).low(20.).high(80.).optimum(optimum).value(level).aria_label(label))
        };
        column(&theme)
            .child(heading("Progress", &theme))
            .child(
                row(&theme)
                    .child(div().w(px(260.)).child(Progress::new("progress-file").value(now).aria_label("Upload")))
                    .child(button("progress-less", "−10", &theme).on_click(step(-10.)))
                    .child(button("progress-more", "+10", &theme).on_click(step(10.)))
                    .child(caption(format!("{now:.0}%"), &theme)),
            )
            .child(
                row(&theme)
                    .child(div().w(px(260.)).child(Progress::new("progress-busy").aria_label("Syncing")))
                    .child(caption("Indeterminate: animates only while the window is visible, still under reduce motion.", &theme)),
            )
            .child(heading("Meter", &theme))
            .child(
                row(&theme)
                    .child(meter("meter-battery", "Battery (high is good)", 90., 100.))
                    .child(meter("meter-half", "Battery", 50., 100.))
                    .child(meter("meter-low", "Battery", 12., 100.))
                    .child(meter("meter-disk", "Disk used (low is good)", 92., 0.)),
            )
            .child(Separator::new("indicators-rule"))
            .child(heading("Avatar", &theme))
            .child(
                row(&theme)
                    .child(Avatar::new("avatar-sm").name("Ada Lovelace").size(AvatarSize::Sm))
                    .child(Avatar::new("avatar-md").name("Grace Hopper"))
                    .child(Avatar::new("avatar-lg").name("Alan Turing").size(AvatarSize::Lg))
                    .child(Avatar::new("avatar-rounded").name("Katherine Johnson").shape(AvatarShape::Rounded))
                    .child(Avatar::new("avatar-anon"))
                    .child(div().h(px(32.)).child(Separator::new("avatar-rule").vertical(true)))
                    .child(caption("Initials and colour come from the name; no name falls back to a glyph.", &theme)),
            )
            .child(heading("Aspect ratio", &theme))
            .child(
                row(&theme)
                    .items_start()
                    .child(
                        AspectRatio::new("ratio-wide", 16. / 9.)
                            .w(px(240.))
                            .bg(theme.color.accent_soft)
                            .child(div().size_full().flex().items_center().justify_center().child("16 : 9")),
                    )
                    .child(
                        AspectRatio::new("ratio-photo", 4. / 3.)
                            .w(px(160.))
                            .bg(theme.color.surface)
                            .child(div().size_full().flex().items_center().justify_center().child("4 : 3")),
                    )
                    .child(
                        AspectRatio::new("ratio-square", 1.)
                            .w(px(100.))
                            .bg(theme.color.surface)
                            .child(div().size_full().flex().items_center().justify_center().child("1 : 1")),
                    ),
            )
    })
    .state(move |_, _| vec![("progress".into(), format!("{:.0}", read.get()).into())])
}

#[derive(Clone)]
struct Upload(&'static str);

struct UploadGhost(&'static str);

impl Render for UploadGhost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(window, cx);
        div()
            .px(theme.space.md)
            .py(theme.space.xs)
            .rounded(theme.radius.md)
            .bg(theme.color.overlay)
            .border_1()
            .border_color(theme.color.accent)
            .text_size(theme.text.ui)
            .child(self.0)
    }
}

fn file_chip(name: &'static str, theme: &Theme) -> Stateful<Div> {
    node(ElementId::Name(name.into()), Role::Button)
        .px(theme.space.md)
        .h(theme.size.control)
        .flex()
        .items_center()
        .rounded(theme.radius.md)
        .border_1()
        .border_color(theme.color.border)
        .bg(theme.color.surface_raised)
        .text_size(theme.text.ui)
        .cursor_grab()
        .child(name)
        .on_drag(Upload(name), move |upload, _, _, cx| {
            let name = upload.0;
            cx.new(|_| UploadGhost(name))
        })
}

fn drag_story() -> Story {
    let inspect = Inspect::new(&[
        ("dropped", "-"),
        ("order", "[\"inbox\", \"review\", \"ship\", \"archive\"]"),
    ]);
    let shown = inspect.clone();
    Story::new("drag-and-sort", "Drop zone & sortable", Category::Navigation, move |window, cx| {
        let theme = Theme::of(window, cx);
        let (dropped, browsed, sorted) = (shown.clone(), shown.clone(), shown.clone());
        column(&theme)
            .child(caption(
                "Drag a file onto the zone: .exe files are rejected. Focus the zone and press Enter for the keyboard fallback.",
                &theme,
            ))
            .child(
                row(&theme)
                    .child(file_chip("notes.txt", &theme))
                    .child(file_chip("photo.png", &theme))
                    .child(file_chip("setup.exe", &theme)),
            )
            .child(
                DropZone::new("uploads")
                    .w(px(420.))
                    .h(px(120.))
                    .aria_label("Drop files to upload")
                    .accept(|upload: &Upload| !upload.0.ends_with(".exe"))
                    .on_drop(move |upload: &Upload, window, _| {
                        dropped.set("dropped", upload.0);
                        window.refresh();
                    })
                    .on_activate(move |_, window, _| {
                        browsed.set("dropped", "opened the file picker");
                        window.refresh();
                    }),
            )
            .child(caption(
                "Sortable: drag rows, or focus one and press Space to lift, arrows to move, Space to drop, Escape to cancel.",
                &theme,
            ))
            .child(
                div().w(px(320.)).child(
                    Sortable::new("stages")
                        .aria_label("Pipeline stages")
                        .item("inbox", "Inbox")
                        .item("review", "Review")
                        .item("ship", "Ship")
                        .item("archive", "Archive")
                        .on_reorder(move |order, window, _| {
                            sorted.set("order", format!("{order:?}"));
                            window.refresh();
                        }),
                ),
            )
    })
    .state(move |_, _| inspect.rows())
}

pub fn stories() -> Vec<Story> {
    vec![
        tabs_story(),
        disclosure_story(),
        toolbar_story(),
        menu_story(),
        scroll_story(),
        resizable_story(),
        indicators_story(),
        drag_story(),
    ]
}
