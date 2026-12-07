use std::cell::RefCell;
use std::rc::Rc;

use gpui::{App, ElementId, Entity, EntityId, Focusable, SharedString, Subscription, Window};

use crate::foundation::bind::{Callback, keyed};
use crate::text::input::{TextEvent, TextInput};

#[derive(Default)]
pub struct TextHooks {
    pub on_change: Option<Callback<SharedString>>,
    pub on_submit: Option<Callback<SharedString>>,
    pub on_cancel: Option<Callback<SharedString>>,
    pub on_blur: Option<Callback<SharedString>>,
}

#[derive(Default)]
struct TextWiring {
    hooks: Rc<RefCell<TextHooks>>,
    input: Option<EntityId>,
    _subscription: Option<Subscription>,
}

pub fn keyed_input(
    id: &ElementId,
    hoisted: Option<&Entity<TextInput>>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<TextInput> {
    match hoisted {
        Some(input) => input.clone(),
        None => keyed(id, "input", window, cx, TextInput::new),
    }
}

pub fn focus_input(input: &Entity<TextInput>, window: &mut Window, cx: &mut App) {
    let (handle, disabled) = {
        let input = input.read(cx);
        (input.focus_handle(cx), input.disabled())
    };
    if !disabled {
        window.focus(&handle, cx);
    }
}

pub fn wire_text(
    id: &ElementId,
    input: &Entity<TextInput>,
    hooks: TextHooks,
    window: &mut Window,
    cx: &mut App,
) {
    let wiring = keyed(id, "text-wiring", window, cx, |_, _| TextWiring::default());
    let (shared, wired) = wiring.read_with(cx, |wiring, _| {
        (
            wiring.hooks.clone(),
            wiring.input == Some(input.entity_id()),
        )
    });
    *shared.borrow_mut() = hooks;
    if wired {
        return;
    }
    let subscription = window.subscribe(input, cx, move |input, event: &TextEvent, window, cx| {
        if matches!(event, TextEvent::Focused | TextEvent::Blurred) {
            window.refresh();
        }
        let hook = {
            let hooks = shared.borrow();
            match event {
                TextEvent::Changed => hooks.on_change.clone(),
                TextEvent::Submitted => hooks.on_submit.clone(),
                TextEvent::Cancelled => hooks.on_cancel.clone(),
                TextEvent::Blurred => hooks.on_blur.clone(),
                TextEvent::Focused => None,
            }
        };
        if let Some(hook) = hook {
            let text = SharedString::from(input.read(cx).text().to_string());
            hook(&text, window, cx);
        }
    });
    let entity = input.entity_id();
    wiring.update(cx, |wiring, _| {
        wiring.input = Some(entity);
        wiring._subscription = Some(subscription);
    });
}
