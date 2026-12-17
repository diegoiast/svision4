// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::{
    impl_widget_any,
    theme::InputSpec,
    widget::{EventCtx, MeasureCtx, PaintCtx, Widget},
    Event, FontSpec, Key, MouseButton, Size, SizePolicy, SizePolicy2D,
};

type TextChangeHandler = Box<dyn FnMut(&str, &mut EventCtx)>;

// FIXME: add menu
// FIXME: add undo support
// FIXME: add password+peek
// FIXME: add clear button
// FIXME: add validators
// FIXME: add selection support

/// A single-line text input field.
///
/// The input accepts text input, moves the cursor with the arrow keys, and
/// supports backspace/delete. It requests focus on click and draws a caret
/// when focused. While the field is empty it shows a muted placeholder, and
/// [`on_change`](Self::on_change) reports every edit.
pub struct Input {
    text: String,
    cursor: usize,
    placeholder: Option<String>,
    font_size: Option<f32>,
    readonly: bool,
    on_change: Option<TextChangeHandler>,
    measured: Size,
}

impl Input {
    /// Creates an empty input.
    pub fn new() -> Self {
        Self {
            text: String::new(),
            cursor: 0,
            placeholder: None,
            font_size: None,
            readonly: false,
            on_change: None,
            measured: Size::ZERO,
        }
    }

    /// Creates an input pre-filled with `text`.
    pub fn with_text(text: impl Into<String>) -> Self {
        let text = text.into();
        let cursor = text.len();
        Self {
            text,
            cursor,
            placeholder: None,
            font_size: None,
            readonly: false,
            on_change: None,
            measured: Size::ZERO,
        }
    }

    /// Returns the current text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the current text and moves the cursor to the end.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.cursor = self.text.len();
    }

    /// Shows `text` in a muted colour while the field is empty.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /// The placeholder shown while the field is empty.
    pub fn placeholder_text(&self) -> Option<&str> {
        self.placeholder.as_deref()
    }

    /// Sets the placeholder shown while the field is empty.
    pub fn set_placeholder(&mut self, text: impl Into<String>) {
        self.placeholder = Some(text.into());
    }

    /// Callback fired whenever the text changes.
    pub fn on_change<F>(mut self, callback: F) -> Self
    where
        F: FnMut(&str, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(callback));
        self
    }

    /// Replaces the change callback.
    pub fn set_on_change<F>(&mut self, callback: F)
    where
        F: FnMut(&str, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(callback));
    }

    /// Returns the cursor position (byte index into `text`).
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Sets whether the input is read-only.
    pub fn readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }

    /// Returns whether the input is read-only.
    pub fn is_readonly(&self) -> bool {
        self.readonly
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    fn font(&self, default_size: f32) -> FontSpec {
        FontSpec::new(self.font_size.unwrap_or(default_size))
    }

    /// Byte index of the previous character boundary from the cursor.
    fn prev_char_boundary(&self) -> usize {
        self.text[..self.cursor]
            .char_indices()
            .rev()
            .next()
            .map(|(byte, _)| byte)
            .unwrap_or(0)
    }

    /// Byte index of the start of the word before the cursor.
    fn prev_word_start(&self) -> usize {
        let mut i = self.cursor;
        while i > 0 && self.text[i - 1..].chars().next().unwrap().is_whitespace() {
            i -= 1;
        }
        while i > 0 && !self.text[i - 1..].chars().next().unwrap().is_whitespace() {
            i -= 1;
        }
        i
    }

    /// Byte index of the end of the word after the cursor.
    fn next_word_end(&self) -> usize {
        let mut i = self.cursor;
        while i < self.text.len() && self.text[i..].chars().next().unwrap().is_whitespace() {
            i += 1;
        }
        while i < self.text.len() && !self.text[i..].chars().next().unwrap().is_whitespace() {
            i += 1;
        }
        i
    }

    /// Byte index of the next character boundary after the cursor.
    fn next_char_boundary(&self) -> usize {
        self.text[self.cursor..]
            .char_indices()
            .next()
            .map(|(byte, _)| self.cursor + byte)
            .unwrap_or(self.text.len())
    }

    /// Byte index of the character closest to `x` (relative to the text start).
    fn cursor_at_position(&self, font: &FontSpec, ui: &crate::Ui, x: f32) -> usize {
        let mut best = 0usize;
        let mut best_dist = f32::INFINITY;
        for (byte, _) in self.text.char_indices() {
            let w = ui.measure_text(&self.text[..byte], font).width;
            let dist = (w - x).abs();
            if dist < best_dist {
                best_dist = dist;
                best = byte;
            }
        }
        let w = ui.measure_text(&self.text, font).width;
        if (w - x).abs() < best_dist {
            best = self.text.len();
        }
        best
    }

    /// Reports the current text to the change callback.
    fn notify_change(&mut self, ctx: &mut EventCtx) {
        if let Some(callback) = self.on_change.as_mut() {
            callback(&self.text, ctx);
        }
    }
}

