// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::json::{
    JsonName, JsonObject, JsonRead, WidgetLoader, color_to_json, f32_to_json, insets_to_json,
};
use crate::{
    Align, Color, Insets, Rect, Size, Theme, impl_widget_any,
    widget::{ArrangeCtx, MeasureCtx, PaintCtx, SizePolicy, SizePolicy2D, Widget},
};

// FIXME: is this a layout? should we move to a layout?

pub struct Row {
    padding: Option<Insets>,
    spacing: Option<f32>,
    margin: Option<Insets>,
    background: Option<Color>,
    align: Align,
    debug: bool,
}

impl Row {
    /// Made from Export to JSON ([`crate::json`]).
    pub fn from_json(json: &JsonObject, _loader: &WidgetLoader) -> Self {
        let mut widget = Self::new();
        if let Some(padding) = json.get_insets("padding") {
            widget.padding = Some(padding);
        }
        if let Some(spacing) = json.get_f32("spacing") {
            widget.spacing = Some(spacing);
        }
        if let Some(margin) = json.get_insets("margin") {
            widget.margin = Some(margin);
        }
        if let Some(color) = json.get_color("background") {
            widget.background = Some(color);
        }
        if let Some(align) = json.get_name("align") {
            widget.align = align;
        }
        if let Some(debug) = json.get_bool("debug") {
            widget.debug = debug;
        }
        widget
    }

    pub fn new() -> Self {
        Self {
            padding: None,
            spacing: None,
            margin: None,
            background: None,
            align: Align::Center,
            debug: true,
        }
    }

    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(Insets::all(padding));
        self
    }

    pub fn padding_xy(mut self, horizontal: f32, vertical: f32) -> Self {
        self.padding = Some(Insets::symmetric(horizontal, vertical));
        self
    }

    pub fn insets(mut self, insets: Insets) -> Self {
        self.padding = Some(insets);
        self
    }

    pub fn set_padding(&mut self, padding: Insets) {
        self.padding = Some(padding);
    }

    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = Some(spacing);
        self
    }

    pub fn set_spacing(&mut self, spacing: f32) {
        self.spacing = Some(spacing);
    }

    pub fn margin(mut self, margin: f32) -> Self {
        self.margin = Some(Insets::all(margin));
        self
    }

    pub fn margin_xy(mut self, horizontal: f32, vertical: f32) -> Self {
        self.margin = Some(Insets::symmetric(horizontal, vertical));
        self
    }

    pub fn margins(mut self, margins: Insets) -> Self {
        self.margin = Some(margins);
        self
    }

    pub fn set_margin(&mut self, margin: Insets) {
        self.margin = Some(margin);
    }

    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    pub fn set_background(&mut self, color: Color) {
        self.background = Some(color);
    }

    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub fn debug(mut self, debug: bool) -> Self {
        self.debug = debug;
        self
    }

    pub fn set_debug(&mut self, debug: bool) {
        self.debug = debug;
    }

    pub fn debug_enabled(&self) -> bool {
        self.debug
    }

    pub fn resolved_padding(&self, theme: &dyn Theme) -> Insets {
        self.padding.unwrap_or_else(|| Insets::all(theme.padding()))
    }

    pub fn resolved_spacing(&self, theme: &dyn Theme) -> f32 {
        self.spacing.unwrap_or(theme.spacing())
    }

    pub fn resolved_margin(&self, theme: &dyn Theme) -> Insets {
        self.margin.unwrap_or_else(|| Insets::all(theme.spacing()))
    }
}

impl Default for Row {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Row {
    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        if let Some(padding) = self.padding {
            json.insert("padding".into(), insets_to_json(padding));
        }
        if let Some(spacing) = self.spacing {
            json.insert("spacing".into(), f32_to_json(spacing));
        }
        if let Some(margin) = self.margin {
            json.insert("margin".into(), insets_to_json(margin));
        }
        if let Some(color) = self.background {
            json.insert("background".into(), color_to_json(color));
        }
        json.insert("align".into(), self.align.json_name().into());
        json.insert("debug".into(), self.debug.into());
        json
    }

