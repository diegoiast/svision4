// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Popup menus: a list of [`Action`]s, shown in a window of its own, such
//! as a text field's context menu on a right click.
//!
//! A widget (or the program) opens one with
//! [`Ui::popup_menu`](crate::Ui::popup_menu), at a point of the window;
//! the host shows it ([`Ui::popup`](crate::Ui::popup)). While it shows:
//! - The pointer highlights the item under it; releasing a button on an
//!   enabled item triggers it.
//! - Up and Down move the highlight over the enabled items, Home and End
//!   to the first and last; Enter or Space trigger the highlighted one; a
//!   letter triggers the item it is the mnemonic of (`&Copy`: C).
//! - Escape, a press elsewhere in the window, or the window moving or
//!   losing focus close it.
//!
//! Triggering an item closes the menu, then triggers its action, with the
//! widget the menu was opened for in the [`ActionCtx`](crate::ActionCtx).

use std::rc::Rc;

use crate::{Action, Point, Rect, Size};

/// One line of a [`PopupMenu`].
#[derive(Clone, Debug)]
pub enum MenuItem {
    /// An action: its title, with the mnemonic underlined, and its first
    /// shortcut; greyed out while disabled.
    Action(Action),
    /// A line between groups of items.
    Separator,
}

/// What a [`PopupMenu`] is, for the theme to draw it so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuKind {
    /// A menu: [`Theme::draw_menu_frame`](crate::Theme::draw_menu_frame),
    /// [`Theme::menu_metrics`](crate::Theme::menu_metrics).
    #[default]
    Menu,
    /// A combo box's list: [`Theme::draw_list_frame`](crate::Theme::draw_list_frame),
    /// [`Theme::list_metrics`](crate::Theme::list_metrics); as a menu
    /// unless the theme says otherwise.
    List,
}

/// A list of actions and separators, shown as a popup menu.
///
/// ```
/// use svision_core::prelude::*;
///
/// let save = Action::new("file.save", "&Save");
/// let menu = PopupMenu::new().action(save).separator();
/// assert_eq!(menu.items().len(), 2);
/// ```
#[derive(Clone, Default)]
pub struct PopupMenu {
    items: Vec<MenuItem>,
    kind: MenuKind,
    min_width: f32,
    highlighted: Option<usize>,
    on_close: Option<Rc<dyn Fn()>>,
}

impl std::fmt::Debug for PopupMenu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PopupMenu")
            .field("items", &self.items)
            .field("kind", &self.kind)
            .field("min_width", &self.min_width)
            .field("highlighted", &self.highlighted)
            .finish_non_exhaustive()
    }
}

impl PopupMenu {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `action`, shared: the menu shows its title and state as they
    /// are when it shows.
    pub fn action(mut self, action: Action) -> Self {
        self.add_action(action);
        self
    }

    /// Adds a separator.
    pub fn separator(mut self) -> Self {
        self.add_separator();
        self
    }

    pub fn add_action(&mut self, action: Action) {
        self.items.push(MenuItem::Action(action));
    }

    pub fn add_separator(&mut self) {
        self.items.push(MenuItem::Separator);
    }

    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    /// What the menu is, for the theme; a [`MenuKind::Menu`] by default.
    pub fn kind(mut self, kind: MenuKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn menu_kind(&self) -> MenuKind {
        self.kind
    }

    /// The least width of the menu's window: a combo box's list is as wide
    /// as the combo box.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    pub fn least_width(&self) -> f32 {
        self.min_width
    }

    /// Highlights item `index` when the menu opens: a combo box's list
    /// opens on its current item. Ignored for a disabled item or a
    /// separator.
    pub fn highlighted(mut self, index: usize) -> Self {
        self.highlighted = Some(index);
        self
    }

    pub fn first_highlighted(&self) -> Option<usize> {
        self.highlighted.filter(|index| self.is_enabled(*index))
    }

    /// Calls `callback` when the menu closes, however it does: an item
    /// triggered (after its action), Escape, a press elsewhere, another
    /// menu opening. It must not use the [`Ui`](crate::Ui).
    pub fn on_close(mut self, callback: impl Fn() + 'static) -> Self {
        self.on_close = Some(Rc::new(callback));
        self
    }

