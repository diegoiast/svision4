// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::json::{
    JsonName, JsonObject, JsonRead, WidgetLoader, color_to_json, f32_to_json,
    size_policy_from_json, size_policy_to_json,
};
use std::borrow::Cow;

use crate::{
    Color, Event, FontSpec, MouseButton, Size, SizePolicy, SizePolicy2D, TextAlign,
    action::parse_mnemonic,
    impl_widget_any,
    theme::LabelSpec,
    ui::{Ui, WidgetId},
    widget::{EventCtx, MeasureCtx, PaintCtx, Widget},
};

/// A text label. Given a buddy ([`set_buddy`](Self::set_buddy)), the
/// widget it names (a text field, say), a click on it focuses the buddy,
/// and so does Alt and its mnemonic, marked with `&` (`"&Username"`: Alt+U,
/// `&&` for a `&`), from anywhere in the window. Without a buddy, `&` shows
/// as it is, as in Qt.
#[derive(Clone, Debug)]
pub struct Label {
    text: String,
    font_size: Option<f32>,
    bold: bool,
    color: Option<Color>,
    muted: bool,
    align: TextAlign,
    measured: Size,
    size_policy: SizePolicy2D,
    buddy: Option<WidgetId>,
}

impl Label {
    /// Made from Export to JSON ([`crate::json`]): without its buddy.
    pub fn from_json(json: &JsonObject, _loader: &WidgetLoader) -> Self {
        let mut label = Self::new(json.get_str("text").unwrap_or_default());
        label.font_size = json.get_f32("font_size");
        if let Some(bold) = json.get_bool("bold") {
            label.bold = bold;
        }
        label.color = json.get_color("color");
        if let Some(muted) = json.get_bool("muted") {
            label.muted = muted;
        }
        if let Some(align) = json.get_name("align") {
            label.align = align;
        }
        if let Some(policy) = size_policy_from_json(json) {
            label.size_policy = policy;
        }
        label
    }

    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            font_size: None,
            bold: false,
            color: None,
            muted: false,
            align: TextAlign::Start,
            measured: Size::ZERO,
            size_policy: SizePolicy2D::new(SizePolicy::Fixed, SizePolicy::Fixed),
            buddy: None,
        }
    }

    /// The widget a click on the label, or Alt and its mnemonic, focuses;
    /// usually added after the
    /// label, so set through its handle:
    ///
    /// ```
    /// use svision_core::prelude::*;
    ///
    /// let ui = Ui::new();
    /// let column = ui.set_root(Column::new());
    /// let label = ui.add_child(&column, Label::new("Username"));
    /// let input = ui.add_child(&column, Input::new());
    /// label.edit(|label: &mut Label| label.set_buddy(Some(input.id())));
    /// ```
    pub fn set_buddy(&mut self, buddy: Option<WidgetId>) {
        self.buddy = buddy;
    }

    pub fn buddy(&self) -> Option<WidgetId> {
        self.buddy
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the text color; `None` goes back to the theme's.
    pub fn set_color(&mut self, color: Option<Color>) {
        self.color = color;
    }

    pub fn muted(mut self) -> Self {
        self.muted = true;
        self
    }

    /// Sets how the label grows in its parent layout. By default it is
    /// exactly as big as its text. With [`SizePolicy::Expanding`] it takes
    /// the free space, and its text is placed in that space: vertically
    /// centred, horizontally by [`Label::align`].
    pub fn with_size_policy(mut self, policy: SizePolicy2D) -> Self {
        self.size_policy = policy;
        self
    }

    pub fn set_size_policy(&mut self, policy: SizePolicy2D) {
        self.size_policy = policy;
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// The text as shown, and its mnemonic: where it is (in bytes), and
    /// the letter. Only with a buddy.
    fn shown_text(&self) -> (Cow<'_, str>, Option<(usize, char)>) {
        if self.buddy.is_none() {
            return (Cow::Borrowed(&self.text), None);
        }
        let (text, mnemonic) = parse_mnemonic(&self.text);
        (Cow::Owned(text), mnemonic)
    }

    /// Whether the buddy is there to take the focus: shown and enabled.
    fn buddy_can_focus(ui: &Ui, buddy: WidgetId) -> bool {
        ui.handle(buddy)
            .is_some_and(|buddy| buddy.is_shown() && buddy.is_enabled())
    }

    fn font(&self, default_size: f32) -> FontSpec {
        FontSpec::new(self.font_size.unwrap_or(default_size)).bold(self.bold)
    }
}

impl Widget for Label {
    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        json.insert("text".into(), self.text.clone().into());
        if let Some(size) = self.font_size {
            json.insert("font_size".into(), f32_to_json(size));
        }
        json.insert("bold".into(), self.bold.into());
        if let Some(color) = self.color {
            json.insert("color".into(), color_to_json(color));
        }
        json.insert("muted".into(), self.muted.into());
        json.insert("align".into(), self.align.json_name().into());
        json.insert("size_policy".into(), size_policy_to_json(self.size_policy));
        json
    }

    fn size_policy(&self) -> SizePolicy2D {
        self.size_policy
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let theme = ctx.theme();
        let font = self.font(theme.font_size());
        let size = ctx.measure_text(&self.shown_text().0, &font);
        self.measured = size;
        size
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let font = self.font(ctx.theme.font_size());
        let (text, mnemonic) = self.shown_text();
        let mnemonic = ctx.mnemonic_underline(&text, mnemonic, &font);
        // Start and End follow the text's direction.
        let rtl = crate::first_strong_is_rtl(&text);
        let align = match self.align {
            TextAlign::Start if rtl => TextAlign::Right,
            TextAlign::Start => TextAlign::Left,
            TextAlign::End if rtl => TextAlign::Left,
            TextAlign::End => TextAlign::Right,
            other => other,
        };
        let spec = LabelSpec {
            text: &text,
            mnemonic,
            font,
            text_size: self.measured,
            color: self.color,
            muted: self.muted,
            align,
        };
        ctx.theme
            .draw_label(&mut *ctx.rasterizer, ctx.bounds, &spec);
    }

    /// A press focuses the buddy, if shown and enabled.
    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        let Some(buddy) = self.buddy else {
            return false;
        };
        let Event::MouseDown {
            position,
            button: MouseButton::Left,
        } = event
        else {
            return false;
        };
        // Else the press is not the label's: it would take the focus.
        if !ctx.bounds.contains(*position) || !Self::buddy_can_focus(ctx.ui(), buddy) {
            return false;
        }
        // Once the press is over: it focuses the widget it went to.
        ctx.ui().defer(move |ui| {
            if Self::buddy_can_focus(ui, buddy) {
                ui.set_focus(Some(buddy));
            }
        });
        true
    }

    fn mnemonic(&self) -> Option<char> {
        self.shown_text().1.map(|(_, letter)| letter)
    }

    fn activate_mnemonic(&mut self, ctx: &mut EventCtx) -> bool {
        match self.buddy {
            Some(buddy) if Self::buddy_can_focus(ctx.ui(), buddy) => {
                ctx.ui().set_focus(Some(buddy));
                true
            }
            _ => false,
        }
    }

    impl_widget_any!();
}
