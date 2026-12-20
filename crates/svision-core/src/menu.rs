// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Popup menus: a list of [`Action`]s and submenus, shown in a window of
//! its own, such as a text field's context menu on a right click, or a
//! menu bar's menu.
//!
//! A widget (or the program) opens one with
//! [`Ui::open_menu`](crate::Ui::open_menu) (or
//! [`Ui::popup_menu`](crate::Ui::popup_menu), at a point), beside an anchor
//! of the window; the host shows it ([`Ui::popup`](crate::Ui::popup)). While
//! it shows:
//! - The pointer highlights the item under it; releasing a button on an
//!   enabled item triggers it, on a submenu opens it.
//! - Hovering a submenu's row opens it after a short delay.
//! - Up and Down move the highlight over the enabled items, Home and End
//!   to the first and last; the forward and back arrows
//!   ([`LayoutDirection::forward_key`]) open a submenu or go back out of
//!   one; Enter or Space trigger the highlighted item; a letter triggers
//!   the item it is the mnemonic of (`&Copy`: C).
//! - Escape, a press elsewhere in the window, or the window moving or
//!   losing focus close it, with every submenu it opened.
//!
//! Triggering an item closes the menus, then triggers its action, with the
//! widget the menu was opened for in the [`ActionCtx`](crate::ActionCtx).
//! Menus are written in logical terms (after, next, previous): see
//! [`LayoutDirection`].

use std::rc::Rc;

use crate::{Action, LayoutDirection, Point, Rect, Size, Ui, action::parse_mnemonic};

/// A callback the menu runs with the Ui.
type UiCallback = Rc<dyn Fn(&Ui)>;
/// A callback the menu runs with the Ui and the step it takes.
type StepCallback = Rc<dyn Fn(&Ui, Step)>;

/// One line of a [`PopupMenu`].
#[derive(Clone, Debug)]
pub enum MenuItem {
    /// An action: its title, with the mnemonic underlined, and its first
    /// shortcut; greyed out while disabled.
    Action(Action),
    /// A line between groups of items.
    Separator,
    /// A menu inside the menu: opens beside its row.
    Submenu(Submenu),
}

impl MenuItem {
    /// The mnemonic, in lower case: of the action, or of the submenu's title.
    pub fn mnemonic(&self) -> Option<char> {
        match self {
            MenuItem::Action(action) => action.mnemonic(),
            MenuItem::Submenu(submenu) => submenu.mnemonic(),
            MenuItem::Separator => None,
        }
    }

    /// Whether the item can be chosen: an enabled action, or a submenu with
    /// an enabled item.
    pub fn is_enabled(&self) -> bool {
        match self {
            MenuItem::Action(action) => action.is_enabled(),
            MenuItem::Submenu(submenu) => submenu.is_enabled(),
            MenuItem::Separator => false,
        }
    }
}

/// A menu inside a menu: a title, and the menu it opens.
#[derive(Clone, Debug)]
pub struct Submenu {
    title: String,
    menu: PopupMenu,
}

impl Submenu {
    /// A submenu titled `title`, with `&` marking its mnemonic.
    pub fn new(title: impl Into<String>, menu: PopupMenu) -> Self {
        Self {
            title: title.into(),
            menu,
        }
    }

    /// The title as given, with its `&` mnemonic marker.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The title as shown: without the mnemonic marker.
    pub fn label(&self) -> String {
        parse_mnemonic(&self.title).0
    }

    /// Where in [`label`](Self::label) (in bytes) the mnemonic is.
    pub fn mnemonic_index(&self) -> Option<usize> {
        parse_mnemonic(&self.title).1.map(|(index, _)| index)
    }

    /// The mnemonic, in lower case.
    pub fn mnemonic(&self) -> Option<char> {
        parse_mnemonic(&self.title).1.map(|(_, c)| c)
    }

    /// The menu it opens.
    pub fn menu(&self) -> &PopupMenu {
        &self.menu
    }

    /// Whether it can open: some item in it can be chosen.
    pub fn is_enabled(&self) -> bool {
        self.menu.has_enabled()
    }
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

/// Which way a [`Step`] moves: to the previous or the next menu of a menu
/// bar, in logical order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Previous,
    Next,
}

