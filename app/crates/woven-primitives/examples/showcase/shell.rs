use std::path::PathBuf;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, Role, SharedString,
    StatefulInteractiveElement, Styled, WeakEntity, Window, div, px,
};
use woven_primitives::collections::{
    CommandGroup, CommandItem, CommandPalette, CommandState, Tree, TreeState,
};
use woven_primitives::controls::{Button, ButtonVariant, ControlSize, Switch, Toggle};
use woven_primitives::foundation::actions::WP_RTL;
use woven_primitives::foundation::probe;
use woven_primitives::navigation::{Panel, Resizable, ScrollArea, Toolbar, ToolbarItem};
use woven_primitives::overlays::toast::{Corner, ToastRegion};
use woven_primitives::prelude::*;

use crate::capture;
use crate::inspector::{inspector, live, story_rows};
use crate::story::{Category, Rows, Story};

pub const STORY_TOASTS: &str = "toasts";

pub struct Capture {
    pub dir: PathBuf,
    pub mode: ThemeMode,
}

pub struct Shell {
    stories: Rc<[Story]>,
    selected: usize,
    rtl: bool,
    palette_open: bool,
    shown: Rows,
    focus: FocusHandle,
    tree: Entity<TreeState>,
    palette: Entity<CommandState>,
    items: Rc<[ItemMeta]>,
    groups: Rc<[CommandGroup]>,
    commands: Rc<[CommandItem]>,
}

fn tree_items(stories: &[Story]) -> Rc<[ItemMeta]> {
    (Category::ALL.iter())
        .flat_map(|&category| {
            let head = ItemMeta::new(category.key(), category.title()).level(0);
            let leaves = (stories.iter())
                .filter(move |story| story.category == category)
                .map(|story| ItemMeta::new(story.id, story.title).level(1));
            std::iter::once(head).chain(leaves)
        })
        .collect()
}

fn command_groups() -> Rc<[CommandGroup]> {
    (Category::ALL.iter())
        .map(|category| CommandGroup::new(category.key(), category.title()))
        .collect()
}

fn command_items(stories: &[Story]) -> Rc<[CommandItem]> {
    (stories.iter())
        .map(|story| {
            CommandItem::new(story.id, story.title)
                .subtitle(story.id)
                .keywords([story.category.title()])
                .group(story.category.key())
        })
        .collect()
}

pub fn shortcut_label() -> &'static str {
    match cfg!(target_os = "macos") {
        true => "⌘K",
        false => "Ctrl+K",
    }
}

impl Shell {
    pub fn new(
        stories: Vec<Story>,
        story: Option<&str>,
        capture: Option<Capture>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let stories: Rc<[Story]> = stories.into();
        let selected = story
            .and_then(|id| stories.iter().position(|story| story.id == id))
            .unwrap_or(0);
        if let (Some(capture), Some(story)) = (capture, stories.get(selected)) {
            let id = story.id;
            window.on_next_frame(move |window, _| {
                window.on_next_frame(move |_, _| {
                    capture::write_marks(&capture.dir, id, capture.mode).ok();
                });
            });
        }
        let tree = cx.new(|cx| TreeState::new(window, cx));
        let expanded = Category::ALL.map(|category| Key::from(category.key()));
        tree.update(cx, |tree, cx| tree.set_expanded(expanded, cx));
        let palette = cx.new(|cx| CommandState::new(window, cx));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut shell = Self {
            items: tree_items(&stories),
            groups: command_groups(),
            commands: command_items(&stories),
            stories,
            selected,
            rtl: false,
            palette_open: false,
            shown: Vec::new(),
            focus,
            tree,
            palette,
        };
        shell.sync_tree(true, cx);
        shell
    }

    pub fn story(&self) -> Option<&Story> {
        self.stories.get(self.selected)
    }

    fn sync_tree(&mut self, reveal: bool, cx: &mut Context<Self>) {
        let Some(story) = self.story() else {
            return;
        };
        let (key, category) = (Key::from(story.id), Key::from(story.category.key()));
        self.tree.update(cx, |tree, cx| {
            if reveal {
                tree.expand(&category, cx);
                tree.set_active(&key, cx);
            }
            tree.set_selected([key.clone()], cx);
        });
    }

