use std::rc::Rc;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::shell::{Folders, Page, Shell, bind_keys, page_menu::made_up, recorder::Recorder};

fn window(cx: &mut TestAppContext) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
    let host = Rc::new(Recorder::default());
    host.picks_ad_filters.set(true);
    let browser = host.clone();
    cx.update(bind_keys);
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space], cx);
        shell.set_space(1, cx);
        shell.set_tabs(
            1,
            Vec::new(),
            vec![10, 11],
            Vec::new(),
            Folders::default(),
            cx,
        );
        let page = |url: &str| Page {
            url: url.to_owned().into(),
            ..Page::default()
        };
        shell.set_page(10, page("https://www.example.com/news"), cx);
        shell.set_page(11, page("file:///tmp/notes.html"), cx);
        shell.set_selected(10, cx);
    });
    cx.run_until_parked();
    host.take();
    (shell, host, cx)
}

const BLOCK_ELEMENT: [&str; 2] = ["Block Element…", "Block element…"];

fn menu_offers_block(
    shell: &Entity<Shell>,
    host: &Recorder,
    tab: u64,
    cx: &mut VisualTestContext,
) -> bool {
    shell.update(cx, |shell, cx| {
        shell.show_page_menu(tab, made_up("text", true), point(px(400.), px(300.)), cx)
    });
    let offered = (host.menus.borrow().last().into_iter().flatten())
        .any(|(title, enabled)| *enabled && BLOCK_ELEMENT.contains(&title.as_ref()));
    cx.update(|_, cx| host.dismiss(cx));
    host.take();
    offered
}

fn choose_block_element(host: &Recorder, cx: &mut VisualTestContext) {
    let title = (host.menus.borrow().last().into_iter().flatten())
        .find(|(title, _)| BLOCK_ELEMENT.contains(&title.as_ref()))
        .map(|(title, _)| title.to_string())
        .expect("Block element in the menu");
    cx.update(|_, cx| host.choose(&title, cx));
    cx.run_until_parked();
}

fn picking(shell: &Entity<Shell>, host: &Recorder, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| {
        shell.show_page_menu(10, made_up("text", true), point(px(400.), px(300.)), cx)
    });
    choose_block_element(host, cx);
    assert!(shell.read_with(cx, |shell, _| shell.block_picking(10)));
}

fn card(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| shell.block_card_drawn.get())
}

fn press(shell: &Entity<Shell>, along: f32, cx: &mut VisualTestContext) {
    let card = card(shell, cx).expect("no block card");
    let at = point(
        card.origin.x + card.size.width * along,
        card.origin.y + card.size.height - px(26.),
    );
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn block_element_is_offered_only_on_a_web_page_while_the_native_blocker_is_on(
    cx: &mut TestAppContext,
) {
    let (shell, host, cx) = window(cx);
    assert!(menu_offers_block(&shell, &host, 10, cx));
    assert!(
        !menu_offers_block(&shell, &host, 11, cx),
        "a file was offered a filter"
    );
    host.picks_ad_filters.set(false);
    assert!(
        !menu_offers_block(&shell, &host, 10, cx),
        "offered with ad blocking off, uBlock Origin chosen, or My filters locked"
    );
    host.picks_ad_filters.set(true);
    shell.update(cx, |shell, _| shell.private = true);
    assert!(
        !menu_offers_block(&shell, &host, 10, cx),
        "offered in private"
    );
    shell.update(cx, |shell, _| shell.private = false);
    host.space_agents.borrow_mut().insert(1, "claude".into());
    assert!(
        !menu_offers_block(&shell, &host, 10, cx),
        "offered in an agent's Space"
    );
    shell.update(cx, |shell, cx| shell.start_block_pick(10, cx));
    assert!(!shell.read_with(cx, |shell, _| shell.block_picking(10)));
    assert_eq!(host.take(), Vec::<String>::new());
}

#[gpui::test]
fn a_click_offers_selectors_broad_to_narrow_and_block_adds_the_one_chosen(cx: &mut TestAppContext) {
    let (shell, host, cx) = window(cx);
    picking(&shell, &host, cx);
    assert_eq!(host.take(), ["page menu 10 closes", "zap 10 true"]);
    assert!(card(&shell, cx).is_some(), "no card while pointing");

    shell.update(cx, |shell, cx| {
        shell.boost_zapped(10, None, cx);
        shell.boost_zapped(10, Some("#main > div:nth-of-type(2) > aside"), cx);
        shell.boost_zapped(10, Some("#other"), cx);
    });
    assert_eq!(
        host.take(),
        ["zap 10 false"],
        "the first pick ends pointing"
    );
    let offered = shell.read_with(cx, |shell, _| {
        let pick = shell.block_pick.clone().expect("a pick");
        (pick.candidates, pick.chosen)
    });
    assert_eq!(
        offered,
        (
            vec![
                "div:nth-of-type(2) > aside".to_string(),
                "#main > div:nth-of-type(2) > aside".to_string(),
            ],
            1
        ),
        "broadest first, the exact pick chosen"
    );

    shell.update(cx, |shell, cx| {
        shell.choose_block(7, cx);
        shell.choose_block(0, cx);
    });
    press(&shell, 0.75, cx);
    assert_eq!(
        host.take(),
        ["ad filter 1 example.com##div:nth-of-type(2) > aside"]
    );
    assert_eq!(card(&shell, cx), None);
    assert!(!shell.read_with(cx, |shell, _| shell.block_picking(10)));
    assert_eq!(
        crate::boosts::with(|boosts| boosts.get(1, "example.com")),
        None,
        "a filter isn't a Boost"
    );
}

#[gpui::test]
fn escape_or_cancel_leaves_without_a_filter(cx: &mut TestAppContext) {
    let (shell, host, cx) = window(cx);
    picking(&shell, &host, cx);
    host.take();
    cx.update(|window, cx| window.focus(&shell.read(cx).focus_handle.clone(), cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(host.take(), ["zap 10 false"]);
    assert_eq!(card(&shell, cx), None);

    picking(&shell, &host, cx);
    shell.update(cx, |shell, cx| shell.boost_zapped(10, Some("#ad"), cx));
    host.take();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(host.take(), Vec::<String>::new(), "pointing had ended");
    assert_eq!(card(&shell, cx), None);

    picking(&shell, &host, cx);
    host.take();
    press(&shell, 0.5, cx);
    assert_eq!(host.take(), ["zap 10 false"], "Cancel while pointing");
    assert_eq!(card(&shell, cx), None);

    picking(&shell, &host, cx);
    shell.update(cx, |shell, cx| shell.boost_zapped(10, Some("#ad"), cx));
    host.take();
    press(&shell, 0.25, cx);
    assert_eq!(host.take(), Vec::<String>::new());
    assert!(!shell.read_with(cx, |shell, _| shell.block_picking(10)));
}

#[gpui::test]
fn a_new_page_or_zap_ends_pointing(cx: &mut TestAppContext) {
    let (shell, host, cx) = window(cx);
    picking(&shell, &host, cx);
    host.take();
    shell.update(cx, |shell, cx| {
        shell.boost_zap_ended(10, cx);
        shell.boost_zapped(10, Some("#ad"), cx);
    });
    assert_eq!(host.take(), Vec::<String>::new());
    assert!(!shell.read_with(cx, |shell, _| shell.block_picking(10)));

    picking(&shell, &host, cx);
    host.take();
    shell.update(cx, |shell, cx| shell.start_zap(cx));
    assert!(!shell.read_with(cx, |shell, _| shell.block_picking(10)));
    assert_eq!(host.take()[0], "zap 10 false");
}
