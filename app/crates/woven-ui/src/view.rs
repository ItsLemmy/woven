use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    Animation, AnimationExt, AnyElement, App, BoxShadow, Context, FontWeight, MouseMoveEvent,
    Render, SharedString, Stateful, Task, Window, WindowAppearance, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, rgba,
};

use crate::cell::{Cell, LIST_WIDTH, Look, TILE_WIDTH, line, monogram};
use crate::chrome::{Chrome, Dwell, Mode};
use crate::earlier::{self, Earlier, Entry};
use crate::edge_sense::{AutoSlim, Edge, Poke, Slimming, Tick};
use crate::field::{self, Field, Key, Open};
use crate::glass;
use crate::kept::{self, Kept};
use crate::layout::{self, Surface, bezel_tick};
use crate::model::{self, Snapshot, TabInfo};
use crate::site_controls::{Change, Controls, Site};
use crate::tokens::{Theme, motion, size, space, text};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Field(field::Action),
    Site(Change),
    Kept(kept::Action),
    Earlier(earlier::Action),
}

pub trait Host {
    fn select(&self, tab: u64, cx: &mut App);
    fn place(&self, panel_width: f32, cx: &mut App);
    fn act(&self, _act: Act, _cx: &mut App) {}
    fn sense_edge(&self, _tab: u64, _cx: &mut App) -> Option<u8> {
        None
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Tabs,
    Kept,
    Earlier,
}

pub struct WovenShell {
    host: Rc<dyn Host>,
    snapshot: Snapshot,
    chrome: Chrome,
    dwell: Option<Task<()>>,
    placed: Mode,
    pane: Pane,
    loading: bool,
    field: Option<Field>,
    site: Controls,
    kept: Kept,
    earlier: Earlier,
    slimming: Slimming,
    edges: HashMap<u64, AutoSlim>,
    sensing: Option<Task<()>>,
}

impl WovenShell {
    pub fn new(host: Rc<dyn Host>, snapshot: Snapshot) -> Self {
        let chrome = Chrome::new(snapshot.page_shown());
        Self {
            host,
            snapshot,
            placed: chrome.mode(),
            chrome,
            dwell: None,
            pane: Pane::Tabs,
            loading: false,
            field: None,
            site: Controls::default(),
            kept: Kept::default(),
            earlier: Earlier::default(),
            slimming: Slimming::Automatic,
            edges: HashMap::new(),
            sensing: None,
        }
    }

    pub fn mode(&self) -> Mode {
        self.chrome.mode()
    }

