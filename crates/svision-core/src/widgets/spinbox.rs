// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

// TODO: support other numeral systems (Arabic-Indic, Persian, Devanagari,
// full-width, Japanese kanji, Hebrew, ...).
//
// Western digits are hardcoded in four places: showing (`sync_text`,
// `to_string`), reading (`commit`, `parse::<i64>`), typing (the validator in
// `update_validator`: ASCII digits and a leading '-') and sizing (`measure`,
// from `min` and `max` as text).
//
// Two kinds of systems:
// - Positional, ten digits (٠١٢٣٤٥٦٧٨٩, ۰۱۲۳۴۵۶۷۸۹, ०१२३४५६७८९, Thai,
//   ０１２３): the number is written as with 0-9, with each digit swapped.
//   Parsing maps them back.
// - Additive, no zero, no positions: Japanese 二百五 = 205 (groups by
//   万 = 10^4; formal 壱/弐 and positional 二〇五 also exist, pick one).
//   Hebrew קכ״ג = 123: gershayim (״) before the last letter, geresh (׳) on a
//   single one, 15/16 are ט״ו/ט״ז, thousands take a geresh (ה׳ = 5000), no
//   zero or negatives, so in practice a range like 1-999. Typed text
//   cannot be checked a character at a time: halfway through, "קכ" is
//   valid but "טו" is not.
//
// Design: a number format on the spin box,
//
//     pub trait NumberFormat {
//         fn format(&self, value: i64) -> String;
//         fn parse(&self, text: &str) -> Option<i64>;
//         /// May `text` still become a number ("-", "קכ", "二百")?
//         fn accepts_partial(&self, text: &str) -> bool;
//     }
//
//     SpinBox::new().range(1, 999).number_format(HebrewNumerals)
//
// - Built in:
//   - `Decimal`, the default, as today.
//   - `DigitSet([char; 10])`, with presets for Arabic-Indic, Persian,
//     Devanagari and full-width.
//   - `JapaneseNumerals` and `HebrewNumerals`.
// - Every format also parses plain 0-9 (what keyboards type): typing 123
//   shows ١٢٣ or קכ״ג on Enter.
// - A format may support only part of the range (Hebrew: no 0, no
//   negatives); the spin box clamps its range to it.
// - Width: in additive systems the longest text is mid-range (399 = שצ״ט
//   is longer than 400 = ת׳). The format gives the widest text, or the
//   range is sampled.
// - Prior art: Qt's QSpinBox::textFromValue/valueFromText and validator;
//   ICU numbering systems ("arab", "deva", "jpan", "hebr"). A future locale
//   could pick the default format.
//
// Outside the spin box:
// - Fonts: the rasterizer needs glyphs (or font fallback) for Hebrew,
//   Arabic and kanji, or they show as boxes.
// - Direction: Hebrew is right to left (Arabic-Indic digits are left to
//   right). The input measures and places the caret assuming left to
//   right: bidi, or at least an RTL field.
// - Japanese input goes through an IME. The input only gets committed text,
//   and the in-progress (preedit) text is not shown while composing.
//
// Order: the trait with `Decimal` and `DigitSet` first (small, covers most
// positional systems); then the Hebrew and Japanese formatters, well
// tested; fonts and bidi as part of text rendering in general.

use crate::json::{JsonObject, JsonRead, WidgetLoader};
use crate::time::{Duration, Instant};

use crate::{
    CursorShape, Event, Input, Key, MouseButton, Point, Rect, Size, SizePolicy, SizePolicy2D,
    ValidationMode, impl_widget_any,
    theme::SpinButtonSpec,
    widget::{CursorCtx, EventCtx, MeasureCtx, PaintCtx, Widget},
};

type ValueHandler = Box<dyn FnMut(i64, &mut EventCtx)>;

/// How long a step button is held before it repeats, and how often then.
const REPEAT_DELAY: Duration = Duration::from_millis(500);
const REPEAT_INTERVAL: Duration = Duration::from_millis(100);

