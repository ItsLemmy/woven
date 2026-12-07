use gpui::{
    AnyElement, App, Div, ElementId, IntoElement, ParentElement, RenderOnce, Role, Stateful,
    Styled, Window, div,
};

use crate::foundation::a11y::node;
use crate::foundation::styling::Styling;
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AspectRatioSnapshot {
    pub ratio: f32,
}

#[derive(IntoElement)]
pub struct AspectRatio {
    id: ElementId,
    ratio: f32,
    children: Vec<AnyElement>,
    styling: Styling<AspectRatioSnapshot, ()>,
}

impl_primitive!(AspectRatio {
    snapshot: AspectRatioSnapshot,
    part: ()
});

impl AspectRatio {
    pub fn new(id: impl Into<ElementId>, ratio: f32) -> Self {
        Self {
            id: id.into(),
            ratio: if ratio.is_finite() && ratio > 0. {
                ratio
            } else {
                1.
            },
            children: Vec::new(),
            styling: Styling::new(),
        }
    }
}

impl ParentElement for AspectRatio {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

fn themed(el: Stateful<Div>, _: &AspectRatioSnapshot, theme: &Theme) -> Stateful<Div> {
    el.w_full().overflow_hidden().rounded(theme.radius.md)
}

impl RenderOnce for AspectRatio {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let snap = AspectRatioSnapshot { ratio: self.ratio };
        let fill = div().absolute().inset_0().children(self.children);
        let root = node(self.id, Role::GenericContainer)
            .flex_none()
            .child(fill);
        self.styling
            .root(root, &snap, themed, window, cx)
            .aspect_ratio(self.ratio)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{TestAppContext, px};

    use super::*;
    use crate::foundation::styling::Primitive;
    use crate::test_support::{harness, mark, redraw};

    #[gpui::test]
    fn the_height_follows_the_width_at_the_given_ratio(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            div()
                .w(px(320.))
                .flex()
                .flex_col()
                .child(AspectRatio::new("wide", 16. / 9.))
                .child(AspectRatio::new("photo", 4. / 3.).w(px(120.)))
                .child(AspectRatio::new("square", 1.).w(px(50.)))
        });
        assert_eq!(mark("wide").bounds.size.height, px(180.));
        assert_eq!(mark("photo").bounds.size.height, px(90.));
        assert_eq!(mark("square").bounds.size.height, px(50.));
    }

    #[gpui::test]
    fn children_fill_the_box_and_a_bad_ratio_falls_back_to_square(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            div().w(px(80.)).child(
                AspectRatio::new("bad", f32::NAN)
                    .unstyled()
                    .child(node("inside", Role::Image).size_full()),
            )
        });
        assert_eq!(mark("bad").bounds.size.height, px(80.));
        assert_eq!(mark("inside").bounds.size, mark("bad").bounds.size);
        assert_eq!(mark("bad").label, "GenericContainer");
    }

    #[gpui::test]
    fn a_portrait_ratio_makes_the_box_taller_than_it_is_wide(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            div().w(px(90.)).child(AspectRatio::new("tall", 9. / 16.))
        });
        assert_eq!(mark("tall").bounds.size.width, px(90.));
        assert_eq!(mark("tall").bounds.size.height, px(160.));
    }

    #[gpui::test]
    fn the_height_tracks_its_parent_when_the_width_changes(cx: &mut TestAppContext) {
        let width = Rc::new(Cell::new(200.));
        let read = width.clone();
        let cx = harness(cx, move |_, _| {
            div().w(px(read.get())).child(AspectRatio::new("video", 2.))
        });
        assert_eq!(mark("video").bounds.size.height, px(100.));
        width.set(300.);
        redraw(cx);
        assert_eq!(mark("video").bounds.size.height, px(150.));
    }
}
