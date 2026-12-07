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
        let finite = |value: f32, fallback: f32| match value.is_finite() {
            true => value,
            false => fallback,
        };
        let min = finite(self.min, 0.);
        let max = finite(self.max, min + 1.).max(min);
        let low = finite(self.low, min).clamp(min, max);
        let high = finite(self.high, max).clamp(low, max);
        Self {
            min,
            max,
            low,
            high,
            optimum: finite(self.optimum, (min + max) / 2.).clamp(min, max),
        }
    }

    pub fn value(self, value: f32) -> f32 {
        let t = self.sane();
        match value.is_finite() {
            true => value.clamp(t.min, t.max),
            false => t.min,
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
        let value = t.value(value);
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
        let limits = self.limits.sane();
        let Thresholds { min, max, .. } = limits;
        let value = limits.value(self.value);
        let fraction = match max > min {
            true => (value - min) / (max - min),
            false => 1.,
        };
        let snap = MeterSnapshot {
            value,
            fraction,
            status: limits.status(value),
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

    #[test]
    fn a_maximum_below_the_minimum_is_the_minimum_and_never_panics() {
        let inverted = Thresholds {
            min: 10.,
            max: 5.,
            low: 10.,
            high: 5.,
            optimum: 7.,
        };
        assert_eq!(inverted.value(3.), 10.);
        assert_eq!(inverted.status(3.), MeterStatus::Optimum);
        assert_eq!(battery().value(f32::NAN), 0.);
    }

    #[gpui::test]
    fn an_inverted_range_or_a_missing_value_renders_without_panicking(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            gpui::div()
                .w(px(100.))
                .child(
                    Meter::new("odd").min(10.).max(5.).value(7.).style_part(
                        MeterPart::Indicator,
                        |el, _, _, _| {
                            el.child(node("odd-fill", Role::GenericContainer).size_full())
                        },
                    ),
                )
                .child(
                    Meter::new("nan").max(10.).value(f32::NAN).style_part(
                        MeterPart::Indicator,
                        |el, _, _, _| {
                            el.child(node("nan-fill", Role::GenericContainer).size_full())
                        },
                    ),
                )
        });
        assert_eq!(
            mark("odd-fill").bounds.size.width,
            px(100.),
            "a collapsed range reads full"
        );
        assert!(
            crate::foundation::probe::find("nan-fill")
                .is_none_or(|fill| fill.bounds.size.width == px(0.)),
            "a missing value draws an empty fill"
        );
    }
}
