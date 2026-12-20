// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use super::button::Button;
use crate::json::{JsonObject, JsonRead, WidgetLoader, f32_to_json};
use std::{cell::Cell, rc::Rc};

use crate::{
    Action, Event, FontSpec, Key, MenuKind, MouseButton, Point, PopupMenu, Size, SizePolicy,
    SizePolicy2D, WidgetHandle, impl_widget_any,
    theme::ComboBoxHeaderSpec,
    widget::{EventCtx, MeasureCtx, PaintCtx, Widget},
};

// FIXME: hardcoded values, should move to the theme

type ChangeHandler = Box<dyn FnMut(usize, &mut EventCtx)>;

/// A simple string combo box. A click, Enter, Space, Alt+Down or F4 open
/// its list as a popup ([`Ui::popup_menu`](crate::Ui::popup_menu)) under
/// it, as wide as it, its current item highlighted; choosing an item
/// selects it. Up, Down, Home and End change the selection while it is
/// closed.
#[derive(Default)]
pub struct ComboBox {
    items: Vec<String>,
    selected: Option<usize>,
    placeholder: Option<String>,
    /// While its list shows; the list's menu clears it as it closes.
    open: Rc<Cell<bool>>,
    min_width: f32,
    on_change: Option<ChangeHandler>,
}

impl ComboBox {
    /// Made from Export to JSON ([`crate::json`]).
    pub fn from_json(json: &JsonObject, _loader: &WidgetLoader) -> Self {
        let mut combo = Self::new(json.get_strings("items").unwrap_or_default());
        combo.selected = json
            .get_usize("selected")
            .filter(|&index| index < combo.items.len());
        combo.placeholder = json.get_str("placeholder").map(str::to_string);
        if let Some(width) = json.get_f32("min_width") {
            combo.min_width = width;
        }
        combo
    }

    pub fn new<I, S>(items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self {
            items: items
                .into_iter()
                .map(|item| item.as_ref().to_string())
                .collect(),
            selected: None,
            placeholder: None,
            open: Rc::default(),
            min_width: 0.0,
            on_change: None,
        }
    }

    pub fn items<I, S>(mut self, items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.items = items
            .into_iter()
            .map(|item| item.as_ref().to_string())
            .collect();
        if self.selected.is_some_and(|index| index >= self.items.len()) {
            self.selected = None;
        }
        self
    }

