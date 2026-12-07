use gpui::{App, KeyBinding, actions};

actions!(
    woven_primitives,
    [
        FocusNext,
        FocusPrev,
        MoveUp,
        MoveDown,
        MoveLeft,
        MoveRight,
        MoveFirst,
        MoveLast,
        PageUp,
        PageDown,
        ExtendUp,
        ExtendDown,
        ExtendFirst,
        ExtendLast,
        SelectAll,
        Activate,
        Increment,
        Decrement,
        IncrementLarge,
        DecrementLarge,
        Expand,
        Collapse,
    ]
);

pub const WP_FOCUS_SCOPE: &str = "WpFocusScope";
pub const WP_LIST: &str = "WpList";
pub const WP_TREE: &str = "WpTree";
pub const WP_ROVING: &str = "WpRoving";
pub const WP_RANGE: &str = "WpRange";
pub const WP_TEXT_INPUT: &str = "WpTextInput";
pub const WP_RTL: &str = "dir=rtl";

pub fn bindings() -> Vec<KeyBinding> {
    let scope = Some(WP_FOCUS_SCOPE);
    let list = Some(WP_LIST);
    let tree = Some(WP_TREE);
    let roving = Some(WP_ROVING);
    let range = Some(WP_RANGE);
    let range_rtl = Some("WpRange && dir == rtl");
    let mut bindings = vec![
        KeyBinding::new("tab", FocusNext, scope),
        KeyBinding::new("shift-tab", FocusPrev, scope),
        KeyBinding::new("up", MoveUp, list),
        KeyBinding::new("down", MoveDown, list),
        KeyBinding::new("left", MoveLeft, list),
        KeyBinding::new("right", MoveRight, list),
        KeyBinding::new("home", MoveFirst, list),
        KeyBinding::new("end", MoveLast, list),
        KeyBinding::new("pageup", PageUp, list),
        KeyBinding::new("pagedown", PageDown, list),
        KeyBinding::new("shift-up", ExtendUp, list),
        KeyBinding::new("shift-down", ExtendDown, list),
        KeyBinding::new("shift-home", ExtendFirst, list),
        KeyBinding::new("shift-end", ExtendLast, list),
        KeyBinding::new("enter", Activate, list),
        KeyBinding::new("space", Activate, list),
        KeyBinding::new("right", Expand, tree),
        KeyBinding::new("left", Collapse, tree),
        KeyBinding::new("up", MoveUp, roving),
        KeyBinding::new("down", MoveDown, roving),
        KeyBinding::new("left", MoveLeft, roving),
        KeyBinding::new("right", MoveRight, roving),
        KeyBinding::new("home", MoveFirst, roving),
        KeyBinding::new("end", MoveLast, roving),
        KeyBinding::new("up", Increment, range),
        KeyBinding::new("right", Increment, range),
        KeyBinding::new("down", Decrement, range),
        KeyBinding::new("left", Decrement, range),
        KeyBinding::new("pageup", IncrementLarge, range),
        KeyBinding::new("shift-up", IncrementLarge, range),
        KeyBinding::new("shift-right", IncrementLarge, range),
        KeyBinding::new("pagedown", DecrementLarge, range),
        KeyBinding::new("shift-down", DecrementLarge, range),
        KeyBinding::new("shift-left", DecrementLarge, range),
        KeyBinding::new("home", MoveFirst, range),
        KeyBinding::new("end", MoveLast, range),
        KeyBinding::new("right", Decrement, range_rtl),
        KeyBinding::new("left", Increment, range_rtl),
        KeyBinding::new("shift-right", DecrementLarge, range_rtl),
        KeyBinding::new("shift-left", IncrementLarge, range_rtl),
    ];
    bindings.extend(platform_bindings());
    bindings
}

#[cfg(target_os = "macos")]
fn platform_bindings() -> Vec<KeyBinding> {
    let list = Some(WP_LIST);
    vec![
        KeyBinding::new("cmd-a", SelectAll, list),
        KeyBinding::new("cmd-up", MoveFirst, list),
        KeyBinding::new("cmd-down", MoveLast, list),
        KeyBinding::new("alt-up", PageUp, list),
        KeyBinding::new("alt-down", PageDown, list),
        KeyBinding::new("cmd-shift-home", ExtendFirst, list),
        KeyBinding::new("cmd-shift-end", ExtendLast, list),
        KeyBinding::new("cmd-shift-up", ExtendFirst, list),
        KeyBinding::new("cmd-shift-down", ExtendLast, list),
    ]
}