    pub fn panel_width(&self) -> f32 {
        layout::panel_width(self.placed)
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn set_snapshot(&mut self, snapshot: Snapshot, cx: &mut Context<Self>) {
        if snapshot == self.snapshot {
            return;
        }
        let previous = self.snapshot.selected;
        if snapshot.selected != previous {
            if let Some(slim) = self.edges.get_mut(&previous) {
                slim.hide();
            }
            self.sensing = None;
        }
        self.edges
            .retain(|tab, _| snapshot.tabs.iter().any(|each| each.id == *tab));
        self.kept.reconcile(&snapshot);
        let shown = self.chrome.page_shown(snapshot.page_shown());
        self.snapshot = snapshot;
        self.follow(shown, cx);
        self.settle_edge(cx);
        cx.notify();
    }

    pub fn loading(&self) -> bool {
        self.loading
    }

    pub fn set_loading(&mut self, loading: bool, cx: &mut Context<Self>) {
        if loading != self.loading {
            self.loading = loading;
            cx.notify();
        }
    }

    pub fn pane(&self) -> Pane {
        self.pane
    }

    pub fn show(&mut self, pane: Pane, cx: &mut Context<Self>) {
        self.pane = match self.pane == pane {
            true => Pane::Tabs,
            false => pane,
        };
        cx.notify();
    }

    pub fn field(&self) -> Option<&Field> {
        self.field.as_ref()
    }

    pub fn site(&self) -> &Controls {
        &self.site
    }

    pub fn kept(&self) -> &Kept {
        &self.kept
    }

    pub fn earlier(&self) -> &Earlier {
        &self.earlier
    }

    pub fn open_field(&mut self, open: Open, cx: &mut Context<Self>) {
        self.field = Some(Field::open(open, &self.snapshot));
        self.site.disarm();
        cx.notify();
    }

    pub fn close_field(&mut self, cx: &mut Context<Self>) {
        if let Some(field) = self.field.take() {
            if field.shape() == field::Shape::Find {
                self.host.act(Act::Field(field::Action::StopFind), cx);
            }
            cx.notify();
        }
    }

    fn reply(&mut self, reply: field::Reply, cx: &mut Context<Self>) {
        if reply.close {
            self.field = None;
        }
        if let Some(action) = reply.action {
            match action {
                field::Action::Select(tab) => self.host.select(tab, cx),
                field::Action::Reopen(id) => self.earlier_act(earlier::Action::Reopen(id), cx),
                action => self.host.act(Act::Field(action), cx),
            }
        }
        cx.notify();
    }

    pub fn field_key(&mut self, key: Key, cx: &mut Context<Self>) {
        let Some(field) = self.field.as_mut() else {
            return;
        };
        let reply = field.key(key, &self.snapshot, &self.earlier);
        self.reply(reply, cx);
    }

    pub fn field_pick(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(field) = self.field.as_mut() else {
            return;
        };
        let reply = field.pick(row, &self.snapshot, &self.earlier);
        self.reply(reply, cx);
    }

    pub fn field_replace(
        &mut self,
        range16: Option<Range<usize>>,
        text: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = self.field.as_mut() else {
            return;
        };
        let reply = field.replace(range16, text, &self.snapshot, &self.earlier);
        self.reply(reply, cx);
    }

    pub fn field_mark(
        &mut self,
        range16: Option<Range<usize>>,
        text: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = self.field.as_mut() else {
            return;
        };
        let reply = field.mark(range16, text, &self.snapshot, &self.earlier);
        self.reply(reply, cx);
    }

    pub fn field_unmark(&mut self, cx: &mut Context<Self>) {
        if let Some(field) = self.field.as_mut() {
            field.unmark();
            cx.notify();
        }
    }

    pub fn set_matches(&mut self, current: u32, total: u32, cx: &mut Context<Self>) {
        if let Some(field) = self.field.as_mut() {
            field.set_matches(current, total);
            cx.notify();
        }
    }

    pub fn set_site(&mut self, site: Site, cx: &mut Context<Self>) {
        self.site.set(site);
        cx.notify();
    }

    pub fn site_change(&mut self, change: Change, cx: &mut Context<Self>) {
        if let Some(change) = self.site.change(change) {
            self.host.act(Act::Site(change), cx);
        }
        cx.notify();
    }

    pub fn kept_act(&mut self, action: kept::Action, cx: &mut Context<Self>) {
        let action = self.kept.act(action);
        match action {
            kept::Action::Select(tab) => self.host.select(tab, cx),
            action => self.host.act(Act::Kept(action), cx),
        }
        cx.notify();
    }

    pub fn undo_close(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(action) = self.kept.undo() else {
            return false;
        };
        self.host.act(Act::Kept(action), cx);
        cx.notify();
        true
    }

    pub fn set_earlier(&mut self, entries: Vec<Entry>, today: i64, cx: &mut Context<Self>) {
        self.earlier.set(entries, today);
        cx.notify();
    }

    pub fn earlier_filter(&mut self, filter: &str, cx: &mut Context<Self>) {
        self.earlier.filter(filter);
        cx.notify();
    }

    pub fn earlier_act(&mut self, action: earlier::Action, cx: &mut Context<Self>) {
        let action = self.earlier.act(action);
        self.host.act(Act::Earlier(action), cx);
        cx.notify();
    }

    pub fn slimming(&self) -> Slimming {
        self.slimming
    }

    pub fn set_slimming(&mut self, slimming: Slimming, cx: &mut Context<Self>) {
        self.slimming = slimming;
        self.settle_edge(cx);
    }

    pub fn edge(&self) -> Edge {
        let sensed = self.edges.get(&self.snapshot.selected);
        self.slimming.resolve(sensed.and_then(AutoSlim::sensed))
    }

    pub fn page_moved(&mut self, tab: u64, poke: Poke, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let delay = self.edges.entry(tab).or_default().poke(poke, now);
        if tab == self.snapshot.selected {
            self.sense_after(tab, delay, cx);
        }
    }

    fn sense_after(&mut self, tab: u64, delay: std::time::Duration, cx: &mut Context<Self>) {
        self.sensing = Some(cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(delay).await;
            shell.update(cx, |shell, cx| shell.sense(tab, cx)).ok();
        }));
    }

    fn sense(&mut self, tab: u64, cx: &mut Context<Self>) {
        self.sensing = None;
        if tab != self.snapshot.selected {
            return;
        }
        let now = cx.background_executor().now();
        let host = self.host.clone();
        let Some(slim) = self.edges.get_mut(&tab) else {
            return;
        };
        if let Tick::Again(delay) = slim.tick(now, || host.sense_edge(tab, cx)) {
            self.sense_after(tab, delay, cx);
        }
        self.settle_edge(cx);
    }

    fn settle_edge(&mut self, cx: &mut Context<Self>) {
        let dwell = self.chrome.edge(self.edge());
        self.follow(dwell, cx);
    }

    pub fn pointer_at(&mut self, x: f32, cx: &mut Context<Self>) {
        let dwell = self.chrome.pointer_at(x);
        self.follow(dwell, cx);
    }