    fn min_size(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let theme = ctx.theme();
        let padding = self.resolved_padding(theme.as_ref());
        let spacing = self.resolved_spacing(theme.as_ref());
        let mut width = padding.horizontal();
        let mut height = 0.0f32;
        let count = ctx.children().len();
        for child in ctx.children().to_vec() {
            let child_min = ctx
                .ui
                .min_size_node(child, Size::new(f32::INFINITY, f32::INFINITY));
            let child_margin = ctx.ui.margin_node(child, theme.as_ref());
            width += child_min.width + child_margin.horizontal();
            height = height.max(child_min.height + child_margin.vertical());
        }
        if count > 1 {
            width += spacing * (count - 1) as f32;
        }
        Size::new(width.max(0.0), (height + padding.vertical()).max(0.0))
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Preferred)
    }

    fn margin(&self, theme: &dyn Theme) -> Insets {
        self.resolved_margin(theme)
    }

    fn padding(&self, theme: &dyn Theme) -> Insets {
        self.resolved_padding(theme)
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        let theme = ctx.theme();
        let padding = self.resolved_padding(theme.as_ref());
        let spacing = self.resolved_spacing(theme.as_ref());
        let content_height = if available.height.is_finite() {
            (available.height - padding.vertical()).max(0.0)
        } else {
            f32::INFINITY
        };

        let mut content_width = 0.0f32;
        let mut tallest = 0.0f32;
        let count = ctx.children().len();

        for child in ctx.children().to_vec() {
            let child_margin = ctx.ui.margin_node(child, theme.as_ref());
            let child_available_height = if content_height.is_finite() {
                (content_height - child_margin.vertical()).max(0.0)
            } else {
                f32::INFINITY
            };
            let child_size =
                ctx.measure_child(child, Size::new(f32::INFINITY, child_available_height));
            content_width += child_size.width + child_margin.horizontal();
            tallest = tallest.max(child_size.height + child_margin.vertical());
        }
        if count > 1 {
            content_width += spacing * (count - 1) as f32;
        }

        let height = if self.align == Align::Stretch && available.height.is_finite() {
            available.height
        } else {
            tallest + padding.vertical()
        };

        Size::new(content_width + padding.horizontal(), height.max(0.0))
    }

    fn arrange(&mut self, ctx: &mut ArrangeCtx, bounds: Rect) {
        let theme = ctx.theme();
        let padding = self.resolved_padding(theme.as_ref());
        let spacing = self.resolved_spacing(theme.as_ref());
        let content = bounds.inset(padding);
        let children = ctx.children().to_vec();
        let count = children.len();
        if count == 0 {
            return;
        }

        let mut min_sizes = Vec::with_capacity(count);
        let mut preferred_sizes = Vec::with_capacity(count);
        let mut policies = Vec::with_capacity(count);
        let mut margins = Vec::with_capacity(count);
        for child in &children {
            let child_margin = ctx.ui.margin_node(*child, theme.as_ref());
            let child_available_height = (content.height - child_margin.vertical()).max(0.0);
            let min_size = ctx
                .ui
                .min_size_node(*child, Size::new(0.0, child_available_height));
            let preferred_size =
                ctx.measure_child(*child, Size::new(f32::INFINITY, child_available_height));
            min_sizes.push(min_size);
            preferred_sizes.push(preferred_size);
            policies.push(ctx.ui.size_policy_node(*child));
            margins.push(child_margin);
        }

        let total_spacing = spacing * (count - 1) as f32;
        let total_preferred: f32 = preferred_sizes
            .iter()
            .zip(margins.iter())
            .map(|(size, margin)| size.width + margin.horizontal())
            .sum::<f32>()
            + total_spacing;
        let mut widths: Vec<f32> = preferred_sizes.iter().map(|size| size.width).collect();
        let extra = (content.width - total_preferred).max(0.0);
        let expanding: Vec<usize> = policies
            .iter()
            .enumerate()
            .filter(|(_, policy)| {
                matches!(
                    policy.horizontal,
                    SizePolicy::Expanding | SizePolicy::MinimumExpanding
                )
            })
            .map(|(index, _)| index)
            .collect();
        if extra > 0.0 && !expanding.is_empty() {
            let share = extra / expanding.len() as f32;
            for index in expanding {
                widths[index] += share;
            }
        }
        let fixed: f32 = margins
            .iter()
            .map(|margin| margin.horizontal())
            .sum::<f32>()
            + total_spacing;
        let mins: Vec<f32> = min_sizes.iter().map(|size| size.width).collect();
        super::shrink_to_fit(&mut widths, &mins, (content.width - fixed).max(0.0));

        let mut x = content.x;
        for (index, child) in children.into_iter().enumerate() {
            let margin = margins[index];
            x += margin.left;
            let height = if matches!(
                policies[index].vertical,
                SizePolicy::Expanding | SizePolicy::MinimumExpanding
            ) || self.align == Align::Stretch
            {
                (content.height - margin.vertical()).max(0.0)
            } else {
                preferred_sizes[index]
                    .height
                    .min((content.height - margin.vertical()).max(0.0))
                    .max(min_sizes[index].height)
            };
            let y = match self.align {
                Align::Center => {
                    content.y + margin.top + ((content.height - margin.vertical()) - height) * 0.5
                }
                Align::End => content.y + content.height - margin.bottom - height,
                Align::Start | Align::Stretch => content.y + margin.top,
            };
            ctx.arrange_child(child, Rect::new(x, y, widths[index], height));
            x += widths[index] + margin.right + spacing;
        }
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        if let Some(color) = self.background {
            ctx.theme
                .draw_container_background(&mut *ctx.rasterizer, ctx.bounds, color);
        }
        if self.debug && ctx.state.layout_debug {
            ctx.theme
                .draw_layout_debug(&mut *ctx.rasterizer, ctx.bounds);
        }
    }

    impl_widget_any!();
}
