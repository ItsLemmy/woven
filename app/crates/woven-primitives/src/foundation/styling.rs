use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, Div, ElementId, Refineable, Stateful, StyleRefinement, Styled, Window};

use crate::foundation::collection::Key;
use crate::foundation::theme::Theme;

pub type PartFn<S> = Rc<dyn Fn(Stateful<Div>, &S, &mut Window, &mut App) -> Stateful<Div>>;

pub struct Styling<S, P> {
    themed: bool,
    root: StyleRefinement,
    parts: Vec<(Option<P>, PartFn<S>)>,
}

impl<S, P> Default for Styling<S, P> {
    fn default() -> Self {
        Self {
            themed: true,
            root: StyleRefinement::default(),
            parts: Vec::new(),
        }
    }
}

impl<S, P: Copy> Clone for Styling<S, P> {
    fn clone(&self) -> Self {
        Self {
            themed: self.themed,
            root: self.root.clone(),
            parts: self.parts.clone(),
        }
    }
}

impl<S, P: Copy + PartialEq> Styling<S, P> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn themed(&self) -> bool {
        self.themed
    }

    pub fn set_themed(&mut self, themed: bool) {
        self.themed = themed;
    }

    pub fn root_style(&mut self) -> &mut StyleRefinement {
        &mut self.root
    }

    pub fn push(&mut self, part: Option<P>, f: PartFn<S>) {
        self.parts.push((part, f));
    }

    pub fn apply(
        &self,
        part: Option<P>,
        el: Stateful<Div>,
        snap: &S,
        recipe: impl FnOnce(Stateful<Div>, &S, &Theme) -> Stateful<Div>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let mut el = if self.themed {
            let theme = Theme::of(window, cx);
            recipe(el, snap, &theme)
        } else {
            el
        };
        for (target, f) in &self.parts {
            if *target == part {
                el = f(el, snap, window, cx);
            }
        }
        if part.is_none() {
            el.style().refine(&self.root);
        }
        el
    }

    pub fn root(
        &self,
        el: Stateful<Div>,
        snap: &S,
        recipe: impl FnOnce(Stateful<Div>, &S, &Theme) -> Stateful<Div>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        self.apply(None, el, snap, recipe, window, cx)
    }

    pub fn part(
        &self,
        part: P,
        el: Stateful<Div>,
        snap: &S,
        recipe: impl FnOnce(Stateful<Div>, &S, &Theme) -> Stateful<Div>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        self.apply(Some(part), el, snap, recipe, window, cx)
    }
}

pub trait Primitive: Sized {
    type Snapshot: 'static;
    type Part: Copy + PartialEq + 'static;

    fn styling(&mut self) -> &mut Styling<Self::Snapshot, Self::Part>;

    fn unstyled(mut self) -> Self {
        self.styling().set_themed(false);
        self
    }

    fn style_root(
        mut self,
        f: impl Fn(Stateful<Div>, &Self::Snapshot, &mut Window, &mut App) -> Stateful<Div> + 'static,
    ) -> Self {
        self.styling().push(None, Rc::new(f));
        self
    }

    fn style_part(
        mut self,
        part: Self::Part,
        f: impl Fn(Stateful<Div>, &Self::Snapshot, &mut Window, &mut App) -> Stateful<Div> + 'static,
    ) -> Self {
        self.styling().push(Some(part), Rc::new(f));
        self
    }
}

pub fn part_id(root: &ElementId, part: &'static str) -> ElementId {
    item_id(root, part)
}

pub fn item_id(root: &ElementId, key: impl Into<Key>) -> ElementId {
    ElementId::NamedChild(Arc::new(root.clone()), key.into())
}

pub fn part_item_id(root: &ElementId, part: &'static str, key: impl Into<Key>) -> ElementId {
    item_id(&part_id(root, part), key)
}

