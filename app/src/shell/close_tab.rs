use std::rc::Rc;

use gpui::{AppContext, TestAppContext};

use crate::shell::{Command, Folders, Shell, recorder::Recorder};

fn closes(host: &Recorder) -> Vec<String> {
    host.take()
        .into_iter()
        .filter(|call| call.starts_with("close "))
        .collect()
}

fn window_with_a_tab(cx: &mut TestAppContext) -> (gpui::Entity<Shell>, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let shell = cx.new(|cx| Shell::new(host.clone(), cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![(
                1,
                "Space 1".into(),
                None,
                0,
                "".into(),
                "".into(),
                "".into(),
            )],
            cx,
        );
        shell.set_tabs(1, Vec::new(), vec![10], Vec::new(), Folders::default(), cx);
        shell.set_space(1, cx);
    });
    (shell, host)
}

#[gpui::test]
fn close_tab_closes_the_window_when_no_tab_is_selected(cx: &mut TestAppContext) {
    let (shell, host) = window_with_a_tab(cx);
    shell.update(cx, |shell, cx| shell.set_selected(0, cx));
    host.take();
    shell.update(cx, |shell, cx| shell.run(Command::CloseTab, "ui", cx));
    assert_eq!(host.take(), ["close window"]);
}

#[gpui::test]
fn close_tab_closes_the_tab_and_not_the_window_when_one_is_selected(cx: &mut TestAppContext) {
    let (shell, host) = window_with_a_tab(cx);
    shell.update(cx, |shell, cx| shell.set_selected(10, cx));
    host.take();
    shell.update(cx, |shell, cx| shell.run(Command::CloseTab, "ui", cx));
    assert_eq!(closes(&host), ["close 10"]);
}

#[gpui::test]
fn close_tab_closes_only_the_shown_pane_of_a_pinned_or_a_today_split(cx: &mut TestAppContext) {
    let (shell, host) = window_with_a_tab(cx);
    shell.update(cx, |shell, cx| {
        let split = |tabs: Vec<u64>| crate::shell::Split {
            tabs,
            ..Default::default()
        };
        let splits = vec![split(vec![10, 11]), split(vec![12, 13])];
        shell.set_tabs(
            1,
            vec![10, 11],
            vec![12, 13],
            splits,
            Folders::default(),
            cx,
        );
        shell.set_selected(11, cx);
    });
    host.take();
    shell.update(cx, |shell, cx| shell.run(Command::CloseTab, "ui", cx));
    assert_eq!(closes(&host), ["close 11"]);
    assert!(host.split_closes.take().is_empty());
    shell.update(cx, |shell, cx| shell.set_selected(13, cx));
    host.take();
    shell.update(cx, |shell, cx| shell.run(Command::CloseTab, "ui", cx));
    assert_eq!(closes(&host), ["close 13"]);
    assert!(host.split_closes.take().is_empty());
}

fn split_window(cx: &mut TestAppContext) -> (gpui::Entity<Shell>, Rc<Recorder>) {
    let (shell, host) = window_with_a_tab(cx);
    shell.update(cx, |shell, cx| {
        let split = crate::shell::Split {
            tabs: vec![12, 13],
            ..Default::default()
        };
        shell.set_tabs(
            1,
            Vec::new(),
            vec![12, 13],
            vec![split],
            Folders::default(),
            cx,
        );
        shell.set_selected(12, cx);
    });
    host.take();
    (shell, host)
}

fn survivor_is_alone(shell: &gpui::Entity<Shell>, cx: &mut TestAppContext) -> bool {
    shell.update(cx, |shell, cx| {
        shell.set_tabs(1, Vec::new(), vec![13], Vec::new(), Folders::default(), cx);
        shell.panes(shell.selected()).len() == 1 && shell.selected() == 13
    })
}

#[gpui::test]
fn closing_the_active_pane_leaves_the_other_a_focused_normal_tab(cx: &mut TestAppContext) {
    let (shell, host) = split_window(cx);
    shell.update(cx, |shell, cx| shell.run(Command::CloseTab, "ui", cx));
    let calls = host.take();
    assert!(calls.contains(&"close 12".to_string()), "{calls:?}");
    assert!(calls.contains(&"select 13".to_string()), "{calls:?}");
    assert!(host.split_closes.take().is_empty());
    shell.update(cx, |shell, cx| shell.set_selected(13, cx));
    assert!(survivor_is_alone(&shell, cx));
}

#[gpui::test]
fn the_split_controls_close_one_pane_or_both(cx: &mut TestAppContext) {
    let (shell, host) = split_window(cx);
    shell.update(cx, |shell, cx| {
        shell.split_controls(13, gpui::point(gpui::px(600.), gpui::px(10.)), cx)
    });
    cx.update(|cx| host.choose("Close this Split Pane", cx));
    let calls = host.take();
    assert!(calls.contains(&"close 13".to_string()), "{calls:?}");
    assert!(!calls.contains(&"select 13".to_string()), "{calls:?}");
    assert!(host.split_closes.take().is_empty());

    let (shell, host) = split_window(cx);
    shell.update(cx, |shell, cx| {
        shell.split_controls(13, gpui::point(gpui::px(600.), gpui::px(10.)), cx)
    });
    cx.update(|cx| host.choose("Close Split View", cx));
    assert_eq!(closes(&host), ["close 13"]);
    assert_eq!(host.split_closes.take(), [13]);
}

#[gpui::test]
fn the_rails_split_close_closes_both_panes_and_a_lone_row_has_none(cx: &mut TestAppContext) {
    let (shell, host) = split_window(cx);
    shell.update(cx, |shell, cx| shell.close_split_of(12, cx));
    assert_eq!(host.split_closes.take(), [12]);
    let (shell, host) = window_with_a_tab(cx);
    host.take();
    shell.update(cx, |shell, cx| shell.close_split_of(10, cx));
    assert!(closes(&host).is_empty());
}
