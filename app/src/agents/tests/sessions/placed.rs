use super::*;
use crate::agents::task::USER_NAMED;

fn act(agents: &Entity<Agents>, key: &str, action: TaskAction, cx: &mut TestAppContext) {
    agents.update(cx, |agents, cx| _ = agents.task_action(key, action, cx));
}

#[gpui::test]
fn the_users_name_for_a_thread_outlasts_its_agents_title(cx: &mut TestAppContext) {
    let (agents, _) = at_work(cx);
    let key = cards(&agents, cx)[0].agent.to_string();
    let start = std::time::Instant::now();
    assert!(
        !call_at(&agents, 3, "title", json!({ "text": "Coupon" }), start, cx)
            .recv()
            .unwrap()
            .error
    );
    act(&agents, &key, TaskAction::Rename("   ".into()), cx);
    assert_eq!(titled(&agents, cx), "Coupon");
    act(
        &agents,
        &key,
        TaskAction::Rename(" Spring sale\n".into()),
        cx,
    );
    assert_eq!(titled(&agents, cx), "Spring sale");

    let later = start + RENAMING * 2;
    let answer = call_at(&agents, 4, "title", json!({ "text": "Basket" }), later, cx);
    let answer = answer.recv().unwrap();
    assert!(!answer.error, "{answer:?}");
    assert!(answer.text.contains("“Spring sale”"), "{}", answer.text);
    assert_eq!(titled(&agents, cx), "Spring sale");
    let logged = log(&agents, "claude-code", cx);
    assert!(
        (logged.iter()).any(|(action, _, refused)| action == "title" && refused == USER_NAMED),
        "{logged:?}"
    );
}

#[gpui::test]
fn a_thread_moves_only_to_a_space_of_its_own_profile(cx: &mut TestAppContext) {
    let (agents, browser) = at_work(cx);
    let key = cards(&agents, cx)[0].agent.to_string();
    let homes = |cx: &mut TestAppContext| agents.read_with(cx, |agents, _| agents.homes_for(&key));
    browser
        .tabs
        .borrow_mut()
        .push((40, 3, "Notes", "https://www.example.com/notes"));
    browser
        .tabs
        .borrow_mut()
        .push((41, 7, "Mail", "https://www.example.com/mail"));
    browser.profiles.borrow_mut().push((7, "Profile 2"));
    assert_eq!(card(&agents, &key, cx).home, 1);
    assert!(
        homes(cx).contains(&3) && !homes(cx).contains(&7),
        "{:?}",
        homes(cx)
    );

    act(&agents, &key, TaskAction::MoveTo(7), cx);
    act(&agents, &key, TaskAction::MoveTo(2), cx);
    assert_eq!(card(&agents, &key, cx).home, 1, "moved out of its profile");
    act(&agents, &key, TaskAction::MoveTo(3), cx);
    assert_eq!(card(&agents, &key, cx).home, 3);
    act(&agents, &key, TaskAction::MoveTo(1), cx);
    assert_eq!(card(&agents, &key, cx).home, 1, "no way back");

    agents.update(cx, |agents, _| {
        agents.task_mut(&key).unwrap().private = true
    });
    assert!(homes(cx).is_empty());
    act(&agents, &key, TaskAction::MoveTo(3), cx);
    assert_eq!(card(&agents, &key, cx).home, 1, "a private thread moved");
}

#[gpui::test]
fn undoing_the_users_first_name_gives_the_name_back_to_the_agent(cx: &mut TestAppContext) {
    let (agents, _) = at_work(cx);
    let key = cards(&agents, cx)[0].agent.to_string();
    let start = std::time::Instant::now();
    _ = call_at(&agents, 3, "title", json!({ "text": "Coupon" }), start, cx).recv();
    act(&agents, &key, TaskAction::Rename("Spring sale".into()), cx);
    act(&agents, &key, TaskAction::GiveBackName("Coupon".into()), cx);
    assert_eq!(titled(&agents, cx), "Coupon");
    assert!(!card(&agents, &key, cx).user_named);

    let later = start + RENAMING * 2;
    let answer = call_at(&agents, 4, "title", json!({ "text": "Basket" }), later, cx);
    assert!(!answer.recv().unwrap().error);
    assert_eq!(titled(&agents, cx), "Basket");
}

#[gpui::test]
fn an_agent_names_its_thread_right_after_the_user_gives_the_name_back(cx: &mut TestAppContext) {
    let (agents, _) = at_work(cx);
    let key = cards(&agents, cx)[0].agent.to_string();
    let before = titled(&agents, cx);
    act(&agents, &key, TaskAction::Rename("Spring sale".into()), cx);
    act(&agents, &key, TaskAction::GiveBackName(before.into()), cx);
    let now = std::time::Instant::now();
    let answer = call_at(&agents, 3, "title", json!({ "text": "Basket" }), now, cx);
    let answer = answer.recv().unwrap();
    assert!(!answer.error, "{answer:?}");
    assert_eq!(titled(&agents, cx), "Basket");
}

#[gpui::test]
fn a_thread_whose_space_is_deleted_goes_to_the_first_one_left(cx: &mut TestAppContext) {
    let (agents, browser) = at_work(cx);
    let key = cards(&agents, cx)[0].agent.to_string();
    browser
        .tabs
        .borrow_mut()
        .push((40, 3, "Notes", "https://www.example.com/notes"));
    act(&agents, &key, TaskAction::MoveTo(3), cx);
    assert_eq!(card(&agents, &key, cx).home, 3);

    browser.tabs.borrow_mut().retain(|tab| tab.1 != 3);
    agents.update(cx, |agents, cx| {
        agents.profiles_are(vec!["Default".into()], cx)
    });
    let home = card(&agents, &key, cx).home;
    let first = agents.read_with(cx, |agents, _| agents.homes_for(&key)[0]);
    assert_eq!(home, first);
    assert_ne!(home, 3);
}

#[gpui::test]
fn an_archived_thread_whose_space_is_deleted_comes_back_to_the_first_one_left(
    cx: &mut TestAppContext,
) {
    let (agents, browser) = at_work(cx);
    let key = cards(&agents, cx)[0].agent.to_string();
    browser
        .tabs
        .borrow_mut()
        .push((40, 3, "Notes", "https://www.example.com/notes"));
    act(&agents, &key, TaskAction::MoveTo(3), cx);
    act(&agents, &key, TaskAction::Dismiss, cx);

    browser.tabs.borrow_mut().retain(|tab| tab.1 != 3);
    agents.update(cx, |agents, cx| {
        agents.profiles_are(vec!["Default".into()], cx)
    });
    act(&agents, &key, TaskAction::Restore, cx);
    let home = card(&agents, &key, cx).home;
    let first = agents.read_with(cx, |agents, _| agents.homes_for(&key)[0]);
    assert_eq!(home, first);
    assert_ne!(home, 3);
}