    pub fn selected(mut self, index: usize) -> Self {
        if index < self.items.len() {
            self.selected = Some(index);
        }
        self
    }

    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    pub fn on_change<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(callback));
        self
    }

    pub fn set_on_change<F>(&mut self, callback: F)
    where
        F: FnMut(usize, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(callback));
    }

    pub fn on_select<F>(self, callback: F) -> Self
    where
        F: FnMut(usize, &mut EventCtx) + 'static,
    {
        self.on_change(callback)
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    pub fn selected_text(&self) -> Option<&str> {
        self.selected
            .and_then(|index| self.items.get(index).map(String::as_str))
    }

    pub fn items_list(&self) -> &[String] {
        &self.items
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn placeholder_text(&self) -> Option<&str> {
        self.placeholder.as_deref()
    }

    /// Whether its list shows.
    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    pub fn set_selected(&mut self, index: Option<usize>) {
        if index.is_some_and(|value| value >= self.items.len()) {
            return;
        }
        self.selected = index;
    }

    /// Shows the list: a menu of the items under the combo box.
    fn open_list(&mut self, ctx: &mut EventCtx) {
        if self.items.is_empty() {
            return;
        }
        let mut menu = PopupMenu::new()
            .kind(MenuKind::List)
            .min_width(ctx.bounds.width);
        for (index, item) in self.items.iter().enumerate() {
            // `&` marks a menu's mnemonic: doubled, it shows as written.
            let title = item.replace('&', "&&");
            let action = Action::new(title, "combobox.item").on_trigger(move |action| {
                action.with_widget(|combo: &mut ComboBox, ctx| combo.select(index, ctx));
            });
            menu.add_action(action);
        }
        if let Some(index) = self.selected {
            menu = menu.highlighted(index);
        }
        let open = self.open.clone();
        open.set(true);
        let menu = menu.on_close(move || open.set(false));
        let at = Point::new(ctx.bounds.x, ctx.bounds.bottom());
        let widget = WidgetHandle::new(ctx.ui.clone(), ctx.id);
        ctx.ui.popup_menu(menu, at, Some(widget));
        ctx.invalidate();
    }

    fn select(&mut self, index: usize, ctx: &mut EventCtx) {
        if index >= self.items.len() {
            return;
        }
        let changed = self.selected != Some(index);
        self.selected = Some(index);
        if changed && let Some(callback) = self.on_change.as_mut() {
            callback(index, ctx);
        }
        ctx.invalidate();
    }

    /// Selects the item `index` (clamped to the list) while the list is
    /// closed.
    fn select_clamped(&mut self, index: isize, ctx: &mut EventCtx) {
        if self.items.is_empty() {
            return;
        }
        let last = self.items.len() as isize - 1;
        self.select(index.clamp(0, last) as usize, ctx);
    }
}

impl Widget for ComboBox {
    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        json.insert("items".into(), self.items.clone().into());
        if let Some(selected) = self.selected {
            json.insert("selected".into(), selected.into());
        }
        if let Some(placeholder) = &self.placeholder {
            json.insert("placeholder".into(), placeholder.clone().into());
        }
        json.insert("min_width".into(), f32_to_json(self.min_width));
        json
    }

    /// As wide as its widest item, without pushing for more: a spacer or
    /// a text field beside it takes the free space (as Qt's `Preferred`,
    /// GTK's natural width, svision3's stretch 0).
    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Preferred, SizePolicy::Minimum)
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        let theme = ctx.theme();
        let font = FontSpec::new(theme.font_size());
        // The widest of the items and the placeholder: choosing another
        // item does not change the width.
        // FIXME: i18n
        let placeholder = self.placeholder.as_deref().unwrap_or("Select...");
        let items = self
            .items
            .iter()
            .map(|item| ctx.measure_text(item, &font).width);
        let text_width = items
            .chain([ctx.measure_text(placeholder, &font).width])
            .fold(0.0, f32::max);
        // The text with the field's padding on each side, and the arrow.
        let padding = theme.button_padding();
        let arrow = theme.combo_arrow_metrics();
        let width = (text_width + 2.0 * padding.left + arrow.width).max(self.min_width);
        let height = Button::standard_height(ctx.measure_text("Ag", &font).height, padding);
        let width = if available.width.is_finite() {
            width.min(available.width).max(0.0)
        } else {
            width
        };
        Size::new(width, height)
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        let is_focused = ctx.state.focused && ctx.state.window_active;
        let text = self
            .selected_text()
            .or(self.placeholder.as_deref())
            // FIXME: i18n
            .unwrap_or("Select...");
        let spec = ComboBoxHeaderSpec {
            text,
            has_selection: self.selected.is_some(),
            font: FontSpec::new(theme.font_size()),
            focused: is_focused,
            open: self.open.get(),
        };
        theme.draw_combobox_header(&mut *ctx.rasterizer, ctx.bounds, &spec);
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled {
            return false;
        }
        match event {
            // With the list showing, a press here closes it instead (the
            // Ui takes it).
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if ctx.bounds.contains(*position) => {
                ctx.request_focus();
                self.open_list(ctx);
                true
            }
            // With the list showing, the keys go to it.
            Event::KeyDown { key, modifiers } if ctx.state.focused => {
                let current = self.selected.map_or(-1, |index| index as isize);
                match key {
                    Key::Enter | Key::Space | Key::F4 => self.open_list(ctx),
                    Key::Down if modifiers.alt => self.open_list(ctx),
                    Key::Up => self.select_clamped(current - 1, ctx),
                    Key::Down => self.select_clamped(current + 1, ctx),
                    Key::Home => self.select_clamped(0, ctx),
                    Key::End => self.select_clamped(isize::MAX, ctx),
                    _ => return false,
                }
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

impl std::fmt::Debug for ComboBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComboBox")
            .field("items", &self.items.len())
            .field("selected", &self.selected)
            .field("open", &self.open.get())
            .finish()
    }
}
