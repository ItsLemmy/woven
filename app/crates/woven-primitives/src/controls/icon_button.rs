use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, Pixels, RenderOnce, SharedString, Window,
};

use crate::controls::button::{Button, ButtonPart, ButtonSnapshot, ButtonVariant};
use crate::controls::support::{ControlSize, RenderFn, render_fn};
use crate::foundation::motion::PRESS_SCALE;
use crate::foundation::press::{OnPress, TriggerElement, TriggerWiring};
use crate::foundation::settling::Settling;
use crate::foundation::styling::Styling;
use crate::impl_primitive;

#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    aria_label: Option<SharedString>,
    icon: Option<AnyElement>,
    variant: ButtonVariant,
    size: ControlSize,
    disabled: bool,
    loading: bool,
    hit_slop: Pixels,
    press_scale: f32,
    settling: Option<Settling>,
    on_press: Option<OnPress>,
    wiring: Option<TriggerWiring>,
    render: Option<RenderFn<ButtonSnapshot>>,
    styling: Styling<ButtonSnapshot, ButtonPart>,
}

impl_primitive!(IconButton {
    snapshot: ButtonSnapshot,
    part: ButtonPart
});

impl IconButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            aria_label: None,
            icon: None,
            variant: ButtonVariant::Ghost,
            size: ControlSize::default(),
            disabled: false,
            loading: false,
            hit_slop: Pixels::ZERO,
            press_scale: PRESS_SCALE,
            settling: None,
            on_press: None,
            wiring: None,
            render: None,
            styling: Styling::new(),
        }
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn hit_slop(mut self, slop: Pixels) -> Self {
        self.hit_slop = slop;
        self
    }

    pub fn press_scale(mut self, scale: f32) -> Self {
        self.press_scale = scale;
        self
    }

    pub fn settling(mut self, settling: &Settling) -> Self {
        self.settling = Some(settling.clone());
        self
    }

    pub fn on_press(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    pub fn render<E: IntoElement>(
        mut self,
        f: impl Fn(&ButtonSnapshot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render = Some(render_fn(f));
        self
    }

    fn into_button(self) -> Button {
        debug_assert!(
            self.aria_label.is_some(),
            "an IconButton needs an aria_label"
        );
        let mut button = Button::new(self.id)
            .variant(self.variant)
            .size(self.size)
            .disabled(self.disabled)
            .loading(self.loading)
            .square(true)
            .hit_slop(self.hit_slop)
            .press_scale(self.press_scale)
            .with_styling(self.styling);
        button.set_parts(
            self.aria_label,
            self.icon,
            self.settling,
            self.on_press,
            self.wiring,
            self.render,
        );
        button
    }
}

impl TriggerElement for IconButton {
    fn wire(mut self, wiring: TriggerWiring) -> AnyElement {
        self.wiring = Some(wiring);
        self.into_any_element()
    }
}

impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.into_button()
    }
}