/// Page Up/Down step this many steps.
const PAGE_STEPS: i64 = 10;

/// One of the two step buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepButton {
    Up,
    Down,
}

impl StepButton {
    fn sign(self) -> i64 {
        match self {
            Self::Up => 1,
            Self::Down => -1,
        }
    }
}

/// A whole number in a range, typed in or stepped with buttons.
///
/// The number is edited as text, with the usual editing keys, selection,
/// clipboard and undo, but only digits (and a leading `-` when the range
/// allows negative numbers) can be typed. The text becomes the value
/// (clamped to the range) on Enter, when the spin box loses focus, and
/// before stepping; text that is not a number goes back to the value.
///
/// Stepping: the "+" and "−" buttons on the right (they repeat while held),
/// Up/Down, Page Up/Page Down (ten steps) and the mouse wheel.
/// [`on_change`](Self::on_change) reports each new value. The theme draws
/// the buttons ([`Theme::draw_spin_button`](crate::Theme::draw_spin_button))
/// and places them ([`Theme::spinbox_rects`](crate::Theme::spinbox_rects)).
pub struct SpinBox {
    value: i64,
    min: i64,
    max: i64,
    step: i64,
    /// The text field; its text is the value, or what is being typed.
    editor: Input,
    on_change: Option<ValueHandler>,
    pointer: Option<Point>,
    pressed: Option<StepButton>,
    /// When the pressed button went down, and when it last stepped.
    repeat: Option<(Instant, Instant)>,
}

impl SpinBox {
    /// Made from Export to JSON ([`crate::json`]).
    pub fn from_json(json: &JsonObject, _loader: &WidgetLoader) -> Self {
        let mut spin = Self::new();
        if let (Some(min), Some(max)) = (json.get_i64("min"), json.get_i64("max")) {
            spin = spin.range(min, max);
        }
        if let Some(step) = json.get_i64("step") {
            spin = spin.step(step);
        }
        if let Some(value) = json.get_i64("value") {
            spin = spin.value(value);
        }
        spin
    }

    /// A spin box from 0 to 100, at 0, stepping by 1.
    pub fn new() -> Self {
        let mut spin = Self {
            value: 0,
            min: 0,
            max: 100,
            step: 1,
            editor: Input::new()
                .clear_button(false)
                .caps_lock_icon(false)
                .validation_mode(ValidationMode::Block),
            on_change: None,
            pointer: None,
            pressed: None,
            repeat: None,
        };
        spin.update_validator();
        spin.sync_text();
        spin
    }

    /// Sets the range (swapped if given backwards); the value is clamped
    /// into it.
    pub fn range(mut self, min: i64, max: i64) -> Self {
        self.set_range(min, max);
        self
    }

    /// Sets the value, clamped to the range.
    pub fn value(mut self, value: i64) -> Self {
        self.set_value(value);
        self
    }

    /// Sets how much one step changes the value (at least 1).
    pub fn step(mut self, step: i64) -> Self {
        self.set_step(step);
        self
    }

