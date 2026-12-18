// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::{
    impl_widget_any,
    theme::ProgressBarSpec,
    widget::{MeasureCtx, PaintCtx, Widget},
    Size, SizePolicy, SizePolicy2D,
};

/// Narrowest a progress bar asks to be.
const MIN_WIDTH: f32 = 40.0;

/// A horizontal bar showing how far along a task is, from 0.0 to 1.0.
///
/// It only displays a value: it takes no input and no focus. It grows
/// horizontally; its height comes from the theme
/// ([`Theme::progress_bar_height`](crate::Theme::progress_bar_height)), which
/// also draws it ([`Theme::draw_progress_bar`](crate::Theme::draw_progress_bar)).
///
/// ```
/// use svision_core::prelude::*;
///
/// let ui = Ui::new();
/// let root = ui.set_root(Column::new());
/// let bar = ui
///     .add_child(&root, ProgressBar::new().value(0.25))
///     .cast::<ProgressBar>()
///     .unwrap();
/// bar.edit(|bar: &mut ProgressBar| bar.set_value(0.5));
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct ProgressBar {
    value: f32,
}

impl ProgressBar {
    /// An empty progress bar.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts the bar at `value`, clamped to `0.0..=1.0`.
    pub fn value(mut self, value: f32) -> Self {
        self.set_value(value);
        self
    }

    /// The current value, in `0.0..=1.0`.
    pub fn current_value(&self) -> f32 {
        self.value
    }

    /// Sets the value, clamped to `0.0..=1.0` (NaN counts as 0). Returns
    /// `true` when it changed.
    pub fn set_value(&mut self, value: f32) -> bool {
        let value = if value.is_nan() {
            0.0
        } else {
            value.clamp(0.0, 1.0)
        };
        if value == self.value {
            return false;
        }
        self.value = value;
        true
    }
}

impl Widget for ProgressBar {
    /// The progress, in percent.
    fn tooltip(&self) -> Option<String> {
        Some(format!("{:.0}%", self.value * 100.0))
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Fixed)
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        Size::new(MIN_WIDTH, ctx.theme().progress_bar_height())
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let spec = ProgressBarSpec {
            value: self.value,
            enabled: ctx.state.enabled,
        };
        ctx.theme
            .draw_progress_bar(&mut *ctx.rasterizer, ctx.bounds, &spec);
    }

    impl_widget_any!();
}