    pub fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix >= self.stories.len() {
            return;
        }
        self.selected = ix;
        self.sync_tree(true, cx);
        cx.notify();
    }

    pub fn select_id(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        match self.stories.iter().position(|story| story.id == id) {
            Some(ix) => {
                self.select(ix, cx);
                true
            }
            None => false,
        }
    }

    fn activate(&mut self, key: &Key, cx: &mut Context<Self>) {
        if self.select_id(key, cx) {
            return;
        }
        self.tree.update(cx, |tree, cx| tree.toggle(key, cx));
        self.sync_tree(false, cx);
    }

    pub fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.stories.len() as isize;
        if len == 0 {
            return;
        }
        let next = (self.selected as isize + delta).rem_euclid(len);
        self.select(next as usize, cx);
    }

    pub fn set_palette_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.palette_open != open {
            self.palette_open = open;
            cx.notify();
        }
    }

    pub fn set_rtl(&mut self, rtl: bool, cx: &mut Context<Self>) {
        if self.rtl != rtl {
            self.rtl = rtl;
            cx.notify();
        }
    }

    fn sidebar(&self, weak: &WeakEntity<Self>, theme: &Theme) -> impl IntoElement {
        let activated = weak.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(theme.space.sm)
            .p(theme.space.md)
            .bg(theme.color.surface)
            .child(label("STORIES", theme))
            .child(
                Tree::new("stories")
                    .state(&self.tree)
                    .items(self.items.clone())
                    .aria_label("Stories")
                    .flex_1()
                    .min_h_0()
                    .on_activate(move |key, _, cx| {
                        activated
                            .update(cx, |shell, cx| shell.activate(key, cx))
                            .ok();
                    }),
            )
    }

    fn toolbar(&self, weak: &WeakEntity<Self>, theme: &Theme, cx: &App) -> impl IntoElement {
        let (prev, next, opened, chosen, rtl) = (
            weak.clone(),
            weak.clone(),
            weak.clone(),
            weak.clone(),
            weak.clone(),
        );
        let tools = Toolbar::new("shell-tools")
            .aria_label("Story navigation")
            .item(
                ToolbarItem::button("prev", "Previous").on_press(move |_, _, cx| {
                    prev.update(cx, |shell, cx| shell.step(-1, cx)).ok();
                }),
            )
            .item(
                ToolbarItem::button("next", "Next").on_press(move |_, _, cx| {
                    next.update(cx, |shell, cx| shell.step(1, cx)).ok();
                }),
            );
        let palette = CommandPalette::new("story-jump")
            .state(&self.palette)
            .groups(self.groups.clone())
            .commands(self.commands.clone())
            .placeholder("Jump to a story…")
            .aria_label("Jump to story")
            .open(self.palette_open)
            .on_open_change(move |open, _, cx| {
                opened
                    .update(cx, |shell, cx| shell.set_palette_open(*open, cx))
                    .ok();
            })
            .on_select(move |key, _, cx| {
                chosen
                    .update(cx, |shell, cx| {
                        shell.select_id(key, cx);
                    })
                    .ok();
            })
            .trigger(
                Button::new("jump-open")
                    .label(format!("Jump to story  {}", shortcut_label()))
                    .variant(ButtonVariant::Soft)
                    .size(ControlSize::Sm),
            );
        let dark = theme.mode == ThemeMode::Dark;
        let toggles = div()
            .flex()
            .items_center()
            .gap(theme.space.lg)
            .child(switch_row(
                Switch::new("theme-switch")
                    .label("Dark mode")
                    .checked(dark)
                    .on_change(|dark, _, cx| {
                        let mode = match dark {
                            true => ThemeMode::Dark,
                            false => ThemeMode::Light,
                        };
                        Theme::set(Theme::for_mode(mode), cx);
                    }),
                "Dark",
                theme,
            ))
            .child(switch_row(
                Switch::new("motion-switch")
                    .label("Reduce motion")
                    .checked(cx.reduce_motion())
                    .on_change(|on, _, cx| cx.set_reduce_motion(*on)),
                "Reduce motion",
                theme,
            ))
            .child(
                Toggle::new("rtl-toggle")
                    .label("RTL")
                    .size(ControlSize::Sm)
                    .pressed(self.rtl)
                    .on_change(move |on, _, cx| {
                        rtl.update(cx, |shell, cx| shell.set_rtl(*on, cx)).ok();
                    }),
            );
        let count = self.stories.len();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(theme.space.lg)
            .h(theme.size.control_lg + theme.space.md)
            .px(theme.space.lg)
            .border_b_1()
            .border_color(theme.color.border)
            .bg(theme.color.surface)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme.space.sm)
                    .child(
                        div()
                            .font_weight(theme.text.medium)
                            .child("woven-primitives"),
                    )
                    .child(pill(format!("{count} stories"), theme)),
            )
            .child(tools)
            .child(palette)
            .child(div().flex_1())
            .child(toggles)
    }

    fn canvas(&self, story: Option<&Story>, body: AnyElement, theme: &Theme) -> impl IntoElement {
        let header = story.map(|story| {
            div()
                .flex()
                .flex_col()
                .gap(theme.space.xs)
                .pb(theme.space.lg)
                .mb(theme.space.xl)
                .border_b_1()
                .border_color(theme.color.border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(theme.space.sm)
                        .child(pill(story.category.title(), theme))
                        .when(self.rtl, |el| el.child(pill("RTL", theme))),
                )
                .child(
                    div()
                        .text_size(theme.text.title)
                        .font_weight(theme.text.medium)
                        .child(story.title),
                )
                .child(
                    div()
                        .text_size(theme.text.sm)
                        .text_color(theme.color.text_muted)
                        .child(story.id),
                )
        });
        let body = node("story-canvas", Role::Group)
            .aria_label("Story canvas")
            .when(self.rtl, |el| el.key_context(WP_RTL))
            .child(body);
        ScrollArea::new("canvas-scroll").size_full().child(
            div()
                .flex()
                .flex_col()
                .p(theme.space.xxl)
                .children(header)
                .child(body),
        )
    }
}

