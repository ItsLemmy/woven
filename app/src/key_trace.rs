use gpui::{App, KeyContext, KeystrokeEvent, OperatingSystem, Window};

pub fn watch(cx: &mut App) {
    cx.observe_keystrokes(|event, window, cx| {
        if crate::drive_events::on() && is_shortcut(event) {
            crate::log!("{}", line(event, window, cx));
        }
    })
    .detach();
}

fn is_shortcut(event: &KeystrokeEvent) -> bool {
    let held = event.keystroke.modifiers;
    held.platform || held.control || held.alt
}

fn line(event: &KeystrokeEvent, window: &Window, cx: &App) -> String {
    let focus = if window.focused(cx).is_some() {
        "some"
    } else {
        "none"
    };
    let action = event.action.as_ref().map_or("none", |action| action.name());
    describe(
        &event.keystroke.unparse(OperatingSystem::Mac),
        window.is_window_active(),
        focus,
        action,
        &event.context_stack,
    )
}

fn describe(key: &str, active: bool, focus: &str, action: &str, contexts: &[KeyContext]) -> String {
    let contexts: Vec<String> = contexts.iter().map(|each| format!("{each:?}")).collect();
    format!(
        "browser: keystroke {key} gpui window active {}, focus {focus}, action {action}, contexts [{}]",
        u8::from(active),
        contexts.join(" > ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_shortcut_names_its_window_focus_and_missing_action() {
        assert_eq!(
            describe("cmd-w", true, "none", "none", &[]),
            "browser: keystroke cmd-w gpui window active 1, focus none, action none, contexts []"
        );
    }

    #[test]
    fn a_taken_shortcut_names_the_action_and_the_contexts_it_was_found_in() {
        let mut shell = KeyContext::default();
        shell.add("Shell");
        let line = describe("cmd-l", false, "some", "browser::Run", &[shell]);
        assert!(line.contains("action browser::Run"), "{line}");
        assert!(line.contains("Shell"), "{line}");
    }
}
