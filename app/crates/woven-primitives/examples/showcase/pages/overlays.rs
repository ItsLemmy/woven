use std::collections::BTreeMap;
use std::time::Duration;

use gpui::{
    AnyElement, App, Div, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};
use woven_primitives::foundation::modality::focus_ring;
use woven_primitives::overlays::alert_dialog::AlertDialog;
use woven_primitives::overlays::context_menu::ContextMenu;
use woven_primitives::overlays::dialog::Dialog;
use woven_primitives::overlays::dropdown_menu::DropdownMenu;
use woven_primitives::overlays::hover_card::HoverCard;
use woven_primitives::overlays::menu::{Menu, MenuCheckbox, MenuItem, MenuRadioGroup, MenuSubmenu};
use woven_primitives::overlays::menubar::Menubar;
use woven_primitives::overlays::popover::Popover;
use woven_primitives::overlays::sheet::Sheet;
use woven_primitives::overlays::toast::{Corner, Toast, ToastRegion, ToastVariant, Toaster};
use woven_primitives::overlays::tooltip::Tooltip;
use woven_primitives::prelude::*;

use crate::story::{Category, Story};

type Notes = BTreeMap<&'static str, SharedString>;

fn notes(story: &'static str, window: &mut Window, cx: &mut App) -> Entity<Notes> {
    keyed(&ElementId::from(story), "notes", window, cx, |_, _| {
        Notes::new()
    })
}

fn note(board: &Entity<Notes>, key: &'static str, value: impl Into<SharedString>, cx: &mut App) {
    let value = value.into();
    board.update(cx, |notes, cx| {
        notes.insert(key, value);
        cx.notify();
    });
}

fn read(
    story: &'static str,
) -> impl Fn(&mut Window, &mut App) -> Vec<(SharedString, SharedString)> {
    move |window, cx| {
        let board = notes(story, window, cx);
        (board.read(cx).iter())
            .map(|(key, value)| (SharedString::from(*key), value.clone()))
            .collect()
    }
}

fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    theme: &Theme,
) -> Stateful<Div> {
    focus_ring(
        node(id, Role::Button)
            .tab_index(0)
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

fn caption(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .text_size(theme.text.sm)
        .text_color(theme.color.text_muted)
        .child(text.into())
}

fn column(theme: &Theme) -> Div {
    div().flex().flex_col().gap(theme.space.lg)
}

fn row(theme: &Theme) -> Div {
    div().flex().flex_wrap().items_center().gap(theme.space.md)
}

fn dialog_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let board = notes("dialog", window, cx);
    let (changed, closed) = (board.clone(), board.clone());
    let dialog = Dialog::new("story-dialog")
        .trigger(button("story-dialog-open", "Rename space…", &theme))
        .title("Rename space")
        .description("Spaces keep their tabs and theme. Only the name changes.")
        .on_open_change(move |open, _, cx| note(&changed, "open", open.to_string(), cx))
        .on_close(move |close, _, cx| note(&closed, "last close", format!("{close:?}"), cx))
        .content({
            let theme = theme.clone();
            move |_, _, _| {
                div()
                    .h(theme.size.control)
                    .px(theme.space.md)
                    .flex()
                    .items_center()
                    .rounded(theme.radius.md)
                    .border_1()
                    .border_color(theme.color.border)
                    .child("Research")
            }
        })
        .footer({
            let theme = theme.clone();
            move |ocx, _, _| {
                let (cancel, save) = (ocx.close.clone(), ocx.close.clone());
                div()
                    .flex()
                    .gap(theme.space.md)
                    .child(button("story-dialog-cancel", "Cancel", &theme).on_click(
                        move |click, window, cx| {
                            cancel.close(Close::new(Why::CloseCommand, By::of(click)), window, cx)
                        },
                    ))
                    .child(
                        button("story-dialog-save", "Save", &theme)
                            .bg(theme.color.accent)
                            .text_color(theme.color.on_accent)
                            .on_click(move |click, window, cx| {
                                save.close(Close::new(Why::Chosen, By::of(click)), window, cx)
                            }),
                    )
            }
        });
    column(&theme)
        .child(caption(
            "Modal, scrim, focus trap and focus return. Escape, the ✕ button or the backdrop close it.",
            &theme,
        ))
        .child(row(&theme).child(dialog))
        .into_any_element()
}

fn alert_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let board = notes("alert-dialog", window, cx);
    let (confirmed, cancelled) = (board.clone(), board.clone());
    let alert = AlertDialog::new("story-alert")
        .trigger(button("story-alert-open", "Delete space…", &theme).text_color(theme.color.danger))
        .title("Delete “Research”?")
        .description("Its 14 tabs close. Pinned tabs move to your default space.")
        .confirm_label("Delete space")
        .destructive(true)
        .on_confirm(move |by, _, cx| note(&confirmed, "answer", format!("confirmed by {by:?}"), cx))
        .on_cancel(move |by, _, cx| note(&cancelled, "answer", format!("cancelled by {by:?}"), cx));
    column(&theme)
        .child(caption(
            "Escape cancels; the backdrop does nothing. Delete ignores presses for the first 500 ms.",
            &theme,
        ))
        .child(row(&theme).child(alert))
        .into_any_element()
}

