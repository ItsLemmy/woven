use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
};

use crate::foundation::a11y::node;
use crate::foundation::bind::Callback;
use crate::foundation::dismiss::{By, Close, DismissOn, Why};
use crate::foundation::modal::Modal;
use crate::foundation::overlay::OverlayCx;
use crate::foundation::popper::AnchorHandle;
use crate::foundation::press::TriggerWiring;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::overlays::support::{
    Content, Tone, TriggerFn, button, closer, content_fn, modal_surface, open_state, trigger_fn,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogPart {
    Title,
    Description,
    Body,
    Footer,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DialogSnapshot {
    pub open: bool,
}

#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    trigger: Option<TriggerFn>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<Callback<bool>>,
    on_close: Option<Callback<Close>>,
    title: Option<SharedString>,
    description: Option<SharedString>,
    content: Option<Content>,
    footer: Option<Content>,
    dismiss_on: DismissOn,
    close_button: bool,
    styling: Styling<DialogSnapshot, DialogPart>,
}

impl_primitive!(Dialog {
    snapshot: DialogSnapshot,
    part: DialogPart
});

impl Dialog {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            trigger: None,
            open: None,
            default_open: false,
            on_open_change: None,
            on_close: None,
            title: None,
            description: None,
            content: None,
            footer: None,
            dismiss_on: DismissOn::MODAL,
            close_button: true,
            styling: Styling::new(),
        }
    }

    pub fn trigger(
        mut self,
        trigger: impl crate::foundation::press::TriggerElement + 'static,
    ) -> Self {
        self.trigger = Some(trigger_fn(trigger));
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn on_open_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f));
        self
    }

    pub fn on_close(mut self, f: impl Fn(&Close, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn content<E: IntoElement>(
        mut self,
        f: impl Fn(&OverlayCx, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(content_fn(f));
        self
    }

    pub fn footer<E: IntoElement>(
        mut self,
        f: impl Fn(&OverlayCx, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.footer = Some(content_fn(f));
        self
    }

    pub fn dismiss_on(mut self, dismiss_on: DismissOn) -> Self {
        self.dismiss_on = dismiss_on;
        self
    }

    pub fn close_button(mut self, shown: bool) -> Self {
        self.close_button = shown;
        self
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = open_state(
            &self.id,
            self.open,
            self.default_open,
            self.on_open_change.clone(),
            window,
            cx,
        );
        let is_open = *open.get();
        let trigger = self.trigger.map(|trigger| {
            let toggle = open.clone();
            let wiring = TriggerWiring::new(move |_, window, cx| toggle.set(true, window, cx))
                .expanded(is_open)
                .anchor(AnchorHandle::keyed(&self.id, "trigger", window, cx));
            trigger(wiring)
        });
        let snap = Rc::new(DialogSnapshot { open: is_open });
        let styling = Rc::new(self.styling);
        let body = Rc::new(Body {
            id: self.id.clone(),
            title: self.title.clone(),
            description: self.description.clone(),
            content: self.content,
            footer: self.footer,
            close_button: self.close_button,
        });
        let (surface_snap, surface_styling) = (snap.clone(), styling.clone());
        let (title, description) = (self.title, self.description);
        let modal = Modal::new(self.id.clone())
            .open(is_open)
            .role(Role::Dialog)
            .dismiss_on(self.dismiss_on)
            .on_close(closer(open, self.on_close))
            .surface(move |el, window, cx| {
                let el = el
                    .when_some(title.clone(), |el, title| el.aria_label(title))
                    .when_some(description.clone(), |el, d| el.aria_description(d));
                surface_styling.root(el, &surface_snap, themed_surface, window, cx)
            })
            .content(move |ocx, window, cx| body.render(ocx, &snap, &styling, window, cx));
        div().children(trigger).child(modal)
    }
}

struct Body {
    id: ElementId,
    title: Option<SharedString>,
    description: Option<SharedString>,
    content: Option<Content>,
    footer: Option<Content>,
    close_button: bool,
}

impl Body {
    fn render(
        &self,
        ocx: &OverlayCx,
        snap: &DialogSnapshot,
        styling: &Styling<DialogSnapshot, DialogPart>,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui::AnyElement {
        let title = self.title.clone().map(|title| {
            let el = node(part_id(&self.id, "title"), Role::Heading).child(title);
            styling.part(DialogPart::Title, el, snap, themed_title, window, cx)
        });
        let description = self.description.clone().map(|text| {
            let el = node(part_id(&self.id, "description"), Role::Paragraph).child(text);
            styling.part(
                DialogPart::Description,
                el,
                snap,
                themed_description,
                window,
                cx,
            )
        });
        let content = self.content.as_ref().map(|content| {
            let el = div()
                .id(part_id(&self.id, "body"))
                .child(content(ocx, window, cx));
            styling.part(DialogPart::Body, el, snap, themed_body, window, cx)
        });
        let footer = self.footer.as_ref().map(|footer| {
            let el = div()
                .id(part_id(&self.id, "footer"))
                .child(footer(ocx, window, cx));
            styling.part(DialogPart::Footer, el, snap, themed_footer, window, cx)
        });
        let close = self.close_button.then(|| {
            let theme = Theme::of(window, cx);
            let shut = ocx.close.clone();
            let el = button(part_id(&self.id, "close"), "✕", Tone::Plain, &theme)
                .aria_label("Close")
                .on_click(move |click: &ClickEvent, window, cx| {
                    shut.close(Close::new(Why::CloseCommand, By::of(click)), window, cx)
                });
            styling.part(DialogPart::Close, el, snap, themed_close, window, cx)
        });
        div()
            .relative()
            .flex()
            .flex_col()
            .children(title)
            .children(description)
            .children(content)
            .children(footer)
            .children(close)
            .into_any_element()
    }
}

fn themed_surface(
    el: Stateful<gpui::Div>,
    _: &DialogSnapshot,
    theme: &Theme,
) -> Stateful<gpui::Div> {
    modal_surface(el, theme)
        .rounded(theme.radius.lg)
        .min_w(gpui::px(320.))
        .max_w(gpui::px(520.))
        .p(theme.space.xxl)
        .gap(theme.space.md)
}

fn themed_title(el: Stateful<gpui::Div>, _: &DialogSnapshot, theme: &Theme) -> Stateful<gpui::Div> {
    el.text_size(theme.text.title)
        .font_weight(theme.text.strong)
        .pr(theme.space.xxl)
}

fn themed_description(
    el: Stateful<gpui::Div>,
    _: &DialogSnapshot,
    theme: &Theme,
) -> Stateful<gpui::Div> {
    el.mt(theme.space.xs).text_color(theme.color.text_muted)
}

fn themed_body(el: Stateful<gpui::Div>, _: &DialogSnapshot, theme: &Theme) -> Stateful<gpui::Div> {
    el.mt(theme.space.lg)
}

fn themed_footer(
    el: Stateful<gpui::Div>,
    _: &DialogSnapshot,
    theme: &Theme,
) -> Stateful<gpui::Div> {
    el.mt(theme.space.xl)
        .flex()
        .justify_end()
        .gap(theme.space.md)
}

fn themed_close(el: Stateful<gpui::Div>, _: &DialogSnapshot, theme: &Theme) -> Stateful<gpui::Div> {
    el.absolute()
        .top(-theme.space.md)
        .right(-theme.space.md)
        .size(theme.size.control)
        .px_0()
        .border_color(gpui::transparent_black())
}
