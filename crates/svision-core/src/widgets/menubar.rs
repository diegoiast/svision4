// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Menu bars: [`MenuBar`], a row of titles, each opening a menu.
//!
//! Pointer: a press on a title opens its menu, a press on the open title
//! closes it; while a menu is open, the pointer over another title opens
//! that one. Keyboard: Alt and a title's letter open its menu; F10, or Alt
//! pressed and released alone, takes the keyboard to the bar, where the
//! arrows move along the titles and Down, Enter or Space open the one
//! highlighted. Escape leaves it, and a menu's Escape returns to it.

use std::{cell::Cell, rc::Rc};

use crate::{
    Event, Key, LayoutDirection, MenuBarItemSpec, MouseButton, Point, Rect, Size, SizePolicy,
    SizePolicy2D, Ui, WidgetHandle, WidgetId,
    action::{Action, parse_mnemonic},
    impl_widget_any,
    json::{JsonObject, Value, WidgetLoader, menu_to_json},
    menu::{Placement, PopupMenu, PopupSide, Step},
    widget::{ArrangeCtx, EventCtx, MeasureCtx, PaintCtx, Widget},
};

/// One title of the bar and the menu it opens.
#[derive(Clone)]
struct Title {
    /// As given, with its `&` mnemonic marker.
    title: String,
    menu: PopupMenu,
}

impl Title {
    /// The menu has something to show.
    fn shown(&self) -> bool {
        !self.menu.shown().is_empty()
    }
}

/// What the bar keeps that its menus' callbacks reach: the open title, the
/// keyboard navigation. Shared with the menus, so it does not borrow the
/// bar, which is out of the tree while it handles an event.
#[derive(Default)]
struct BarState {
    /// The title whose menu is open.
    open: Cell<Option<usize>>,
    /// The keyboard navigates the bar.
    keyboard: Cell<bool>,
    /// The title the keyboard is on.
    active: Cell<Option<usize>>,
    /// The bar's own id, set when it handles an event.
    id: Cell<Option<WidgetId>>,
    /// The focus before the bar took it, to give back.
    previous_focus: Cell<Option<WidgetId>>,
}

/// A row of titles along the top of a window, each opening a menu
/// ([`PopupMenu`]), beside the title, with the menu's own keys and submenus.
///
/// ```
/// use svision_core::prelude::*;
///
/// let quit = Action::new("&Quit", "app.quit");
/// let bar = MenuBar::new().menu("&File", PopupMenu::new().action(quit));
/// assert_eq!(bar.menu_count(), 1);
/// ```
///
/// Its actions' shortcuts work wherever the focus is, while the bar shows
/// ([`Widget::window_actions`]).
pub struct MenuBar {
    titles: Vec<Title>,
    shared: Rc<BarState>,
    /// The bar's box and its titles' boxes, from the last arrange.
    bounds: Rect,
    rects: Vec<Rect>,
    /// The width of each title, from the last measure.
    widths: Vec<f32>,
    /// The height of a title's box, and of a line of its text, from the
    /// last measure.
    title_height: f32,
    line_height: f32,
    /// The title under the pointer.
    hovered: Option<usize>,
}

impl MenuBar {
    /// Made from Export to JSON ([`crate::json`]): its titles and menus.
    pub fn from_json(json: &JsonObject, loader: &WidgetLoader) -> Self {
        let mut bar = Self::new();
        let menus = json.get("menus").and_then(|menus| menus.as_array());
        for entry in menus.map(Vec::as_slice).unwrap_or_default() {
            let title = entry.get("title").and_then(|title| title.as_str());
            if let (Some(title), Some(menu)) = (title, entry.get("menu")) {
                bar.add_menu(title, loader.menu(menu));
            }
        }
        bar
    }

    pub fn new() -> Self {
        Self {
            titles: Vec::new(),
            shared: Rc::new(BarState::default()),
            bounds: Rect::ZERO,
            rects: Vec::new(),
            widths: Vec::new(),
            title_height: 0.0,
            line_height: 0.0,
            hovered: None,
        }
    }