fn sheet_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let board = notes("sheet", window, cx);
    let sheets = [
        ("left", "Left", Side::Left),
        ("right", "Right", Side::Right),
        ("top", "Top", Side::Top),
        ("bottom", "Bottom", Side::Bottom),
    ]
    .map(|(key, label, side)| {
        let board = board.clone();
        Sheet::new(SharedString::from(format!("story-sheet-{key}")))
            .trigger(button(
                SharedString::from(format!("story-sheet-{key}-open")),
                label,
                &theme,
            ))
            .side(side)
            .size(match side {
                Side::Left | Side::Right => px(320.),
                Side::Top | Side::Bottom => px(220.),
            })
            .title(format!("{label} sheet"))
            .description("Edge-anchored drawer with the same trap and return as a dialog.")
            .on_open_change(move |open, _, cx| {
                if *open {
                    note(&board, "last side", key, cx);
                }
            })
            .content({
                let theme = theme.clone();
                move |_, _, _| {
                    caption(
                        "Downloads, history or reading list content goes here.",
                        &theme,
                    )
                }
            })
    });
    column(&theme)
        .child(caption("One trigger per edge.", &theme))
        .child(row(&theme).children(sheets))
        .into_any_element()
}

fn popover_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let board = notes("popover", window, cx);
    let modal = board.read(cx).get("modal").is_some_and(|v| v == "true");
    let toggle = board.clone();
    let popovers = [
        ("top", Placement::TOP),
        ("right", Placement::RIGHT),
        ("bottom", Placement::BOTTOM),
        ("left", Placement::LEFT),
    ]
    .map(|(key, placement)| {
        Popover::new(SharedString::from(format!("story-popover-{key}")))
            .trigger(button(
                SharedString::from(format!("story-popover-{key}-open")),
                key,
                &theme,
            ))
            .placement(placement)
            .arrow(true)
            .modal(modal)
            .aria_label(format!("{key} popover"))
            .content({
                let theme = theme.clone();
                move |ocx, _, _| {
                    let side = ocx
                        .placed
                        .map(|placed| format!("{:?}", placed.placement.side))
                        .unwrap_or_default();
                    column(&theme)
                        .w(px(200.))
                        .child(div().font_weight(theme.text.strong).child("Site settings"))
                        .child(caption(format!("Placed on {side}"), &theme))
                }
            })
    });
    column(&theme)
        .child(caption(
            "Non-modal by default. Arrows point at the trigger; collisions flip the side.",
            &theme,
        ))
        .child(
            row(&theme)
                .child(
                    button(
                        "story-popover-modal",
                        if modal { "Modal: on" } else { "Modal: off" },
                        &theme,
                    )
                    .on_click(move |_, _, cx| note(&toggle, "modal", (!modal).to_string(), cx)),
                )
                .children(popovers),
        )
        .into_any_element()
}

