//! The move's Welcome (#4510): its words and what the update kept, as a chip for each thing there
//! is of it (MV3), beside the user's own sidebar, drawn by the sidebar's parts. Their Spaces,
//! favourites and pinned tabs arrive into it one after another, each chip coming up as its part
//! does, then the knot ties them off and the picture holds; the next pass builds again over it,
//! so the plane is never empty. With Reduce Motion it's the finished sidebar, still.

use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, SharedString, Styled, div, px, svg,
};

use super::super::SECONDARY;
use super::super::favorites::{tile_fill, tile_places_in};
use super::super::sidebar_piece::{piece_field, piece_name, piece_row};
use super::card::{self, Inks};
use super::{Shell, Step, cubic_bezier};
use crate::elevation::Level;
use crate::tokens::shell::onboarding::card as t;
use crate::tokens::shell::{
    BLOCK_TOP, FAVICON_DRAWN, FOLDER_INDENT, HAIRLINE, PLATE_INSET, SIDEBAR_WIDTH, TILE_HEIGHT,
    TILE_RADIUS,
};

/// What the profile ilo last opened still has.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Kept {
    pub spaces: usize,
    pub pinned: usize,
    pub extensions: usize,
    pub history: bool,
    pub sync: bool,
}

/// What a chip counts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Chip {
    Spaces,
    Pinned,
    Extensions,
    History,
    Sync,
}

/// A chip for each thing kept, in MV3's order, with what it counts. One at 0 is left out.
pub(super) fn kinds(kept: Kept) -> Vec<(Chip, String)> {
    let count = |chip: Chip, count: usize, one: &str, many: &str| match count {
        0 => None,
        1 => Some((chip, format!("1 {one}"))),
        count => Some((chip, format!("{count} {many}"))),
    };
    [
        count(Chip::Spaces, kept.spaces, "Space", "Spaces"),
        count(Chip::Pinned, kept.pinned, "pinned tab", "pinned tabs"),
        count(Chip::Extensions, kept.extensions, "extension", "extensions"),
        kept.history.then(|| (Chip::History, "History".to_string())),
        kept.sync.then(|| (Chip::Sync, "Sync".to_string())),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The chips' words.
pub(super) fn chips(kept: Kept) -> Vec<String> {
    kinds(kept).into_iter().map(|(_, words)| words).collect()
}

/// A part of the picture, as it arrives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Part {
    /// A Space's window.
    Space(u64),
    /// A favourite's tile.
    Favorite(u64),
    /// A pinned row of the Space in front: a tab or a folder.
    Pinned(u64),
    /// One of its Today tabs.
    Today(u64),
}

/// The picture of the user's sidebar: the Space in front, the Spaces behind it nearest first, and
/// every part in the order it arrives.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Picture {
    pub front: u64,
    pub behind: Vec<u64>,
    pub parts: Vec<Part>,
}

/// The picture `at` seconds into its loop: how far each part has arrived, how far the knot is
/// tied, how much of this pass shows, and how strongly the finished picture shows under it.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Frame {
    pub parts: Vec<f32>,
    pub knot: f32,
    pub shown: f32,
    /// The finished picture under the pass: `moved-ghost` while it plays, so the plane is never
    /// empty, and none when it's still, as the pass is the finished picture then.
    pub under: f32,
}

/// The large surfaces' curve each part arrives on.
fn ease(x: f32) -> f32 {
    let [x1, y1, x2, y2] = t::MOVED_EASE;
    along([x1, y1, x2, y2], x)
}

/// The cord's curve, DRAW, as the knot ties.
fn draw(x: f32) -> f32 {
    along(t::DRAW, x)
}

/// Where `curve` is at `x`, exactly 0 before it and 1 after, as a part not yet started or all in
/// is.
fn along([x1, y1, x2, y2]: [f32; 4], x: f32) -> f32 {
    match x {
        x if x <= 0. => 0.,
        x if x >= 1. => 1.,
        x => cubic_bezier(x1, y1, x2, y2, x),
    }
}

impl Picture {
    /// When part `index` starts to arrive.
    fn start(index: usize) -> f32 {
        let [_, stagger, _] = t::MOVED_ARRIVE;
        index as f32 * stagger
    }