    /// Adds a title opening `menu`, its mnemonic marked with `&`.
    pub fn menu(mut self, title: impl Into<String>, menu: PopupMenu) -> Self {
        self.add_menu(title, menu);
        self
    }

    pub fn add_menu(&mut self, title: impl Into<String>, menu: PopupMenu) {
        self.titles.push(Title {
            title: title.into(),
            menu,
        });
    }

    /// Inserts a title at `index` (past the end, at the end).
    pub fn insert_menu(&mut self, index: usize, title: impl Into<String>, menu: PopupMenu) {
        let index = index.min(self.titles.len());
        self.titles.insert(
            index,
            Title {
                title: title.into(),
                menu,
            },
        );
    }

    /// Removes the title at `index`; `false` if there is none.
    pub fn remove_menu(&mut self, index: usize) -> bool {
        if index >= self.titles.len() {
            return false;
        }
        self.titles.remove(index);
        self.shared.open.set(None);
        true
    }

    /// Replaces the menu of the title at `index`: for menus that change, such
    /// as a list of recent files. `false` if there is no such title.
    pub fn set_menu(&mut self, index: usize, menu: PopupMenu) -> bool {
        match self.titles.get_mut(index) {
            Some(title) => {
                title.menu = menu;
                true
            }
            None => false,
        }
    }

    pub fn menu_count(&self) -> usize {
        self.titles.len()
    }

    /// The menu of the title at `index`.
    pub fn menu_at(&self, index: usize) -> Option<&PopupMenu> {
        self.titles.get(index).map(|title| &title.menu)
    }

    /// Where title `index` is, in its window, from the last layout.
    pub fn title_rect(&self, index: usize) -> Option<Rect> {
        self.rects
            .get(index)
            .copied()
            .filter(|rect| rect.width > 0.0)
    }

    /// The title at `index`, as given.
    pub fn title_at(&self, index: usize) -> Option<&str> {
        self.titles.get(index).map(|title| title.title.as_str())
    }

    /// The index of the title whose label (without its mnemonic marker) is
    /// `label`.
    pub fn find_menu(&self, label: &str) -> Option<usize> {
        self.titles
            .iter()
            .position(|title| parse_mnemonic(&title.title).0 == label)
    }

    /// The title `point` is over, among the shown ones.
    fn title_at_point(&self, point: Point) -> Option<usize> {
        self.rects
            .iter()
            .enumerate()
            .find(|(index, rect)| {
                rect.width > 0.0 && rect.contains(point) && self.titles[*index].shown()
            })
            .map(|(index, _)| index)
    }

    /// The next shown title from `from` (none: the first, or the last going
    /// back), wrapping around; `None` when none is shown.
    fn next_shown(&self, from: Option<usize>, forward: bool) -> Option<usize> {
        let count = self.titles.len();
        (1..=count).find_map(|step| {
            let index = match (from, forward) {
                (Some(from), true) => (from + step) % count,
                (Some(from), false) => (from + count - step % count) % count,
                (None, true) => (step - 1) % count,
                (None, false) => (count - step) % count,
            };
            self.titles[index].shown().then_some(index)
        })
    }

    /// The title with mnemonic `letter` among the shown ones.
    fn title_for_letter(&self, letter: char) -> Option<usize> {
        let letter = letter.to_lowercase().next().unwrap_or(letter);
        self.titles.iter().enumerate().find_map(|(index, title)| {
            let mnemonic = parse_mnemonic(&title.title).1.map(|(_, c)| c);
            (mnemonic == Some(letter) && title.shown()).then_some(index)
        })
    }

    /// What is needed to open title `index`: its menu, its box and the bar's.
    fn launch_data(&self, index: usize) -> Option<(PopupMenu, Rect, Rect)> {
        let title = self.titles.get(index)?;
        let rect = *self.rects.get(index)?;
        Some((title.menu.clone(), rect, self.bounds))
    }

    /// Opens title `index`'s menu for the bar `bar`, from the bar's `shared`
    /// state. With `keyboard`, the first item is highlighted and the keyboard
    /// stays on the bar.
    fn open(&self, ui: &Ui, bar: WidgetId, index: usize, keyboard: bool) {
        let Some((menu, rect, bounds)) = self.launch_data(index) else {
            return;
        };
        launch(ui, bar, &self.shared, index, menu, rect, bounds, keyboard);
    }

