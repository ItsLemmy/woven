use gpui::{App, KeyBinding, actions};

use crate::foundation::actions::WP_TEXT_INPUT;

actions!(
    woven_text,
    [
        Backspace,
        Delete,
        DeleteWordBack,
        DeleteWordForward,
        DeleteToStart,
        DeleteToEnd,
        Left,
        Right,
        Up,
        Down,
        WordLeft,
        WordRight,
        Home,
        End,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectWordLeft,
        SelectWordRight,
        SelectToStart,
        SelectToEnd,
        SelectAll,
        Copy,
        Cut,
        Paste,
        Undo,
        Redo,
        Submit,
        Cancel,
        Newline,
        ShowCharacterPalette,
    ]
);

pub const MULTILINE: &str = "multiline";

const ON_MAC: bool = cfg!(target_os = "macos");

pub fn bindings() -> Vec<KeyBinding> {
    let field = Some(WP_TEXT_INPUT);
    let single = Some("WpTextInput && !multiline");
    let lines = Some("WpTextInput && multiline");
    let mut bindings = vec![
        KeyBinding::new("backspace", Backspace, field),
        KeyBinding::new("shift-backspace", Backspace, field),
        KeyBinding::new("delete", Delete, field),
        KeyBinding::new("left", Left, field),
        KeyBinding::new("right", Right, field),
        KeyBinding::new("shift-left", SelectLeft, field),
        KeyBinding::new("shift-right", SelectRight, field),
        KeyBinding::new("home", Home, field),
        KeyBinding::new("end", End, field),
        KeyBinding::new("shift-home", SelectToStart, field),
        KeyBinding::new("shift-end", SelectToEnd, field),
        KeyBinding::new("escape", Cancel, field),
        KeyBinding::new("enter", Submit, single),
        KeyBinding::new("enter", Newline, lines),
        KeyBinding::new("shift-enter", Newline, lines),
        KeyBinding::new("up", Up, lines),
        KeyBinding::new("down", Down, lines),
        KeyBinding::new("shift-up", SelectUp, lines),
        KeyBinding::new("shift-down", SelectDown, lines),
    ];
    if ON_MAC {
        bindings.extend([
            KeyBinding::new("cmd-a", SelectAll, field),
            KeyBinding::new("cmd-c", Copy, field),
            KeyBinding::new("cmd-x", Cut, field),
            KeyBinding::new("cmd-v", Paste, field),
            KeyBinding::new("cmd-z", Undo, field),
            KeyBinding::new("cmd-shift-z", Redo, field),
            KeyBinding::new("alt-backspace", DeleteWordBack, field),
            KeyBinding::new("alt-delete", DeleteWordForward, field),
            KeyBinding::new("cmd-backspace", DeleteToStart, field),
            KeyBinding::new("cmd-delete", DeleteToEnd, field),
            KeyBinding::new("ctrl-k", DeleteToEnd, field),
            KeyBinding::new("ctrl-d", Delete, field),
            KeyBinding::new("alt-left", WordLeft, field),
            KeyBinding::new("alt-right", WordRight, field),
            KeyBinding::new("alt-shift-left", SelectWordLeft, field),
            KeyBinding::new("alt-shift-right", SelectWordRight, field),
            KeyBinding::new("cmd-left", Home, field),
            KeyBinding::new("cmd-right", End, field),
            KeyBinding::new("cmd-shift-left", SelectToStart, field),
            KeyBinding::new("cmd-shift-right", SelectToEnd, field),
            KeyBinding::new("ctrl-a", Home, field),
            KeyBinding::new("ctrl-e", End, field),
            KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, field),
            KeyBinding::new("cmd-enter", Submit, lines),
        ]);
    } else {
        bindings.extend([
            KeyBinding::new("ctrl-a", SelectAll, field),
            KeyBinding::new("ctrl-c", Copy, field),
            KeyBinding::new("ctrl-x", Cut, field),
            KeyBinding::new("ctrl-v", Paste, field),
            KeyBinding::new("ctrl-z", Undo, field),
            KeyBinding::new("ctrl-shift-z", Redo, field),
            KeyBinding::new("ctrl-y", Redo, field),
            KeyBinding::new("ctrl-backspace", DeleteWordBack, field),
            KeyBinding::new("ctrl-delete", DeleteWordForward, field),
            KeyBinding::new("ctrl-shift-backspace", DeleteToStart, field),
            KeyBinding::new("ctrl-shift-delete", DeleteToEnd, field),
            KeyBinding::new("ctrl-left", WordLeft, field),
            KeyBinding::new("ctrl-right", WordRight, field),
            KeyBinding::new("ctrl-shift-left", SelectWordLeft, field),
            KeyBinding::new("ctrl-shift-right", SelectWordRight, field),
            KeyBinding::new("ctrl-enter", Submit, lines),
        ]);
    }
    bindings
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(bindings());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_binding_lives_in_the_text_input_context() {
        let all = bindings();
        assert!(all.len() > 30);
        for binding in &all {
            let context = binding.predicate().map(|predicate| predicate.to_string());
            assert!(
                context.is_some_and(|context| context.contains(WP_TEXT_INPUT)),
                "{binding:?}"
            );
        }
    }
}
