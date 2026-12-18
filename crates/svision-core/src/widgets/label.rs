// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::{
    impl_widget_any,
    theme::LabelSpec,
    widget::{MeasureCtx, PaintCtx, Widget},
    Color, FontSpec, Size, SizePolicy, SizePolicy2D, TextAlign,
};

/// A non-interactive text label.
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
}

impl Label {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            font_size: None,
            bold: false,
            color: None,
            muted: false,
            align: TextAlign::Left,
            measured: Size::ZERO,
            size_policy: SizePolicy2D::new(SizePolicy::Fixed, SizePolicy::Fixed),
        }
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

    fn font(&self, default_size: f32) -> FontSpec {
        FontSpec::new(self.font_size.unwrap_or(default_size)).bold(self.bold)
    }
}

impl Widget for Label {
    fn size_policy(&self) -> SizePolicy2D {
        self.size_policy
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let theme = ctx.theme();
        let font = self.font(theme.font_size());
        let size = ctx.measure_text(&self.text, &font);
        self.measured = size;
        size
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let font = self.font(ctx.theme.font_size());
        let spec = LabelSpec {
            text: &self.text,
            font,
            text_size: self.measured,
            color: self.color,
            muted: self.muted,
            align: self.align,
        };
        ctx.theme
            .draw_label(&mut *ctx.rasterizer, ctx.bounds, &spec);
    }

    impl_widget_any!();
}
