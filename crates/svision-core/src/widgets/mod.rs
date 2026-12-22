// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

mod button;
pub mod checkbox;
mod column;
mod combobox;
mod icongrid;
mod imageview;
mod input;
mod label;
mod listview;
mod menubar;
mod progressbar;
pub mod radiobutton;
mod row;
mod scrollbar;
mod slider;
mod spacer;
mod spinbox;
mod stack;
mod statusbar;
mod tabbar;
mod tableview;
mod tabwidget;
pub mod toolbar;
mod treeview;

pub use button::Button;
pub type HBoxLayout = Row;
pub type VBoxLayout = Column;

pub use crate::theme::TabOrientation;
pub use checkbox::Checkbox;
pub use column::Column;
pub use combobox::ComboBox;
pub use icongrid::IconGrid;
pub use imageview::{ImageView, Zoom};
pub use input::{Input, ValidationMode};
pub use label::Label;
pub use listview::ListView;
pub use menubar::MenuBar;
pub use progressbar::ProgressBar;
pub use radiobutton::{RadioButton, RadioButtonGroup};
pub use row::Row;
pub use scrollbar::{Orientation, ScrollBar};
pub use slider::Slider;
pub use spacer::Spacer;
pub use spinbox::SpinBox;
pub use stack::Stack;
pub use statusbar::{
    AppearEffect, PulseEffect, SpinnerEffect, StatusBar, StatusSection, TextEffect,
};
pub use tabbar::{TAB_HEIGHT, TabBar};
pub use tableview::{SortMode, TableView};
pub use tabwidget::TabWidget;
pub use treeview::TreeView;

/// The built-in widgets, for Export to JSON ([`crate::json`]).
pub(crate) fn register_json(loader: &mut crate::json::WidgetLoader) {
    loader.register("Button", Button::from_json);
    loader.register("Checkbox", Checkbox::from_json);
    loader.register("Column", Column::from_json);
    loader.register("ComboBox", ComboBox::from_json);
    loader.register("ImageView", ImageView::from_json);
    loader.register("Input", Input::from_json);
    loader.register("Label", Label::from_json);
    loader.register("ListView", ListView::from_json);
    loader.register("MenuBar", MenuBar::from_json);
    loader.register("ProgressBar", ProgressBar::from_json);
    loader.register("RadioButton", RadioButton::from_json);
    loader.register("RadioButtonGroup", RadioButtonGroup::from_json);
    loader.register("Row", Row::from_json);
    loader.register("ScrollBar", ScrollBar::from_json);
    loader.register("Slider", Slider::from_json);
    loader.register("Spacer", Spacer::from_json);
    loader.register("SpinBox", SpinBox::from_json);
    loader.register("Stack", Stack::from_json);
    loader.register("StatusBar", StatusBar::from_json);
    loader.register("TabBar", TabBar::from_json);
    loader.register("TabWidget", TabWidget::from_json);
    loader.register("ToolBar", toolbar::ToolBar::from_json);
    loader.register("ToolButton", toolbar::ToolButton::from_json);
    loader.register("ToolSeparator", toolbar::ToolSeparator::from_json);
}
pub use toolbar::{ToolBar, ToolButton, ToolSeparator};

/// Alignment along either axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
    Stretch,
}

/// Alignment of a container's children on its cross axis.
pub type CrossAlign = Align;

pub use crate::theme::TextAlign;

/// Shrinks main-axis `sizes` so that they add up to `available`.
///
/// Children start at their preferred size. When there is less room than that,
/// the shortfall is taken from each child in proportion to how far it is above
/// its minimum, so children already at their minimum keep their size. Below
/// the total minimum every child gets its minimum and the layout overflows.
pub(crate) fn shrink_to_fit(sizes: &mut [f32], mins: &[f32], available: f32) {
    for (size, min) in sizes.iter_mut().zip(mins) {
        *size = size.max(*min);
    }
    let total: f32 = sizes.iter().sum();
    if total <= available {
        return;
    }
    let slack: f32 = sizes.iter().zip(mins).map(|(size, min)| size - min).sum();
    let shortfall = total - available;
    if slack <= 0.0 || shortfall >= slack {
        sizes.copy_from_slice(mins);
        return;
    }
    let ratio = shortfall / slack;
    for (size, min) in sizes.iter_mut().zip(mins) {
        *size -= (*size - min) * ratio;
    }
}