    fn rail_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let dwell = self.chrome.rail_hovered(hovered);
        self.follow(dwell, cx);
    }

    fn sheet_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.chrome.sheet_hovered(hovered);
        self.follow(Dwell::Keep, cx);
    }

    fn follow(&mut self, dwell: Dwell, cx: &mut Context<Self>) {
        match dwell {
            Dwell::Start => {
                self.dwell = Some(cx.spawn(async move |shell, cx| {
                    cx.background_executor().timer(motion::DWELL).await;
                    shell
                        .update(cx, |shell, cx| {
                            shell.dwell = None;
                            shell.chrome.dwell_elapsed();
                            shell.follow(Dwell::Keep, cx);
                        })
                        .ok();
                }));
            }
            Dwell::Cancel => self.dwell = None,
            Dwell::Keep => {}
        }
        let mode = self.chrome.mode();
        if mode != self.placed {
            self.placed = mode;
            if mode != Mode::Sheet {
                self.pane = Pane::Tabs;
            }
            self.host.place(layout::panel_width(mode), cx);
            cx.notify();
        }
    }

    fn select(&self, tab: u64) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        let host = self.host.clone();
        move |_, _, cx| host.select(tab, cx)
    }

    fn surface(&self, viewport_height: f32) -> Surface {
        let open = self.snapshot.open().count();
        let selected_open = (self.snapshot.open()).position(|tab| tab.id == self.snapshot.selected);
        layout::surface(
            self.chrome.mode(),
            viewport_height,
            self.snapshot.anchors().count(),
            open,
            selected_open,
        )
    }

    fn rail(
        &self,
        theme: &'static Theme,
        shown: &Surface,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let selected = self.snapshot.selected;
        let anchors: Vec<&TabInfo> = self.snapshot.anchors().collect();
        let tabs: Vec<&TabInfo> = self.snapshot.open().take(shown.tabs).collect();
        let anchor_width = layout::ANCHOR_COLUMNS as f32 * size::RAIL_ICON + space::GRID_GAP;
        frosted("woven-rail", theme, shown)
            .flex()
            .flex_col()
            .items_center()
            .py(px(space::RAIL_PAD))
            .gap(px(space::RAIL_SECTION))
            .on_hover(cx.listener(|shell, hovered: &bool, _, cx| shell.rail_hovered(*hovered, cx)))
            .when(!anchors.is_empty(), |rail| {
                rail.child(
                    div()
                        .w(px(anchor_width))
                        .flex()
                        .flex_wrap()
                        .gap(px(space::GRID_GAP))
                        .children(anchors.into_iter().map(|tab| {
                            div()
                                .id(("woven-anchor", tab.id))
                                .child(monogram(
                                    theme,
                                    size::RAIL_ICON,
                                    model::monogram(&tab.title),
                                ))
                                .on_click(self.select(tab.id))
                        })),
                )
            })
            .when(!tabs.is_empty(), |rail| {
                rail.child(div().flex().flex_col().gap(px(space::LIST_GAP)).children(
                    tabs.into_iter().map(|tab| {
                        div()
                            .id(("woven-rail-tab", tab.id))
                            .w(px(size::RAIL_TAB_WIDTH))
                            .h(px(size::RAIL_TAB_HEIGHT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(size::RAIL_TAB_HEIGHT / 2.))
                            .when(tab.id == selected, |item| {
                                item.bg(rgba(theme.lift))
                                    .shadow(vec![line(theme.lift_line)])
                            })
                            .hover(|item| item.bg(rgba(theme.fill)))
                            .child(monogram(
                                theme,
                                size::RAIL_ICON,
                                model::monogram(&tab.title),
                            ))
                            .on_click(self.select(tab.id))
                    }),
                ))
            })
    }

    fn bezel(
        &self,
        theme: &'static Theme,
        shown: &Surface,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let selected = self.snapshot.selected;
        let ticks: Vec<bool> = (self.snapshot.open().take(shown.tabs))
            .map(|tab| tab.id == selected)
            .collect();
        let tint = match glass::live() {
            true => theme.bezel,
            false => theme.glass_solid,
        };
        placed("woven-bezel", theme, shown)
            .bg(rgba(tint))
            .shadow(vec![line(theme.bezel_line)])
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(space::LIST_GAP))
            .on_hover(cx.listener(|shell, hovered: &bool, _, cx| shell.rail_hovered(*hovered, cx)))
            .children(ticks.into_iter().map(|picked| {
                div()
                    .w(px(size::BEZEL_TICK))
                    .h(px(bezel_tick(picked)))
                    .rounded(px(size::BEZEL_TICK / 2.))
                    .bg(rgba(match picked {
                        true => theme.ink2,
                        false => theme.ink4,
                    }))
            }))
    }

    fn sheet(
        &self,
        theme: &'static Theme,
        shown: &Surface,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let selected = self.snapshot.selected;
        let tab_cell = |tab: &TabInfo, width: f32, rest: Look| {
            let look = match tab.id == selected {
                true => Look::Lifted,
                false => rest,
            };
            Cell::new(
                ("woven-sheet-tab", tab.id),
                theme,
                width,
                model::monogram(&tab.title),
                SharedString::from(tab.title.to_string()),
            )
            .look(look)
            .on_click(self.select(tab.id))
        };
        let kept: Vec<Cell> = (self.snapshot.kept())
            .map(|tab| {
                let look = match self.kept.is_closed(tab.id) {
                    true => Look::Quiet,
                    false => Look::Well,
                };
                tab_cell(tab, TILE_WIDTH, look)
            })
            .collect();
        let keep = self.on_kept(cx);
        let open: Vec<Cell> = (self.snapshot.open())
            .map(|tab| {
                let keep = keep.clone();
                let id = tab.id;
                tab_cell(tab, LIST_WIDTH, Look::Plain).reveal(crate::cell::link(
                    ("sheet-keep", id),
                    theme,
                    "Keep",
                    move |_, window, cx| keep(kept::Action::Keep(id), window, cx),
                ))
            })
            .collect();
        let pane = self.pane;
        let foot = |id: &'static str, icon: &'static str, label: &'static str, to: Pane| {
            let look = match pane == to {
                true => Look::Lifted,
                false => Look::Quiet,
            };
            Cell::new(id, theme, TILE_WIDTH, icon, label).look(look)
        };
        let kept_foot = foot("woven-kept", "☆", "Kept", Pane::Kept)
            .on_click(cx.listener(|shell, _, _, cx| shell.show(Pane::Kept, cx)));
        let earlier_foot = foot("woven-earlier", "↺", "Earlier", Pane::Earlier)
            .on_click(cx.listener(|shell, _, _, cx| shell.show(Pane::Earlier, cx)));
        let middle: Vec<AnyElement> = match pane {
            Pane::Tabs => Vec::new(),
            Pane::Kept => kept::rows(&self.kept, &self.snapshot, theme, &keep),
            Pane::Earlier => earlier::rows(&self.earlier, theme, &self.on_earlier(cx)),
        };
        let agents = self.snapshot.agents_row().map(|row| {
            let label = match row.active {
                1 => row.lead.to_string(),
                more => format!("{} +{}", row.lead, more - 1),
            };
            let (cue, color) = match row.needs_you {
                true => ("needs you", theme.signal),
                false => ("working", theme.ink3),
            };
            Cell::new("woven-agents", theme, LIST_WIDTH, "✦", label).cue(cue, color)
        });
        frosted("woven-sheet", theme, shown)
            .flex()
            .flex_col()
            .p(px(space::SHEET_PAD))
            .on_hover(cx.listener(|shell, hovered: &bool, _, cx| shell.sheet_hovered(*hovered, cx)))
            .child(
                div()
                    .flex_none()
                    .h(px(size::SPACE_HEADER))
                    .px(px(space::CELL_PAD))
                    .flex()
                    .items_center()
                    .text_size(px(text::SPACE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(theme.ink))
                    .truncate()
                    .child(SharedString::from(self.snapshot.space.to_string())),
            )
            .when(pane == Pane::Tabs && !kept.is_empty(), |sheet| {
                sheet.child(
                    div()
                        .flex_none()
                        .mt(px(space::SHEET_PAD))
                        .flex()
                        .flex_wrap()
                        .gap(px(space::GRID_GAP))
                        .children(kept),
                )
            })
            .when(pane == Pane::Tabs, |sheet| {
                sheet.child(
                    div()
                        .id("woven-open-tabs")
                        .flex_1()
                        .min_h_0()
                        .mt(px(space::SHEET_SECTION))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(space::LIST_GAP))
                        .children(open),
                )
            })
            .when(pane != Pane::Tabs, |sheet| {
                let title = match pane {
                    Pane::Kept => "Kept",
                    _ => "Earlier",
                };
                sheet
                    .child(
                        Cell::new(
                            "pane-back",
                            theme,
                            LIST_WIDTH,
                            "‹",
                            SharedString::from(self.snapshot.space.to_string()),
                        )
                        .look(Look::Quiet)
                        .on_click(cx.listener(|shell, _, _, cx| shell.show(Pane::Tabs, cx))),
                    )
                    .child(
                        div()
                            .flex_none()
                            .h(px(size::SPACE_HEADER))
                            .px(px(space::CELL_PAD))
                            .pb(px(space::TITLE_PAD))
                            .flex()
                            .items_center()
                            .text_size(px(text::TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgba(theme.ink))
                            .child(title),
                    )
                    .child(
                        div()
                            .id("pane-rows")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(space::LIST_GAP))
                            .children(middle),
                    )
            })
            .children(agents)
            .child(
                div()
                    .flex_none()
                    .mt(px(space::FOOT))
                    .h(px(0.5))
                    .mx(px(space::CELL_PAD))
                    .bg(rgba(theme.hair)),
            )
            .child(
                div()
                    .flex_none()
                    .mt(px(space::FOOT))
                    .flex()
                    .gap(px(space::GRID_GAP))
                    .child(kept_foot)
                    .child(earlier_foot),
            )
    }

    fn on_kept(&self, cx: &mut Context<Self>) -> kept::OnAct {
        let shell = cx.entity().downgrade();
        Rc::new(move |action, _, cx| {
            shell
                .update(cx, |shell, cx| shell.kept_act(action, cx))
                .ok();
        })
    }

    fn on_earlier(&self, cx: &mut Context<Self>) -> earlier::OnAct {
        let shell = cx.entity().downgrade();
        Rc::new(move |action, _, cx| {
            shell
                .update(cx, |shell, cx| shell.earlier_act(action, cx))
                .ok();
        })
    }
}

