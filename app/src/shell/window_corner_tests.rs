use std::rc::Rc;

use gpui::{AppContext, Entity, TestAppContext};

use crate::shell::{Shell, recorder::Recorder};
use crate::tokens::shell::WINDOW_RADIUS;

fn corner(shell: &Entity<Shell>, cx: &mut TestAppContext) -> f32 {
    shell.update(cx, |shell, cx| shell.bounds_changed(cx));
    shell.read_with(cx, |shell, _| shell.window_corner())
}

#[gpui::test]
fn a_floating_translucent_window_is_rounded(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    host.translucent.set(true);
    let shell = cx.new(|cx| Shell::new(host.clone(), cx));
    assert_eq!(corner(&shell, cx), WINDOW_RADIUS);
}

#[gpui::test]
fn maximized_or_full_screen_windows_stay_square(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    host.translucent.set(true);
    let shell = cx.new(|cx| Shell::new(host.clone(), cx));
    host.maximized.set(true);
    assert_eq!(corner(&shell, cx), 0.);
    host.maximized.set(false);
    assert_eq!(corner(&shell, cx), WINDOW_RADIUS);
    host.full_screen.set(true);
    assert_eq!(corner(&shell, cx), 0.);
}

#[gpui::test]
fn a_window_that_cannot_show_through_stays_square(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    let shell = cx.new(|cx| Shell::new(host.clone(), cx));
    assert_eq!(corner(&shell, cx), 0.);
}