impl Widget for Input {
    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Fixed)
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let theme = ctx.theme();
        let font = self.font(theme.font_size());
        let size = ctx.measure_text(&self.text, &font);
        self.measured = size;
        Size::new((size.width + 8.0).max(120.0), (size.height + 8.0).max(36.0))
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        let is_focused = ctx.state.focused && ctx.state.window_active;
        let font = self.font(theme.font_size());

        let shown = if self.text.is_empty() {
            self.placeholder.as_deref().unwrap_or("")
        } else {
            &self.text
        };
        let text_size = ctx.ui.measure_text(shown, &font);
        let cursor_x = if self.text.is_empty() {
            0.0
        } else {
            ctx.ui
                .measure_text(&self.text[..self.cursor.min(self.text.len())], &font)
                .width
        };

        let spec = InputSpec {
            text: &self.text,
            placeholder: self.placeholder.as_deref(),
            font,
            text_size,
            cursor_x,
            enabled: ctx.state.enabled,
            focused: is_focused,
        };
        theme.draw_input(&mut *ctx.rasterizer, ctx.bounds, &spec);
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
                let font = self.font(ctx.ui.theme().font_size());
                let rel_x = position.x - (ctx.bounds.x + 4.0);
                self.cursor = self.cursor_at_position(&font, &ctx.ui, rel_x);
                self.cursor = self.cursor.min(self.text.len());
                ctx.invalidate();
                true
            }
            Event::TextInput(s) if !self.readonly => {
                self.text.insert_str(self.cursor, s);
                self.cursor += s.len();
                self.notify_change(ctx);
                ctx.invalidate();
                true
            }
            Event::KeyDown { key, modifiers } if !self.readonly => {
                let before = self.text.len();
                let handled = match key {
                    Key::Backspace => {
                        if self.cursor > 0 {
                            let prev = self.prev_char_boundary();
                            self.text.replace_range(prev..self.cursor, "");
                            self.cursor = prev;
                        }
                        true
                    }
                    Key::Delete => {
                        if self.cursor < self.text.len() {
                            let next = self.next_char_boundary();
                            self.text.replace_range(self.cursor..next, "");
                        }
                        true
                    }
                    Key::Left => {
                        self.cursor = if modifiers.ctrl {
                            self.prev_word_start()
                        } else {
                            self.prev_char_boundary()
                        };
                        true
                    }
                    Key::Right => {
                        self.cursor = if modifiers.ctrl {
                            self.next_word_end()
                        } else {
                            self.next_char_boundary()
                        };
                        true
                    }
                    Key::Home => {
                        self.cursor = 0;
                        true
                    }
                    Key::End => {
                        self.cursor = self.text.len();
                        true
                    }
                    Key::Character(c) => {
                        self.text.insert(self.cursor, *c);
                        self.cursor += c.len_utf8();
                        true
                    }
                    Key::Space => {
                        self.text.insert(self.cursor, ' ');
                        self.cursor += 1;
                        true
                    }
                    _ => false,
                };
                if handled {
                    if self.text.len() != before {
                        self.notify_change(ctx);
                    }
                    ctx.invalidate();
                }
                handled
            }
            Event::FocusGained => {
                ctx.invalidate();
                true
            }
            Event::FocusLost => {
                ctx.invalidate();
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

impl Default for Input {
    fn default() -> Self {
        Self::new()
    }
}