/// A list of actions, submenus and separators, shown as a popup menu.
///
/// ```
/// use svision_core::prelude::*;
///
/// let save = Action::new("&Save", "file.save");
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
    on_step: Option<StepCallback>,
    on_escape: Option<UiCallback>,
    on_leave: Option<UiCallback>,
    press_through: Option<Rect>,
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

    /// Adds a submenu titled `title`, opening `menu`.
    pub fn submenu(mut self, title: impl Into<String>, menu: PopupMenu) -> Self {
        self.add_submenu(title, menu);
        self
    }

    pub fn add_action(&mut self, action: Action) {
        self.items.push(MenuItem::Action(action));
    }

    pub fn add_separator(&mut self) {
        self.items.push(MenuItem::Separator);
    }

    pub fn add_submenu(&mut self, title: impl Into<String>, menu: PopupMenu) {
        self.items
            .push(MenuItem::Submenu(Submenu::new(title, menu)));
    }

    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    /// The item at `index`.
    pub fn item(&self, index: usize) -> Option<&MenuItem> {
        self.items.get(index)
    }

    /// What the menu is, for the theme; a [`MenuKind::Menu`] by default.
    pub fn kind(mut self, kind: MenuKind) -> Self {
        self.kind = kind;
        self
    }

    /// The narrowest the menu is ([`min_width`](Self::min_width)).
    pub(crate) fn minimum_width(&self) -> f32 {
        self.min_width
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

    /// Calls `callback` when the keys step past the menu's end: Back in it
    /// (not in a submenu), or Forward on an item that opens nothing. A menu
    /// bar moves to its neighbour this way. Called with the Ui free.
    pub fn on_step(mut self, callback: impl Fn(&Ui, Step) + 'static) -> Self {
        self.on_step = Some(Rc::new(callback));
        self
    }

    /// Calls `callback` when Escape closes the menu (the root one). Called
    /// with the Ui free, after the menus closed: a menu bar returns to its
    /// keyboard navigation this way.
    pub fn on_escape(mut self, callback: impl Fn(&Ui) + 'static) -> Self {
        self.on_escape = Some(Rc::new(callback));
        self
    }

    /// Calls `callback` after the menus closed, by any way: an item
    /// triggered, Escape, a press elsewhere, the keys stepping past the
    /// end. Called with the Ui free, unlike [`on_close`](Self::on_close),
    /// which runs as the menu drops: a menu bar gives the focus back this
    /// way.
    pub fn on_leave(mut self, callback: impl Fn(&Ui) + 'static) -> Self {
        self.on_leave = Some(Rc::new(callback));
        self
    }

    pub(crate) fn leave_callback(&self) -> Option<UiCallback> {
        self.on_leave.clone()
    }

    /// Presses inside `rect` (window coordinates) do not close the menu:
    /// they reach the widget under them, which opens, switches or closes
    /// the menu itself. A menu bar's titles are such a rect.
    pub fn press_through(mut self, rect: Rect) -> Self {
        self.press_through = Some(rect);
        self
    }

    /// The callback [`on_close`](Self::on_close) set, to call from another
    /// (a button keeping track of its menu calls the program's too).
    pub(crate) fn close_callback(&self) -> Option<Rc<dyn Fn()>> {
        self.on_close.clone()
    }

    pub(crate) fn step_callback(&self) -> Option<StepCallback> {
        self.on_step.clone()
    }

    pub(crate) fn escape_callback(&self) -> Option<UiCallback> {
        self.on_escape.clone()
    }

    /// The first item that can be chosen.
    pub fn first_enabled(&self) -> Option<usize> {
        (0..self.items.len()).find(|index| self.is_enabled(*index))
    }

    /// The rect presses pass through ([`press_through`](Self::press_through)).
    pub(crate) fn press_through_rect(&self) -> Option<Rect> {
        self.press_through
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The action at `index`, unless it is a separator or a submenu.
    pub fn action_at(&self, index: usize) -> Option<&Action> {
        match self.items.get(index)? {
            MenuItem::Action(action) => Some(action),
            MenuItem::Separator | MenuItem::Submenu(_) => None,
        }
    }

    /// The submenu at `index`, unless it is not one.
    pub fn submenu_at(&self, index: usize) -> Option<&Submenu> {
        match self.items.get(index)? {
            MenuItem::Submenu(submenu) => Some(submenu),
            _ => None,
        }
    }

    /// The menu as it shows: without hidden actions
    /// ([`Action::set_visible`]), without submenus left empty, nor the
    /// separators that leaves first, last or next to another. Submenus are
    /// shown as they are, at any depth.
    pub fn shown(&self) -> PopupMenu {
        let mut items: Vec<MenuItem> = Vec::new();
        let mut highlighted = None;
        for (index, item) in self.items.iter().enumerate() {
            let shown_item = match item {
                MenuItem::Action(action) => action.is_visible().then(|| item.clone()),
                MenuItem::Separator => {
                    // First, or after another: not shown.
                    (!matches!(items.last(), None | Some(MenuItem::Separator)))
                        .then(|| item.clone())
                }
                MenuItem::Submenu(submenu) => {
                    let menu = submenu.menu.shown();
                    (!menu.is_empty())
                        .then(|| MenuItem::Submenu(Submenu::new(submenu.title.clone(), menu)))
                }
            };
            if let Some(shown_item) = shown_item {
                if self.highlighted == Some(index) {
                    highlighted = Some(items.len());
                }
                items.push(shown_item);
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

    /// Whether the item at `index` can be chosen: see [`MenuItem::is_enabled`].
    pub fn is_enabled(&self, index: usize) -> bool {
        self.items.get(index).is_some_and(MenuItem::is_enabled)
    }

    /// Whether some item can be chosen.
    pub fn has_enabled(&self) -> bool {
        (0..self.items.len()).any(|index| self.is_enabled(index))
    }
}

/// Where a menu opens: beside `anchor` (a rect of the window it opens from),
/// on `side` of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub anchor: Rect,
    pub side: PopupSide,
}

impl Placement {
    /// Below `at`, its top left there: a context menu.
    pub fn at(at: Point) -> Self {
        Self {
            anchor: Rect::new(at.x, at.y, 0.0, 0.0),
            side: PopupSide::Below,
        }
    }
}

/// Which side of its anchor a menu opens on; it flips to the other side
/// where the screen ends. Logical: see [`LayoutDirection`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupSide {
    /// Below, start edges lined up: a menu bar's title, a button.
    Below,
    /// After it (right in left-to-right, left in right-to-left), top
    /// edges lined up: a submenu's row.
    After,
}

/// A menu the host is to show: where, and which one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Popup {
    /// The point it opens at, in the window it opens from: its top left
    /// corner goes there, unless the screen's edge is in the way. The
    /// anchor's top left, as [`Placement`] gives it.
    pub at: Point,
    /// Tells menus apart: a new menu has a new serial, even at the same
    /// point, so the host opens a new window for it.
    pub serial: u64,
    /// The rect it opens beside, and the side.
    pub anchor: Rect,
    pub side: PopupSide,
    /// The layout direction it is laid out in.
    pub direction: LayoutDirection,
    /// 0 for the menu opened first, 1 for its submenu, and so on.
    pub level: usize,
}

/// A menu showing, kept by the [`Ui`]. The Ui keeps a stack of them: the
/// menu first, then each submenu it opened.
pub(crate) struct MenuState {
    pub menu: PopupMenu,
    pub widget: Option<crate::WidgetHandle>,
    pub popup: Popup,
    pub highlighted: Option<usize>,
    /// The row of the menu below this one that opened it.
    pub opened_from: Option<usize>,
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
                && self.menu.item(*index).is_some_and(|item| {
                    item.mnemonic()
                        .is_some_and(|own| own.to_lowercase().collect::<String>() == letter)
                })
        })
    }
}