    /// When the knot starts to tie: once the last part is in.
    fn tie_at(&self) -> f32 {
        let [arrive, _, _] = t::MOVED_ARRIVE;
        Self::start(self.parts.len().saturating_sub(1)) + arrive
    }

    /// One pass of the loop: the parts, the knot, the hold and the fade into the picture under.
    pub(super) fn pass(&self) -> f32 {
        let [tie, hold, out] = t::MOVED_LOOP;
        self.tie_at() + tie + hold + out
    }

    /// The picture `at` seconds after it started, or finished and still, with Reduce Motion.
    pub(super) fn frame(&self, at: Option<f32>) -> Frame {
        let Some(at) = at else {
            return Frame {
                parts: vec![1.; self.parts.len()],
                knot: 1.,
                shown: 1.,
                under: 0.,
            };
        };
        let [arrive, _, _] = t::MOVED_ARRIVE;
        let [tie, hold, out] = t::MOVED_LOOP;
        let at = at.max(0.) % self.pass();
        let tie_at = self.tie_at();
        Frame {
            parts: (0..self.parts.len())
                .map(|index| ease((at - Self::start(index)) / arrive))
                .collect(),
            knot: draw((at - tie_at) / tie),
            shown: 1. - ((at - tie_at - tie - hold) / out).clamp(0., 1.),
            under: t::MOVED_GHOST,
        }
    }

    /// How far `chip` has come up `at` seconds after the picture started: with its part's first
    /// arrival, or the knot for what the sidebar doesn't show; lit for good after the first pass.
    pub(super) fn lit(&self, chip: Chip, at: Option<f32>) -> f32 {
        let Some(at) = at.filter(|&at| at < self.pass()) else {
            return 1.;
        };
        let first = |of: fn(&Part) -> bool| self.parts.iter().position(of).map(Self::start);
        let start = match chip {
            Chip::Spaces => first(|part| matches!(part, Part::Space(_))),
            Chip::Pinned => first(|part| matches!(part, Part::Pinned(_))),
            _ => None,
        };
        let [arrive, _, _] = t::MOVED_ARRIVE;
        ease((at - start.unwrap_or(self.tie_at())) / arrive)
    }
}

/// What the picture and its chips last drew, for a test to read them arrive.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Drawn {
    /// Each Space's window, back to front, and how far it has arrived.
    pub spaces: Vec<(u64, f32)>,
    /// The favourites' tiles and how far each has arrived.
    pub tiles: Vec<(u64, f32)>,
    /// The pinned folders' names.
    pub folders: Vec<SharedString>,
    /// The front Space's tab rows, pinned then Today's, and how far each has arrived.
    pub rows: Vec<(SharedString, f32)>,
    /// How many of those rows are pinned tabs.
    pub pinned: usize,
    pub knot: f32,
    pub shown: f32,
    /// The finished picture's strength under the pass.
    pub under: f32,
    /// Each chip and how far it has come up.
    pub chips: Vec<(String, f32)>,
}

#[cfg(test)]
thread_local! {
    pub(super) static DRAWN: std::cell::RefCell<Drawn> = std::cell::RefCell::default();
}

/// Writes what the pass draws, for a test; the picture under it is the same, finished.
#[cfg(test)]
fn drawn(record: bool, write: impl FnOnce(&mut Drawn)) {
    if record {
        DRAWN.with_borrow_mut(write)
    }
}

#[cfg(not(test))]
fn drawn(_: bool, _: impl FnOnce(&mut Drawn)) {}

impl Shell {
    /// What the user's own Spaces, extensions and account have. An agent's Space is its own, and
    /// the browser's ad blocker isn't one the user added. The core keeps no bare count of the
    /// history, which stays in the profile the move kept, so it's always there.
    pub(super) fn kept(&self, cx: &App) -> Kept {
        let extensions: std::collections::HashSet<&str> = (self.extensions.values().flatten())
            .filter(|extension| extension.removable)
            .map(|extension| extension.id.as_ref())
            .collect();
        Kept {
            spaces: self.own_spaces().count(),
            pinned: self
                .own_spaces()
                .map(|space| own_pinned(space).count())
                .sum(),
            extensions: extensions.len(),
            history: true,
            sync: cx
                .try_global::<crate::account::Synced>()
                .is_some_and(|synced| synced.0.status == crate::account::Status::On),
        }
    }

