// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::json::{JsonName, JsonObject, JsonRead, WidgetLoader, f32_to_json};
use crate::{
    Event, Key, MouseButton, Rect, Size, SizePolicy, SizePolicy2D, impl_widget_any,
    theme::ScrollBarSpec,
    widget::{EventCtx, MeasureCtx, PaintCtx, Widget},
};

pub use crate::theme::Orientation;

// FIXME: hardcoded values, move tp theme
const DEFAULT_LENGTH: f32 = 100.0;
/// The thickness before the theme's is set, in `arrange`.
const INITIAL_THICKNESS: f32 = 16.0;

type ChangeHandler = Box<dyn FnMut(f32)>;

pub struct ScrollBar {
    orientation: Orientation,
    value: f32,
    min: f32,
    max: f32,
    step_small: f32,
    step_page: f32,
    length: f32,
    /// The theme's [`scrollbar_thickness`](crate::Theme::scrollbar_thickness),
    /// as of the last measure, paint or event.
    thickness: std::cell::Cell<f32>,
    dragging: bool,
    drag_start_mouse: f32,
    drag_start_value: f32,
    hovered_start: bool,
    pressed_start: bool,
    hovered_end: bool,
    pressed_end: bool,
    hovered_thumb: bool,
    auto_repeat_target: Option<i8>,
    auto_repeat_started: Option<crate::Instant>,
    auto_repeat_last_fired: Option<crate::Instant>,
    auto_repeat_delay: f32,
    auto_repeat_interval: f32,
    on_change: Option<ChangeHandler>,
    /// Whether the theme gives this bar arrow buttons; read from the theme
    /// as it paints and handles events.
    buttons: std::cell::Cell<bool>,
}

impl ScrollBar {
    /// Made from Export to JSON ([`crate::json`]).
    pub fn from_json(json: &JsonObject, _loader: &WidgetLoader) -> Self {
        let orientation = json.get_name("orientation").unwrap_or_default();
        let mut bar = Self::new(orientation);
        if let (Some(min), Some(max)) = (json.get_f32("min"), json.get_f32("max")) {
            bar = bar.range(min, max);
        }
        if let Some(step) = json.get_f32("step_small") {
            bar = bar.step_small(step);
        }
        if let Some(step) = json.get_f32("step_page") {
            bar = bar.step_page(step);
        }
        if let Some(length) = json.get_f32("length") {
            bar = bar.length(length);
        }
        if let Some(value) = json.get_f32("value") {
            bar = bar.value(value);
        }
        bar
    }

    pub fn new(orientation: Orientation) -> Self {
        Self {
            orientation,
            value: 0.0,
            min: 0.0,
            max: 100.0,
            step_small: 1.0,
            step_page: 10.0,
            length: DEFAULT_LENGTH,
            thickness: std::cell::Cell::new(INITIAL_THICKNESS),
            dragging: false,
            drag_start_mouse: 0.0,
            drag_start_value: 0.0,
            hovered_start: false,
            pressed_start: false,
            hovered_end: false,
            pressed_end: false,
            hovered_thumb: false,
            auto_repeat_target: None,
            auto_repeat_started: None,
            auto_repeat_last_fired: None,
            auto_repeat_delay: 0.5,
            auto_repeat_interval: 0.1,
            on_change: None,
            buttons: std::cell::Cell::new(true),
        }
    }

    pub fn horizontal() -> Self {
        Self::new(Orientation::Horizontal)
    }

