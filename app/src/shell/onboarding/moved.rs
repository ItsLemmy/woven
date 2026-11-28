//! The move's Welcome (#4510): what the update kept, as a chip for each thing there is of it (MV3).

use gpui::{Context, IntoElement, ParentElement, Styled, div, px};

use super::Shell;
use super::card::Inks;
use crate::tokens::shell::onboarding::card as t;

/// What the profile ilo last opened still has.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Kept {
    pub spaces: usize,
    pub pinned: usize,
    pub extensions: usize,
    pub history: bool,
    pub sync: bool,
}

/// A chip for each thing kept, in MV3's order. One at 0 is left out.
pub(super) fn chips(kept: Kept) -> Vec<String> {
    let count = |count: usize, one: &str, many: &str| match count {
        0 => None,
        1 => Some(format!("1 {one}")),
        count => Some(format!("{count} {many}")),
    };
    [
        count(kept.spaces, "Space", "Spaces"),
        count(kept.pinned, "pinned tab", "pinned tabs"),
        count(kept.extensions, "extension", "extensions"),
        kept.history.then(|| "History".to_string()),
        kept.sync.then(|| "Sync".to_string()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

impl Shell {
    /// What the user's own Spaces, extensions and account have. An agent's Space is its own, and
    /// the browser's ad blocker isn't one the user added. The core keeps no bare count of the
    /// history, which stays in the profile the move kept, so it's always there.
    pub(super) fn kept(&self, cx: &gpui::App) -> Kept {
        let own = || (self.spaces.iter()).filter(|space| space.agent.is_empty());
        let extensions: std::collections::HashSet<&str> = (self.extensions.values().flatten())
            .filter(|extension| extension.removable)
            .map(|extension| extension.id.as_ref())
            .collect();
        Kept {
            spaces: own().count(),
            pinned: own()
                .map(|space| {
                    (space.pinned.iter())
                        .filter(|&&row| !space.is_folder(row))
                        .count()
                })
                .sum(),
            extensions: extensions.len(),
            history: true,
            sync: cx
                .try_global::<crate::account::Synced>()
                .is_some_and(|synced| synced.0.status == crate::account::Status::On),
        }
    }

    /// The Welcome's chips, in a row that wraps.
    pub(super) fn moved_chips(&self, inks: Inks, cx: &mut Context<Self>) -> gpui::AnyElement {
        let [height, radius, inset, size] = t::SMALL_BUTTON;
        div()
            .flex()
            .flex_wrap()
            .gap(px(t::FOOT_GAP / 2.))
            .children(chips(self.kept(cx)).into_iter().map(|words| {
                div()
                    .h(px(height))
                    .px(px(inset))
                    .flex()
                    .items_center()
                    .rounded(px(radius))
                    .bg(inks.group())
                    .text_size(px(size))
                    .text_color(inks.text_2())
                    .child(words)
            }))
            .into_any_element()
    }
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
}