fn label(text: &'static str, theme: &Theme) -> Div {
    div()
        .px(theme.space.xs)
        .text_size(theme.text.xs)
        .font_weight(theme.text.medium)
        .text_color(theme.color.text_muted)
        .child(text)
}

fn pill(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .px(theme.space.sm)
        .rounded(theme.radius.full)
        .bg(theme.color.accent_soft)
        .text_size(theme.text.xs)
        .text_color(theme.color.text)
        .child(text.into())
}

fn switch_row(switch: Switch, text: &'static str, theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap(theme.space.xs)
        .text_size(theme.text.sm)
        .child(switch)
        .child(text)
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(window, cx);
        let weak = cx.entity().downgrade();
        let story = self.story().cloned();
        let body = match &story {
            Some(story) => (story.render)(window, cx),
            None => div().child("No stories yet").into_any_element(),
        };
        self.shown = story_rows(story.as_ref(), window, cx);
        let live = live(window, cx);
        let toasts = story.as_ref().is_none_or(|story| story.id != STORY_TOASTS);
        let panes = Resizable::new("panes")
            .panel(
                Panel::new("sidebar").default(0.2).min(px(180.)),
                self.sidebar(&weak, &theme),
            )
            .panel(
                Panel::new("canvas").default(0.56).min(px(320.)),
                self.canvas(story.as_ref(), body, &theme),
            )
            .panel(
                Panel::new("inspector").default(0.24).min(px(220.)),
                div().size_full().bg(theme.color.surface).child(
                    ScrollArea::new("inspector-scroll")
                        .size_full()
                        .child(inspector(self.shown.clone(), &live, &theme)),
                ),
            );
        let toolbar = self.toolbar(&weak, &theme, cx);
        div()
            .id("shell")
            .key_context("Showcase")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.color.background)
            .text_color(theme.color.text)
            .text_size(theme.text.ui)
            .on_key_down(cx.listener(|shell, event: &KeyDownEvent, _, cx| {
                let stroke = &event.keystroke;
                if stroke.key == "k" && stroke.modifiers.secondary(cx) {
                    shell.set_palette_open(true, cx);
                    cx.stop_propagation();
                }
            }))
            .children(probe::frame())
            .child(toolbar)
            .child(div().flex_1().min_h_0().child(panes))
            .when(toasts, |el| {
                el.child(ToastRegion::new("shell-toasts").corner(Corner::BottomRight))
            })
    }
}

