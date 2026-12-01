use gpui::{
    App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render, Styled,
    Subscription, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, div, px, size,
};

use super::{Shell, card};
use crate::elevation::{Reach, reach_of};
use crate::tokens::shell::onboarding::card as t;

pub struct FirstRun {
    shell: Entity<Shell>,
    _shell: Subscription,
}

pub(super) fn room(shadow_in_window: bool) -> Reach {
    let edge = match shadow_in_window {
        true => [false, true]
            .map(|light| {
                let (color, y, blur) = card::drop(light);
                let reach = reach_of(color, y, blur);
                reach.above.max(reach.below).max(reach.sides)
            })
            .into_iter()
            .fold(0., f32::max)
            .ceil(),
        false => 0.,
    };
    Reach {
        above: edge,
        below: edge,
        sides: edge,
    }
}

pub(super) fn inside(viewport: (f32, f32), room: Reach) -> (f32, f32) {
    (
        viewport.0 - 2. * room.sides,
        viewport.1 - room.above - room.below,
    )
}

fn window_options(glass: bool, shown: bool, room: Reach, cx: &App) -> WindowOptions {
    let card = size(px(t::WIDTH), px(t::HEIGHT));
    let bounds = Bounds::centered(None, room.around(card), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        #[cfg(target_os = "linux")]
        window_decorations: Some(gpui::WindowDecorations::Client),
        kind: WindowKind::Normal,
        is_resizable: false,
        is_minimizable: false,
        show: shown,
        focus: shown,
        window_background: match glass {
            true => WindowBackgroundAppearance::Blurred,
            false => WindowBackgroundAppearance::Transparent,
        },
        ..Default::default()
    }
}

impl FirstRun {
    pub fn open(shell: Entity<Shell>, cx: &mut App) -> Option<WindowHandle<FirstRun>> {
        let (glass, shown, room) = {
            let shell = shell.read(cx);
            let shown = shell.browser.shows_first_run_at_open();
            (shell.blurred, shown, shell.first_run_room())
        };
        let options = window_options(glass, shown, room, cx);
        cx.open_window(options, move |window, cx| {
            window.on_window_should_close(cx, |_, _| false);
            cx.new(|cx| {
                cx.on_release(|first_run: &mut FirstRun, cx| {
                    (first_run.shell).update(cx, |shell, cx| shell.first_run_gone(cx));
                })
                .detach();
                FirstRun {
                    _shell: cx.observe(&shell, |_, shell, cx| {
                        if !shell.read(cx).holds_first_run_frame() {
                            cx.notify();
                        }
                    }),
                    shell,
                }
            })
        })
        .ok()
    }

    #[cfg(test)]
    pub(crate) fn shell(&self) -> Entity<Shell> {
        self.shell.clone()
    }
}

impl Render for FirstRun {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = (self.shell).update(cx, |shell, cx| {
            shell.a11y = window.is_a11y_active();
            shell.onboarding_layer(window, cx)
        });
        let room = self.shell.read(cx).first_run_room();
        div()
            .size_full()
            .pt(px(room.above))
            .px(px(room.sides))
            .pb(px(room.below))
            .child(
                div()
                    .size_full()
                    .relative()
                    .font_family(crate::face::UI)
                    .text_size(px(crate::tokens::text::BODY))
                    .children(card),
            )
    }
}
