use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::foundation::a11y::node;
use crate::foundation::bind::Callback;
use crate::foundation::dismiss::{By, Close, DismissOn, Why};
use crate::foundation::modal::Modal;
use crate::foundation::overlay::OverlayCx;
use crate::foundation::popper::AnchorHandle;
use crate::foundation::press::{TriggerElement, TriggerWiring, pressable};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::overlays::support::{
    Content, Tone, TriggerFn, button, closer, content_fn, modal_surface, open_state, trigger_fn,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertDialogPart {
    Title,
    Description,
    Body,
    Footer,
    Cancel,
    Confirm,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlertDialogSnapshot {
    pub open: bool,
    pub destructive: bool,
    pub settled: bool,
}

pub type OnAnswer = Rc<dyn Fn(&By, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct AlertDialog {
    id: ElementId,
    trigger: Option<TriggerFn>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<Callback<bool>>,
    on_close: Option<Callback<Close>>,
    title: Option<SharedString>,
    description: Option<SharedString>,
    content: Option<Content>,
    confirm_label: SharedString,
    cancel_label: SharedString,
    on_confirm: Option<OnAnswer>,
    on_cancel: Option<OnAnswer>,
    destructive: bool,
    settling: bool,
    styling: Styling<AlertDialogSnapshot, AlertDialogPart>,
}

impl_primitive!(AlertDialog {
    snapshot: AlertDialogSnapshot,
    part: AlertDialogPart
});

impl AlertDialog {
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
            confirm_label: "Continue".into(),
            cancel_label: "Cancel".into(),
            on_confirm: None,
            on_cancel: None,
            destructive: false,
            settling: true,
            styling: Styling::new(),
        }
    }

    pub fn trigger(mut self, trigger: impl TriggerElement + 'static) -> Self {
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

    pub fn confirm_label(mut self, label: impl Into<SharedString>) -> Self {
        self.confirm_label = label.into();
        self
    }

    pub fn cancel_label(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel_label = label.into();
        self
    }

    pub fn on_confirm(mut self, f: impl Fn(&By, &mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }

    pub fn on_cancel(mut self, f: impl Fn(&By, &mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }

    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    pub fn settling(mut self, settling: bool) -> Self {
        self.settling = settling;
        self
    }
}

struct Body {
    id: ElementId,
    title: Option<SharedString>,
    description: Option<SharedString>,
    content: Option<Content>,
    confirm_label: SharedString,
    cancel_label: SharedString,
    on_confirm: Option<OnAnswer>,
    on_cancel: Option<OnAnswer>,
    open: bool,
    destructive: bool,
    styling: Styling<AlertDialogSnapshot, AlertDialogPart>,
}

impl RenderOnce for AlertDialog {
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
            let show = open.clone();
            let wiring = TriggerWiring::new(move |_, window, cx| show.set(true, window, cx))
                .expanded(is_open)
                .anchor(AnchorHandle::keyed(&self.id, "trigger", window, cx));
            trigger(wiring)
        });
        let body = Rc::new(Body {
            id: self.id.clone(),
            title: self.title.clone(),
            description: self.description.clone(),
            content: self.content,
            confirm_label: self.confirm_label,
            cancel_label: self.cancel_label,
            on_confirm: self.on_confirm,
            on_cancel: self.on_cancel.clone(),
            open: is_open,
            destructive: self.destructive,
            styling: self.styling,
        });
        let on_cancel = self.on_cancel;
        let close = closer(open, self.on_close);
        let surface = body.clone();
        let modal = Modal::new(self.id.clone())
            .open(is_open)
            .role(Role::AlertDialog)
            .dismiss_on(DismissOn::ALERT)
            .settling(self.settling)
            .on_close(move |c, window, cx| {
                if c.why == Why::Escape
                    && let Some(on_cancel) = &on_cancel
                {
                    on_cancel(&c.by, window, cx);
                }
                close(c, window, cx)
            })
            .surface(move |el, window, cx| {
                let snap = surface.snapshot(None, cx);
                let el = el
                    .when_some(surface.title.clone(), |el, t| el.aria_label(t))
                    .when_some(surface.description.clone(), |el, d| el.aria_description(d));
                surface.styling.root(el, &snap, themed_surface, window, cx)
            })
            .content(move |ocx, window, cx| body.render(ocx, window, cx));
        div().children(trigger).child(modal)
    }
}

impl Body {
    fn snapshot(&self, ocx: Option<&OverlayCx>, cx: &App) -> AlertDialogSnapshot {
        let settled = ocx
            .and_then(|ocx| ocx.settling.as_ref())
            .is_none_or(|settling| settling.settled(cx));
        AlertDialogSnapshot {
            open: self.open,
            destructive: self.destructive,
            settled,
        }
    }

    fn render(&self, ocx: &OverlayCx, window: &mut Window, cx: &mut App) -> AnyElement {
        let snap = self.snapshot(Some(ocx), cx);
        let theme = Theme::of(window, cx);
        let styling = &self.styling;
        let title = self.title.clone().map(|title| {
            let el = node(part_id(&self.id, "title"), Role::Heading).child(title);
            styling.part(AlertDialogPart::Title, el, &snap, themed_title, window, cx)
        });
        let description = self.description.clone().map(|text| {
            let el = node(part_id(&self.id, "description"), Role::Paragraph).child(text);
            styling.part(
                AlertDialogPart::Description,
                el,
                &snap,
                themed_description,
                window,
                cx,
            )
        });
        let content = self.content.as_ref().map(|content| {
            let el = div()
                .id(part_id(&self.id, "body"))
                .child(content(ocx, window, cx));
            styling.part(AlertDialogPart::Body, el, &snap, themed_body, window, cx)
        });
        let (shut, on_cancel) = (ocx.close.clone(), self.on_cancel.clone());
        let cancel = button(
            part_id(&self.id, "cancel"),
            self.cancel_label.clone(),
            Tone::Plain,
            &theme,
        )
        .on_click(move |click, window, cx| {
            let by = By::of(click);
            if let Some(on_cancel) = &on_cancel {
                on_cancel(&by, window, cx);
            }
            shut.close(Close::new(Why::CloseCommand, by), window, cx);
        });
        let cancel = styling.part(
            AlertDialogPart::Cancel,
            cancel,
            &snap,
            themed_cancel,
            window,
            cx,
        );
        let tone = match self.destructive {
            true => Tone::Danger,
            false => Tone::Accent,
        };
        let (shut, on_confirm) = (ocx.close.clone(), self.on_confirm.clone());
        let confirm = pressable(
            button(
                part_id(&self.id, "confirm"),
                self.confirm_label.clone(),
                tone,
                &theme,
            ),
            false,
            ocx.settling.as_ref(),
            Rc::new(move |click, window, cx| {
                let by = By::of(click);
                if let Some(on_confirm) = &on_confirm {
                    on_confirm(&by, window, cx);
                }
                shut.close(Close::new(Why::Chosen, by), window, cx);
            }),
            cx,
        );
        let confirm = styling.part(
            AlertDialogPart::Confirm,
            confirm,
            &snap,
            themed_confirm,
            window,
            cx,
        );
        let footer = div()
            .id(part_id(&self.id, "footer"))
            .child(cancel)
            .child(confirm);
        let footer = styling.part(
            AlertDialogPart::Footer,
            footer,
            &snap,
            themed_footer,
            window,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .children(title)
            .children(description)
            .children(content)
            .child(footer)
            .into_any_element()
    }
}

fn themed_surface(el: Stateful<Div>, _: &AlertDialogSnapshot, theme: &Theme) -> Stateful<Div> {
    modal_surface(el, theme)
        .rounded(theme.radius.lg)
        .min_w(px(320.))
        .max_w(px(440.))
        .p(theme.space.xxl)
}

fn themed_title(el: Stateful<Div>, _: &AlertDialogSnapshot, theme: &Theme) -> Stateful<Div> {
    el.text_size(theme.text.title)
        .font_weight(theme.text.strong)
}

fn themed_description(el: Stateful<Div>, _: &AlertDialogSnapshot, theme: &Theme) -> Stateful<Div> {
    el.mt(theme.space.sm).text_color(theme.color.text_muted)
}

fn themed_body(el: Stateful<Div>, _: &AlertDialogSnapshot, theme: &Theme) -> Stateful<Div> {
    el.mt(theme.space.lg)
}

fn themed_footer(el: Stateful<Div>, _: &AlertDialogSnapshot, theme: &Theme) -> Stateful<Div> {
    el.mt(theme.space.xl)
        .flex()
        .justify_end()
        .gap(theme.space.md)
}

fn themed_cancel(el: Stateful<Div>, _: &AlertDialogSnapshot, _: &Theme) -> Stateful<Div> {
    el
}

fn themed_confirm(el: Stateful<Div>, _: &AlertDialogSnapshot, _: &Theme) -> Stateful<Div> {
    el
}