#[macro_export]
macro_rules! impl_primitive {
    ($ty:ty { snapshot: $snap:ty, part: $part:ty $(,)? }) => {
        $crate::impl_primitive!($ty {
            snapshot: $snap,
            part: $part,
            field: styling
        });
    };
    ($ty:ty { snapshot: $snap:ty, part: $part:ty, field: $field:ident $(,)? }) => {
        impl $crate::foundation::styling::Primitive for $ty {
            type Snapshot = $snap;
            type Part = $part;

            fn styling(&mut self) -> &mut $crate::foundation::styling::Styling<$snap, $part> {
                &mut self.$field
            }
        }

        impl $crate::__gpui::Styled for $ty {
            fn style(&mut self) -> &mut $crate::__gpui::StyleRefinement {
                self.$field.root_style()
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use gpui::{
        App, Div, InteractiveElement, Stateful, Styled, TestAppContext, VisualTestContext, Window,
        div, px,
    };

    use super::*;
    use crate::foundation::theme::Theme;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum SwatchPart {
        Indicator,
        Label,
    }

    struct SwatchSnapshot {
        on: bool,
    }

    #[derive(Default)]
    struct Swatch {
        styling: Styling<SwatchSnapshot, SwatchPart>,
    }

    crate::impl_primitive!(Swatch {
        snapshot: SwatchSnapshot,
        part: SwatchPart
    });

    struct Renamed {
        looks: Styling<SwatchSnapshot, SwatchPart>,
    }

    crate::impl_primitive!(Renamed {
        snapshot: SwatchSnapshot,
        part: SwatchPart,
        field: looks
    });

    fn opacity_recipe(
        value: f32,
    ) -> impl FnOnce(Stateful<Div>, &SwatchSnapshot, &Theme) -> Stateful<Div> {
        move |el, _, _| el.opacity(value)
    }

    fn opacity(el: &mut Stateful<Div>) -> Option<f32> {
        el.style().opacity
    }

    fn with_window<R>(cx: &mut TestAppContext, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let cx: &mut VisualTestContext = cx.add_empty_window();
        cx.update(f)
    }

    #[gpui::test]
    fn recipe_runs_first_then_part_closures_in_call_order_then_root_refinement(
        cx: &mut TestAppContext,
    ) {
        let swatch = Swatch::default()
            .style_root(|el, _, _, _| el.opacity(0.4))
            .style_root(|el, _, _, _| el.opacity(0.5))
            .opacity(0.9);
        let mut el = with_window(cx, |window, cx| {
            swatch.styling.root(
                div().id("swatch"),
                &SwatchSnapshot { on: true },
                opacity_recipe(0.1),
                window,
                cx,
            )
        });
        assert_eq!(opacity(&mut el), Some(0.9));
    }

    #[gpui::test]
    fn later_part_closures_override_earlier_ones_and_the_recipe(cx: &mut TestAppContext) {
        let swatch = Swatch::default()
            .style_part(SwatchPart::Indicator, |el, _, _, _| el.opacity(0.4))
            .style_part(SwatchPart::Indicator, |el, _, _, _| el.opacity(0.6));
        let mut el = with_window(cx, |window, cx| {
            swatch.styling.part(
                SwatchPart::Indicator,
                div().id("indicator"),
                &SwatchSnapshot { on: false },
                opacity_recipe(0.1),
                window,
                cx,
            )
        });
        assert_eq!(opacity(&mut el), Some(0.6));
    }

    #[gpui::test]
    fn part_closures_only_touch_their_own_part_and_root_style_stays_on_the_root(
        cx: &mut TestAppContext,
    ) {
        let swatch = Swatch::default()
            .style_part(SwatchPart::Indicator, |el, _, _, _| el.opacity(0.4))
            .w(px(30.));
        let mut el = with_window(cx, |window, cx| {
            swatch.styling.part(
                SwatchPart::Label,
                div().id("label"),
                &SwatchSnapshot { on: false },
                opacity_recipe(0.2),
                window,
                cx,
            )
        });
        assert_eq!(opacity(&mut el), Some(0.2));
        assert_eq!(el.style().size.width, None);
    }

    #[gpui::test]
    fn unstyled_skips_the_recipe_but_keeps_closures(cx: &mut TestAppContext) {
        let swatch = Swatch::default()
            .unstyled()
            .style_part(SwatchPart::Label, |el, _, _, _| el.w(px(12.)));
        let (mut label, mut indicator) = with_window(cx, |window, cx| {
            let snap = SwatchSnapshot { on: true };
            let label = swatch.styling.part(
                SwatchPart::Label,
                div().id("label"),
                &snap,
                opacity_recipe(0.3),
                window,
                cx,
            );
            let indicator = swatch.styling.part(
                SwatchPart::Indicator,
                div().id("indicator"),
                &snap,
                opacity_recipe(0.3),
                window,
                cx,
            );
            (label, indicator)
        });
        assert_eq!(opacity(&mut label), None);
        assert!(label.style().size.width.is_some());
        assert_eq!(opacity(&mut indicator), None);
    }

    #[gpui::test]
    fn closures_read_the_snapshot(cx: &mut TestAppContext) {
        let swatch = Swatch::default().style_root(|el, snap: &SwatchSnapshot, _, _| {
            if snap.on {
                el.opacity(1.)
            } else {
                el.opacity(0.)
            }
        });
        let (mut on, mut off) = with_window(cx, |window, cx| {
            let keep = |el, _: &SwatchSnapshot, _: &Theme| el;
            (
                swatch.styling.root(
                    div().id("a"),
                    &SwatchSnapshot { on: true },
                    keep,
                    window,
                    cx,
                ),
                swatch.styling.root(
                    div().id("b"),
                    &SwatchSnapshot { on: false },
                    keep,
                    window,
                    cx,
                ),
            )
        });
        assert_eq!(opacity(&mut on), Some(1.));
        assert_eq!(opacity(&mut off), Some(0.));
    }

    #[gpui::test]
    fn recipe_receives_the_active_theme(cx: &mut TestAppContext) {
        cx.update(|cx| Theme::set(Theme::dark(), cx));
        let swatch = Swatch::default();
        let mode = with_window(cx, |window, cx| {
            let mut seen = None;
            swatch.styling.root(
                div().id("a"),
                &SwatchSnapshot { on: true },
                |el, _, theme| {
                    seen = Some(theme.mode);
                    el
                },
                window,
                cx,
            );
            seen
        });
        assert_eq!(mode, Some(crate::foundation::theme::ThemeMode::Dark));
    }

    #[test]
    fn styled_methods_write_to_the_named_styling_field() {
        let mut renamed = Renamed {
            looks: Styling::default(),
        }
        .w(px(10.));
        assert!(renamed.looks.root_style().size.width.is_some());
        assert!(renamed.styling().themed());
        assert!(!renamed.unstyled().looks.themed());
    }

    #[test]
    fn part_ids_nest_under_the_root_id() {
        let id = part_id(&"wifi".into(), "indicator");
        assert_eq!(id.to_string(), "wifi-indicator");
        assert_ne!(id, part_id(&"wifi".into(), "label"));
    }
}