#[cfg(test)]
impl Shell {
    pub fn stories(&self) -> &[Story] {
        &self.stories
    }

    pub fn shown(&self) -> &Rows {
        &self.shown
    }

    pub fn rtl(&self) -> bool {
        self.rtl
    }

    pub fn palette_open(&self) -> bool {
        self.palette_open
    }

    pub fn tree(&self) -> &Entity<TreeState> {
        &self.tree
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext};
    use woven_primitives::foundation::probe;

    use super::*;
    use crate::pages;

    fn open(cx: &mut TestAppContext, mode: ThemeMode) -> (Entity<Shell>, &mut VisualTestContext) {
        probe::enable();
        cx.update(|cx| {
            woven_primitives::init(cx);
            Theme::set(Theme::for_mode(mode), cx);
        });
        let (shell, cx) =
            cx.add_window_view(|window, cx| Shell::new(pages::all(), None, None, window, cx));
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        (shell, cx)
    }

    fn mark(id: &str) -> probe::Mark {
        probe::find(id).unwrap_or_else(|| {
            let known: Vec<_> = probe::marks().into_iter().map(|mark| mark.id).collect();
            panic!("{id} was not drawn; drawn: {known:?}")
        })
    }

    fn press(cx: &mut VisualTestContext, id: &str) {
        cx.simulate_click(mark(id).center(), Modifiers::none());
        cx.run_until_parked();
    }

    fn active(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> &'static str {
        cx.read(|cx| shell.read(cx).story().map(|story| story.id).unwrap_or(""))
    }

    fn mode(cx: &mut VisualTestContext) -> ThemeMode {
        cx.update(|window, cx| Theme::of(window, cx).mode)
    }

