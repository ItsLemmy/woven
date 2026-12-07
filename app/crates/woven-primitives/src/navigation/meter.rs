use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, relative,
};

use crate::foundation::a11y::{node, range};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeterStatus {
    Optimum,
    Suboptimal,
    Critical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeterPart {
    Indicator,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeterSnapshot {
    pub value: f32,
    pub fraction: f32,
    pub status: MeterStatus,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thresholds {
    pub min: f32,
    pub max: f32,
    pub low: f32,
    pub high: f32,
    pub optimum: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Region {
    Low,
    Middle,
    High,
}

impl Thresholds {
    pub fn new(min: f32, max: f32) -> Self {
        let max = max.max(min);
        Self {
            min,
            max,
            low: min,
            high: max,
            optimum: (min + max) / 2.,
        }
    }

    fn sane(self) -> Self {
        let low = self.low.clamp(self.min, self.max);
        let high = self.high.clamp(low, self.max);
        Self {
            low,
            high,
            optimum: self.optimum.clamp(self.min, self.max),
            ..self
        }
    }

    fn region(&self, value: f32) -> Region {
        match value {
            v if v < self.low => Region::Low,
            v if v > self.high => Region::High,
            _ => Region::Middle,
        }
    }

    pub fn status(self, value: f32) -> MeterStatus {
        let t = self.sane();
        let value = value.clamp(t.min, t.max);
        match (t.region(t.optimum), t.region(value)) {
            (best, now) if best == now => MeterStatus::Optimum,
            (Region::Middle, _) | (_, Region::Middle) => MeterStatus::Suboptimal,
            _ => MeterStatus::Critical,
        }
    }
}

#[derive(IntoElement)]
pub struct Meter {
    id: ElementId,
    value: f32,
    limits: Thresholds,
    label: Option<SharedString>,
    styling: Styling<MeterSnapshot, MeterPart>,
}

impl_primitive!(Meter {
    snapshot: MeterSnapshot,
    part: MeterPart
});

impl Meter {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: 0.,
            limits: Thresholds::new(0., 1.),
            label: None,
            styling: Styling::new(),
        }
    }

    pub fn value(mut self, value: f32) -> Self {
        self.value = value;
        self
    }

    pub fn min(mut self, min: f32) -> Self {
        let was = self.limits.min;
        self.limits.min = min;
        if self.limits.low == was {
            self.limits.low = min;
        }
        self.limits.optimum = (self.limits.min + self.limits.max) / 2.;
        self
    }

    pub fn max(mut self, max: f32) -> Self {
        let was = self.limits.max;
        self.limits.max = max;
        if self.limits.high == was {
            self.limits.high = max;
        }
        self.limits.optimum = (self.limits.min + self.limits.max) / 2.;
        self
    }

    pub fn low(mut self, low: f32) -> Self {
        self.limits.low = low;
        self
    }

    pub fn high(mut self, high: f32) -> Self {
        self.limits.high = high;
        self
    }

    pub fn optimum(mut self, optimum: f32) -> Self {
        self.limits.optimum = optimum;
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

fn themed_track(el: Stateful<Div>, _: &MeterSnapshot, theme: &Theme) -> Stateful<Div> {
    el.w_full()
        .h(theme.size.track * 1.5)
        .rounded(theme.radius.full)
        .overflow_hidden()
        .bg(theme.color.border)
}

fn themed_indicator(el: Stateful<Div>, snap: &MeterSnapshot, theme: &Theme) -> Stateful<Div> {
    el.h_full()
        .rounded(theme.radius.full)
        .bg(match snap.status {
            MeterStatus::Optimum => theme.color.success,
            MeterStatus::Suboptimal => theme.color.warning,
            MeterStatus::Critical => theme.color.danger,
        })
}

impl RenderOnce for Meter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let Thresholds { min, max, .. } = self.limits;
        let value = self.value.clamp(min, max);
        let span = (max - min).max(f32::EPSILON);
        let snap = MeterSnapshot {
            value,
            fraction: (value - min) / span,
            status: self.limits.status(value),
        };
        let indicator = div()
            .id(part_id(&id, "indicator"))
            .w(relative(snap.fraction));
        let indicator = self.styling.part(
            MeterPart::Indicator,
            indicator,
            &snap,
            themed_indicator,
            window,
            cx,
        );
        let root = range(
            node(id, Role::Meter),
            value as f64,
            min as f64..=max as f64,
            0.,
        )
        .when_some(self.label, |el, label| el.aria_label(label))
        .child(indicator);
        self.styling.root(root, &snap, themed_track, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{TestAppContext, px};

    use super::*;
    use crate::foundation::styling::Primitive;
    use crate::test_support::{harness, mark};

    fn battery() -> Thresholds {
        Thresholds {
            min: 0.,
            max: 100.,
            low: 20.,
            high: 80.,
            optimum: 100.,
        }
    }

    #[test]
    fn a_high_optimum_rates_high_values_best_and_low_values_critical() {
        assert_eq!(battery().status(90.), MeterStatus::Optimum);
        assert_eq!(battery().status(50.), MeterStatus::Suboptimal);
        assert_eq!(battery().status(10.), MeterStatus::Critical);
    }

    #[test]
    fn a_low_optimum_mirrors_the_rating() {
        let disk = Thresholds {
            optimum: 0.,
            ..battery()
        };
        assert_eq!(disk.status(5.), MeterStatus::Optimum);
        assert_eq!(disk.status(50.), MeterStatus::Suboptimal);
        assert_eq!(disk.status(95.), MeterStatus::Critical);
    }

    #[test]
    fn a_middle_optimum_rates_both_ends_suboptimal_and_bad_thresholds_are_clamped() {
        let cpu = Thresholds {
            optimum: 50.,
            ..battery()
        };
        assert_eq!(cpu.status(50.), MeterStatus::Optimum);
        assert_eq!(cpu.status(5.), MeterStatus::Suboptimal);
        assert_eq!(cpu.status(95.), MeterStatus::Suboptimal);
        let odd = Thresholds {
            low: 90.,
            high: 10.,
            ..battery()
        };
        assert_eq!(odd.status(95.), MeterStatus::Optimum);
        assert_eq!(Thresholds::new(0., 1.).status(0.5), MeterStatus::Optimum);
    }

    #[gpui::test]
    fn a_meter_fills_its_fraction_and_styles_its_status(cx: &mut TestAppContext) {
        let seen = Rc::new(Cell::new(None));
        let held = seen.clone();
        harness(cx, move |_, _| {
            let held = held.clone();
            gpui::div().w(px(200.)).child(
                Meter::new("battery")
                    .min(0.)
                    .max(100.)
                    .low(20.)
                    .high(80.)
                    .optimum(100.)
                    .value(15.)
                    .aria_label("Battery")
                    .style_part(MeterPart::Indicator, move |el, snap, _, _| {
                        held.set(Some(snap.status));
                        el.child(node("battery-fill", Role::GenericContainer).size_full())
                    }),
            )
        });
        assert_eq!(mark("battery").label, "Meter");
        assert_eq!(mark("battery-fill").bounds.size.width, px(30.));
        assert_eq!(seen.get(), Some(MeterStatus::Critical));
    }

    #[gpui::test]
    fn values_outside_the_range_are_clamped(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            gpui::div().w(px(100.)).child(
                Meter::new("over")
                    .max(10.)
                    .value(25.)
                    .style_part(MeterPart::Indicator, |el, _, _, _| {
                        el.child(node("over-fill", Role::GenericContainer).size_full())
                    }),
            )
        });
        assert_eq!(mark("over-fill").bounds.size.width, px(100.));
    }
}