fn tooltip_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let tips = [
        ("back", "Back", "cmd-["),
        ("forward", "Forward", "cmd-]"),
        ("reload", "Reload", "cmd-r"),
    ]
    .map(|(key, label, keys)| {
        Tooltip::new(SharedString::from(format!("story-tip-{key}")))
            .trigger(button(
                SharedString::from(format!("story-tip-{key}-trigger")),
                label,
                &theme,
            ))
            .text(label)
            .shortcut(keys)
    });
    let detailed = Tooltip::new("story-tip-detail")
        .trigger(button("story-tip-detail-trigger", "Little ilo", &theme))
        .text("Open in Little ilo")
        .detail("Links from other apps open here")
        .placement(Placement::BOTTOM);
    let slow = Tooltip::new("story-tip-slow")
        .trigger(button("story-tip-slow-trigger", "Slow (1 s)", &theme))
        .text("A custom delay")
        .delay(Duration::from_millis(1_000));
    let off = Tooltip::new("story-tip-off")
        .trigger(button("story-tip-off-trigger", "Disabled", &theme))
        .text("Never shown")
        .disabled(true);
    column(&theme)
        .child(caption(
            "Hover one, then slide to its siblings: once warm, the group opens the next tip at once. Keyboard focus opens tips too; Escape closes and still reaches the page.",
            &theme,
        ))
        .child(row(&theme).children(tips))
        .child(row(&theme).child(detailed).child(slow).child(off))
        .into_any_element()
}

fn hover_card_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let card = HoverCard::new("story-hover-card")
        .trigger(button("story-hover-card-trigger", "@woven", &theme))
        .placement(Placement::BOTTOM_START)
        .side_offset(px(24.))
        .content({
            let theme = theme.clone();
            move |_, _, _| {
                column(&theme)
                    .child(div().font_weight(theme.text.strong).child("woven"))
                    .child(caption(
                        "An open browser that cannot be taken away.",
                        &theme,
                    ))
                    .child(button("story-hover-card-follow", "Follow", &theme))
            }
        });
    column(&theme)
        .child(caption(
            "The card sits 24 px below. Move diagonally into it: the safe triangle keeps it open.",
            &theme,
        ))
        .child(row(&theme).child(card))
        .into_any_element()
}

fn menu_content(board: &Entity<Notes>) -> impl Fn(Menu, &mut Window, &mut App) -> Menu + 'static {
    let board = board.clone();
    move |menu, _, cx| {
        let pick = |board: &Entity<Notes>| {
            let board = board.clone();
            move |key: &Key, _: &mut Window, cx: &mut App| note(&board, "chosen", key.clone(), cx)
        };
        let wrap = board.read(cx).get("wrap").is_some_and(|v| v == "true");
        let density = board
            .read(cx)
            .get("density")
            .cloned()
            .unwrap_or("cozy".into());
        let (wrapped, dense) = (board.clone(), board.clone());
        menu.label("Edit")
            .item(
                MenuItem::new("undo", "Undo")
                    .shortcut("cmd-z")
                    .on_select(pick(&board)),
            )
            .item(
                MenuItem::new("redo", "Redo")
                    .shortcut("cmd-shift-z")
                    .disabled(true),
            )
            .separator()
            .item(
                MenuItem::new("cut", "Cut")
                    .shortcut("cmd-x")
                    .on_select(pick(&board)),
            )
            .item(
                MenuItem::new("copy", "Copy")
                    .shortcut("cmd-c")
                    .on_select(pick(&board)),
            )
            .item(
                MenuItem::new("paste", "Paste")
                    .shortcut("cmd-v")
                    .on_select(pick(&board)),
            )
            .separator()
            .checkbox(
                MenuCheckbox::new("wrap", "Word wrap")
                    .checked(wrap)
                    .on_change(move |on, _, cx| note(&wrapped, "wrap", on.to_string(), cx)),
            )
            .label("Density")
            .radio_group(
                MenuRadioGroup::new("density")
                    .value(density)
                    .item("cozy", "Cozy")
                    .item("compact", "Compact")
                    .on_change(move |key, _, cx| note(&dense, "density", key.clone(), cx)),
            )
            .separator()
            .submenu(MenuSubmenu::new("share", "Share").menu({
                let board = board.clone();
                move |menu, _, _| {
                    let pick = |board: &Entity<Notes>| {
                        let board = board.clone();
                        move |key: &Key, _: &mut Window, cx: &mut App| {
                            note(&board, "chosen", key.clone(), cx)
                        }
                    };
                    menu.item(MenuItem::new("mail", "Mail link").on_select(pick(&board)))
                        .item(MenuItem::new("qr", "QR code").on_select(pick(&board)))
                        .submenu(MenuSubmenu::new("more", "More").menu({
                            let board = board.clone();
                            move |menu, _, _| {
                                let board = board.clone();
                                menu.item(MenuItem::new("airdrop", "Nearby device").on_select(
                                    move |key, _, cx| note(&board, "chosen", key.clone(), cx),
                                ))
                            }
                        }))
                }
            }))
            .item(
                MenuItem::new("delete", "Delete")
                    .shortcut("cmd-backspace")
                    .destructive(true)
                    .on_select(pick(&board)),
            )
    }
}

