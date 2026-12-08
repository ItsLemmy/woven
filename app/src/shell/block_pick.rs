use gpui::{Context, FontWeight, div, prelude::*, px, svg};

use super::{
    NAV_RADIUS, Shell, TITLE, URL_FIELD,
    permission::{BESIDE_CLOSE, BUTTONS_TOP, Look, card_button_as, card_close, card_listener},
};
use crate::ad_block::picked;
use crate::boosts;
use crate::palette::{STATE_HOVERED, STATE_PRESSED};
use crate::tokens::shell::boost::{LIST_TOP, PUT_BACK_GLYPH, ROW_GAP};
use crate::tokens::shell::permission::{BUTTON_GAP, DETAIL};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Pick {
    tab: u64,
    profile: u64,
    site: String,
    candidates: Vec<String>,
    chosen: usize,
}

impl Shell {
    pub(super) fn block_pick_site(&self, tab: u64) -> Option<(u64, String)> {
        let agents = !self.browser.space_agent(self.space).is_empty();
        let offered = self.browser.picks_ad_filters();
        if tab == 0 || self.private || agents || !offered || self.page(tab).system_engine {
            return None;
        }
        let profile = self.shown_space()?.profile;
        Some((profile, boosts::site_of(&self.url(tab))?))
    }

    pub fn block_picking(&self, tab: u64) -> bool {
        self.block_pick.as_ref().is_some_and(|pick| pick.tab == tab)
    }

    pub(super) fn start_block_pick(&mut self, tab: u64, cx: &mut Context<Self>) {
        let Some((profile, site)) = self.block_pick_site(tab) else {
            return;
        };
        self.end_block_pick(cx);
        self.close_boost_card(cx);
        self.stop_zap(cx);
        self.stop_arrange(cx);
        log!("browser: block picker {tab} on");
        self.block_pick = Some(Pick {
            tab,
            profile,
            site,
            candidates: Vec::new(),
            chosen: 0,
        });
        self.browser.zap(tab, true, cx);
        cx.notify();
    }

    pub(super) fn block_picked(
        &mut self,
        tab: u64,
        selector: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let Some(pick) = self.block_pick.as_mut().filter(|pick| pick.tab == tab) else {
            return;
        };
        let candidates = selector.map(picked::candidates).unwrap_or_default();
        if !pick.candidates.is_empty() || candidates.is_empty() {
            return;
        }
        log!("browser: block picker {tab} offers {}", candidates.len());
        pick.chosen = candidates.len() - 1;
        pick.candidates = candidates;
        self.browser.zap(tab, false, cx);
        cx.notify();
    }

    pub(super) fn block_zap_ended(&mut self, tab: u64, cx: &mut Context<Self>) {
        let pointing = (self.block_pick.as_ref())
            .is_some_and(|pick| pick.tab == tab && pick.candidates.is_empty());
        if pointing {
            self.block_pick = None;
            log!("browser: block picker {tab} ended");
            cx.notify();
        }
    }

    pub(super) fn choose_block(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(pick) = (self.block_pick.as_mut()).filter(|pick| at < pick.candidates.len()) {
            pick.chosen = at;
            cx.notify();
        }
    }

    pub(super) fn block_chosen(&mut self, cx: &mut Context<Self>) {
        let Some(pick) = self.block_pick.take() else {
            return;
        };
        let Some(selector) = pick.candidates.get(pick.chosen) else {
            self.block_pick = Some(pick);
            return;
        };
        log!("browser: block picker {} added a filter", pick.tab);
        self.browser
            .add_ad_filter(pick.profile, &pick.site, selector, cx);
        cx.notify();
    }

    pub fn end_block_pick(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(pick) = self.block_pick.take() else {
            return false;
        };
        if pick.candidates.is_empty() {
            self.browser.zap(pick.tab, false, cx);
        }
        log!("browser: block picker {} off", pick.tab);
        cx.notify();
        true
    }

    pub(super) fn block_card(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let tab = self.field_tab();
        let Some(pick) = self.block_pick.as_ref().filter(|pick| pick.tab == tab) else {
            self.block_card_drawn.set(None);
            return None;
        };
        let palette = &self.palette;
        let cancel = card_button_as(palette, "block-cancel", "Cancel", Look::Quiet)
            .debug_selector(|| "block-cancel".into())
            .on_click(cx.listener(|shell, _, _, cx| _ = shell.end_block_pick(cx)));
        let (title, detail) = match pick.candidates.is_empty() {
            true => (
                "Click what to block".to_string(),
                format!(
                    "A filter for {} goes in My filters. Esc to cancel.",
                    pick.site
                ),
            ),
            false => (
                format!("Block on {}", pick.site),
                "Broadest first. The filter hides everything it matches on this site.".into(),
            ),
        };
        let small = px(crate::tokens::text::SMALL);
        let rows = pick.candidates.iter().enumerate().map(|(at, selector)| {
            let chosen = at == pick.chosen;
            div()
                .id(("block-choice", at))
                .debug_selector(move || format!("block-choice-{at}"))
                .flex()
                .items_center()
                .gap(px(ROW_GAP))
                .px(px(BUTTON_GAP))
                .py(px(BUTTON_GAP / 2.))
                .rounded(px(NAV_RADIUS))
                .when(chosen, |row| row.bg(palette.plate(URL_FIELD)))
                .hover(|style| style.bg(palette.state(URL_FIELD, STATE_HOVERED)))
                .active(|style| style.bg(palette.state(URL_FIELD, STATE_PRESSED)))
                .child(
                    div()
                        .flex_none()
                        .size(px(PUT_BACK_GLYPH))
                        .when(chosen, |mark| {
                            mark.child(
                                svg()
                                    .path("icons/check.svg")
                                    .size(px(PUT_BACK_GLYPH))
                                    .text_color(palette.text(TITLE)),
                            )
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(small)
                        .text_color(palette.text(TITLE))
                        .child(selector.clone()),
                )
                .on_click(cx.listener(move |shell, _, _, cx| shell.choose_block(at, cx)))
        });
        let buttons: Vec<gpui::AnyElement> = match pick.candidates.is_empty() {
            true => vec![cancel.col_span_full().into_any_element()],
            false => vec![
                cancel.into_any_element(),
                card_button_as(palette, "block-add", "Block", Look::Primary)
                    .debug_selector(|| "block-add".into())
                    .on_click(cx.listener(|shell, _, _, cx| shell.block_chosen(cx)))
                    .into_any_element(),
            ],
        };
        let close = card_close(palette, "block-close")
            .on_click(cx.listener(|shell, _, _, cx| _ = shell.end_block_pick(cx)));
        let listener = card_listener("block card", &self.block_card_drawn, tab);
        Some(
            self.plate("block-card")
                .children(listener)
                .child(
                    div()
                        .pr(px(BESIDE_CLOSE))
                        .text_color(palette.text(TITLE))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(div().text_color(palette.on_overlay(DETAIL)).child(detail))
                .when(!pick.candidates.is_empty(), |card| {
                    card.child(div().mt(px(LIST_TOP)).flex().flex_col().children(rows))
                })
                .child(
                    div()
                        .mt(px(BUTTONS_TOP))
                        .grid()
                        .grid_cols(2)
                        .gap(px(BUTTON_GAP))
                        .children(buttons),
                )
                .child(close),
        )
    }
}

#[cfg(test)]
mod tests;