    /// The callback [`on_close`](Self::on_close) set, to call from another
    /// (a button keeping track of its menu calls the program's too).
    pub(crate) fn close_callback(&self) -> Option<Rc<dyn Fn()>> {
        self.on_close.clone()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The action at `index`, unless it is a separator.
    pub fn action_at(&self, index: usize) -> Option<&Action> {
        match self.items.get(index)? {
            MenuItem::Action(action) => Some(action),
            MenuItem::Separator => None,
        }
    }

    /// The menu as it shows: without hidden actions
    /// ([`Action::set_visible`]), nor the separators that leaves first,
    /// last or next to another.
    pub fn shown(&self) -> PopupMenu {
        let mut items: Vec<MenuItem> = Vec::new();
        let mut highlighted = None;
        for (index, item) in self.items.iter().enumerate() {
            let skip = match item {
                MenuItem::Action(action) => !action.is_visible(),
                // First, or after another.
                MenuItem::Separator => {
                    matches!(items.last(), None | Some(MenuItem::Separator))
                }
            };
            if !skip {
                if self.highlighted == Some(index) {
                    highlighted = Some(items.len());
                }
                items.push(item.clone());
            }
        }
        if matches!(items.last(), Some(MenuItem::Separator)) {
            items.pop();
        }
        PopupMenu {
            items,
            highlighted,
            ..self.clone()
        }
    }

    /// Whether the item at `index` can be triggered: an enabled action.
    pub fn is_enabled(&self, index: usize) -> bool {
        self.action_at(index).is_some_and(Action::is_enabled)
    }
}

/// A menu the host is to show: where, and which one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Popup {
    /// The point it opens at, in the window: its top left corner goes
    /// there, unless the screen's edge is in the way.
    pub at: Point,
    /// Tells menus apart: a new menu has a new serial, even at the same
    /// point, so the host opens a new window for it.
    pub serial: u64,
}

/// The menu showing, kept by the [`Ui`](crate::Ui).
pub(crate) struct MenuState {
    pub menu: PopupMenu,
    pub widget: Option<crate::WidgetHandle>,
    pub popup: Popup,
    pub highlighted: Option<usize>,
}

impl Drop for MenuState {
    /// However the menu closes.
    fn drop(&mut self) {
        if let Some(callback) = &self.menu.on_close {
            callback();
        }
    }
}

impl MenuState {
    /// The enabled item after (`forward`) or before the highlighted one,
    /// around the ends; the first or last without a highlight.
    pub fn step(&self, forward: bool) -> Option<usize> {
        let count = self.menu.items().len();
        if count == 0 {
            return None;
        }
        let start = match self.highlighted {
            Some(index) => index,
            None if forward => count - 1,
            None => 0,
        };
        (1..=count)
            .map(|step| {
                if forward {
                    (start + step) % count
                } else {
                    (start + count - step % count) % count
                }
            })
            .find(|index| self.menu.is_enabled(*index))
    }

    /// The first (`first`) or last enabled item.
    pub fn end(&self, first: bool) -> Option<usize> {
        let count = self.menu.items().len();
        let mut indices: Box<dyn Iterator<Item = usize>> = if first {
            Box::new(0..count)
        } else {
            Box::new((0..count).rev())
        };
        indices.find(|index| self.menu.is_enabled(*index))
    }

    /// The enabled item `letter` is the mnemonic of.
    pub fn mnemonic(&self, letter: char) -> Option<usize> {
        let letter: String = letter.to_lowercase().collect();
        (0..self.menu.items().len()).find(|index| {
            self.menu.is_enabled(*index)
                && self.menu.action_at(*index).is_some_and(|action| {
                    action
                        .mnemonic()
                        .is_some_and(|own| own.to_lowercase().collect::<String>() == letter)
                })
        })
    }
}

/// Where a menu of `size` opening at `at` goes on `screen` (all in the
/// same coordinates): its top left at the point, or flipped to the left
/// of it and above it where the screen ends, then kept on the screen. For
/// hosts that place menus themselves (X11).
pub fn place(at: Point, size: Size, screen: Rect) -> Point {
    let x = if at.x + size.width > screen.right() {
        at.x - size.width
    } else {
        at.x
    };
    let y = if at.y + size.height > screen.bottom() {
        at.y - size.height
    } else {
        at.y
    };
    Point::new(
        x.min(screen.right() - size.width).max(screen.x),
        y.min(screen.bottom() - size.height).max(screen.y),
    )
}
