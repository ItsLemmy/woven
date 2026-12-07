use std::ops::RangeInclusive;

use gpui::prelude::FluentBuilder;
use gpui::{
    Div, ElementId, InteractiveElement, Orientation, ParentElement, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Toggled, div,
};

use crate::foundation::probe;

pub fn node(id: impl Into<ElementId>, role: Role) -> Stateful<Div> {
    let id = id.into();
    let mark = probe::enabled()
        .then(|| probe::track_id(&id, format!("{role:?}")))
        .flatten();
    div().relative().children(mark).id(id).role(role)
}

pub fn toggled(on: Option<bool>) -> Toggled {
    match on {
        Some(true) => Toggled::True,
        Some(false) => Toggled::False,
        None => Toggled::Mixed,
    }
}

pub fn labelled(
    el: Stateful<Div>,
    label: Option<SharedString>,
    description: Option<SharedString>,
) -> Stateful<Div> {
    el.when_some(label, |el, label| el.aria_label(label))
        .when_some(description, |el, description| {
            el.aria_description(description)
        })
}

pub fn range(
    el: Stateful<Div>,
    value: f64,
    bounds: RangeInclusive<f64>,
    step: f64,
) -> Stateful<Div> {
    el.aria_numeric_value(value.clamp(*bounds.start(), *bounds.end()))
        .aria_min_numeric_value(*bounds.start())
        .aria_max_numeric_value(*bounds.end())
        .when(step > 0., |el| el.aria_numeric_value_step(step))
}

pub fn orientation(el: Stateful<Div>, vertical: bool) -> Stateful<Div> {
    el.aria_orientation(match vertical {
        true => Orientation::Vertical,
        false => Orientation::Horizontal,
    })
}

pub fn in_set(el: Stateful<Div>, index: usize, size: usize) -> Stateful<Div> {
    el.aria_position_in_set(index + 1).aria_size_of_set(size)
}

pub fn shortcut(el: Stateful<Div>, keys: Option<SharedString>) -> Stateful<Div> {
    el.when_some(keys, |el, keys| el.aria_keyshortcuts(keys))
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px};

    use super::*;
    use crate::test_support::{harness, mark};

    #[test]
    fn tri_state_maps_none_to_mixed() {
        assert_eq!(toggled(Some(true)), Toggled::True);
        assert_eq!(toggled(Some(false)), Toggled::False);
        assert_eq!(toggled(None), Toggled::Mixed);
    }

    #[gpui::test]
    fn a_node_is_relative_and_carries_a_probe_mark_named_by_its_role(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            div().flex().gap(px(4.)).children([
                labelled(
                    node("volume", Role::Slider),
                    Some("Volume".into()),
                    Some("Output level".into()),
                )
                .size(px(60.)),
                in_set(node("item", Role::ListBoxOption), 0, 3).size(px(10.)),
            ])
        });
        let slider = mark("volume");
        assert_eq!(slider.label, "Slider");
        assert_eq!(slider.bounds.size.width, px(60.));
        assert_eq!(mark("item").label, "ListBoxOption");
    }

    #[gpui::test]
    fn range_orientation_and_shortcut_helpers_build_on_a_node(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            let slider = range(node("level", Role::Slider), 140., 0.0..=100., 5.);
            shortcut(orientation(slider, true), Some("cmd-l".into())).size(px(20.))
        });
        assert_eq!(mark("level").label, "Slider");
    }
}