#[cfg(not(target_os = "macos"))]
fn platform_bindings() -> Vec<KeyBinding> {
    let list = Some(WP_LIST);
    vec![
        KeyBinding::new("ctrl-a", SelectAll, list),
        KeyBinding::new("ctrl-home", MoveFirst, list),
        KeyBinding::new("ctrl-end", MoveLast, list),
        KeyBinding::new("ctrl-shift-home", ExtendFirst, list),
        KeyBinding::new("ctrl-shift-end", ExtendLast, list),
    ]
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(bindings());
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{
        Action, Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render,
        Styled, TestAppContext, Window, div,
    };

    use super::*;

    struct Recorder {
        context: &'static str,
        focus: FocusHandle,
        seen: Rc<RefCell<Vec<&'static str>>>,
    }

    fn record<A: Action>(
        seen: &Rc<RefCell<Vec<&'static str>>>,
        name: &'static str,
    ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
        let seen = seen.clone();
        move |_, _, _| seen.borrow_mut().push(name)
    }

    impl Render for Recorder {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let seen = &self.seen;
            div()
                .key_context(self.context)
                .track_focus(&self.focus)
                .size_full()
                .on_action(record::<MoveUp>(seen, "move-up"))
                .on_action(record::<MoveDown>(seen, "move-down"))
                .on_action(record::<MoveFirst>(seen, "move-first"))
                .on_action(record::<ExtendDown>(seen, "extend-down"))
                .on_action(record::<ExtendFirst>(seen, "extend-first"))
                .on_action(record::<ExtendLast>(seen, "extend-last"))
                .on_action(record::<Activate>(seen, "activate"))
                .on_action(record::<SelectAll>(seen, "select-all"))
                .on_action(record::<Expand>(seen, "expand"))
                .on_action(record::<Collapse>(seen, "collapse"))
                .on_action(record::<MoveRight>(seen, "move-right"))
                .on_action(record::<Increment>(seen, "increment"))
                .on_action(record::<Decrement>(seen, "decrement"))
                .on_action(record::<IncrementLarge>(seen, "increment-large"))
                .on_action(record::<FocusNext>(seen, "focus-next"))
                .on_action(record::<FocusPrev>(seen, "focus-prev"))
                .child(div())
        }
    }

    fn pressed(context: &'static str, keys: &str, cx: &mut TestAppContext) -> Vec<&'static str> {
        cx.update(crate::init);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let recorded = seen.clone();
        let (view, cx) = cx.add_window_view(move |_, cx| Recorder {
            context,
            focus: cx.focus_handle(),
            seen: recorded,
        });
        cx.update(|window, cx| {
            let focus = view.read(cx).focus.clone();
            focus.focus(window, cx)
        });
        cx.simulate_keystrokes(keys);
        seen.borrow().clone()
    }

    #[cfg(target_os = "macos")]
    const SELECT_ALL: &str = "cmd-a";
    #[cfg(not(target_os = "macos"))]
    const SELECT_ALL: &str = "ctrl-a";

    #[gpui::test]
    fn list_keys_move_extend_and_activate(cx: &mut TestAppContext) {
        let keys = format!("up down home shift-down enter space {SELECT_ALL}");
        assert_eq!(
            pressed(WP_LIST, &keys, cx),
            [
                "move-up",
                "move-down",
                "move-first",
                "extend-down",
                "activate",
                "activate",
                "select-all"
            ]
        );
    }

    #[cfg(target_os = "macos")]
    const PRIMARY: &str = "cmd";
    #[cfg(not(target_os = "macos"))]
    const PRIMARY: &str = "ctrl";

    #[gpui::test]
    fn primary_shift_home_and_end_extend_the_selection_to_either_end(cx: &mut TestAppContext) {
        let keys = format!("{PRIMARY}-shift-home {PRIMARY}-shift-end shift-home shift-end");
        assert_eq!(
            pressed(WP_LIST, &keys, cx),
            ["extend-first", "extend-last", "extend-first", "extend-last"]
        );
    }

    #[gpui::test]
    fn tree_context_turns_horizontal_arrows_into_expand_and_collapse(cx: &mut TestAppContext) {
        assert_eq!(
            pressed("WpList WpTree", "right left down", cx),
            ["expand", "collapse", "move-down"]
        );
    }

    #[gpui::test]
    fn plain_list_keeps_horizontal_arrows_as_moves(cx: &mut TestAppContext) {
        assert_eq!(pressed(WP_LIST, "right", cx), ["move-right"]);
    }

    #[gpui::test]
    fn range_keys_step_up_and_down(cx: &mut TestAppContext) {
        assert_eq!(
            pressed(WP_RANGE, "up right down left pageup shift-up", cx),
            [
                "increment",
                "increment",
                "decrement",
                "decrement",
                "increment-large",
                "increment-large"
            ]
        );
    }

    #[gpui::test]
    fn right_to_left_range_mirrors_horizontal_arrows(cx: &mut TestAppContext) {
        assert_eq!(
            pressed("WpRange dir=rtl", "right left up", cx),
            ["decrement", "increment", "increment"]
        );
    }

    #[gpui::test]
    fn tab_moves_focus_only_inside_a_focus_scope(cx: &mut TestAppContext) {
        assert_eq!(
            pressed(WP_FOCUS_SCOPE, "tab shift-tab", cx),
            ["focus-next", "focus-prev"]
        );
    }

    #[gpui::test]
    fn no_binding_fires_outside_primitive_contexts(cx: &mut TestAppContext) {
        assert!(pressed("Elsewhere", "up enter tab right", cx).is_empty());
    }

    #[gpui::test]
    fn init_twice_binds_each_key_once(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let once = cx.update(|cx| cx.key_bindings().borrow().bindings().count());
        cx.update(crate::init);
        let twice = cx.update(|cx| cx.key_bindings().borrow().bindings().count());
        assert!(once >= bindings().len());
        assert_eq!(twice, once);
    }
}
