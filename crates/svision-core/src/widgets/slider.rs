// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::json::{JsonName, JsonObject, JsonRead, WidgetLoader, f32_to_json};
use crate::{
    Event, Key, MouseButton, Orientation, Point, Rect, Size, SizePolicy, SizePolicy2D,
    impl_widget_any,
    theme::{SliderSpec, slider_handle_rect},
    widget::{EventCtx, MeasureCtx, PaintCtx, Widget},
};

type SliderChangeHandler = Box<dyn FnMut(f32, &mut EventCtx)>;

/// Picks a value in a range by dragging a handle along a groove.
///
/// The range defaults to `0..=100`. Clicking anywhere on the slider moves the
/// handle there and starts a drag; with focus, the arrow keys step by 5% of
/// the range, Page Up/Down by 20%, and Home/End jump to the ends. A vertical
/// slider has its minimum at the bottom.
///
/// The theme draws it ([`Theme::draw_slider`](crate::Theme::draw_slider)) and
/// sizes it ([`Theme::slider_metrics`](crate::Theme::slider_metrics)): the
/// handle, the groove, how thick it is and the length it asks for.
///
/// ```
/// use svision_core::prelude::*;
///
/// let ui = Ui::new();
/// let root = ui.set_root(Column::new());
/// ui.add_child(
///     &root,
///     Slider::horizontal()
///         .range(0.0, 10.0)
///         .value(3.0)
///         .on_change(|value, _ctx| println!("{value}")),
/// );
/// ```
pub struct Slider {
    orientation: Orientation,
    value: f32,
    min: f32,
    max: f32,
    dragging: bool,
    on_change: Option<SliderChangeHandler>,
}

impl Slider {
    /// Made from Export to JSON ([`crate::json`]).
    pub fn from_json(json: &JsonObject, _loader: &WidgetLoader) -> Self {
        let orientation = json.get_name("orientation").unwrap_or_default();
        let mut slider = Self::new(orientation);
        if let (Some(min), Some(max)) = (json.get_f32("min"), json.get_f32("max")) {
            slider = slider.range(min, max);
        }
        if let Some(value) = json.get_f32("value") {
            slider = slider.value(value);
        }
        slider
    }

    pub fn new(orientation: Orientation) -> Self {
        Self {
            orientation,
            value: 0.0,
            min: 0.0,
            max: 100.0,
            dragging: false,
            on_change: None,
        }
    }

    pub fn horizontal() -> Self {
        Self::new(Orientation::Horizontal)
    }

    pub fn vertical() -> Self {
        Self::new(Orientation::Vertical)
    }

    pub fn orientation_value(&self) -> Orientation {
        self.orientation
    }

    /// Sets the range; the value is clamped into it.
    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.set_range(min, max);
        self
    }

    /// Starts the slider at `value`, clamped to the range.
    pub fn value(mut self, value: f32) -> Self {
        self.set_value(value);
        self
    }

    /// Callback fired when the user changes the value (mouse or keys), with
    /// the new value. Not fired by [`Slider::set_value`].
    pub fn on_change<F>(mut self, callback: F) -> Self
    where
        F: FnMut(f32, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(callback));
        self
    }

    pub fn set_on_change<F>(&mut self, callback: F)
    where
        F: FnMut(f32, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(callback));
    }

    pub fn current_value(&self) -> f32 {
        self.value
    }

    pub fn minimum(&self) -> f32 {
        self.min
    }

    pub fn maximum(&self) -> f32 {
        self.max
    }

    /// Sets the range (swapped if given backwards); the value is clamped
    /// into it.
    pub fn set_range(&mut self, min: f32, max: f32) {
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        self.min = min;
        self.max = max;
        self.set_value(self.value);
    }

    /// Sets the value, clamped to the range (NaN counts as the minimum).
    /// Does not fire the change callback. Returns `true` when it changed.
    pub fn set_value(&mut self, value: f32) -> bool {
        let value = if value.is_nan() {
            self.min
        } else {
            value.clamp(self.min, self.max)
        };
        if value == self.value {
            return false;
        }
        self.value = value;
        true
    }

    /// Where the value sits in the range, from 0.0 to 1.0.
    pub fn ratio(&self) -> f32 {
        let span = self.max - self.min;
        if span > 0.0 {
            (self.value - self.min) / span
        } else {
            0.0
        }
    }

    fn horizontal_axis(&self) -> bool {
        self.orientation == Orientation::Horizontal
    }

    /// The value under `point`, for a slider laid out in `bounds`.
    /// One step of the keys and the wheel: a twentieth of the range.
    fn step(&self) -> f32 {
        let span = self.max - self.min;
        if span > 0.0 { span / 20.0 } else { 1.0 }
    }

    fn value_at(&self, point: Point, bounds: Rect, ctx: &EventCtx) -> f32 {
        let handle = ctx.theme().slider_metrics().handle_length;
        let (start, length, pos) = if self.horizontal_axis() {
            (bounds.x, bounds.width, point.x)
        } else {
            (bounds.y, bounds.height, point.y)
        };
        let track = length - handle;
        if track <= 0.0 {
            return self.min;
        }
        let offset = pos - start - handle / 2.0;
        let ratio = (offset / track).clamp(0.0, 1.0);
        // Vertical sliders grow upwards.
        let ratio = if self.horizontal_axis() {
            ratio
        } else {
            1.0 - ratio
        };
        self.min + ratio * (self.max - self.min)
    }

    /// Sets a value chosen by the user and reports it if it changed.
    fn change_to(&mut self, value: f32, ctx: &mut EventCtx) {
        if self.set_value(value) {
            let value = self.value;
            if let Some(callback) = self.on_change.as_mut() {
                callback(value, ctx);
            }
        }
        ctx.invalidate();
    }

    /// The handle's rectangle in `bounds`, as the theme draws it.
    pub fn handle_rect(&self, bounds: Rect, metrics: crate::SliderMetrics) -> Rect {
        slider_handle_rect(bounds, self.ratio(), self.orientation, metrics)
    }
}