    /// Leaves the keyboard: the bar gives the focus back, if it has it.
    fn leave_keyboard(&self, ui: &Ui) {
        self.shared.keyboard.set(false);
        self.shared.active.set(None);
        if let Some(bar) = self.shared.id.get()
            && ui.focused() == Some(bar)
        {
            ui.set_focus(self.shared.previous_focus.take());
        }
    }

    /// Takes the keyboard to the bar, on the first shown title.
    fn enter_keyboard(&mut self, ui: &Ui, bar: WidgetId) -> bool {
        let Some(first) = self.next_shown(None, true) else {
            return false;
        };
        if ui.focused() != Some(bar) {
            self.shared.previous_focus.set(ui.focused());
        }
        self.shared.keyboard.set(true);
        self.shared.active.set(Some(first));
        ui.set_focus(Some(bar));
        true
    }

    /// The actions of the menus, at any depth.
    fn all_actions(&self) -> Vec<Action> {
        fn collect(menu: &PopupMenu, out: &mut Vec<Action>) {
            for item in menu.items() {
                match item {
                    crate::MenuItem::Action(action) => out.push(action.clone()),
                    crate::MenuItem::Submenu(submenu) => collect(submenu.menu(), out),
                    crate::MenuItem::Separator => {}
                }
            }
        }
        let mut actions = Vec::new();
        for title in &self.titles {
            collect(&title.menu, &mut actions);
        }
        actions
    }
}

/// Opens `menu`, title `index` of the bar `bar`, below `rect` (the title's box;
/// `bounds` the bar's, for presses that pass through to it). The keys and
/// closing are wired to the bar's `shared` state, which the menus keep.
#[allow(clippy::too_many_arguments)]
fn launch(
    ui: &Ui,
    bar: WidgetId,
    shared: &Rc<BarState>,
    index: usize,
    menu: PopupMenu,
    rect: Rect,
    bounds: Rect,
    keyboard: bool,
) {
    let shown = menu.shown();
    if shown.is_empty() {
        return;
    }
    let menu = match (keyboard, shown.first_enabled()) {
        (true, Some(first)) => shown.highlighted(first),
        _ => shown,
    };
    let theirs = menu.close_callback();
    let on_close = Rc::clone(shared);
    let on_step = Rc::clone(shared);
    let on_escape = Rc::clone(shared);
    let on_leave = Rc::clone(shared);
    let menu = menu
        .press_through(bounds)
        .on_close(move || {
            on_close.open.set(None);
            if let Some(theirs) = &theirs {
                theirs();
            }
        })
        .on_step(move |ui, step| {
            // The keys step past the menu's end: to the neighbour, in the
            // keyboard.
            let from = on_step.active.get();
            let neighbour = WidgetHandle::new(ui.clone(), bar)
                .cast::<MenuBar>()
                .and_then(|handle| {
                    handle.with(|bar| {
                        let forward = step == Step::Next;
                        bar.next_shown(from, forward)
                            .and_then(|next| bar.launch_data(next).map(|data| (next, data)))
                    })
                });
            if let Some((next, (menu, rect, bounds))) = neighbour {
                on_step.keyboard.set(true);
                launch(ui, bar, &on_step, next, menu, rect, bounds, true);
            }
        })
        .on_escape(move |ui| {
            // Back to the bar, on the title whose menu it was.
            on_escape.keyboard.set(true);
            on_escape.active.set(Some(index));
            ui.set_focus(Some(bar));
        })
        .on_leave(move |ui| {
            // The title stays: a step reads it after the menu closed.
            on_leave.keyboard.set(false);
            if ui.focused() == Some(bar) {
                ui.set_focus(on_leave.previous_focus.take());
            }
        });
    if !shared.keyboard.get() {
        shared.previous_focus.set(ui.focused());
    }
    ui.open_menu(
        menu,
        Placement {
            anchor: rect,
            side: PopupSide::Below,
        },
        Some(WidgetHandle::new(ui.clone(), bar)),
    );
    if ui.popup().is_some() {
        shared.open.set(Some(index));
        shared.active.set(Some(index));
        shared.keyboard.set(keyboard);
        ui.mark_dirty();
    }
}

