use std::rc::Rc;
use std::time::Duration;

use gpui::{
    App, BoxShadow, FontWeight, Global, Hsla, Pixels, SharedString, StyleRefinement, Styled,
    Window, WindowAppearance, point, px, rgb, rgba,
};

use crate::foundation::window_ui::WindowUi;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeColors {
    pub background: Hsla,
    pub surface: Hsla,
    pub surface_raised: Hsla,
    pub overlay: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_disabled: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub accent_soft: Hsla,
    pub ring: Hsla,
    pub danger: Hsla,
    pub on_danger: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub scrim: Hsla,
    pub selection: Hsla,
    pub hover: Hsla,
    pub pressed: Hsla,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeRadii {
    pub sm: Pixels,
    pub md: Pixels,
    pub lg: Pixels,
    pub full: Pixels,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeSpace {
    pub xxs: Pixels,
    pub xs: Pixels,
    pub sm: Pixels,
    pub md: Pixels,
    pub lg: Pixels,
    pub xl: Pixels,
    pub xxl: Pixels,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeText {
    pub family: Option<SharedString>,
    pub mono: SharedString,
    pub xs: Pixels,
    pub sm: Pixels,
    pub ui: Pixels,
    pub lg: Pixels,
    pub title: Pixels,
    pub line_height: f32,
    pub regular: FontWeight,
    pub medium: FontWeight,
    pub strong: FontWeight,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeShadows {
    pub popup: Vec<BoxShadow>,
    pub modal: Vec<BoxShadow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeMotion {
    pub small: Duration,
    pub large: Duration,
    pub settle: Duration,
    pub hover_open: Duration,
    pub hover_grace: Duration,
    pub corridor: Duration,
    pub caret_blink: Duration,
    pub type_ahead: Duration,
    pub slide: Pixels,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeSizes {
    pub hairline: Pixels,
    pub ring: Pixels,
    pub control_sm: Pixels,
    pub control: Pixels,
    pub control_lg: Pixels,
    pub item: Pixels,
    pub icon_sm: Pixels,
    pub icon: Pixels,
    pub indicator: Pixels,
    pub switch_width: Pixels,
    pub switch_height: Pixels,
    pub track: Pixels,
    pub thumb: Pixels,
    pub scrollbar: Pixels,
    pub popup_min_width: Pixels,
    pub tooltip_max_width: Pixels,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub mode: ThemeMode,
    pub color: ThemeColors,
    pub radius: ThemeRadii,
    pub space: ThemeSpace,
    pub text: ThemeText,
    pub shadow: ThemeShadows,
    pub motion: ThemeMotion,
    pub size: ThemeSizes,
}

pub const RING_ALPHA: f32 = 0.45;
pub const CORRIDOR: Duration = Duration::from_millis(400);

struct AppTheme(Rc<Theme>);

impl Global for AppTheme {}

thread_local! {
    static LIGHT: Rc<Theme> = Rc::new(Theme::light());
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

fn hexa(value: u32) -> Hsla {
    rgba(value).into()
}

fn with_alpha(color: Hsla, alpha: f32) -> Hsla {
    Hsla { a: alpha, ..color }
}

fn shadow(color: Hsla, y: f32, blur: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset: false,
    }
}

impl Theme {
    pub fn light() -> Self {
        let accent = hex(0x2f6fed);
        Self::with_colors(
            ThemeMode::Light,
            ThemeColors {
                background: hex(0xffffff),
                surface: hex(0xf6f6f7),
                surface_raised: hex(0xffffff),
                overlay: hex(0xffffff),
                text: hex(0x18181b),
                text_muted: hex(0x63636b),
                text_disabled: hex(0xa1a1aa),
                border: hex(0xe4e4e7),
                border_strong: hex(0xc9c9cf),
                accent,
                on_accent: hex(0xffffff),
                accent_soft: with_alpha(accent, 0.12),
                ring: with_alpha(accent, RING_ALPHA),
                danger: hex(0xd92d20),
                on_danger: hex(0xffffff),
                success: hex(0x12a150),
                warning: hex(0xc27803),
                scrim: hexa(0x00000052),
                selection: with_alpha(accent, 0.24),
                hover: hexa(0x0000000d),
                pressed: hexa(0x00000017),
            },
            ThemeShadows {
                popup: vec![
                    shadow(hexa(0x0000000f), 1., 2.),
                    shadow(hexa(0x0000001f), 8., 24.),
                ],
                modal: vec![
                    shadow(hexa(0x00000014), 2., 4.),
                    shadow(hexa(0x0000002e), 24., 48.),
                ],
            },
        )
    }

    pub fn dark() -> Self {
        let accent = hex(0x5b8cff);
        Self::with_colors(
            ThemeMode::Dark,
            ThemeColors {
                background: hex(0x161618),
                surface: hex(0x1e1e21),
                surface_raised: hex(0x26262a),
                overlay: hex(0x2a2a2e),
                text: hex(0xf4f4f5),
                text_muted: hex(0xa1a1aa),
                text_disabled: hex(0x63636b),
                border: hexa(0xffffff1a),
                border_strong: hexa(0xffffff29),
                accent,
                on_accent: hex(0xffffff),
                accent_soft: with_alpha(accent, 0.18),
                ring: with_alpha(accent, RING_ALPHA),
                danger: hex(0xf0645a),
                on_danger: hex(0x160606),
                success: hex(0x3ccf7a),
                warning: hex(0xe6a23c),
                scrim: hexa(0x00000080),
                selection: with_alpha(accent, 0.32),
                hover: hexa(0xffffff0f),
                pressed: hexa(0xffffff1a),
            },
            ThemeShadows {
                popup: vec![
                    shadow(hexa(0x00000052), 1., 2.),
                    shadow(hexa(0x00000066), 8., 24.),
                ],
                modal: vec![
                    shadow(hexa(0x0000005c), 2., 4.),
                    shadow(hexa(0x00000080), 24., 48.),
                ],
            },
        )
    }

    fn with_colors(mode: ThemeMode, color: ThemeColors, shadow: ThemeShadows) -> Self {
        Self {
            mode,
            color,
            radius: ThemeRadii {
                sm: px(4.),
                md: px(6.),
                lg: px(10.),
                full: px(9999.),
            },
            space: ThemeSpace {
                xxs: px(2.),
                xs: px(4.),
                sm: px(6.),
                md: px(8.),
                lg: px(12.),
                xl: px(16.),
                xxl: px(24.),
            },
            text: ThemeText {
                family: None,
                mono: mono_family().into(),
                xs: px(11.),
                sm: px(12.),
                ui: px(13.),
                lg: px(15.),
                title: px(17.),
                line_height: 1.35,
                regular: FontWeight::NORMAL,
                medium: FontWeight::MEDIUM,
                strong: FontWeight::SEMIBOLD,
            },
            shadow,
            motion: ThemeMotion {
                small: Duration::from_millis(110),
                large: Duration::from_millis(270),
                settle: Duration::from_millis(500),
                hover_open: Duration::from_millis(500),
                hover_grace: Duration::from_millis(400),
                corridor: CORRIDOR,
                caret_blink: Duration::from_millis(500),
                type_ahead: Duration::from_millis(1000),
                slide: px(8.),
            },
            size: ThemeSizes {
                hairline: px(1.),
                ring: px(2.),
                control_sm: px(24.),
                control: px(28.),
                control_lg: px(34.),
                item: px(28.),
                icon_sm: px(12.),
                icon: px(16.),
                indicator: px(16.),
                switch_width: px(30.),
                switch_height: px(18.),
                track: px(4.),
                thumb: px(16.),
                scrollbar: px(8.),
                popup_min_width: px(160.),
                tooltip_max_width: px(280.),
            },
        }
    }

    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        }
    }

    pub fn matching(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
        }
    }

    pub fn of(window: &Window, cx: &App) -> Rc<Theme> {
        WindowUi::try_of(window, cx)
            .and_then(|ui| ui.read(cx).theme())
            .unwrap_or_else(|| Self::app(cx))
    }

    pub fn app(cx: &App) -> Rc<Theme> {
        match cx.try_global::<AppTheme>() {
            Some(theme) => theme.0.clone(),
            None => LIGHT.with(Rc::clone),
        }
    }

    pub fn set(theme: Theme, cx: &mut App) {
        cx.set_global(AppTheme(Rc::new(theme)));
        cx.refresh_windows();
    }

    pub fn set_for_window(theme: Option<Theme>, window: &mut Window, cx: &mut App) {
        let ui = WindowUi::of(window, cx);
        ui.update(cx, |ui, _| ui.set_theme(theme.map(Rc::new)));
        window.refresh();
    }

    pub fn ring_shadow(&self, inset: bool) -> BoxShadow {
        BoxShadow {
            color: self.color.ring,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: self.size.ring,
            inset,
        }
    }

    pub fn focus_ring(&self) -> impl FnOnce(StyleRefinement) -> StyleRefinement + 'static {
        let ring = self.ring_shadow(false);
        move |style| style.shadow(vec![ring])
    }

    pub fn focus_ring_inset(&self) -> impl FnOnce(StyleRefinement) -> StyleRefinement + 'static {
        let ring = self.ring_shadow(true);
        move |style| style.shadow(vec![ring])
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

#[cfg(target_os = "macos")]
fn mono_family() -> &'static str {
    "Menlo"
}

#[cfg(target_os = "windows")]
fn mono_family() -> &'static str {
    "Consolas"
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn mono_family() -> &'static str {
    "DejaVu Sans Mono"
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{
        App, Context, InteractiveElement, IntoElement, Render, StyleRefinement, TestAppContext,
        Window, WindowAppearance, div, px,
    };

    use super::*;

    fn luminance(color: Hsla) -> f32 {
        color.l
    }

    #[test]
    fn light_and_dark_name_their_mode_and_keep_text_readable_on_background() {
        for (theme, mode) in [
            (Theme::light(), ThemeMode::Light),
            (Theme::dark(), ThemeMode::Dark),
        ] {
            assert_eq!(theme.mode, mode);
            let contrast = (luminance(theme.color.text) - luminance(theme.color.background)).abs();
            assert!(contrast > 0.7, "{mode:?} contrast {contrast}");
        }
        assert!(Theme::light().color.background.l > Theme::dark().color.background.l);
    }

    #[test]
    fn motion_tokens_carry_the_measured_woven_values() {
        let motion = Theme::light().motion;
        assert_eq!(motion.small, Duration::from_millis(110));
        assert_eq!(motion.large, Duration::from_millis(270));
        assert_eq!(motion.settle, Duration::from_millis(500));
        assert_eq!(motion.hover_open, Duration::from_millis(500));
        assert_eq!(motion.hover_grace, Duration::from_millis(400));
        assert_eq!(motion.corridor, Duration::from_millis(400));
        assert_eq!(motion.slide, px(8.));
        assert_eq!(Theme::dark().motion, motion);
    }

    #[test]
    fn default_look_is_six_pixel_radius_thirteen_pixel_text_and_hairlines() {
        let theme = Theme::default();
        assert_eq!(theme.radius.md, px(6.));
        assert_eq!(theme.text.ui, px(13.));
        assert_eq!(theme.size.hairline, px(1.));
        assert_eq!(theme.size.ring, px(2.));
        assert_eq!(theme.size.control_lg, px(34.));
    }

    #[test]
    fn ring_is_a_two_pixel_spread_of_the_accent_at_keyboard_alpha() {
        let theme = Theme::dark();
        let ring = theme.ring_shadow(false);
        assert_eq!(ring.spread_radius, px(2.));
        assert_eq!(ring.blur_radius, px(0.));
        assert!(!ring.inset);
        assert_eq!(ring.color.a, RING_ALPHA);
        assert_eq!(
            Hsla {
                a: 1.,
                ..ring.color
            },
            theme.color.accent
        );
        assert!(theme.ring_shadow(true).inset);
    }

    #[test]
    fn focus_ring_refinements_draw_one_shadow() {
        let theme = Theme::light();
        let outset = (theme.focus_ring())(StyleRefinement::default());
        let inset = (theme.focus_ring_inset())(StyleRefinement::default());
        assert_eq!(outset.box_shadow, Some(vec![theme.ring_shadow(false)]));
        assert_eq!(inset.box_shadow, Some(vec![theme.ring_shadow(true)]));
    }

    #[test]
    fn system_appearance_picks_the_matching_mode() {
        assert_eq!(
            Theme::matching(WindowAppearance::Dark).mode,
            ThemeMode::Dark
        );
        assert_eq!(
            Theme::matching(WindowAppearance::VibrantDark).mode,
            ThemeMode::Dark
        );
        assert_eq!(
            Theme::matching(WindowAppearance::Light).mode,
            ThemeMode::Light
        );
        assert_eq!(Theme::for_mode(ThemeMode::Dark), Theme::dark());
    }

    struct Blank;

    impl Render for Blank {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().id("blank")
        }
    }

    fn mode_in(window: &Window, cx: &App) -> ThemeMode {
        Theme::of(window, cx).mode
    }

    #[gpui::test]
    fn app_theme_defaults_to_light_and_set_replaces_it(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Blank);
        assert_eq!(
            cx.update(|window, cx| mode_in(window, cx)),
            ThemeMode::Light
        );
        cx.update(|_, cx| Theme::set(Theme::dark(), cx));
        assert_eq!(cx.update(|window, cx| mode_in(window, cx)), ThemeMode::Dark);
        assert_eq!(cx.read(|cx| Theme::app(cx).mode), ThemeMode::Dark);
    }

    #[gpui::test]
    fn a_window_override_applies_to_that_window_only(cx: &mut TestAppContext) {
        let (_, first) = cx.add_window_view(|_, _| Blank);
        let mut first = first.clone();
        let (_, second) = cx.add_window_view(|_, _| Blank);
        first.update(|window, cx| Theme::set_for_window(Some(Theme::dark()), window, cx));
        assert_eq!(
            first.update(|window, cx| mode_in(window, cx)),
            ThemeMode::Dark
        );
        assert_eq!(
            second.update(|window, cx| mode_in(window, cx)),
            ThemeMode::Light
        );
        first.update(|window, cx| Theme::set_for_window(None, window, cx));
        assert_eq!(
            first.update(|window, cx| mode_in(window, cx)),
            ThemeMode::Light
        );
    }

    #[gpui::test]
    fn a_window_override_outlives_app_theme_changes(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Blank);
        cx.update(|window, cx| Theme::set_for_window(Some(Theme::dark()), window, cx));
        cx.update(|_, cx| Theme::set(Theme::light(), cx));
        assert_eq!(cx.update(|window, cx| mode_in(window, cx)), ThemeMode::Dark);
    }
}
