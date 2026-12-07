mod combobox;
#[allow(clippy::single_range_in_vec_init)]
mod command_palette;
mod list_box;
mod select;
mod tag_group;
mod tree;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Entity, EntityInputHandler, KeyUpEvent, Keystroke, Modifiers, VisualTestContext};

use crate::foundation::collection::{ItemKind, ItemMeta, Key};
use crate::foundation::dismiss::Close;
use crate::foundation::probe;
use crate::foundation::window_ui::WindowUi;
use crate::test_support::keys;
use crate::text::input::TextInput;

#[derive(Clone)]
pub struct Log<T>(Rc<RefCell<Vec<T>>>);

impl<T> Default for Log<T> {
    fn default() -> Self {
        Self(Rc::default())
    }
}

impl<T: Clone + 'static> Log<T> {
    pub fn push(&self, value: T) {
        self.0.borrow_mut().push(value);
    }

    pub fn all(&self) -> Vec<T> {
        self.0.borrow().clone()
    }

    pub fn last(&self) -> Option<T> {
        self.0.borrow().last().cloned()
    }

    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
}

#[derive(Clone)]
pub struct Cell<T>(Rc<RefCell<T>>);

impl<T: Clone + 'static> Cell<T> {
    pub fn new(value: T) -> Self {
        Self(Rc::new(RefCell::new(value)))
    }

    pub fn get(&self) -> T {
        self.0.borrow().clone()
    }

    pub fn set(&self, value: T) {
        *self.0.borrow_mut() = value;
    }
}

pub fn key(text: &str) -> Key {
    Key::from(text.to_lowercase().replace(' ', "-"))
}

pub fn keys_of(list: &[&str]) -> Vec<Key> {
    list.iter().map(|text| key(text)).collect()
}

pub fn list(entries: &[&str]) -> Rc<[ItemMeta]> {
    (entries.iter())
        .map(|entry| match *entry {
            "-" => ItemMeta::new("sep", "").kind(ItemKind::Separator),
            _ if entry.starts_with('#') => {
                ItemMeta::new(key(&entry[1..]), entry[1..].to_string()).kind(ItemKind::Group)
            }
            _ if entry.starts_with('!') => {
                ItemMeta::new(key(&entry[1..]), entry[1..].to_string()).disabled(true)
            }
            _ => ItemMeta::new(key(entry), entry.to_string()),
        })
        .collect()
}

pub fn foreground(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
}

pub fn click_key(cx: &mut VisualTestContext, stroke: &'static str) {
    keys(cx, stroke);
    let keystroke = Keystroke::parse(stroke).unwrap();
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.run_until_parked();
}

pub fn secondary(cx: &mut VisualTestContext) -> Modifiers {
    cx.update(|_, cx| Modifiers::secondary_key(cx))
}

pub fn select_all_keys() -> &'static str {
    match cfg!(target_os = "macos") {
        true => "cmd-a",
        false => "ctrl-a",
    }
}

pub fn shown(id: &str) -> bool {
    probe::find(id).is_some()
}

pub fn marks_with(prefix: &str) -> Vec<String> {
    (probe::marks().into_iter())
        .map(|mark| mark.id.to_string())
        .filter(|id| id.starts_with(prefix))
        .collect()
}

pub fn last_close(cx: &mut VisualTestContext) -> Option<Close> {
    cx.update(|window, cx| {
        WindowUi::of(window, cx)
            .read(cx)
            .last_close()
            .map(|(_, close)| close)
    })
}

pub fn compose(cx: &mut VisualTestContext, input: &Entity<TextInput>, text: &str) {
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, text, None, window, cx)
        })
    });
    cx.run_until_parked();
}

pub fn commit(cx: &mut VisualTestContext, input: &Entity<TextInput>, text: &str) {
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.replace_text_in_range(None, text, window, cx)
        })
    });
    cx.run_until_parked();
}

pub fn text_of(cx: &mut VisualTestContext, input: &Entity<TextInput>) -> String {
    cx.read(|cx| input.read(cx).text().to_string())
}

pub fn focused(cx: &mut VisualTestContext, input: &Entity<TextInput>) -> bool {
    cx.update(|window, cx| input.read(cx).is_focused(window))
}
