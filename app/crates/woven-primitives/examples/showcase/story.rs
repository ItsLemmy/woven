use std::rc::Rc;

use gpui::{AnyElement, App, IntoElement, SharedString, Window};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Foundations,
    Controls,
    Overlays,
    Collections,
    Navigation,
    KeyboardA11y,
}

impl Category {
    pub const ALL: [Category; 6] = [
        Category::Foundations,
        Category::Controls,
        Category::Overlays,
        Category::Collections,
        Category::Navigation,
        Category::KeyboardA11y,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Category::Foundations => "Foundations",
            Category::Controls => "Controls",
            Category::Overlays => "Overlays",
            Category::Collections => "Collections",
            Category::Navigation => "Navigation",
            Category::KeyboardA11y => "Keyboard & a11y",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Category::Foundations => "category:foundations",
            Category::Controls => "category:controls",
            Category::Overlays => "category:overlays",
            Category::Collections => "category:collections",
            Category::Navigation => "category:navigation",
            Category::KeyboardA11y => "category:keyboard-a11y",
        }
    }
}

pub type Rows = Vec<(SharedString, SharedString)>;
pub type StoryRender = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
pub type StoryState = Rc<dyn Fn(&mut Window, &mut App) -> Rows>;

#[derive(Clone)]
pub struct Story {
    pub id: &'static str,
    pub title: &'static str,
    pub category: Category,
    pub render: StoryRender,
    pub state: StoryState,
}

impl Story {
    pub fn new<E: IntoElement>(
        id: &'static str,
        title: &'static str,
        category: Category,
        render: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Self {
            id,
            title,
            category,
            render: Rc::new(move |window, cx| render(window, cx).into_any_element()),
            state: Rc::new(|_, _| Vec::new()),
        }
    }

    pub fn state(mut self, f: impl Fn(&mut Window, &mut App) -> Rows + 'static) -> Self {
        self.state = Rc::new(f);
        self
    }
}

pub fn row(key: impl Into<SharedString>, value: impl ToString) -> (SharedString, SharedString) {
    (key.into(), value.to_string().into())
}