    /// The user's own Spaces, not an agent's.
    fn own_spaces(&self) -> impl Iterator<Item = &super::super::Space> {
        (self.spaces.iter()).filter(|space| space.agent.is_empty())
    }

    /// The picture of the user's sidebar: in front their first Space with pinned tabs, or their
    /// first, and the others behind it, as many as there's room for; in it the favourites, the
    /// pinned rows as the sidebar lists them, folders and all, and Today's.
    pub(super) fn moved_picture_parts(&self) -> Option<Picture> {
        let [sheets, _] = t::MOVED_SHEETS;
        let [favorites, pinned, today] = t::MOVED_ROWS;
        let front = (self
            .own_spaces()
            .find(|space| own_pinned(space).next().is_some()))
        .or_else(|| self.own_spaces().next())?;
        let behind: Vec<u64> = (self.own_spaces())
            .filter(|space| space.id != front.id)
            .map(|space| space.id)
            .take((sheets as usize).saturating_sub(1))
            .collect();
        let (rows, todays) = front.rows();
        let parts = (behind.iter().rev().map(|&space| Part::Space(space)))
            .chain([Part::Space(front.id)])
            .chain(
                (self.favorites.iter().copied())
                    .take(favorites as usize)
                    .map(Part::Favorite),
            )
            .chain(rows.into_iter().take(pinned as usize).map(Part::Pinned))
            .chain(todays.into_iter().take(today as usize).map(Part::Today))
            .collect();
        Some(Picture {
            front: front.id,
            behind,
            parts,
        })
    }

    /// The picture's seconds since it started, from the step's content coming; None with Reduce
    /// Motion, as it's still.
    fn moved_at(&self, cx: &App) -> Option<f32> {
        let onboarding = self.onboarding.as_ref()?;
        (!crate::motion::still(cx))
            .then(|| (onboarding.secs_since(onboarding.since) - t::STEP_FADE).max(0.))
    }