fn dropdown_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let board = notes("dropdown-menu", window, cx);
    let menu = DropdownMenu::new("story-dropdown")
        .trigger(button("story-dropdown-open", "Edit ▾", &theme))
        .menu(menu_content(&board));
    column(&theme)
        .child(caption(
            "Down/Up/Enter/Space open it. Type to jump, Right/Left walk submenus, hovering a submenu row opens it with a safe triangle.",
            &theme,
        ))
        .child(row(&theme).child(menu))
        .into_any_element()
}

fn context_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let board = notes("context-menu", window, cx);
    let area = div()
        .w(px(420.))
        .h(px(220.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.radius.lg)
        .border_1()
        .border_dashed()
        .border_color(theme.color.border_strong)
        .text_color(theme.color.text_muted)
        .child("Right-click here, or focus and press Shift-F10");
    let menu = ContextMenu::new("story-context")
        .focusable(true)
        .area(area)
        .menu(menu_content(&board));
    column(&theme)
        .child(caption(
            "Opens at the pointer, or at the area's corner from the keyboard.",
            &theme,
        ))
        .child(menu)
        .into_any_element()
}

fn menubar_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let board = notes("menubar", window, cx);
    let open = board
        .read(cx)
        .get("open")
        .cloned()
        .filter(|v| !v.is_empty());
    let (changed, file, view) = (board.clone(), board.clone(), board.clone());
    let bar = Menubar::new("story-menubar")
        .value(open)
        .on_change(move |open, _, cx| note(&changed, "open", open.clone().unwrap_or_default(), cx))
        .menu("file", "File", move |menu, _, _| {
            let pick = file.clone();
            menu.item(
                MenuItem::new("new-tab", "New tab")
                    .shortcut("cmd-t")
                    .on_select(move |key, _, cx| note(&pick, "chosen", key.clone(), cx)),
            )
            .item(MenuItem::new("new-window", "New window").shortcut("cmd-n"))
            .separator()
            .item(MenuItem::new("close-tab", "Close tab").shortcut("cmd-w"))
        })
        .menu("edit", "Edit", menu_content(&board))
        .disabled_menu("history", "History")
        .menu("view", "View", move |menu, _, _| {
            let pick = view.clone();
            menu.checkbox(MenuCheckbox::new("sidebar", "Show sidebar").default_checked(true))
                .item(
                    MenuItem::new("zoom", "Actual size")
                        .shortcut("cmd-0")
                        .on_select(move |key, _, cx| note(&pick, "chosen", key.clone(), cx)),
                )
        });
    column(&theme)
        .child(caption(
            "Click a menu, then hover or press Left/Right: the open menu follows. Escape returns to the bar.",
            &theme,
        ))
        .child(bar)
        .into_any_element()
}

