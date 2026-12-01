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
    let none = Reach {
        above: 0.,
        below: 0.,
        sides: 0.,
    };
    if !shadow_in_window {
        return none;
    }
    [false, true]
        .map(|light| {
            let (color, y, blur) = card::drop(light);
            reach_of(color, y, blur)
        })
        .into_iter()
        .fold(none, |room, reach| Reach {
            above: room.above.max(reach.above.ceil()),
            below: room.below.max(reach.below.ceil()),
            sides: room.sides.max(reach.sides.ceil()),
        })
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
            let shadowed = shell.browser.draws_first_run_shadow();
            (shell.blurred && !shadowed, shown, shell.first_run_room())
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
        let shell = self.shell.read(cx);
        let room = shell.first_run_room();
        let layer = div()
            .relative()
            .font_family(crate::face::UI)
            .text_size(px(crate::tokens::text::BODY))
            .children(card);
        div()
            .size_full()
            .pt(px(room.above))
            .pl(px(room.sides))
            .child(match shell.browser.draws_first_run_shadow() {
                true => layer.w(px(t::WIDTH)).h(px(t::HEIGHT)),
                false => layer.size_full(),
            })
    }
}