    /// The Welcome's column, centred down the card beside the picture: the title, its line and
    /// the chips, in a row that wraps, each coming up as its part of the picture arrives.
    pub(super) fn moved_column(
        &self,
        (title, line): (SharedString, SharedString),
        inks: Inks,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let [_, heading_top, size, height] = t::HEADING;
        let [gap, line_size, line_height] = t::LINE;
        // The chips keep the gap under the line that a step's controls keep under its heading.
        let chips_gap = t::BODY_TOP - (heading_top + height + gap + line_height);
        let [chip_height, radius, inset, chip_size] = t::SMALL_BUTTON;
        let picture = self.moved_picture_parts();
        let at = self.moved_at(cx);
        let chips: Vec<(String, f32)> = (kinds(self.kept(cx)).into_iter())
            .map(|(chip, words)| {
                let lit = picture.as_ref().map_or(1., |picture| picture.lit(chip, at));
                (words, lit)
            })
            .collect();
        #[cfg(test)]
        DRAWN.with_borrow_mut(|drawn| drawn.chips = chips.clone());
        let words = div()
            .relative()
            .flex()
            .flex_col()
            .children(self.place(Step::Moved, "words"))
            .child(card::heading_text(title, size, height, cx).text_color(inks.text(1.)))
            .child(
                div()
                    .mt(px(gap))
                    .text_size(px(line_size))
                    .line_height(px(line_height))
                    .text_color(inks.text_2())
                    .child(line),
            )
            .child(
                div()
                    .mt(px(chips_gap))
                    .flex()
                    .flex_wrap()
                    .gap(px(t::FOOT_GAP / 2.))
                    .children(chips.into_iter().map(|(words, lit)| {
                        div()
                            .h(px(chip_height))
                            .px(px(inset))
                            .flex()
                            .items_center()
                            .rounded(px(radius))
                            .bg(inks.group())
                            .text_size(px(chip_size))
                            .text_color(inks.text_2())
                            .opacity(t::BRING_OFF + (1. - t::BRING_OFF) * lit)
                            .child(words)
                    })),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .child(words)
            .into_any_element()
    }

    /// The picture in the plane: this pass over the finished picture held under it, so the plane
    /// never empties between passes.
    pub(super) fn moved_picture(&self, cx: &App) -> Option<gpui::Div> {
        let picture = self.moved_picture_parts()?;
        let frame = picture.frame(self.moved_at(cx));
        #[cfg(test)]
        DRAWN.with_borrow_mut(|drawn| {
            *drawn = Drawn {
                chips: std::mem::take(&mut drawn.chips),
                knot: frame.knot,
                shown: frame.shown,
                under: frame.under,
                ..Drawn::default()
            }
        });
        let finished = vec![1.; picture.parts.len()];
        let under = (frame.under > 0.)
            .then(|| (self.moved_layer(&picture, &finished, 1., false)).opacity(frame.under));
        let pass =
            (self.moved_layer(&picture, &frame.parts, frame.knot, true)).opacity(frame.shown);
        Some(
            div()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .rounded(px(t::PLANE_RADIUS))
                .children(under)
                .child(pass),
        )
    }

    /// The user's sidebar with each part `arrived` as far as it has: the Spaces behind as sheets
    /// of their own colours, and in front the first's sidebar as the sidebar draws it, on the
    /// plane's ground: the favourites, the pinned rows and folders, and Today's; then the knot,
    /// tied `knot` of the way, in the page's middle. `record` writes it down for a test.
    fn moved_layer(
        &self,
        picture: &Picture,
        arrived: &[f32],
        knot: f32,
        record: bool,
    ) -> gpui::Div {
        let [_, _, rise] = t::MOVED_ARRIVE;
        let [_, step] = t::MOVED_SHEETS;
        let [inset, _, _] = t::SPACE_PIECE;
        let arrived = |part: Part| {
            (picture.parts.iter().position(|&each| each == part)).map_or(1., |at| arrived[at])
        };
        let risen = |shown: f32| rise * (1. - shown);
        let Some(front) = self.spaces.iter().find(|space| space.id == picture.front) else {
            return div();
        };
        let palette = self.palette_of(front.id);
        // A row arrives rising into its place in the list as it fades in, a folder's contents in
        // by the folder's indent, as the sidebar draws them.
        let row = |part: Part| {
            let (Part::Pinned(row) | Part::Today(row)) = part else {
                return None;
            };
            let shown = arrived(part);
            let drawn_row = match front.folders.folders.get(&row) {
                Some((name, open)) => {
                    drawn(record, |drawn| drawn.folders.push(name.clone()));
                    let glyph = svg()
                        .path(super::super::swap::folder_glyph(*open, false))
                        .size(px(FAVICON_DRAWN))
                        .flex_none()
                        .text_color(palette.text(SECONDARY));
                    piece_row(&palette, glyph, name.clone(), false, None::<gpui::Div>)
                }
                None => {
                    let label = self.title(row);
                    drawn(record, |drawn| {
                        drawn.rows.push((label.clone(), shown));
                        drawn.pinned += usize::from(matches!(part, Part::Pinned(_)));
                    });
                    piece_row(
                        &palette,
                        self.tab_icon_in(&palette, row),
                        label,
                        row == front.shown,
                        None::<gpui::Div>,
                    )
                }
            };
            Some(
                drawn_row
                    .pl(px(PLATE_INSET + front.depth(row) as f32 * FOLDER_INDENT))
                    .relative()
                    .top(px(risen(shown)))
                    .opacity(shown)
                    .into_any_element(),
            )
        };
        let host: Option<SharedString> = (self.tabs.get(&front.shown))
            .and_then(|tab| url::Url::parse(&tab.page.url).ok())
            .and_then(|url| {
                url.host_str()
                    .map(|host| host.trim_start_matches("www.").to_string().into())
            });
        let mut list = vec![piece_field(&palette, host).into_any_element()];
        let favorites: Vec<u64> = (picture.parts.iter())
            .filter_map(|part| match part {
                Part::Favorite(tab) => Some(*tab),
                _ => None,
            })
            .collect();
        if !favorites.is_empty() {
            let places = tile_places_in(SIDEBAR_WIDTH, favorites.len());
            let height = places.last().map_or(0., |place| place[1] + TILE_HEIGHT);
            let tiles = favorites
                .iter()
                .zip(places)
                .map(|(&tab, [left, top, width])| {
                    let shown = arrived(Part::Favorite(tab));
                    drawn(record, |drawn| drawn.tiles.push((tab, shown)));
                    div()
                        .absolute()
                        .left(px(left))
                        .top(px(top + risen(shown)))
                        .w(px(width))
                        .h(px(TILE_HEIGHT))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(TILE_RADIUS))
                        .border(px(HAIRLINE))
                        .border_color(Level::Resting.rim_in(&palette))
                        .bg(tile_fill(&palette, false, 0.))
                        .opacity(shown)
                        .child(self.tab_icon_in(&palette, tab))
                });
            list.push(
                div()
                    .relative()
                    .flex_none()
                    .mt(px(BLOCK_TOP))
                    .h(px(height))
                    .children(tiles)
                    .into_any_element(),
            );
        }
        list.push(piece_name(&palette, front.name.clone()).into_any_element());
        let parts = || picture.parts.iter().copied();
        list.extend(
            parts()
                .filter(|part| matches!(part, Part::Pinned(_)))
                .filter_map(&row),
        );
        list.push(self.piece_divider(&palette).into_any_element());
        list.extend(
            parts()
                .filter(|part| matches!(part, Part::Today(_)))
                .filter_map(&row),
        );
        // The knot in the middle of the page beside the sidebar.
        let [plane_width, plane_height] = [t::PLANE[2], t::PLANE[3]];
        let page = plane_width - inset - SIDEBAR_WIDTH;
        let size = t::MOVED_KNOT;
        let knot = card::at(
            SIDEBAR_WIDTH + (page - size) / 2.,
            (plane_height - inset - size) / 2.,
        )
        .child(card::knot(
            size,
            knot,
            palette.text(super::super::SECONDARY).into(),
        ));
        let shown = arrived(Part::Space(front.id));
        let window = (self.piece_window(front.id, front.name.clone(), list, inset))
            .top(px(inset + risen(shown)))
            .opacity(shown)
            .child(knot);
        // The Spaces behind, farthest first, each a step further up and left.
        let sheets: Vec<gpui::Div> = (picture.behind.iter().enumerate().rev())
            .map(|(at, &space)| {
                let shown = arrived(Part::Space(space));
                drawn(record, |drawn| drawn.spaces.push((space, shown)));
                let inset = inset - (at + 1) as f32 * step;
                (self.piece_sheet(space, inset))
                    .top(px(inset + risen(shown)))
                    .opacity(shown)
            })
            .collect();
        drawn(record, |drawn| drawn.spaces.push((front.id, shown)));
        // Over the sheets, the front window stands on its own ground.
        let backing = (self.piece_backing(front.id, inset))
            .top(px(inset + risen(shown)))
            .opacity(shown);
        (div().absolute().inset_0())
            .children(sheets)
            .child(backing)
            .child(window)
    }
}