    /// Callback fired with the new value whenever the user changes it.
    pub fn on_change<F>(mut self, callback: F) -> Self
    where
        F: FnMut(i64, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(callback));
        self
    }

    pub fn set_on_change<F>(&mut self, callback: F)
    where
        F: FnMut(i64, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(callback));
    }

    pub fn current_value(&self) -> i64 {
        self.value
    }

    pub fn minimum(&self) -> i64 {
        self.min
    }

    pub fn maximum(&self) -> i64 {
        self.max
    }

    pub fn current_step(&self) -> i64 {
        self.step
    }

    /// The text in the field: the value, or what is being typed.
    pub fn text(&self) -> &str {
        self.editor.text()
    }

    /// Sets the range (swapped if given backwards); the value is clamped
    /// into it.
    pub fn set_range(&mut self, min: i64, max: i64) {
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        self.min = min;
        self.max = max;
        self.update_validator();
        self.value = self.value.clamp(min, max);
        self.sync_text();
    }

    /// Sets the value, clamped to the range, and drops any typed text.
    /// Does not fire the change callback. Returns `true` when it changed.
    pub fn set_value(&mut self, value: i64) -> bool {
        let value = value.clamp(self.min, self.max);
        let changed = value != self.value;
        self.value = value;
        self.sync_text();
        changed
    }

    pub fn set_step(&mut self, step: i64) {
        self.step = step.max(1);
    }

    /// Only what can become a number in the range may be typed.
    fn update_validator(&mut self) {
        let negative = self.min < 0;
        self.editor.set_validator(move |text| {
            let digits = match text.strip_prefix('-') {
                Some(rest) if negative => rest,
                _ => text,
            };
            digits.chars().all(|c| c.is_ascii_digit())
        });
    }

    /// Shows the value in the field.
    fn sync_text(&mut self) {
        self.editor.set_text(self.value.to_string());
    }

    /// Changes the value, as the user did: clamps, shows it, and fires the
    /// callback when it changed.
    fn change_value(&mut self, value: i64, ctx: &mut EventCtx) {
        if self.set_value(value)
            && let Some(callback) = self.on_change.as_mut()
        {
            callback(self.value, ctx);
        }
        ctx.invalidate();
    }

    /// Turns the typed text into the value; text that is not a number (or
    /// is unchanged) just shows the value again.
    fn commit(&mut self, ctx: &mut EventCtx) {
        match self.editor.text().parse::<i64>() {
            Ok(typed) => self.change_value(typed, ctx),
            Err(_) => {
                self.sync_text();
                ctx.invalidate();
            }
        }
    }

    /// Commits the text, then moves the value by `steps` steps.
    fn step_by(&mut self, steps: i64, ctx: &mut EventCtx) {
        self.commit(ctx);
        let delta = self.step.saturating_mul(steps);
        self.change_value(self.value.saturating_add(delta), ctx);
    }

    fn button_at(&self, point: Point, bounds: Rect, ctx: &EventCtx) -> Option<StepButton> {
        let (_, up, down) = ctx.theme().spinbox_rects(bounds);
        if up.contains(point) {
            Some(StepButton::Up)
        } else if down.contains(point) {
            Some(StepButton::Down)
        } else {
            None
        }
    }

    /// The same context, aimed at the text field.
    fn editor_ctx(ctx: &EventCtx, field: Rect) -> EventCtx {
        EventCtx {
            ui: ctx.ui.clone(),
            id: ctx.id(),
            bounds: field,
            state: ctx.state,
        }
    }

    /// Repeats the held step button. Returns when to call again.
    pub fn auto_repeat_tick(&mut self, ctx: &mut EventCtx, now: Instant) -> Option<Instant> {
        let button = self.pressed?;
        let (pressed_at, last) = self.repeat?;
        let first = pressed_at + REPEAT_DELAY;
        if now < first {
            return Some(first);
        }
        let due = (last + REPEAT_INTERVAL).max(first);
        if now < due {
            return Some(due);
        }
        // Held, but moved off the button: wait until the pointer is back.
        let over = self
            .pointer
            .and_then(|p| self.button_at(p, ctx.bounds, ctx))
            == Some(button);
        if over {
            self.step_by(button.sign(), ctx);
        }
        self.repeat = Some((pressed_at, now));
        Some(now + REPEAT_INTERVAL)
    }
}

impl Default for SpinBox {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for SpinBox {
    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        json.insert("min".into(), self.min.into());
        json.insert("max".into(), self.max.into());
        json.insert("step".into(), self.step.into());
        json.insert("value".into(), self.value.into());
        json
    }