    pub fn vertical() -> Self {
        Self::new(Orientation::Vertical)
    }

    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn value(mut self, value: f32) -> Self {
        self.value = value.clamp(self.min, self.max);
        self
    }

    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max;
        self.value = self.value.clamp(self.min, self.max);
        self
    }

    pub fn min(mut self, min: f32) -> Self {
        self.min = min;
        self.value = self.value.clamp(self.min, self.max);
        self
    }

    pub fn max(mut self, max: f32) -> Self {
        self.max = max;
        self.value = self.value.clamp(self.min, self.max);
        self
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step_small = step;
        self
    }

    pub fn step_small(mut self, step: f32) -> Self {
        self.step_small = step;
        self
    }

    pub fn step_page(mut self, step: f32) -> Self {
        self.step_page = step;
        self
    }

    pub fn length(mut self, length: f32) -> Self {
        self.length = length;
        self
    }

    pub fn on_change<F>(mut self, callback: F) -> Self
    where
        F: FnMut(f32) + 'static,
    {
        self.on_change = Some(Box::new(callback));
        self
    }

    pub fn value_ref(&self) -> f32 {
        self.value
    }

    pub fn min_ref(&self) -> f32 {
        self.min
    }

    pub fn max_ref(&self) -> f32 {
        self.max
    }

    pub fn auto_repeat_tick(
        &mut self,
        ctx: &mut EventCtx,
        now: crate::Instant,
    ) -> Option<crate::Instant> {
        let target = self.auto_repeat_target?;
        if !(self.pressed_start || self.pressed_end) {
            self.auto_repeat_target = None;
            self.auto_repeat_started = None;
            self.auto_repeat_last_fired = None;
            return None;
        }
        let started = self.auto_repeat_started?;
        let delay = crate::Duration::from_secs_f32(self.auto_repeat_delay.max(0.0));
        let interval = crate::Duration::from_secs_f32(self.auto_repeat_interval.max(0.001));
        let first_due = started + delay;
        if now < first_due {
            return Some(first_due);
        }
        let last_fired = self.auto_repeat_last_fired.unwrap_or(started);
        let next_due = last_fired + interval;
        if now >= next_due {
            if target < 0 {
                self.set_value(self.value - self.step_small);
            } else {
                self.set_value(self.value + self.step_small);
            }
            ctx.invalidate();
            self.auto_repeat_last_fired = Some(now);
            Some(now + interval)
        } else {
            Some(next_due)
        }
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    pub fn set_value(&mut self, value: f32) {
        let value = value.clamp(self.min, self.max);
        if (value - self.value).abs() > f32::EPSILON {
            self.value = value;
            if let Some(callback) = self.on_change.as_mut() {
                callback(self.value);
            }
        }
    }

    /// How far the arrow buttons and the keys move.
    pub fn set_step_small(&mut self, step: f32) {
        self.step_small = step;
    }

    /// How far a click on the track moves: usually what is in view.
    pub fn set_step_page(&mut self, step: f32) {
        self.step_page = step;
    }

    pub fn set_range(&mut self, min: f32, max: f32) {
        self.min = min;
        self.max = max;
        self.set_value(self.value);
    }

    pub fn normalized_value(&self) -> f32 {
        let range = self.max - self.min;
        if range <= 0.0 {
            0.0
        } else {
            (self.value - self.min) / range
        }
    }

    fn is_horizontal(&self) -> bool {
        matches!(self.orientation, Orientation::Horizontal)
    }

    /// The arrow buttons are square, as wide as the bar is thick; none when
    /// the theme has no buttons.
    fn button_size(&self) -> f32 {
        if self.buttons.get() {
            self.thickness.get()
        } else {
            0.0
        }
    }

    pub fn start_button_rect(&self, bounds: Rect) -> Rect {
        let size = self.button_size();
        if self.is_horizontal() {
            Rect::new(
                bounds.x,
                bounds.y + (bounds.height - size) * 0.5,
                size,
                size,
            )
        } else {
            Rect::new(bounds.x + (bounds.width - size) * 0.5, bounds.y, size, size)
        }
    }

    pub fn end_button_rect(&self, bounds: Rect) -> Rect {
        let size = self.button_size();
        if self.is_horizontal() {
            Rect::new(
                bounds.right() - size,
                bounds.y + (bounds.height - size) * 0.5,
                size,
                size,
            )
        } else {
            Rect::new(
                bounds.x + (bounds.width - size) * 0.5,
                bounds.bottom() - size,
                size,
                size,
            )
        }
    }

    pub fn track_rect(&self, bounds: Rect) -> Rect {
        let size = self.button_size();
        let thickness = self.thickness.get();
        if self.is_horizontal() {
            Rect::new(
                bounds.x + size,
                bounds.y + (bounds.height - thickness) * 0.5,
                (bounds.width - size * 2.0).max(0.0),
                thickness,
            )
        } else {
            Rect::new(
                bounds.x + (bounds.width - thickness) * 0.5,
                bounds.y + size,
                thickness,
                (bounds.height - size * 2.0).max(0.0),
            )
        }
    }

    /// The shortest a thumb is, along the bar: twice the bar's thickness, so
    /// it can be grabbed on a thin bar too.
    fn min_thumb(&self) -> f32 {
        self.thickness.get() * 2.0
    }

    pub fn thumb_rect(&self, bounds: Rect) -> Rect {
        let track = self.track_rect(bounds);
        let normalized = self.normalized_value();
        let min = self.min_thumb();
        if self.is_horizontal() {
            let thumb_width = (track.width * 0.2).max(min).min(track.width.max(min));
            let travel = (track.width - thumb_width).max(0.0);
            let x = track.x + normalized * travel;
            Rect::new(x, track.y, thumb_width, track.height)
        } else {
            let thumb_height = (track.height * 0.2).max(min).min(track.height.max(min));
            let travel = (track.height - thumb_height).max(0.0);
            let y = track.y + normalized * travel;
            Rect::new(track.x, y, track.width, thumb_height)
        }
    }

    fn set_from_mouse(&mut self, bounds: Rect, mouse: f32) {
        let track = self.track_rect(bounds);
        let thumb = self.thumb_rect(bounds);
        if self.is_horizontal() {
            let travel = (track.width - thumb.width).max(1.0);
            let relative = (mouse - track.x - thumb.width * 0.5).clamp(0.0, travel);
            self.set_value(self.min + (relative / travel) * (self.max - self.min));
        } else {
            let travel = (track.height - thumb.height).max(1.0);
            let relative = (mouse - track.y - thumb.height * 0.5).clamp(0.0, travel);
            self.set_value(self.min + (relative / travel) * (self.max - self.min));
        }
    }
}