/// Where a menu of `size` opening at `at` goes on `screen` (all in the same
/// coordinates): its top left at the point, or flipped to the left of it
/// and above it where the screen ends, then kept on the screen. For hosts
/// that place menus themselves (X11).
pub fn place(at: Point, size: Size, screen: Rect) -> Point {
    place_beside(
        Rect::new(at.x, at.y, 0.0, 0.0),
        PopupSide::Below,
        LayoutDirection::LeftToRight,
        size,
        screen,
    )
}

/// Where a menu of `size` opening beside `anchor` on `side` goes on
/// `screen` (all in the same coordinates). It prefers the side `side` and
/// `direction` give (a menu opened after its row goes forward of it), and
/// flips to the other side where that does not fit; then it is kept on the
/// screen.
pub fn place_beside(
    anchor: Rect,
    side: PopupSide,
    direction: LayoutDirection,
    size: Size,
    screen: Rect,
) -> Point {
    let rtl = direction.is_rtl();
    let (first_x, second_x) = match side {
        PopupSide::Below if rtl => (anchor.right() - size.width, anchor.x),
        PopupSide::Below => (anchor.x, anchor.right() - size.width),
        PopupSide::After if rtl => (anchor.x - size.width, anchor.right()),
        PopupSide::After => (anchor.right(), anchor.x - size.width),
    };
    let (first_y, second_y) = match side {
        PopupSide::Below => (anchor.bottom(), anchor.y - size.height),
        PopupSide::After => (anchor.y, anchor.bottom() - size.height),
    };
    let fits_x = |x: f32| x >= screen.x && x + size.width <= screen.right();
    let fits_y = |y: f32| y >= screen.y && y + size.height <= screen.bottom();
    let x = if fits_x(first_x) { first_x } else { second_x };
    let y = if fits_y(first_y) { first_y } else { second_y };
    Point::new(
        x.min(screen.right() - size.width).max(screen.x),
        y.min(screen.bottom() - size.height).max(screen.y),
    )
}