    #[gpui::test]
    fn every_story_in_every_category_mounts_in_light_and_dark(cx: &mut TestAppContext) {
        let (shell, cx) = open(cx, ThemeMode::Light);
        let stories = cx.read(|cx| shell.read(cx).stories().to_vec());
        for category in Category::ALL {
            assert!(
                stories.iter().any(|story| story.category == category),
                "{} has no stories",
                category.title()
            );
        }
        for theme in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|_, cx| Theme::set(Theme::for_mode(theme), cx));
            cx.run_until_parked();
            for (ix, story) in stories.iter().enumerate() {
                shell.update(cx, |shell, cx| shell.select(ix, cx));
                cx.run_until_parked();
                assert_eq!(active(&shell, cx), story.id);
                assert_eq!(mode(cx), theme);
                assert!(probe::find("story-canvas").is_some(), "{} drew", story.id);
                assert!(probe::find("stories").is_some());
            }
        }
    }

    #[gpui::test]
    fn the_tree_collapses_categories_and_picks_a_story_for_the_inspector(cx: &mut TestAppContext) {
        let (shell, cx) = open(cx, ThemeMode::Light);
        assert_eq!(active(&shell, cx), "theme-colors");
        for category in [
            Category::Foundations,
            Category::Controls,
            Category::Overlays,
        ] {
            press(cx, &format!("stories-{}", category.key()));
        }
        assert!(probe::find("stories-theme-colors").is_none());
        press(cx, "stories-select");
        assert_eq!(active(&shell, cx), "select");
        let tree = cx.read(|cx| shell.read(cx).tree().clone());
        assert!(cx.read(|cx| tree.read(cx).is_selected(&Key::from("select"))));
        let shown = cx.read(|cx| shell.read(cx).shown().clone());
        assert!(
            shown.iter().any(|(key, _)| key.as_ref() == "value"),
            "the inspector shows the select story's state: {shown:?}"
        );
    }

    #[gpui::test]
    fn the_dark_switch_flips_the_theme_mode(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, ThemeMode::Light);
        press(cx, "theme-switch");
        assert_eq!(mode(cx), ThemeMode::Dark);
        press(cx, "theme-switch");
        assert_eq!(mode(cx), ThemeMode::Light);
    }

    #[gpui::test]
    fn the_reduce_motion_switch_flips_the_app_setting(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, ThemeMode::Light);
        assert!(!cx.update(|_, cx| cx.reduce_motion()));
        press(cx, "motion-switch");
        assert!(cx.update(|_, cx| cx.reduce_motion()));
        press(cx, "motion-switch");
        assert!(!cx.update(|_, cx| cx.reduce_motion()));
    }

    #[gpui::test]
    fn the_rtl_toggle_is_tracked_by_the_shell(cx: &mut TestAppContext) {
        let (shell, cx) = open(cx, ThemeMode::Light);
        press(cx, "rtl-toggle");
        assert!(cx.read(|cx| shell.read(cx).rtl()));
    }

    #[gpui::test]
    fn the_toolbar_steps_through_stories(cx: &mut TestAppContext) {
        let (shell, cx) = open(cx, ThemeMode::Light);
        press(cx, "shell-tools-item-next");
        assert_eq!(active(&shell, cx), "modality");
        press(cx, "shell-tools-item-prev");
        press(cx, "shell-tools-item-prev");
        let last = cx.read(|cx| shell.read(cx).stories().last().map(|story| story.id));
        assert_eq!(Some(active(&shell, cx)), last);
    }

    #[gpui::test]
    fn the_jump_button_opens_the_palette_and_choosing_jumps(cx: &mut TestAppContext) {
        let (shell, cx) = open(cx, ThemeMode::Light);
        press(cx, "jump-open");
        assert!(probe::find("story-jump-dialog-surface").is_some());
        assert!(cx.read(|cx| shell.read(cx).palette_open()));
        cx.simulate_input("TagGroup");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(active(&shell, cx), "tag-group");
        assert!(probe::find("story-jump-dialog-surface").is_none());
        assert!(!cx.read(|cx| shell.read(cx).palette_open()));
    }

    #[gpui::test]
    fn the_secondary_k_shortcut_opens_the_palette(cx: &mut TestAppContext) {
        let (shell, cx) = open(cx, ThemeMode::Light);
        let stroke = match cfg!(target_os = "macos") {
            true => "cmd-k",
            false => "ctrl-k",
        };
        cx.simulate_keystrokes(stroke);
        cx.run_until_parked();
        assert!(cx.read(|cx| shell.read(cx).palette_open()));
        assert!(probe::find("story-jump-dialog-surface").is_some());
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!cx.read(|cx| shell.read(cx).palette_open()));
    }

    #[gpui::test]
    fn a_capture_run_writes_the_story_marks_after_two_frames(cx: &mut TestAppContext) {
        probe::enable();
        cx.update(woven_primitives::init);
        let dir = std::env::temp_dir()
            .join(["woven-showcase-shell", &std::process::id().to_string()].join("-"));
        let capture = Capture {
            dir: dir.clone(),
            mode: ThemeMode::Dark,
        };
        let (_, cx) = cx.add_window_view(|window, cx| {
            Shell::new(pages::all(), Some("focus-lab"), Some(capture), window, cx)
        });
        cx.run_until_parked();
        assert!(cx.update(|window, cx| window.simulate_next_frame(cx)) >= 1);
        cx.run_until_parked();
        assert!(!dir.join("focus-lab.dark.marks.tsv").exists());
        assert!(cx.update(|window, cx| window.simulate_next_frame(cx)) >= 1);
        let tsv = std::fs::read_to_string(dir.join("focus-lab.dark.marks.tsv"))
            .expect("the capture wrote its marks");
        assert!(tsv.lines().any(|line| line.starts_with("story-canvas\t")));
        assert!(tsv.lines().any(|line| line.starts_with("trap-first\t")));
    }

    #[gpui::test]
    fn the_inspector_logs_a_palette_close(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, ThemeMode::Light);
        press(cx, "jump-open");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        let seen = cx.update(|window, cx| live(window, cx));
        assert!(seen.layers.is_empty());
        assert!(!seen.composing);
        assert!(seen.marks.is_some_and(|marks| marks > 0));
        assert_eq!(
            seen.closes.first().map(|(_, close)| close.why),
            Some(Why::Escape)
        );
    }
}