impl Widget for ScrollBar {
    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        json.insert("orientation".into(), self.orientation.json_name().into());
        json.insert("min".into(), f32_to_json(self.min));
        json.insert("max".into(), f32_to_json(self.max));
        json.insert("value".into(), f32_to_json(self.value));
        json.insert("step_small".into(), f32_to_json(self.step_small));
        json.insert("step_page".into(), f32_to_json(self.step_page));
        json.insert("length".into(), f32_to_json(self.length));
        json
    }

    fn size_policy(&self) -> SizePolicy2D {
        if self.is_horizontal() {
            SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Fixed)
        } else {
            SizePolicy2D::new(SizePolicy::Fixed, SizePolicy::Expanding)
        }
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        let thickness = ctx.theme().scrollbar_thickness();
        self.thickness.set(thickness);
        if self.is_horizontal() {
            let width = if available.width.is_finite() && available.width > 0.0 {
                available.width
            } else {
                self.length
            };
            Size::new(width, thickness)
        } else {
            let height = if available.height.is_finite() && available.height > 0.0 {
                available.height
            } else {
                self.length
            };
            Size::new(thickness, height)
        }
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        self.buttons.set(theme.scrollbar_buttons());
        self.thickness.set(theme.scrollbar_thickness());
        let bounds = ctx.bounds;
        let spec = ScrollBarSpec {
            orientation: self.orientation,
            track: self.track_rect(bounds),
            thumb: self.thumb_rect(bounds),
            start_button: self.start_button_rect(bounds),
            end_button: self.end_button_rect(bounds),
            hovered_start: self.hovered_start,
            hovered_end: self.hovered_end,
            hovered_thumb: self.hovered_thumb,
            pressed_start: self.pressed_start,
            pressed_end: self.pressed_end,
            dragging_thumb: self.dragging,
            focused: ctx.state.focused && ctx.state.window_active,
        };
        theme.draw_scrollbar(&mut *ctx.rasterizer, bounds, &spec);
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        self.buttons.set(ctx.theme().scrollbar_buttons());
        self.thickness.set(ctx.theme().scrollbar_thickness());
        match event {
            Event::CursorMoved { position } if ctx.bounds.contains(*position) => {
                if !self.dragging {
                    self.hovered_start = self.start_button_rect(ctx.bounds).contains(*position);
                    self.hovered_end = self.end_button_rect(ctx.bounds).contains(*position);
                    self.hovered_thumb = self.thumb_rect(ctx.bounds).contains(*position);
                }
                if self.dragging {
                    let mouse = if self.is_horizontal() {
                        position.x
                    } else {
                        position.y
                    };
                    self.set_from_mouse(ctx.bounds, mouse);
                    ctx.invalidate();
                }
                true
            }
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if ctx.bounds.contains(*position) => {
                ctx.request_focus();
                let start = self.start_button_rect(ctx.bounds);
                let end = self.end_button_rect(ctx.bounds);
                let thumb = self.thumb_rect(ctx.bounds);
                if start.contains(*position) {
                    self.pressed_start = true;
                    self.auto_repeat_target = Some(-1);
                    let now = ctx.now();
                    self.auto_repeat_started = Some(now);
                    self.auto_repeat_last_fired = Some(now);
                    self.set_value(self.value - self.step_small);
                    ctx.invalidate();
                    true
                } else if end.contains(*position) {
                    self.pressed_end = true;
                    self.auto_repeat_target = Some(1);
                    let now = ctx.now();
                    self.auto_repeat_started = Some(now);
                    self.auto_repeat_last_fired = Some(now);
                    self.set_value(self.value + self.step_small);
                    ctx.invalidate();
                    true
                } else if thumb.contains(*position) {
                    self.dragging = true;
                    self.drag_start_mouse = if self.is_horizontal() {
                        position.x
                    } else {
                        position.y
                    };
                    self.drag_start_value = self.value;
                    ctx.invalidate();
                    true
                } else {
                    let track = self.track_rect(ctx.bounds);
                    if self.is_horizontal() {
                        if position.x < thumb.x {
                            self.set_value(self.value - self.step_page);
                        } else {
                            self.set_value(self.value + self.step_page);
                        }
                    } else if position.y < thumb.y {
                        self.set_value(self.value - self.step_page);
                    } else {
                        self.set_value(self.value + self.step_page);
                    }
                    let _ = track;
                    ctx.invalidate();
                    true
                }
            }
            Event::MouseUp {
                position: _,
                button: MouseButton::Left,
            } if self.dragging || self.pressed_start || self.pressed_end => {
                self.dragging = false;
                self.pressed_start = false;
                self.pressed_end = false;
                self.auto_repeat_target = None;
                self.auto_repeat_started = None;
                self.auto_repeat_last_fired = None;
                self.hovered_start = false;
                self.hovered_end = false;
                self.hovered_thumb = false;
                ctx.invalidate();
                true
            }
            Event::CursorMoved { position } if self.dragging => {
                let mouse = if self.is_horizontal() {
                    position.x
                } else {
                    position.y
                };
                let delta = mouse - self.drag_start_mouse;
                let bounds = ctx.bounds;
                let track = self.track_rect(bounds);
                let thumb = self.thumb_rect(bounds);
                if self.is_horizontal() {
                    let travel = (track.width - thumb.width).max(1.0);
                    let normalized = (self.drag_start_value - self.min)
                        / (self.max - self.min).max(1.0)
                        + delta / travel;
                    self.set_value(self.min + normalized.clamp(0.0, 1.0) * (self.max - self.min));
                } else {
                    let travel = (track.height - thumb.height).max(1.0);
                    let normalized = (self.drag_start_value - self.min)
                        / (self.max - self.min).max(1.0)
                        + delta / travel;
                    self.set_value(self.min + normalized.clamp(0.0, 1.0) * (self.max - self.min));
                }
                ctx.invalidate();
                true
            }
            Event::KeyDown { key, .. } if ctx.state.focused => {
                let horizontal = self.is_horizontal();
                let prev = if horizontal { Key::Left } else { Key::Up };
                let next = if horizontal { Key::Right } else { Key::Down };
                match key {
                    key if *key == prev => {
                        self.set_value(self.value - self.step_small);
                        ctx.invalidate();
                        true
                    }
                    key if *key == next => {
                        self.set_value(self.value + self.step_small);
                        ctx.invalidate();
                        true
                    }
                    Key::Home => {
                        self.set_value(self.min);
                        ctx.invalidate();
                        true
                    }
                    Key::End => {
                        self.set_value(self.max);
                        ctx.invalidate();
                        true
                    }
                    Key::PageUp => {
                        self.set_value(self.value - self.step_page);
                        ctx.invalidate();
                        true
                    }
                    Key::PageDown => {
                        self.set_value(self.value + self.step_page);
                        ctx.invalidate();
                        true
                    }
                    _ => false,
                }
            }
            // The pointer went elsewhere: nothing is hovered any more.
            Event::CursorMoved { .. }
                if self.hovered_start || self.hovered_end || self.hovered_thumb =>
            {
                self.hovered_start = false;
                self.hovered_end = false;
                self.hovered_thumb = false;
                ctx.invalidate();
                false
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    impl_widget_any!();
}

impl std::fmt::Debug for ScrollBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScrollBar")
            .field("orientation", &self.orientation)
            .field("value", &self.value)
            .field("range", &(self.min, self.max))
            .finish()
    }
}