pub(crate) fn placed(
    id: &'static str,
    theme: &'static Theme,
    shown: &Surface,
) -> Stateful<gpui::Div> {
    let dark = std::ptr::eq(theme, Theme::of(true));
    div()
        .id(id)
        .absolute()
        .left(px(shown.rect.x))
        .top(px(shown.rect.y))
        .w(px(shown.rect.width))
        .h(px(shown.rect.height))
        .rounded(px(shown.radius))
        .child(glass::plate(shown.radius, dark))
}

pub(crate) fn frosted(
    id: &'static str,
    theme: &'static Theme,
    shown: &Surface,
) -> Stateful<gpui::Div> {
    let surface = placed(id, theme, shown).shadow(vec![
        BoxShadow {
            color: rgba(theme.glass_rim).into(),
            offset: point(px(0.), px(1.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: true,
        },
        line(theme.glass_line),
        BoxShadow {
            color: rgba(theme.glass_shadow).into(),
            offset: point(px(0.), px(20.)),
            blur_radius: px(50.),
            spread_radius: px(0.),
            inset: false,
        },
    ]);
    match glass::live() {
        true => surface.bg(linear_gradient(
            155.,
            linear_color_stop(rgba(theme.glass_top), 0.),
            linear_color_stop(rgba(theme.glass_bottom), 1.),
        )),
        false => surface.bg(rgba(theme.glass_solid)),
    }
}

impl Render for WovenShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let theme = Theme::of(dark);
        let shown = self.surface(window.viewport_size().height.into());
        let mode = self.chrome.mode();
        let layer = match mode {
            Mode::Rail => self.rail(theme, &shown, cx),
            Mode::Bezel => self.bezel(theme, &shown, cx),
            Mode::Sheet => self.sheet(theme, &shown, cx),
        };
        div()
            .id("woven-shell")
            .size_full()
            .relative()
            .on_mouse_move(cx.listener(|shell, event: &MouseMoveEvent, _, cx| {
                shell.pointer_at(event.position.x.into(), cx)
            }))
            .child(layer.with_animation(
                ("woven-layer", mode as usize),
                Animation::new(motion::FADE).with_easing(motion::ease),
                |layer, t| layer.opacity(t),
            ))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::time::Duration;

    use gpui::{Bounds, Modifiers, TestAppContext, VisualTestContext, point, size};

    use super::*;
    use crate::glass::Plate;
    use crate::model::{Agent, AgentState};
    use crate::site_controls;

    #[derive(Default)]
    struct Recorder {
        placed: RefCell<Vec<f32>>,
        selected: RefCell<Vec<u64>>,
        acts: RefCell<Vec<Act>>,
        scores: RefCell<Vec<u8>>,
        sensed: RefCell<Vec<u64>>,
    }

    impl Host for Recorder {
        fn select(&self, tab: u64, _: &mut App) {
            self.selected.borrow_mut().push(tab);
        }

        fn place(&self, panel_width: f32, _: &mut App) {
            self.placed.borrow_mut().push(panel_width);
        }

        fn act(&self, act: Act, _: &mut App) {
            self.acts.borrow_mut().push(act);
        }

        fn sense_edge(&self, tab: u64, _: &mut App) -> Option<u8> {
            self.sensed.borrow_mut().push(tab);
            self.scores.borrow().first().copied()
        }
    }

    thread_local! {
        static PLATES: RefCell<Vec<Plate>> = RefCell::default();
    }

    fn record(_: &Window, plate: Plate) -> bool {
        PLATES.with_borrow_mut(|plates| plates.push(plate));
        true
    }

    fn tab(id: u64, title: &str, url: &str, pinned: bool) -> TabInfo {
        TabInfo {
            id,
            title: title.into(),
            url: url.into(),
            pinned,
        }
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            space: "Work".into(),
            tabs: vec![
                tab(1, "Docs", "https://docs.example", false),
                tab(2, "Mail", "https://mail.example", false),
                tab(3, "News", "", false),
            ],
            selected: 1,
            agents: Vec::new(),
        }
    }

    fn open(
        cx: &mut TestAppContext,
        snapshot: Snapshot,
    ) -> (
        gpui::Entity<WovenShell>,
        Rc<Recorder>,
        &mut VisualTestContext,
    ) {
        let host = Rc::new(Recorder::default());
        let shell_host: Rc<dyn Host> = host.clone();
        let (shell, cx) = cx.add_window_view(|_, _| WovenShell::new(shell_host, snapshot));
        cx.run_until_parked();
        (shell, host, cx)
    }

    fn surface_of(shell: &gpui::Entity<WovenShell>, cx: &mut VisualTestContext) -> Surface {
        let height = cx.update(|window, _| window.viewport_size().height.into());
        shell.read_with(cx, |shell, _| shell.surface(height))
    }

    fn bounds(surface: &Surface) -> Bounds<gpui::Pixels> {
        let rect = surface.rect;
        Bounds::new(
            point(px(rect.x), px(rect.y)),
            size(px(rect.width), px(rect.height)),
        )
    }

    #[gpui::test]
    fn the_shell_slims_and_wakes_and_tells_the_host_each_panel_width(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.panel_width()),
            layout::panel_width(Mode::Rail)
        );
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Bezel);
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        shell.update(cx, |shell, cx| shell.pointer_at(20., cx));
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
        assert_eq!(
            *host.placed.borrow(),
            [
                layout::panel_width(Mode::Bezel),
                layout::panel_width(Mode::Rail)
            ],
            "the host is told once per change, never per pointer move"
        );
    }

    #[gpui::test]
    fn selecting_a_blank_tab_wakes_the_rail(cx: &mut TestAppContext) {
        let (shell, _, cx) = open(cx, snapshot());
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Bezel);
        let blank = Snapshot {
            selected: 3,
            ..snapshot()
        };
        shell.update(cx, |shell, cx| shell.set_snapshot(blank, cx));
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
    }

    #[gpui::test]
    fn a_dwell_on_the_rail_opens_the_sheet_and_leaving_it_closes_it(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        shell.update(cx, |shell, cx| shell.rail_hovered(true, cx));
        cx.executor()
            .advance_clock(motion::DWELL - Duration::from_millis(1));
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
        cx.executor().advance_clock(Duration::from_millis(1));
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Sheet);
        shell.update(cx, |shell, cx| shell.sheet_hovered(false, cx));
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
        assert_eq!(
            *host.placed.borrow(),
            [
                layout::panel_width(Mode::Sheet),
                layout::panel_width(Mode::Rail)
            ]
        );
    }

    #[gpui::test]
    fn a_rail_left_before_the_dwell_never_opens_the_sheet(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        shell.update(cx, |shell, cx| shell.rail_hovered(true, cx));
        shell.update(cx, |shell, cx| shell.rail_hovered(false, cx));
        cx.executor().advance_clock(motion::DWELL * 2);
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
        assert!(host.placed.borrow().is_empty());
    }

    #[gpui::test]
    fn clicking_a_rail_tab_asks_the_host_to_select_it(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        let rail = surface_of(&shell, cx).rect;
        let first = point(
            px(rail.x + size::RAIL / 2.),
            px(rail.y + space::RAIL_PAD + size::RAIL_TAB_HEIGHT / 2.),
        );
        let second = point(
            first.x,
            first.y + px(size::RAIL_TAB_HEIGHT + space::LIST_GAP),
        );
        cx.simulate_click(second, Modifiers::none());
        cx.simulate_click(first, Modifiers::none());
        assert_eq!(*host.selected.borrow(), [2, 1]);
    }

    #[gpui::test]
    fn the_glass_plate_is_the_surface_in_every_mode(cx: &mut TestAppContext) {
        glass::set_host(record);
        let (shell, _, cx) = open(cx, snapshot());
        let rail = surface_of(&shell, cx);
        assert_eq!(
            PLATES.take(),
            [Plate {
                bounds: bounds(&rail),
                radius: radius_of(Mode::Rail),
                dark: false
            }]
        );
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        cx.run_until_parked();
        let bezel = surface_of(&shell, cx);
        assert_eq!(
            PLATES.take(),
            [Plate {
                bounds: bounds(&bezel),
                radius: radius_of(Mode::Bezel),
                dark: false
            }]
        );
        shell.update(cx, |shell, cx| {
            shell.pointer_at(20., cx);
            shell.rail_hovered(true, cx);
        });
        cx.executor().advance_clock(motion::DWELL);
        cx.run_until_parked();
        let sheet = surface_of(&shell, cx);
        assert_eq!(sheet.rect.x, space::SHEET_INSET);
        assert_eq!(
            PLATES.take().last(),
            Some(&Plate {
                bounds: bounds(&sheet),
                radius: radius_of(Mode::Sheet),
                dark: false
            })
        );
    }

    fn radius_of(mode: Mode) -> f32 {
        layout::surface(mode, 800., 0, 0, None).radius
    }

    #[gpui::test]
    fn the_sheet_draws_kept_tiles_open_tabs_and_a_waking_agents_row(cx: &mut TestAppContext) {
        let mut busy = snapshot();
        busy.tabs
            .push(tab(4, "Calendar", "https://cal.example", true));
        busy.agents = vec![Agent {
            name: "claude".into(),
            state: AgentState::NeedsYou,
        }];
        let (shell, _, cx) = open(cx, busy);
        shell.update(cx, |shell, cx| shell.rail_hovered(true, cx));
        cx.executor().advance_clock(motion::DWELL);
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Sheet);
        let idle = Snapshot {
            agents: vec![Agent {
                name: "claude".into(),
                state: AgentState::Idle,
            }],
            ..shell.read_with(cx, |shell, _| shell.snapshot.clone())
        };
        shell.update(cx, |shell, cx| shell.set_snapshot(idle, cx));
        cx.run_until_parked();
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.snapshot.agents_row()),
            None
        );
    }

    fn mode_of(shell: &gpui::Entity<WovenShell>, cx: &mut VisualTestContext) -> Mode {
        shell.read_with(cx, |shell, _| shell.mode())
    }

    fn open_sheet(shell: &gpui::Entity<WovenShell>, cx: &mut VisualTestContext) {
        shell.update(cx, |shell, cx| shell.rail_hovered(true, cx));
        cx.executor().advance_clock(motion::DWELL);
        cx.run_until_parked();
        assert_eq!(mode_of(shell, cx), Mode::Sheet);
    }

    #[gpui::test]
    fn a_clear_page_edge_keeps_the_rail_and_a_busy_one_slims_it(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        assert_eq!(mode_of(&shell, cx), Mode::Bezel, "an unsensed page yields");
        host.scores.replace(vec![0]);
        shell.update(cx, |shell, cx| shell.page_moved(1, Poke::Other, cx));
        cx.executor()
            .advance_clock(crate::edge_sense::SETTLE - Duration::from_millis(1));
        cx.run_until_parked();
        assert!(
            host.sensed.borrow().is_empty(),
            "the check waits for the page to settle"
        );
        cx.executor().advance_clock(Duration::from_millis(1));
        cx.run_until_parked();
        assert_eq!(*host.sensed.borrow(), [1]);
        assert_eq!(mode_of(&shell, cx), Mode::Rail);
        host.scores.replace(vec![2]);
        shell.update(cx, |shell, cx| shell.page_moved(1, Poke::Other, cx));
        cx.executor().advance_clock(crate::edge_sense::SETTLE);
        cx.run_until_parked();
        assert_eq!(mode_of(&shell, cx), Mode::Bezel);
        cx.executor().advance_clock(Duration::from_secs(5));
        cx.run_until_parked();
        assert_eq!(
            host.sensed.borrow().len(),
            2,
            "an idle page is never polled"
        );
    }

    #[gpui::test]
    fn the_slimming_override_wins_and_automatic_restores_the_verdict(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        shell.update(cx, |shell, cx| shell.set_slimming(Slimming::AlwaysRail, cx));
        assert_eq!(mode_of(&shell, cx), Mode::Rail);
        host.scores.replace(vec![3]);
        shell.update(cx, |shell, cx| shell.page_moved(1, Poke::Other, cx));
        cx.executor().advance_clock(crate::edge_sense::SETTLE);
        cx.run_until_parked();
        assert_eq!(mode_of(&shell, cx), Mode::Rail);
        shell.update(cx, |shell, cx| shell.set_slimming(Slimming::Automatic, cx));
        assert_eq!(mode_of(&shell, cx), Mode::Bezel);
        shell.update(cx, |shell, cx| {
            shell.set_slimming(Slimming::AlwaysBezel, cx)
        });
        assert_eq!(shell.read_with(cx, |shell, _| shell.edge()), Edge::Busy);
    }

    #[gpui::test]
    fn a_hidden_tab_is_never_sensed_and_a_switch_reads_the_cached_verdict(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        host.scores.replace(vec![0]);
        shell.update(cx, |shell, cx| shell.page_moved(1, Poke::Other, cx));
        cx.executor().advance_clock(crate::edge_sense::SETTLE);
        cx.run_until_parked();
        assert_eq!(mode_of(&shell, cx), Mode::Rail);
        shell.update(cx, |shell, cx| shell.page_moved(2, Poke::Other, cx));
        let second = Snapshot {
            selected: 2,
            ..snapshot()
        };
        shell.update(cx, |shell, cx| shell.set_snapshot(second, cx));
        cx.executor().advance_clock(crate::edge_sense::SETTLE);
        cx.run_until_parked();
        assert_eq!(*host.sensed.borrow(), [1]);
        assert_eq!(mode_of(&shell, cx), Mode::Bezel, "tab 2 has no verdict yet");
        shell.update(cx, |shell, cx| shell.set_snapshot(snapshot(), cx));
        assert_eq!(
            mode_of(&shell, cx),
            Mode::Rail,
            "tab 1's verdict, without a new check"
        );
        assert_eq!(*host.sensed.borrow(), [1]);
    }

    #[gpui::test]
    fn kept_and_earlier_take_over_the_sheet_and_lead_back(cx: &mut TestAppContext) {
        let mut kept = snapshot();
        kept.tabs
            .push(tab(4, "Calendar", "https://cal.example", true));
        let (shell, host, cx) = open(cx, kept);
        open_sheet(&shell, cx);
        shell.update(cx, |shell, cx| shell.show(Pane::Kept, cx));
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.pane()), Pane::Kept);
        shell.update(cx, |shell, cx| shell.kept_act(kept::Action::Close(4), cx));
        cx.run_until_parked();
        assert!(shell.read_with(cx, |shell, _| shell.kept().is_closed(4)));
        assert!(shell.update(cx, |shell, cx| shell.undo_close(cx)));
        assert!(!shell.update(cx, |shell, cx| shell.undo_close(cx)));
        shell.update(cx, |shell, cx| shell.kept_act(kept::Action::Unkeep(4), cx));
        shell.update(cx, |shell, cx| shell.kept_act(kept::Action::Select(1), cx));
        assert_eq!(
            *host.acts.borrow(),
            [
                Act::Kept(kept::Action::Close(4)),
                Act::Kept(kept::Action::Reopen(4)),
                Act::Kept(kept::Action::Unkeep(4))
            ]
        );
        assert_eq!(*host.selected.borrow(), [1]);
        shell.update(cx, |shell, cx| shell.show(Pane::Earlier, cx));
        shell.update(cx, |shell, cx| {
            shell.set_earlier(
                vec![Entry {
                    id: 9,
                    title: "Maps".into(),
                    url: "https://maps.example".into(),
                    at: 50,
                    closed: true,
                }],
                0,
                cx,
            );
            shell.earlier_filter("map", cx);
        });
        cx.run_until_parked();
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.earlier().shown().len()),
            1
        );
        shell.update(cx, |shell, cx| {
            shell.earlier_act(earlier::Action::Reopen(9), cx)
        });
        assert!(shell.read_with(cx, |shell, _| shell.earlier().shown().is_empty()));
        shell.update(cx, |shell, cx| shell.show(Pane::Earlier, cx));
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.pane()),
            Pane::Tabs,
            "the same foot cell leads back"
        );
        shell.update(cx, |shell, cx| shell.show(Pane::Kept, cx));
        shell.update(cx, |shell, cx| shell.sheet_hovered(false, cx));
        assert_eq!(shell.read_with(cx, |shell, _| shell.pane()), Pane::Tabs);
    }

    fn top(
        cx: &mut TestAppContext,
        snapshot: Snapshot,
    ) -> (
        gpui::Entity<WovenShell>,
        gpui::Entity<crate::capsule::Top>,
        Rc<Recorder>,
        &mut VisualTestContext,
    ) {
        let host = Rc::new(Recorder::default());
        let shell_host: Rc<dyn Host> = host.clone();
        let shell = cx.new(|_| WovenShell::new(shell_host, snapshot));
        let (top, cx) =
            cx.add_window_view(|window, cx| crate::capsule::Top::new(shell.clone(), window, cx));
        cx.run_until_parked();
        (shell, top, host, cx)
    }

    fn query(shell: &gpui::Entity<WovenShell>, cx: &mut VisualTestContext) -> String {
        shell.read_with(cx, |shell, _| {
            shell
                .field()
                .map(|field| field.query().text().to_string())
                .unwrap_or_default()
        })
    }

    #[gpui::test]
    fn the_capsule_opens_the_field_for_this_page_and_escape_closes_it(cx: &mut TestAppContext) {
        let (shell, _, host, cx) = top(cx, snapshot());
        let width: f32 = cx.update(|window, _| window.viewport_size().width.into());
        let rest = shell.read_with(cx, |shell, _| crate::capsule::surface(shell, width));
        assert_eq!(rest.rect.width, size::CAPSULE_WIDTH);
        let middle = point(
            px(rest.rect.x + rest.rect.width / 2.),
            px(rest.rect.y + rest.rect.height / 2.),
        );
        cx.simulate_click(middle, Modifiers::none());
        cx.run_until_parked();
        let field = shell.read_with(cx, |shell, _| shell.field().cloned());
        let field = field.expect("a click on the capsule opens the field");
        assert_eq!(field.opened_as(), Open::Location);
        assert!(
            field.controls(),
            "the site's controls come with its address"
        );
        assert_eq!(query(&shell, cx), "https://docs.example");
        let open = shell.read_with(cx, |shell, _| crate::capsule::surface(shell, width));
        assert_eq!(
            (open.rect.width, open.rect.y),
            (size::FIELD, space::CAPSULE_TOP)
        );
        cx.simulate_keystrokes("escape");
        assert!(shell.read_with(cx, |shell, _| shell.field().is_none()));
        assert!(host.acts.borrow().is_empty());
    }

    #[gpui::test]
    fn typing_ranks_and_arrows_and_enter_take_the_lifted_row(cx: &mut TestAppContext) {
        let (shell, _, host, cx) = top(cx, snapshot());
        shell.update(cx, |shell, cx| shell.open_field(Open::New, cx));
        cx.run_until_parked();
        cx.simulate_input("mail");
        assert_eq!(query(&shell, cx), "mail");
        let rows = shell.read_with(cx, |shell, _| {
            shell
                .field()
                .map(|field| field.rows().to_vec())
                .unwrap_or_default()
        });
        assert_eq!(rows[0].kind, field::Kind::Tab { id: 2, kept: false });
        cx.simulate_keystrokes("backspace");
        assert_eq!(query(&shell, cx), "mai");
        cx.simulate_keystrokes("down up enter");
        assert_eq!(*host.selected.borrow(), [2]);
        assert!(shell.read_with(cx, |shell, _| shell.field().is_none()));
        shell.update(cx, |shell, cx| shell.open_field(Open::New, cx));
        cx.run_until_parked();
        cx.simulate_input("rust");
        cx.simulate_keystrokes("up enter");
        assert_eq!(
            host.acts.borrow().last(),
            Some(&Act::Field(field::Action::Search("rust".into())))
        );
    }

    #[gpui::test]
    fn cmd_f_finds_steps_and_escape_stops(cx: &mut TestAppContext) {
        let (shell, _, host, cx) = top(cx, snapshot());
        shell.update(cx, |shell, cx| shell.open_field(Open::Find, cx));
        cx.run_until_parked();
        cx.simulate_input("doc");
        let find = |query: &str, step| {
            Act::Field(field::Action::Find {
                query: query.into(),
                step,
            })
        };
        assert_eq!(
            host.acts.borrow().last(),
            Some(&find("doc", field::Step::Fresh))
        );
        shell.update(cx, |shell, cx| shell.set_matches(1, 3, cx));
        cx.simulate_keystrokes("enter shift-enter cmd-g");
        let acts = host.acts.borrow().clone();
        assert_eq!(
            acts[acts.len() - 3..],
            [
                find("doc", field::Step::Next),
                find("doc", field::Step::Previous),
                find("doc", field::Step::Next)
            ]
        );
        cx.simulate_keystrokes("escape");
        assert_eq!(
            host.acts.borrow().last(),
            Some(&Act::Field(field::Action::StopFind))
        );
        assert!(shell.read_with(cx, |shell, _| shell.field().is_none()));
    }

    #[gpui::test]
    fn ime_text_composes_in_the_field_before_it_commits(cx: &mut TestAppContext) {
        use gpui::EntityInputHandler;
        let (shell, top, _, cx) = top(cx, snapshot());
        shell.update(cx, |shell, cx| shell.open_field(Open::New, cx));
        cx.run_until_parked();
        top.update_in(cx, |top, window, cx| {
            top.replace_and_mark_text_in_range(None, "とう", None, window, cx);
            assert_eq!(top.marked_text_range(window, cx), Some(0..2));
            top.replace_text_in_range(None, "東", window, cx);
            assert_eq!(top.marked_text_range(window, cx), None);
        });
        assert_eq!(query(&shell, cx), "東");
    }

    #[gpui::test]
    fn site_controls_tell_the_host_and_reset_their_reverse_state(cx: &mut TestAppContext) {
        let (shell, _, host, cx) = top(cx, snapshot());
        shell.update(cx, |shell, cx| {
            shell.set_site(
                Site {
                    grants: vec![(
                        site_controls::Permission::Camera,
                        site_controls::Grant::Allowed,
                    )],
                    ..Default::default()
                },
                cx,
            );
            shell.open_field(Open::Location, cx);
            shell.site_change(Change::Shield(false), cx);
            shell.site_change(
                Change::Grant(site_controls::Permission::Camera, site_controls::Grant::Ask),
                cx,
            );
            shell.site_change(Change::ClearData, cx);
        });
        cx.run_until_parked();
        assert_eq!(
            *host.acts.borrow(),
            [
                Act::Site(Change::Shield(false)),
                Act::Site(Change::Grant(
                    site_controls::Permission::Camera,
                    site_controls::Grant::Ask
                )),
            ],
            "clearing data waits for its second click"
        );
        shell.update(cx, |shell, cx| shell.site_change(Change::ClearData, cx));
        assert_eq!(
            host.acts.borrow().last(),
            Some(&Act::Site(Change::ClearData))
        );
    }
}
