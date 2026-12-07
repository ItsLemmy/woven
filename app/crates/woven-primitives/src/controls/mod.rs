pub mod button;
pub mod checkbox;
pub mod checkbox_group;
pub mod color_picker;
pub mod field;
pub mod icon_button;
pub mod link;
pub mod number_field;
pub mod password_input;
pub mod radio_group;
pub mod search_field;
pub mod segmented_control;
pub mod selectable_text;
pub mod shortcut_recorder;
pub mod slider;
pub mod support;
pub mod switch;
pub mod text_field;
pub mod toggle;
pub mod toggle_group;

#[cfg(test)]
mod tests;

pub use button::{Button, ButtonPart, ButtonSnapshot, ButtonVariant};
pub use checkbox::{Checkbox, CheckboxPart, CheckboxSnapshot};
pub use checkbox_group::{CheckboxGroup, CheckboxGroupPart, CheckboxGroupSnapshot};
pub use color_picker::{
    Channel, ColorPicker, ColorPickerPart, ColorPickerSnapshot, Swatch, normalize_hex, parse_hex,
    to_hex,
};
pub use field::{Field, FieldPart, FieldProps, FieldSnapshot};
pub use icon_button::IconButton;
pub use link::{Link, LinkPart, LinkSnapshot};
pub use number_field::{NumberField, NumberFieldPart, NumberFieldSnapshot, NumberModel};
pub use password_input::{PasswordInput, PasswordInputPart, PasswordInputSnapshot, Reveal};
pub use radio_group::{RadioGroup, RadioGroupPart, RadioGroupSnapshot, RadioItem};
pub use search_field::{SearchField, SearchFieldPart, SearchFieldSnapshot};
pub use segmented_control::{
    SegmentedControl, SegmentedControlPart, SegmentedControlSnapshot, SegmentedItem,
};
pub use selectable_text::{
    SelectableText, SelectableTextPart, SelectableTextSnapshot, Selection, Spot,
};
pub use shortcut_recorder::{
    Capture, KeyChord, ShortcutRecorder, ShortcutRecorderPart, ShortcutRecorderSnapshot, capture,
};
pub use slider::{
    RangeSlider, RangeSliderSnapshot, Scale, Slider, SliderPart, SliderSnapshot, Thumb,
};
pub use support::ControlSize;
pub use switch::{Switch, SwitchPart, SwitchSnapshot};
pub use text_field::{TextField, TextFieldPart, TextFieldSnapshot};
pub use toggle::{Toggle, TogglePart, ToggleSnapshot};
pub use toggle_group::{ToggleGroup, ToggleGroupItem, ToggleGroupPart, ToggleGroupSnapshot};

struct Installed;

impl gpui::Global for Installed {}

pub fn init(cx: &mut gpui::App) {
    if cx.has_global::<Installed>() {
        return;
    }
    cx.set_global(Installed);
    cx.bind_keys(selectable_text::bindings());
}