fn toast_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let board = notes("toasts", window, cx);
    let variants = [
        ("default", "Default", ToastVariant::Default),
        ("info", "Info", ToastVariant::Info),
        ("success", "Success", ToastVariant::Success),
        ("warning", "Warning", ToastVariant::Warning),
        ("error", "Error", ToastVariant::Error),
    ]
    .map(|(key, label, variant)| {
        button(
            SharedString::from(format!("story-toast-{key}")),
            label,
            &theme,
        )
        .on_click(move |_, window, cx| {
            let toaster = Toaster::of(window, cx);
            toaster.update(cx, |t, cx| {
                t.show(
                    Toast::new(format!("{label} toast"))
                        .description("Shown for 5 s; hover pauses it.")
                        .variant(variant),
                    cx,
                );
            });
        })
    });
    let undone = board.clone();
    let undo =
        button("story-toast-undo", "Close tab (undo)", &theme).on_click(move |_, window, cx| {
            let undone = undone.clone();
            let toaster = Toaster::of(window, cx);
            toaster.update(cx, |t, cx| {
                t.show(
                    Toast::new("Tab closed")
                        .description("example.com")
                        .action("Undo", move |id, _, cx| {
                            note(&undone, "undone", format!("toast {}", id.0), cx)
                        }),
                    cx,
                );
            });
        });
    let sticky = button("story-toast-sticky", "Persistent", &theme).on_click(|_, window, cx| {
        let toaster = Toaster::of(window, cx);
        toaster.update(cx, |t, cx| {
            t.show(
                Toast::new("Sync paused")
                    .description("Stays until dismissed.")
                    .persistent(),
                cx,
            );
        });
    });
    column(&theme)
        .child(caption(
            "Three stack at most; the rest queue. Hover, focus (F8) or window blur pause expiry.",
            &theme,
        ))
        .child(row(&theme).children(variants))
        .child(row(&theme).child(undo).child(sticky))
        .child(ToastRegion::new("story-toasts").corner(Corner::BottomRight))
        .into_any_element()
}

fn toast_state(window: &mut Window, cx: &mut App) -> Vec<(SharedString, SharedString)> {
    let toaster = Toaster::of(window, cx);
    let t = toaster.read(cx);
    let mut out = vec![
        ("queued".into(), t.len().to_string().into()),
        ("paused".into(), t.is_paused().to_string().into()),
        ("timer".into(), t.has_timer().to_string().into()),
    ];
    out.extend(read("toasts")(window, cx));
    out
}

pub fn stories() -> Vec<Story> {
    vec![
        Story::new("dialog", "Dialog", Category::Overlays, dialog_story).state(read("dialog")),
        Story::new(
            "alert-dialog",
            "Alert dialog",
            Category::Overlays,
            alert_story,
        )
        .state(read("alert-dialog")),
        Story::new("sheet", "Sheet", Category::Overlays, sheet_story).state(read("sheet")),
        Story::new("popover", "Popover", Category::Overlays, popover_story).state(read("popover")),
        Story::new(
            "tooltips",
            "Tooltip group",
            Category::Overlays,
            tooltip_story,
        ),
        Story::new(
            "hover-card",
            "Hover card",
            Category::Overlays,
            hover_card_story,
        ),
        Story::new(
            "dropdown-menu",
            "Dropdown menu",
            Category::Overlays,
            dropdown_story,
        )
        .state(read("dropdown-menu")),
        Story::new(
            "context-menu",
            "Context menu",
            Category::Overlays,
            context_story,
        )
        .state(read("context-menu")),
        Story::new("menubar", "Menubar", Category::Overlays, menubar_story).state(read("menubar")),
        Story::new("toasts", "Toasts", Category::Overlays, toast_story).state(toast_state),
    ]
}