impl Widget for Slider {
    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        json.insert("orientation".into(), self.orientation.json_name().into());
        json.insert("min".into(), f32_to_json(self.min));
        json.insert("max".into(), f32_to_json(self.max));
        json.insert("value".into(), f32_to_json(self.value));
        json
    }

    fn size_policy(&self) -> SizePolicy2D {
        if self.horizontal_axis() {
            SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Fixed)
        } else {
            SizePolicy2D::new(SizePolicy::Fixed, SizePolicy::Expanding)
        }
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let metrics = ctx.theme().slider_metrics();
        let length = metrics.preferred_length;
        let thickness = metrics.thickness.max(metrics.handle_thickness);
        if self.horizontal_axis() {
            Size::new(length, thickness)
        } else {
            Size::new(thickness, length)
        }
    }

    fn min_size(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let metrics = ctx.theme().slider_metrics();
        let thickness = metrics.thickness.max(metrics.handle_thickness);
        // Room for the handle to travel at least its own length.
        let length = metrics.handle_length * 2.0;
        if self.horizontal_axis() {
            Size::new(length, thickness)
        } else {
            Size::new(thickness, length)
        }
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let spec = SliderSpec {
            ratio: self.ratio(),
            orientation: self.orientation,
            enabled: ctx.state.enabled,
            focused: ctx.state.focused && ctx.state.window_active,
            hovered: ctx.state.is_hovered(),
            pressed: self.dragging || ctx.state.is_pressed(),
        };
        ctx.theme
            .draw_slider(&mut *ctx.rasterizer, ctx.bounds, &spec);
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled {
            return false;
        }
        match event {
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if ctx.bounds.contains(*position) => {
                ctx.request_focus();
                self.dragging = true;
                let value = self.value_at(*position, ctx.bounds, ctx);
                self.change_to(value, ctx);
                true
            }
            Event::CursorMoved { position } if self.dragging => {
                let value = self.value_at(*position, ctx.bounds, ctx);
                self.change_to(value, ctx);
                true
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } if self.dragging => {
                self.dragging = false;
                ctx.invalidate();
                true
            }
            // The wheel, and a touchpad's two-finger scroll: up (or right)
            // increases, one step per event, as the arrow keys do.
            Event::MouseWheel {
                position,
                delta_x,
                delta_y,
            } if ctx.bounds.contains(*position) && (*delta_y != 0.0 || *delta_x != 0.0) => {
                let turn = if *delta_y != 0.0 { *delta_y } else { *delta_x };
                let value = self.value + turn.signum() * self.step();
                self.change_to(value, ctx);
                true
            }
            Event::KeyDown { key, .. } if ctx.state.focused => {
                let step = self.step();
                let value = match key {
                    Key::Left | Key::Down => self.value - step,
                    Key::Right | Key::Up => self.value + step,
                    Key::PageDown => self.value - step * 4.0,
                    Key::PageUp => self.value + step * 4.0,
                    Key::Home => self.min,
                    Key::End => self.max,
                    _ => return false,
                };
                self.change_to(value, ctx);
                true
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    impl_widget_any!();
}
