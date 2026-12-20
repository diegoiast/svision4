// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Toolbars: [`ToolBar`], [`ToolButton`], [`ToolSeparator`].

use crate::json::{JsonObject, JsonRead, WidgetLoader, action_to_json};
use crate::{
    Align, Button, Insets, Rect, Row, Size, SizePolicy, SizePolicy2D,
    action::Action,
    impl_widget_any,
    widget::{ArrangeCtx, MeasureCtx, PaintCtx, Widget, WidgetWrapper},
};

/// A row of tool buttons, separators and other widgets, added as its
/// children: tool buttons each show an [`Action`], beside separators and
/// other widgets (a combo box, a checkbox).
///
/// ```
/// use svision_core::prelude::*;
///
/// let ui = Ui::new();
/// let root = ui.set_root(Column::new());
/// let save = Action::new("&Save", "file.save").on_trigger(|_| println!("saved"));
/// let bar = ui.add_child(&root, ToolBar::new());
/// ui.add_child(&bar, ToolButton::new(save.clone()));
/// ui.add_child(&bar, ToolSeparator::new());
/// ui.add_child(&bar, Spacer::horizontal_stretch());
/// ui.add_child(&bar, ComboBox::new(["Light", "Dark"]));
/// // Its shortcut works window wide when the window has it too.
/// ui.add_action(save);
/// ```
///
/// A tool button shows its action; it does not own its shortcut: add the
/// action to the window ([`Ui::add_action`](crate::Ui::add_action)) for
/// the keys to work. Tool buttons take no focus, so a click leaves it where
/// it was.
pub struct ToolBar {
    row: Row,
}

impl ToolBar {
    /// Made from Export to JSON ([`crate::json`]): its buttons are its
    /// children.
    pub fn from_json(_json: &JsonObject, _loader: &WidgetLoader) -> Self {
        Self::new()
    }

    pub fn new() -> Self {
        Self {
            row: Row::new().margin(0.0).align(Align::Center),
        }
    }

    /// Takes the theme's padding and spacing. Before both sizes: the
    /// layout may ask for the minimum before it measures.
    fn sync(&mut self, theme: &dyn crate::Theme) {
        let metrics = theme.toolbar_metrics();
        let padding = metrics.padding;
        self.row
            .set_padding(Insets::symmetric(padding.width, padding.height));
        self.row.set_spacing(metrics.spacing);
    }
}

impl Default for ToolBar {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetWrapper for ToolBar {
    fn json_type(&self) -> &'static str {
        "ToolBar"
    }

    /// Its padding and spacing are the theme's: nothing of its own.
    fn to_json(&self) -> JsonObject {
        JsonObject::new()
    }

    fn inner(&self) -> &dyn Widget {
        &self.row
    }

    fn inner_mut(&mut self) -> &mut dyn Widget {
        &mut self.row
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Fixed)
    }

    /// Lays out as the theme's metrics say.
    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        self.sync(ctx.theme().as_ref());
        self.row.measure(ctx, available)
    }

    fn min_size(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        self.sync(ctx.theme().as_ref());
        self.row.min_size(ctx, available)
    }

    fn arrange(&mut self, ctx: &mut ArrangeCtx, bounds: Rect) {
        self.row.arrange(ctx, bounds)
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        ctx.theme.draw_toolbar(&mut *ctx.rasterizer, ctx.bounds);
        self.row.paint(ctx);
    }
}

/// A flat button showing an [`Action`]: its title (without the mnemonic
/// marker), its tooltip with the shortcut, greyed while it is disabled,
/// pressed while checked. A click triggers it. Takes no focus.
pub struct ToolButton {
    button: Button,
    action: Action,
}

impl ToolButton {
    /// Made from Export to JSON ([`crate::json`]): a button for its
    /// action, which calls what the loader gives it, if anything. Without
    /// an action, a button for an action with no id and no title.
    pub fn from_json(json: &JsonObject, loader: &WidgetLoader) -> Self {
        let action = json.get("action").and_then(|action| loader.action(action));
        let action = action.unwrap_or_else(|| Action::new("", ""));
        Self::new(action).auto_repeat(json.get_bool("auto_repeat").unwrap_or(false))
    }

    pub fn new(action: Action) -> Self {
        let button = Button::new(escape_ampersands(&action.label()))
            .flat(true)
            .takes_focus(false)
            .min_height(0.0)
            .toolbar_icon(true)
            .action(action.clone());
        Self { button, action }
    }

    /// Repeats the action while held, as a button with
    /// [`Button::auto_repeat`].
    pub fn auto_repeat(mut self, enabled: bool) -> Self {
        self.button = self.button.auto_repeat(enabled);
        self
    }

    pub fn action(&self) -> &Action {
        &self.action
    }

    /// Takes the theme's padding and the action's title as they are now.
    /// Before both sizes: the layout may ask for the minimum first.
    fn sync(&mut self, ctx: &MeasureCtx) {
        let theme = ctx.theme();
        let metrics = theme.toolbar_metrics();
        let mut padding = metrics.button_padding;
        if metrics.button_text_spaces {
            let font = crate::FontSpec::new(theme.font_size());
            padding.width += ctx.measure_text(" ", &font).width;
        }
        self.button
            .set_padding(Insets::symmetric(padding.width, padding.height));
        self.button.set_min_height(metrics.button_min_height);
        self.button
            .set_text(escape_ampersands(&self.action.label()));
    }
}

impl WidgetWrapper for ToolButton {
    fn json_type(&self) -> &'static str {
        "ToolButton"
    }

    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        json.insert("action".into(), action_to_json(&self.action));
        json.insert("auto_repeat".into(), self.button.is_auto_repeat().into());
        json
    }

    fn inner(&self) -> &dyn Widget {
        &self.button
    }

    fn inner_mut(&mut self) -> &mut dyn Widget {
        &mut self.button
    }

    /// The action's title as it is now, in the theme's padding.
    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        self.sync(ctx);
        self.button.measure(ctx, available)
    }

    fn min_size(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        self.sync(ctx);
        self.button.min_size(ctx, available)
    }
}

/// A line between groups of a toolbar's items.
#[derive(Clone, Copy, Debug, Default)]
pub struct ToolSeparator;

impl ToolSeparator {
    /// Made from Export to JSON ([`crate::json`]).
    pub fn from_json(_json: &JsonObject, _loader: &WidgetLoader) -> Self {
        Self::new()
    }

    pub fn new() -> Self {
        Self
    }
}

impl Widget for ToolSeparator {
    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Fixed, SizePolicy::Fixed)
    }

    /// As tall as a line of text with a button's padding: the height of the
    /// buttons beside it.
    fn measure(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let theme = ctx.theme();
        let metrics = theme.toolbar_metrics();
        let line = ctx
            .measure_text("Ag", &crate::FontSpec::new(theme.font_size()))
            .height;
        let tall = line + 2.0 * metrics.button_padding.height;
        Size::new(metrics.separator_width, tall.max(metrics.button_min_height))
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        ctx.theme
            .draw_toolbar_separator(&mut *ctx.rasterizer, ctx.bounds);
    }

    impl_widget_any!();
}

/// `text` with each `&` doubled: shown as written, not taken by the
/// button for a mnemonic (the action has its own, in the window).
fn escape_ampersands(text: &str) -> String {
    text.replace('&', "&&")
}
