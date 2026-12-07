use gpui::{App, Div, ElementId, IntoElement, RenderOnce, Role, Stateful, Styled, Window};

use crate::foundation::a11y::{node, orientation};
use crate::foundation::styling::Styling;
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeparatorSnapshot {
    pub vertical: bool,
    pub decorative: bool,
}

#[derive(IntoElement)]
pub struct Separator {
    id: ElementId,
    vertical: bool,
    decorative: bool,
    styling: Styling<SeparatorSnapshot, ()>,
}

impl_primitive!(Separator {
    snapshot: SeparatorSnapshot,
    part: ()
});

impl Separator {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            vertical: false,
            decorative: false,
            styling: Styling::new(),
        }
    }

    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    pub fn decorative(mut self, decorative: bool) -> Self {
        self.decorative = decorative;
        self
    }
}

fn themed(el: Stateful<Div>, snap: &SeparatorSnapshot, theme: &Theme) -> Stateful<Div> {
    let el = el.flex_none().bg(theme.color.border);
    match snap.vertical {
        true => el.w(theme.size.hairline).h_full(),
        false => el.h(theme.size.hairline).w_full(),
    }
}

impl RenderOnce for Separator {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let snap = SeparatorSnapshot {
            vertical: self.vertical,
            decorative: self.decorative,
        };
        let el = match self.decorative {
            true => node(self.id, Role::GenericContainer),
            false => orientation(node(self.id, Role::Splitter), self.vertical),
        };
        self.styling.root(el, &snap, themed, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{ParentElement, TestAppContext, div, px};

    use super::*;
    use crate::foundation::styling::Primitive;
    use crate::test_support::{harness, mark};

    #[gpui::test]
    fn a_semantic_separator_is_a_hairline_splitter_across_its_parent(cx: &mut TestAppContext) {
        harness(cx, |_, _| div().w(px(200.)).child(Separator::new("rule")));
        let rule = mark("rule");
        assert_eq!(rule.label, "Splitter");
        assert_eq!(rule.bounds.size.height, px(1.));
        assert_eq!(rule.bounds.size.width, px(200.));
    }

    #[gpui::test]
    fn a_vertical_separator_fills_its_row_height(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            div()
                .flex()
                .h(px(40.))
                .child(Separator::new("bar").vertical(true))
        });
        let bar = mark("bar");
        assert_eq!(bar.bounds.size.width, px(1.));
        assert_eq!(bar.bounds.size.height, px(40.));
    }

    #[gpui::test]
    fn a_decorative_separator_drops_its_splitter_role(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            div()
                .w(px(50.))
                .child(Separator::new("line").decorative(true))
        });
        assert_eq!(mark("line").label, "GenericContainer");
    }

    #[gpui::test]
    fn an_unstyled_separator_keeps_its_role_and_takes_caller_styles(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            div()
                .w(px(50.))
                .child(Separator::new("custom").unstyled().h(px(3.)).w(px(20.)))
        });
        let custom = mark("custom");
        assert_eq!(custom.label, "Splitter");
        assert_eq!(custom.bounds.size.height, px(3.));
        assert_eq!(custom.bounds.size.width, px(20.));
    }
}