impl Default for MenuBar {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for MenuBar {
    fn json_type(&self) -> &'static str {
        "MenuBar"
    }

    fn to_json(&self) -> JsonObject {
        let menus: Vec<Value> = self
            .titles
            .iter()
            .map(|title| {
                let mut json = JsonObject::new();
                json.insert("title".into(), title.title.clone().into());
                json.insert("menu".into(), menu_to_json(&title.menu));
                Value::Object(json)
            })
            .collect();
        let mut json = JsonObject::new();
        json.insert("menus".into(), menus.into());
        json
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Fixed)
    }

    /// The titles' widths, and the bar's height: a line of text with the
    /// bar's and the titles' padding, and its line under.
    fn measure(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let theme = ctx.theme();
        let metrics = theme.menubar_metrics();
        let font = theme.menu_font();
        let line = ctx.measure_text("Ag", &font).height;
        self.line_height = line;
        // FIXME: what is this 2.0?
        self.title_height = line + 2.0 * metrics.item_padding.height;
        self.widths = self
            .titles
            .iter()
            .map(|title| {
                if !title.shown() {
                    return 0.0;
                }
                let label = parse_mnemonic(&title.title).0;
                // FIXME: what is this 2.0?
                ctx.measure_text(&label, &font).width
                    + 2.0 * (metrics.item_padding.width + metrics.item_margin.width)
            })
            .collect();
        let width: f32 = self.widths.iter().sum();

        // FIXME: what is this 2.0, 1.0?
        Size::new(
            width + 2.0 * metrics.padding.width,
            self.title_height + 2.0 * metrics.padding.height + 1.0,
        )
    }

    /// Lays the titles out from the start edge, mirrored once when the
    /// window is right-to-left.
    fn arrange(&mut self, ctx: &mut ArrangeCtx, bounds: Rect) {
        let metrics = ctx.theme().menubar_metrics();
        self.bounds = bounds;
        let mut x = bounds.x + metrics.padding.width;
        let y = bounds.y + metrics.padding.height;
        self.rects = self
            .widths
            .iter()
            .map(|width| {
                let rect = Rect::new(x, y, *width, self.title_height);
                x += width;
                rect
            })
            .collect();
        if ctx.layout_direction() == LayoutDirection::RightToLeft {
            for rect in &mut self.rects {
                *rect = rect.mirrored(bounds);
            }
        }
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        theme.draw_menubar(&mut *ctx.rasterizer, ctx.bounds);
        let open = self.shared.open.get();
        let keyboard = self.shared.keyboard.get();
        let active = self.shared.active.get();
        let font = theme.menu_font();
        let item_padding = theme.menubar_metrics().item_padding;
        // The bar hears of the pointer only while it is over it: the Ui's
        // state says whether it still is.
        // One highlight at a time: the keyboard's, while it is on the bar.
        let hovered = if ctx.state.is_hovered() && !keyboard {
            self.hovered
        } else {
            None
        };
        for (index, (title, rect)) in self.titles.iter().zip(&self.rects).enumerate() {
            if rect.width <= 0.0 {
                continue;
            }
            let (label, mnemonic) = parse_mnemonic(&title.title);
            let mnemonic = ctx.mnemonic_underline(&label, mnemonic, &font);
            let spec = MenuBarItemSpec {
                label: &label,
                mnemonic,
                enabled: title.shown(),
                highlighted: hovered == Some(index) || (keyboard && active == Some(index)),
                open: open == Some(index),
                font: font.clone(),
                line_height: self.line_height,
                item_padding,
            };
            theme.draw_menubar_item(&mut *ctx.rasterizer, *rect, &spec);
        }
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        let bar = ctx.handle().id();
        self.shared.id.set(Some(bar));
        match event {
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } => {
                let ui = ctx.ui().clone();
                match self.title_at_point(*position) {
                    Some(index) if self.shared.open.get() == Some(index) => {
                        ui.close_menu();
                    }
                    Some(index) => self.open(&ui, bar, index, false),
                    None => {
                        // The bar itself: closes what is open.
                        ui.close_menu();
                        self.leave_keyboard(&ui);
                    }
                }
                ctx.invalidate();
                true
            }
            Event::CursorMoved { position } => {
                let hover = self.title_at_point(*position);
                // The pointer on a title with no menu open hands the
                // highlight back from the keyboard.
                if hover.is_some() && self.shared.keyboard.get() && self.shared.open.get().is_none()
                {
                    let ui = ctx.ui().clone();
                    self.leave_keyboard(&ui);
                    ctx.invalidate();
                }
                if hover != self.hovered {
                    self.hovered = hover;
                    ctx.invalidate();
                }
                // While a menu is open, another title's opens instead.
                if let (Some(index), Some(open)) = (hover, self.shared.open.get())
                    && index != open
                {
                    let ui = ctx.ui().clone();
                    self.open(&ui, bar, index, false);
                }
                true
            }
            Event::CursorLeft => {
                if self.hovered.take().is_some() {
                    ctx.invalidate();
                }
                true
            }
            Event::KeyDown { key, .. } if self.shared.keyboard.get() => {
                self.keyboard_key(ctx, *key)
            }
            // The focus went elsewhere (a click on a field, say): the bar
            // has no keyboard, and its title is no longer the active one.
            Event::FocusOut if self.shared.keyboard.get() => {
                self.shared.keyboard.set(false);
                self.shared.active.set(None);
                ctx.invalidate();
                true
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        self.shared.keyboard.get()
    }

    fn mnemonics(&self) -> Vec<char> {
        self.titles
            .iter()
            .filter(|title| title.shown())
            .filter_map(|title| parse_mnemonic(&title.title).1.map(|(_, c)| c))
            .collect()
    }

    fn activate_mnemonic_letter(&mut self, ctx: &mut EventCtx, letter: char) -> bool {
        let Some(index) = self.title_for_letter(letter) else {
            return false;
        };
        let bar = ctx.handle().id();
        let ui = ctx.ui().clone();
        self.open(&ui, bar, index, true);
        true
    }

    /// F10, or Alt alone: takes the keyboard, or leaves it.
    fn activate_menu_keys(&mut self, ctx: &mut EventCtx) -> bool {
        let bar = ctx.handle().id();
        let ui = ctx.ui().clone();
        if self.shared.keyboard.get() {
            self.leave_keyboard(&ui);
            true
        } else {
            self.enter_keyboard(&ui, bar)
        }
    }

    fn window_actions(&self) -> Vec<Action> {
        self.all_actions()
    }

    fn type_name(&self) -> &'static str {
        "MenuBar"
    }

    impl_widget_any!();
}

impl MenuBar {
    /// The keyboard on the bar: the arrows move along its titles; Down,
    /// Enter and Space open the one it is on; a letter opens its title; Escape
    /// leaves.
    fn keyboard_key(&mut self, ctx: &mut EventCtx, key: Key) -> bool {
        let bar = ctx.handle().id();
        let ui = ctx.ui().clone();
        let direction = ui.layout_direction();
        if key == Key::Escape {
            self.leave_keyboard(&ui);
            ctx.invalidate();
            return true;
        }
        if key == direction.forward_key() || key == direction.back_key() {
            let forward = key == direction.forward_key();
            if let Some(next) = self.next_shown(self.shared.active.get(), forward) {
                self.shared.active.set(Some(next));
                ctx.invalidate();
            }
            return true;
        }
        match key {
            Key::Down | Key::Enter | Key::Space | Key::Character(' ') => {
                if let Some(index) = self.shared.active.get() {
                    self.open(&ui, bar, index, true);
                    return true;
                }
                false
            }
            Key::Character(letter) => {
                if let Some(index) = self.title_for_letter(letter) {
                    self.open(&ui, bar, index, true);
                    return true;
                }
                false
            }
            _ => false,
        }
    }
}
