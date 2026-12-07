use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, Hsla, ImageSource, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, StyledImage,
    Window, div, hsla, img,
};

use crate::foundation::a11y::node;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::{Theme, ThemeMode};
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvatarSize {
    Sm,
    #[default]
    Md,
    Lg,
}

impl AvatarSize {
    pub fn pixels(self, theme: &Theme) -> Pixels {
        match self {
            AvatarSize::Sm => theme.size.control_sm,
            AvatarSize::Md => theme.size.control_lg,
            AvatarSize::Lg => theme.size.control_lg * 1.5,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvatarShape {
    #[default]
    Circle,
    Rounded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AvatarPart {
    Image,
    Fallback,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AvatarSnapshot {
    pub name: SharedString,
    pub initials: SharedString,
    pub hue: f32,
    pub size: AvatarSize,
    pub shape: AvatarShape,
    pub has_image: bool,
}

#[derive(IntoElement)]
pub struct Avatar {
    id: ElementId,
    name: SharedString,
    src: Option<ImageSource>,
    size: AvatarSize,
    shape: AvatarShape,
    styling: Styling<AvatarSnapshot, AvatarPart>,
}

impl_primitive!(Avatar {
    snapshot: AvatarSnapshot,
    part: AvatarPart
});

pub fn initials(name: &str) -> SharedString {
    let words: Vec<&str> = name.split_whitespace().collect();
    let letter = |word: &str| word.chars().find(|c| c.is_alphanumeric());
    let picked: String = match words.as_slice() {
        [] => return SharedString::default(),
        [only] => letter(only).into_iter().collect(),
        [first, .., last] => letter(first).into_iter().chain(letter(last)).collect(),
    };
    picked.to_uppercase().into()
}

pub fn hue(name: &str) -> f32 {
    let hash = name.bytes().fold(0x811c_9dc5u32, |hash, byte| {
        (hash ^ byte as u32).wrapping_mul(0x0100_0193)
    });
    (hash % 360) as f32 / 360.
}

impl Avatar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            name: SharedString::default(),
            src: None,
            size: AvatarSize::Md,
            shape: AvatarShape::Circle,
            styling: Styling::new(),
        }
    }

    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into();
        self
    }

    pub fn src(mut self, src: impl Into<ImageSource>) -> Self {
        self.src = Some(src.into());
        self
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    pub fn shape(mut self, shape: AvatarShape) -> Self {
        self.shape = shape;
        self
    }
}

fn tint(snap: &AvatarSnapshot, theme: &Theme) -> (Hsla, Hsla) {
    match theme.mode {
        ThemeMode::Light => (hsla(snap.hue, 0.55, 0.88, 1.), hsla(snap.hue, 0.6, 0.3, 1.)),
        ThemeMode::Dark => (hsla(snap.hue, 0.35, 0.3, 1.), hsla(snap.hue, 0.7, 0.85, 1.)),
    }
}

fn themed_root(el: Stateful<Div>, snap: &AvatarSnapshot, theme: &Theme) -> Stateful<Div> {
    let side = snap.size.pixels(theme);
    el.flex_none()
        .size(side)
        .overflow_hidden()
        .rounded(match snap.shape {
            AvatarShape::Circle => theme.radius.full,
            AvatarShape::Rounded => theme.radius.md,
        })
}

fn themed_fallback(el: Stateful<Div>, snap: &AvatarSnapshot, theme: &Theme) -> Stateful<Div> {
    let (bg, fg) = tint(snap, theme);
    let text = match snap.size {
        AvatarSize::Sm => theme.text.xs,
        AvatarSize::Md => theme.text.ui,
        AvatarSize::Lg => theme.text.title,
    };
    el.absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(bg)
        .text_color(fg)
        .text_size(text)
        .font_weight(theme.text.strong)
}

fn themed_image(el: Stateful<Div>, _: &AvatarSnapshot, _: &Theme) -> Stateful<Div> {
    el.absolute().inset_0()
}

fn glyph(snap: &AvatarSnapshot, theme: &Theme) -> Div {
    let side = snap.size.pixels(theme);
    let (_, fg) = tint(snap, theme);
    div()
        .flex()
        .flex_col()
        .items_center()
        .size(side * 0.6)
        .child(div().size(side * 0.26).rounded(theme.radius.full).bg(fg))
        .child(
            div()
                .mt(side * 0.04)
                .w(side * 0.5)
                .h(side * 0.22)
                .rounded_t(theme.radius.full)
                .bg(fg),
        )
}

impl RenderOnce for Avatar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let theme = Theme::of(window, cx);
        let snap = AvatarSnapshot {
            name: self.name.clone(),
            initials: initials(&self.name),
            hue: hue(&self.name),
            size: self.size,
            shape: self.shape,
            has_image: self.src.is_some(),
        };
        let fallback = div()
            .id(part_id(&id, "fallback"))
            .when(snap.initials.is_empty(), |el| {
                el.child(glyph(&snap, &theme))
            })
            .when(!snap.initials.is_empty(), |el| {
                el.child(snap.initials.clone())
            });
        let fallback = self.styling.part(
            AvatarPart::Fallback,
            fallback,
            &snap,
            themed_fallback,
            window,
            cx,
        );
        let image = self.src.map(|src| {
            let picture = img(src)
                .size_full()
                .with_fallback(|| div().into_any_element());
            let el = div().id(part_id(&id, "image")).child(picture);
            self.styling
                .part(AvatarPart::Image, el, &snap, themed_image, window, cx)
        });
        let label = match self.name.is_empty() {
            true => SharedString::from("Avatar"),
            false => self.name.clone(),
        };
        let root = node(id, Role::Image)
            .aria_label(label)
            .child(fallback)
            .children(image);
        self.styling.root(root, &snap, themed_root, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px};

    use super::*;
    use crate::test_support::{harness, mark};

    #[test]
    fn initials_take_the_first_and_last_words() {
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials("grace brewster murray hopper"), "GH");
        assert_eq!(initials("  linus "), "L");
        assert_eq!(initials("(ok) zoë"), "OZ");
        assert_eq!(initials(""), "");
    }

    #[test]
    fn the_fallback_colour_is_stable_per_name() {
        assert_eq!(hue("Ada Lovelace"), hue("Ada Lovelace"));
        assert_ne!(hue("Ada Lovelace"), hue("Alan Turing"));
        assert!((0. ..1.).contains(&hue("anything")));
    }

    #[gpui::test]
    fn sizes_map_to_control_heights_and_the_root_is_a_labelled_image(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            gpui::div()
                .flex()
                .child(Avatar::new("sm").name("Ada Lovelace").size(AvatarSize::Sm))
                .child(Avatar::new("md").name("Ada Lovelace"))
                .child(
                    Avatar::new("lg")
                        .name("Ada Lovelace")
                        .size(AvatarSize::Lg)
                        .shape(AvatarShape::Rounded),
                )
        });
        assert_eq!(mark("sm").label, "Image");
        assert_eq!(mark("sm").bounds.size.width, px(24.));
        assert_eq!(mark("md").bounds.size.width, px(34.));
        assert_eq!(mark("lg").bounds.size.height, px(51.));
    }

    #[gpui::test]
    fn a_missing_image_and_name_still_render_a_glyph(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            gpui::div()
                .flex()
                .child(Avatar::new("nobody"))
                .child(Avatar::new("photo").name("Ada").src("missing://avatar.png"))
        });
        assert_eq!(mark("nobody").bounds.size.width, px(34.));
        assert_eq!(mark("photo").bounds.size.width, px(34.));
    }
}