impl Shell {
    /// Leaves one Space with no pinned tabs, as a profile with little in it, for the preview's
    /// almost empty move.
    pub fn onboarding_sparse(&mut self, cx: &mut Context<Self>) {
        self.spaces.truncate(1);
        if let Some(space) = self.spaces.first_mut() {
            space.pinned.clear();
        }
        cx.notify();
    }
}

/// A Space's pinned tabs, not its folders.
fn own_pinned(space: &super::super::Space) -> impl Iterator<Item = u64> + '_ {
    (space.pinned.iter().copied()).filter(|&row| !space.is_folder(row))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_chip_counts_what_was_kept_and_one_at_nothing_is_left_out() {
        let kept = Kept {
            spaces: 1,
            pinned: 3,
            extensions: 0,
            history: true,
            sync: false,
        };
        assert_eq!(chips(kept), ["1 Space", "3 pinned tabs", "History"]);
        let kept = Kept {
            spaces: 2,
            pinned: 1,
            extensions: 1,
            history: true,
            sync: true,
        };
        assert_eq!(
            chips(kept),
            ["2 Spaces", "1 pinned tab", "1 extension", "History", "Sync"]
        );
        assert!(chips(Kept::default()).is_empty());
    }

    /// The parts arrive one after another on the large surfaces' timing, then the knot ties, the
    /// picture holds and the pass fades into the picture under it, and the loop plays again.
    #[test]
    fn the_parts_arrive_in_turn_then_the_knot_ties_and_it_plays_again() {
        let [arrive, stagger, _] = t::MOVED_ARRIVE;
        let [tie, hold, out] = t::MOVED_LOOP;
        let picture = Picture {
            front: 1,
            behind: vec![2],
            parts: vec![
                Part::Space(2),
                Part::Space(1),
                Part::Pinned(10),
                Part::Today(11),
            ],
        };
        let at = |seconds: f32| picture.frame(Some(seconds));
        assert_eq!(at(0.).parts, [0., 0., 0., 0.]);
        let first_in = at(arrive);
        assert_eq!(first_in.parts[0], 1., "the first is in after its arrival");
        assert!(
            first_in.parts[1] > 0. && first_in.parts[1] < 1.,
            "the next is on its way"
        );
        assert_eq!(at(stagger * 3. + arrive).parts, [1.; 4], "all in");
        assert_eq!(
            at(stagger * 3. + arrive).knot,
            0.,
            "the knot ties after the last"
        );
        let tied = stagger * 3. + arrive + tie;
        assert_eq!(at(tied).knot, 1.);
        assert_eq!(at(tied + hold).shown, 1., "it holds");
        assert!(
            at(tied + hold + out * 0.99).shown < 0.02,
            "then the pass fades"
        );
        assert_eq!(picture.pass(), tied + hold + out);
        assert_eq!(at(picture.pass()).parts, [0.; 4], "and plays again");
        let still = picture.frame(None);
        assert_eq!(
            (still.parts, still.knot, still.shown, still.under),
            (vec![1.; 4], 1., 1., 0.),
            "still, the pass is the finished picture, alone"
        );
    }

    /// No frame of the loop leaves the plane empty: the finished picture is under every pass, so
    /// as one pass fades and the next starts from nothing, each part still shows.
    #[test]
    fn no_frame_of_the_loop_has_an_empty_picture() {
        let picture = Picture {
            front: 1,
            behind: vec![2],
            parts: vec![
                Part::Space(2),
                Part::Space(1),
                Part::Favorite(5),
                Part::Pinned(10),
                Part::Today(11),
            ],
        };
        let pass = picture.pass();
        let frames = 600;
        for index in 0..=frames {
            let at = 3. * pass * index as f32 / frames as f32;
            let frame = picture.frame(Some(at));
            for (part, arrived) in picture.parts.iter().zip(&frame.parts) {
                let seen = frame.under.max(arrived * frame.shown);
                assert!(seen >= t::MOVED_GHOST, "{part:?} at {at}: {frame:?}");
            }
        }
        // Each pass still starts from nothing over it, so the build is seen.
        assert_eq!(picture.frame(Some(pass)).parts, [0.; 5]);
    }

    /// The picture holds, finished, for the hold its token gives before the next pass.
    #[test]
    fn the_finished_picture_holds_before_the_next_pass() {
        let picture = Picture {
            front: 1,
            behind: Vec::new(),
            parts: vec![Part::Space(1), Part::Today(11)],
        };
        let [_, hold, _] = t::MOVED_LOOP;
        let tied = (0..1000)
            .map(|index| index as f32 / 100.)
            .find(|&at| picture.frame(Some(at)).knot == 1.)
            .unwrap();
        let fades = (0..2000)
            .map(|index| tied + index as f32 / 100.)
            .find(|&at| picture.frame(Some(at)).shown < 1.)
            .unwrap();
        assert!(((fades - tied) - hold).abs() <= 0.02, "{}", fades - tied);
        assert!(hold >= 5., "about 6 s, as the lead asked");
    }
}