    /// The value.
    fn tooltip(&self) -> Option<String> {
        Some(self.value.to_string())
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Preferred, SizePolicy::Fixed)
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        let height = self.editor.measure(ctx, available).height;
        let theme = ctx.theme();
        let font = crate::FontSpec::new(theme.font_size());
        let widest = [self.min, self.max]
            .iter()
            .map(|n| ctx.measure_text(&n.to_string(), &font).width)
            .fold(0.0, f32::max);
        let probe = Rect::new(0.0, 0.0, 1000.0, height);
        let (field, ..) = theme.spinbox_rects(probe);
        let text = theme.input_text_rect(field, &[]);
        let chrome = probe.width - text.width;
        Size::new(widest + chrome + 16.0, height)
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        let (field, up, down) = theme.spinbox_rects(ctx.bounds);
        let mut editor_ctx = PaintCtx {
            rasterizer: &mut *ctx.rasterizer,
            ui: ctx.ui,
            theme: ctx.theme.clone(),
            bounds: field,
            state: ctx.state,
        };
        self.editor.paint(&mut editor_ctx);

        let hovered = ctx.state.is_hovered();
        for (button, rect) in [(StepButton::Up, up), (StepButton::Down, down)] {
            let over = hovered && self.pointer.is_some_and(|p| rect.contains(p));
            let spec = SpinButtonSpec {
                rect,
                up: button == StepButton::Up,
                hovered: over,
                pressed: over && self.pressed == Some(button),
                enabled: ctx.state.enabled,
            };
            theme.draw_spin_button(&mut *ctx.rasterizer, &spec);
        }
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled {
            return false;
        }
        let (field, ..) = ctx.theme().spinbox_rects(ctx.bounds);
        match event {
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if self.button_at(*position, ctx.bounds, ctx).is_some() => {
                let button = self.button_at(*position, ctx.bounds, ctx);
                ctx.request_focus();
                self.pointer = Some(*position);
                self.pressed = button;
                let now = ctx.now();
                self.repeat = Some((now, now));
                if let Some(button) = button {
                    self.step_by(button.sign(), ctx);
                }
                true
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } if self.pressed.is_some() => {
                self.pressed = None;
                self.repeat = None;
                ctx.invalidate();
                true
            }
            Event::CursorMoved { position } => {
                let before = self
                    .pointer
                    .and_then(|p| self.button_at(p, ctx.bounds, ctx));
                let after = self.button_at(*position, ctx.bounds, ctx);
                self.pointer = Some(*position);
                if before != after {
                    ctx.invalidate();
                }
                self.editor.event(&mut Self::editor_ctx(ctx, field), event)
            }
            Event::MouseWheel {
                position, delta_y, ..
            } if ctx.bounds.contains(*position) && *delta_y != 0.0 => {
                self.step_by(delta_y.signum() as i64, ctx);
                true
            }
            Event::KeyDown { key, .. } if ctx.state.focused => {
                let steps = match key {
                    Key::Up => 1,
                    Key::Down => -1,
                    Key::PageUp => PAGE_STEPS,
                    Key::PageDown => -PAGE_STEPS,
                    Key::Enter => {
                        self.commit(ctx);
                        return true;
                    }
                    _ => return self.editor.event(&mut Self::editor_ctx(ctx, field), event),
                };
                self.step_by(steps, ctx);
                true
            }
            Event::FocusOut => {
                self.commit(ctx);
                true
            }
            _ => self.editor.event(&mut Self::editor_ctx(ctx, field), event),
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    /// The text field's cursor over the field, the arrow over the step
    /// buttons.
    fn cursor_shape(&self, ctx: &CursorCtx) -> Option<CursorShape> {
        let (field, _, _) = ctx.theme.spinbox_rects(ctx.bounds);
        // Outside the field (the buttons, or past the widget during a press)
        // the arrow: the field's editor would answer an I-beam for a point it
        // does not hold.
        if !field.contains(ctx.position) {
            return Some(CursorShape::Default);
        }
        let field_ctx = CursorCtx {
            ui: ctx.ui,
            theme: ctx.theme.clone(),
            position: ctx.position,
            bounds: field,
            state: ctx.state,
        };
        self.editor.cursor_shape(&field_ctx)
    }

    impl_widget_any!();
}

impl std::fmt::Debug for SpinBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpinBox")
            .field("value", &self.value)
            .field("range", &(self.min, self.max))
            .field("step", &self.step)
            .finish()
    }
}
