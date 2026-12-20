// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Actions: things the program or a widget can do, described for the
//! user: a title, a tooltip and keyboard shortcuts.
//!
//! An action has a callback ([`Action::on_trigger`]), called when the
//! action is triggered: from a menu (which calls [`Action::trigger`],
//! [`Ui::trigger_action`](crate::Ui::trigger_action) or
//! [`WidgetHandle::trigger_action`](crate::WidgetHandle::trigger_action)),
//! by one of its shortcuts, or by its title's mnemonic: in `"&Copy"` the
//! `&` marks `C` (`"&&"` is a plain `&`). In a menu showing the action, C
//! triggers it; a program's action Alt+C triggers in the whole window.
//! A widget's mnemonics work only in menus, so they do not take Alt and
//! a letter away from the program's menus.
//!
//! Actions come from three places:
//! - Widgets: [`Widget::actions`](crate::Widget::actions) lists a
//!   widget's own, such as a text field's Cut, Copy, Paste, Delete, Select
//!   All and moves; their callbacks get the widget in the [`ActionCtx`]. Their
//!   shortcuts work while the widget or one inside it has the focus.
//! - The program, on any widget:
//!   [`WidgetHandle::add_action`](crate::WidgetHandle::add_action). They
//!   work as the widget's own, and come before them: one can take a
//!   shortcut over from the widget.
//! - The program, on the window: [`Ui::add_action`](crate::Ui::add_action).
//!   Their shortcuts work anywhere in the window. The `Ui` starts with
//!   two: Focus Next (Tab) and Focus Previous (Shift+Tab).
//!
//! A key press first goes to the actions: those of the focused widget
//! (added, then its own), then of its parents, then the window's; the
//! first enabled action it is a shortcut of runs. Then the window's
//! mnemonics (Alt and a letter). A key no action takes goes to the
//! focused widget as usual. Disabled actions take no keys, so Delete
//! deletes the selection through the Delete action, and without a
//! selection the character after the cursor, as an ordinary key.

use std::{cell::RefCell, fmt, rc::Rc};

use crate::{
    EventCtx, Key, KeyPlatform, Modifiers, Ui, Widget, WidgetHandle,
    keybindings::{EditAction, TextKeyBindings},
};

/// A key with its modifiers, such as Ctrl+C.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub modifiers: Modifiers,
    pub key: Key,
}

impl Shortcut {
    pub const fn new(modifiers: Modifiers, key: Key) -> Self {
        Self { modifiers, key }
    }

    /// Reads a shortcut such as `"Ctrl+Shift+Z"`, `"Shift+Insert"`,
    /// `"Cmd+C"` or `"Delete"`. Modifiers: Ctrl (Control), Shift, Alt
    /// (Option), Meta (Super, Cmd, Action). Case does not matter. `None`
    /// for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let mut modifiers = Modifiers::NONE;
        let mut key = None;
        let parts: Vec<&str> = text.split('+').map(str::trim).collect();
        // "Ctrl++": the key is the plus sign.
        let parts: Vec<&str> = if text.ends_with("++") {
            let mut parts = parts[..parts.len() - 2].to_vec();
            parts.push("+");
            parts
        } else {
            parts
        };
        let last = parts.len().checked_sub(1)?;
        for (index, part) in parts.iter().enumerate() {
            let lower = part.to_ascii_lowercase();
            if index < last {
                match lower.as_str() {
                    "ctrl" | "control" => modifiers.ctrl = true,
                    "shift" => modifiers.shift = true,
                    "alt" | "option" => modifiers.alt = true,
                    "meta" | "super" | "cmd" | "command" => modifiers.meta = true,
                    _ => return None,
                }
            } else {
                key = parse_key(part);
            }
        }
        Some(Self::new(modifiers, key?))
    }

    /// Whether pressing `key` with `modifiers` is this shortcut. Modifiers
    /// must match exactly; letters match in either case (with Shift held,
    /// the key may come as a capital).
    pub fn matches(&self, key: Key, modifiers: Modifiers) -> bool {
        if modifiers != self.modifiers {
            return false;
        }
        match (self.key, key) {
            (Key::Character(own), Key::Character(pressed)) => {
                own.to_lowercase().eq(pressed.to_lowercase())
            }
            (own, pressed) => own == pressed,
        }
    }

    /// The shortcut as `platform` writes it: `Ctrl+Shift+Z` on Windows and
    /// Linux, `⇧⌘Z` on macOS.
    pub fn text(&self, platform: KeyPlatform) -> String {
        let key = key_name(self.key, platform);
        let m = self.modifiers;
        if platform == KeyPlatform::MacOS {
            let mut text = String::new();
            for (held, symbol) in [(m.ctrl, '⌃'), (m.alt, '⌥'), (m.shift, '⇧'), (m.meta, '⌘')]
            {
                if held {
                    text.push(symbol);
                }
            }
            return text + &key;
        }
        let mut parts = Vec::new();
        for (held, name) in [
            (m.ctrl, "Ctrl"),
            (m.alt, "Alt"),
            (m.shift, "Shift"),
            (m.meta, "Meta"),
        ] {
            if held {
                parts.push(name.to_string());
            }
        }
        parts.push(key);
        parts.join("+")
    }
}

/// Written as the program's platform writes it.
impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text(KeyPlatform::native()))
    }
}

fn parse_key(name: &str) -> Option<Key> {
    let lower = name.to_ascii_lowercase();
    let key = match lower.as_str() {
        "enter" | "return" => Key::Enter,
        "space" => Key::Space,
        "tab" => Key::Tab,
        "escape" | "esc" => Key::Escape,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "insert" | "ins" => Key::Insert,
        "left" => Key::Left,
        "right" => Key::Right,
        "up" => Key::Up,
        "down" => Key::Down,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" | "pgup" => Key::PageUp,
        "pagedown" | "pgdn" => Key::PageDown,
        // F1 to F20; a lone "f" is the letter.
        _ if lower.len() > 1 && lower.starts_with('f') => {
            let number: u8 = lower[1..].parse().ok()?;
            Key::function(number)?
        }
        _ => {
            let mut chars = name.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else {
                return None;
            };
            Key::Character(c.to_lowercase().next().unwrap_or(c))
        }
    };
    Some(key)
}

fn key_name(key: Key, platform: KeyPlatform) -> String {
    let mac = platform == KeyPlatform::MacOS;
    let name = match key {
        Key::Enter => {
            if mac {
                "↩"
            } else {
                "Enter"
            }
        }
        Key::Space => "Space",
        Key::Tab => {
            if mac {
                "⇥"
            } else {
                "Tab"
            }
        }
        Key::Escape => {
            if mac {
                "⎋"
            } else {
                "Esc"
            }
        }
        Key::Backspace => {
            if mac {
                "⌫"
            } else {
                "Backspace"
            }
        }
        Key::Delete => {
            if mac {
                "⌦"
            } else {
                "Del"
            }
        }
        Key::Insert => "Ins",
        Key::Left => "←",
        Key::Right => "→",
        Key::Up => "↑",
        Key::Down => "↓",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "PgUp",
        Key::PageDown => "PgDown",
        Key::Character(c) => return c.to_uppercase().collect(),
        Key::Other => "?",
        function => match function.function_number() {
            Some(number) => return format!("F{number}"),
            None => "?",
        },
    };
    name.to_string()
}

/// What an action's callback gets: the `Ui`, the widget the action
/// belongs to (none for the window's), and a checkable action's state.
pub struct ActionCtx<'a> {
    pub ui: &'a Ui,
    pub widget: Option<WidgetHandle>,
    /// A checkable action's state, already toggled by this trigger;
    /// `None` for an action that is not checkable.
    pub checked: Option<bool>,
}

impl ActionCtx<'_> {
    /// Runs `f` with the action's widget, as a `W` (or the `W` it wraps,
    /// [`WidgetWrapper`](crate::WidgetWrapper)), and a context for it
    /// (to redraw it, or tell of changes). `None` without a widget, or when
    /// it is not a `W`.
    pub fn with_widget<W: Widget, R>(
        &self,
        f: impl FnOnce(&mut W, &mut EventCtx) -> R,
    ) -> Option<R> {
        let id = self.widget.as_ref()?.id();
        self.ui
            .with_widget(id, |widget, ctx| {
                widget.find_mut::<W>().map(|widget| f(widget, ctx))
            })
            .flatten()
    }
}

type Callback = Rc<RefCell<dyn FnMut(&ActionCtx)>>;
type Alive = Rc<dyn Fn() -> bool>;

/// Something a callback lives only as long as
/// ([`Action::connect_with_owner`]): once the owner is gone, the callback
/// is forgotten. An [`Rc`] is gone when its last clone is dropped; a widget
/// ([`WidgetHandle`], [`TypedWidgetHandle`](crate::TypedWidgetHandle)) when
/// it is removed from the tree.
pub trait ActionOwner {
    /// A check that the owner is still there. It must not keep the owner
    /// alive.
    fn alive(&self) -> Rc<dyn Fn() -> bool>;
}

impl<T: ?Sized + 'static> ActionOwner for Rc<T> {
    fn alive(&self) -> Rc<dyn Fn() -> bool> {
        let weak = Rc::downgrade(self);
        Rc::new(move || weak.strong_count() > 0)
    }
}

/// Names a callback connected to an action, to disconnect it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CallbackId(u64);

struct Slot {
    id: u64,
    /// `None`: lives as long as the action.
    alive: Option<Alive>,
    callback: Callback,
}

impl Slot {
    fn is_alive(&self) -> bool {
        self.alive.as_ref().is_none_or(|alive| alive())
    }
}

struct State {
    title: String,
    tooltip: Option<String>,
    /// The icon's name in the icon theme (`icons::actions`), or any name.
    icon: Option<String>,
    shortcuts: Vec<Shortcut>,
    enabled: bool,
    /// `None`: not checkable; else whether it is checked.
    checked: Option<bool>,
    visible: bool,
    callbacks: Vec<Slot>,
    next_callback: u64,
    /// How many times it was triggered ([`Action::trigger_count`]).
    triggers: u64,
}

/// Something the program or a widget can do; see [the module](self).
///
/// An action is shared: its clones are the same action, so a widget can
/// keep its own, a menu show it, and the program connect callbacks to it,
/// all seeing the same title, shortcuts and enabled state.
#[derive(Clone)]
pub struct Action {
    id: String,
    state: Rc<RefCell<State>>,
}

impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.state.borrow();
        f.debug_struct("Action")
            .field("id", &self.id)
            .field("title", &state.title)
            .field("tooltip", &state.tooltip)
            .field("shortcuts", &state.shortcuts)
            .field("enabled", &state.enabled)
            .field("checked", &state.checked)
            .field("visible", &state.visible)
            .field("callbacks", &state.callbacks.len())
            .finish()
    }
}

impl Action {
    /// An action shown as `title`, where `&` marks the mnemonic (`"&Copy"`),
    /// named `id` (such as `"edit.copy"`); enabled, without shortcuts or
    /// callbacks.
    pub fn new(title: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            state: Rc::new(RefCell::new(State {
                title: title.into(),
                tooltip: None,
                shortcuts: Vec::new(),
                enabled: true,
                checked: None,
                visible: true,
                callbacks: Vec::new(),
                next_callback: 1,
                triggers: 0,
                icon: None,
            })),
        }
    }

    /// An action shown as `title`, with no id the program chose: it gets the
    /// next of a running count, `"action.1"`, `"action.2"` and so on, so it
    /// is unique in the program. Use [`new`](Self::new) when the program
    /// looks the action up by its id.
    pub fn unnamed(title: impl Into<String>) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self::new(title, format!("action.{number}"))
    }

    /// Adds a callback, called when the action is triggered.
    pub fn on_trigger(self, callback: impl FnMut(&ActionCtx) + 'static) -> Self {
        self.connect(callback);
        self
    }

    /// Adds a callback, called when the action is triggered, after those
    /// added before it. It stays until disconnected, or the action is gone.
    pub fn connect(&self, callback: impl FnMut(&ActionCtx) + 'static) -> CallbackId {
        self.add_callback(None, Rc::new(RefCell::new(callback)))
    }

    /// Adds a callback that lives only as long as `owner`: once the owner
    /// is gone, it is forgotten.
    pub fn connect_with_owner(
        &self,
        owner: &impl ActionOwner,
        callback: impl FnMut(&ActionCtx) + 'static,
    ) -> CallbackId {
        self.add_callback(Some(owner.alive()), Rc::new(RefCell::new(callback)))
    }

    fn add_callback(&self, alive: Option<Alive>, callback: Callback) -> CallbackId {
        let mut state = self.state.borrow_mut();
        let id = state.next_callback;
        state.next_callback += 1;
        state.callbacks.push(Slot {
            id,
            alive,
            callback,
        });
        CallbackId(id)
    }

    /// Removes a callback. Returns whether it was there.
    pub fn disconnect(&self, id: CallbackId) -> bool {
        let mut state = self.state.borrow_mut();
        let before = state.callbacks.len();
        state.callbacks.retain(|slot| slot.id != id.0);
        state.callbacks.len() != before
    }

    /// How many times the action was triggered while enabled, from
    /// anywhere: a widget showing it can tell it ran since it last looked
    /// (a [`Button`](crate::Button) shows a click).
    pub fn trigger_count(&self) -> u64 {
        self.state.borrow().triggers
    }

    /// How many callbacks the action has, not counting those whose owner is
    /// gone.
    pub fn callback_count(&self) -> usize {
        let mut state = self.state.borrow_mut();
        state.callbacks.retain(Slot::is_alive);
        state.callbacks.len()
    }

    /// Triggers the action: toggles it if it is checkable, then calls its
    /// callbacks, in the order they were added, with `widget` (the one the
    /// action belongs to, if any) and the new state.
    /// Callbacks whose owner is gone are forgotten, and one already running
    /// (the action triggered from its own callback) is skipped. Returns
    /// whether any was called; none is when the action is disabled.
    ///
    /// The window is redrawn: a button bound to the action shows a click
    /// ([`trigger_count`](Self::trigger_count)).
    pub fn trigger(&self, ui: &Ui, widget: Option<WidgetHandle>) -> bool {
        // A copy: callbacks may add and remove callbacks.
        let callbacks: Vec<(Option<Alive>, Callback)> = {
            let mut state = self.state.borrow_mut();
            if !state.enabled {
                return false;
            }
            state.triggers += 1;
            if let Some(checked) = &mut state.checked {
                *checked = !*checked;
            }
            state.callbacks.retain(Slot::is_alive);
            state
                .callbacks
                .iter()
                .map(|slot| (slot.alive.clone(), slot.callback.clone()))
                .collect()
        };
        ui.invalidate();
        let checked = self.state.borrow().checked;
        let ctx = ActionCtx {
            ui,
            widget,
            checked,
        };
        let mut called = false;
        for (alive, callback) in callbacks {
            // The owner may have gone in an earlier callback.
            if alive.is_some_and(|alive| !alive()) {
                continue;
            }
            if let Ok(mut callback) = callback.try_borrow_mut() {
                callback(&ctx);
                called = true;
            }
        }
        called
    }

    /// Sets the tooltip, for where the action shows (a toolbar button).
    pub fn tooltip(self, tooltip: impl Into<String>) -> Self {
        self.set_tooltip(tooltip);
        self
    }

    pub fn set_tooltip(&self, tooltip: impl Into<String>) {
        self.state.borrow_mut().tooltip = Some(tooltip.into());
    }

    /// Names the action's icon, in the icon theme: a name from
    /// [`icons`](crate::icons), or any other.
    pub fn icon(self, name: impl Into<String>) -> Self {
        self.set_icon(name);
        self
    }

    pub fn set_icon(&self, name: impl Into<String>) {
        self.state.borrow_mut().icon = Some(name.into());
    }

    /// The icon's name, as given.
    pub fn icon_name(&self) -> Option<String> {
        self.state.borrow().icon.clone()
    }

    /// Adds a shortcut. The first is the one menus show.
    pub fn shortcut(self, shortcut: Shortcut) -> Self {
        self.state.borrow_mut().shortcuts.push(shortcut);
        self
    }

    /// Adds shortcuts.
    pub fn shortcuts(self, shortcuts: impl IntoIterator<Item = Shortcut>) -> Self {
        self.state.borrow_mut().shortcuts.extend(shortcuts);
        self
    }

    /// Replaces the shortcuts.
    pub fn set_shortcuts(&self, shortcuts: impl IntoIterator<Item = Shortcut>) {
        self.state.borrow_mut().shortcuts = shortcuts.into_iter().collect();
    }

    pub fn enabled(self, enabled: bool) -> Self {
        self.set_enabled(enabled);
        self
    }

    /// Enables or disables the action, for all who share it.
    pub fn set_enabled(&self, enabled: bool) {
        self.state.borrow_mut().enabled = enabled;
    }

    /// Makes the action checkable (a toggle: Word Wrap, Show Toolbar),
    /// unchecked: each trigger flips it, then calls the callbacks with the
    /// new state ([`ActionCtx::checked`]). Menus show it checked or not.
    pub fn checkable(self) -> Self {
        self.set_checkable(true);
        self
    }

    /// Makes the action checkable, unchecked, or not checkable.
    pub fn set_checkable(&self, checkable: bool) {
        let mut state = self.state.borrow_mut();
        state.checked = match (checkable, state.checked) {
            (true, Some(checked)) => Some(checked),
            (true, None) => Some(false),
            (false, _) => None,
        };
    }

    /// Makes the action checkable, checked or not.
    pub fn checked(self, checked: bool) -> Self {
        self.set_checked(checked);
        self
    }

    /// Checks or unchecks the action, making it checkable, for all who
    /// share it. Calls no callbacks: it is the program saying how things
    /// are, not the user changing them.
    pub fn set_checked(&self, checked: bool) {
        self.state.borrow_mut().checked = Some(checked);
    }

    pub fn is_checkable(&self) -> bool {
        self.state.borrow().checked.is_some()
    }

    /// Whether the action is checked; false when it is not checkable.
    pub fn is_checked(&self) -> bool {
        self.state.borrow().checked == Some(true)
    }

    pub fn visible(self, visible: bool) -> Self {
        self.set_visible(visible);
        self
    }

    /// Shows or hides the action, for all who share it: menus leave a
    /// hidden action out, and its shortcuts and mnemonic take no keys (as
    /// Qt's). [`trigger`](Self::trigger) still runs it while enabled.
    pub fn set_visible(&self, visible: bool) {
        self.state.borrow_mut().visible = visible;
    }

    pub fn is_visible(&self) -> bool {
        self.state.borrow().visible
    }

    pub fn set_title(&self, title: impl Into<String>) {
        self.state.borrow_mut().title = title.into();
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Whether `other` is this action (a clone of it), not merely one with
    /// the same id.
    pub fn same(&self, other: &Action) -> bool {
        Rc::ptr_eq(&self.state, &other.state)
    }

    /// The title as given, with its `&` mnemonic marker.
    pub fn title(&self) -> String {
        self.state.borrow().title.clone()
    }

    /// The title as shown: without the mnemonic marker.
    pub fn label(&self) -> String {
        parse_mnemonic(&self.state.borrow().title).0
    }

    /// The mnemonic, in lower case: it triggers the action in a menu, and
    /// with Alt a program's action in the window.
    pub fn mnemonic(&self) -> Option<char> {
        parse_mnemonic(&self.state.borrow().title).1.map(|(_, c)| c)
    }

    /// Where in [`label`](Self::label) (in bytes) the mnemonic is, to
    /// underline it.
    pub fn mnemonic_index(&self) -> Option<usize> {
        parse_mnemonic(&self.state.borrow().title)
            .1
            .map(|(index, _)| index)
    }

    /// The tooltip as given.
    pub fn tooltip_text(&self) -> Option<String> {
        self.state.borrow().tooltip.clone()
    }

    /// What a tooltip for the action shows: the tooltip, or else the
    /// label, with the first shortcut, as in `Copy (Ctrl+C)`.
    pub fn display_tooltip(&self, platform: KeyPlatform) -> String {
        let text = self.tooltip_text().unwrap_or_else(|| self.label());
        match self.state.borrow().shortcuts.first() {
            Some(shortcut) => format!("{text} ({})", shortcut.text(platform)),
            None => text,
        }
    }

    pub fn shortcut_list(&self) -> Vec<Shortcut> {
        self.state.borrow().shortcuts.clone()
    }

    pub fn is_enabled(&self) -> bool {
        self.state.borrow().enabled
    }

    /// Whether pressing `key` with `modifiers` is one of its shortcuts.
    pub fn matches_shortcut(&self, key: Key, modifiers: Modifiers) -> bool {
        self.state
            .borrow()
            .shortcuts
            .iter()
            .any(|shortcut| shortcut.matches(key, modifiers))
    }

    /// Whether pressing `key` with `modifiers` is Alt and its mnemonic.
    pub fn matches_mnemonic(&self, key: Key, modifiers: Modifiers) -> bool {
        let Key::Character(pressed) = key else {
            return false;
        };
        modifiers == Modifiers::ALT
            && self
                .mnemonic()
                .is_some_and(|own| pressed.to_lowercase().eq(own.to_lowercase()))
    }
}

/// Splits a title into the text shown and its mnemonic: where it is in that
/// text (in bytes) and the character, in lower case. `&` marks the
/// mnemonic, the first one counts, and `&&` is a plain `&`.
pub fn parse_mnemonic(title: &str) -> (String, Option<(usize, char)>) {
    let mut text = String::with_capacity(title.len());
    let mut mnemonic = None;
    let mut chars = title.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '&' {
            text.push(c);
            continue;
        }
        match chars.next() {
            Some('&') => text.push('&'),
            Some(next) => {
                if mnemonic.is_none() {
                    let lower = next.to_lowercase().next().unwrap_or(next);
                    mnemonic = Some((text.len(), lower));
                }
                text.push(next);
            }
            None => {}
        }
    }
    (text, mnemonic)
}

/// The usual actions, with each platform's shortcuts: editing, moving the
/// cursor in text, and moving the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandardAction {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
    /// Shows a password field's text: a toggle when its reveal is sticky,
    /// else a peek of a moment ([`Input::reveal_peek`](crate::Input::reveal_peek)).
    ShowPassword,
    /// Moves the cursor to the start of the word before it.
    MovePreviousWord,
    /// Moves the cursor past the next word.
    MoveNextWord,
    /// Moves the cursor to the start of the line.
    MoveLineStart,
    /// Moves the cursor to the end of the line.
    MoveLineEnd,
    /// Moves the focus to the next widget.
    FocusNext,
    /// Moves the focus to the previous widget.
    FocusPrevious,
}

impl StandardAction {
    pub const UNDO: &'static str = "edit.undo";
    pub const REDO: &'static str = "edit.redo";
    pub const CUT: &'static str = "edit.cut";
    pub const COPY: &'static str = "edit.copy";
    pub const PASTE: &'static str = "edit.paste";
    pub const DELETE: &'static str = "edit.delete";
    pub const SELECT_ALL: &'static str = "edit.select-all";
    pub const SHOW_PASSWORD: &'static str = "text.show-password";
    pub const MOVE_PREVIOUS_WORD: &'static str = "edit.move-previous-word";
    pub const MOVE_NEXT_WORD: &'static str = "edit.move-next-word";
    pub const MOVE_LINE_START: &'static str = "edit.move-line-start";
    pub const MOVE_LINE_END: &'static str = "edit.move-line-end";
    pub const FOCUS_NEXT: &'static str = "focus.next";
    pub const FOCUS_PREVIOUS: &'static str = "focus.previous";

    pub fn id(self) -> &'static str {
        match self {
            Self::Undo => Self::UNDO,
            Self::Redo => Self::REDO,
            Self::Cut => Self::CUT,
            Self::Copy => Self::COPY,
            Self::Paste => Self::PASTE,
            Self::Delete => Self::DELETE,
            Self::SelectAll => Self::SELECT_ALL,
            Self::ShowPassword => Self::SHOW_PASSWORD,
            Self::MovePreviousWord => Self::MOVE_PREVIOUS_WORD,
            Self::MoveNextWord => Self::MOVE_NEXT_WORD,
            Self::MoveLineStart => Self::MOVE_LINE_START,
            Self::MoveLineEnd => Self::MOVE_LINE_END,
            Self::FocusNext => Self::FOCUS_NEXT,
            Self::FocusPrevious => Self::FOCUS_PREVIOUS,
        }
    }

    /// All of them, in the order a menu lists them.
    pub const ALL: [Self; 14] = [
        Self::Undo,
        Self::Redo,
        Self::Cut,
        Self::Copy,
        Self::Paste,
        Self::Delete,
        Self::SelectAll,
        Self::ShowPassword,
        Self::MovePreviousWord,
        Self::MoveNextWord,
        Self::MoveLineStart,
        Self::MoveLineEnd,
        Self::FocusNext,
        Self::FocusPrevious,
    ];

    /// The standard action with id `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|standard| standard.id() == id)
    }

    /// The key binding doing the same: its keys are the action's shortcuts
    /// ([`StandardAction::shortcuts`]).
    pub fn edit_action(self) -> Option<EditAction> {
        match self {
            Self::Undo => Some(EditAction::Undo),
            Self::Redo => Some(EditAction::Redo),
            Self::SelectAll => Some(EditAction::SelectAll),
            Self::MovePreviousWord => Some(EditAction::MoveWordLeft),
            Self::MoveNextWord => Some(EditAction::MoveWordRight),
            Self::MoveLineStart => Some(EditAction::MoveLineStart),
            Self::MoveLineEnd => Some(EditAction::MoveLineEnd),
            _ => None,
        }
    }

    /// The shortcuts the action has with `bindings`: the keys bound to its
    /// [`edit_action`](Self::edit_action), else those of the bindings'
    /// platform.
    pub fn shortcuts(self, bindings: &TextKeyBindings) -> Vec<Shortcut> {
        match self.edit_action() {
            Some(edit) => bindings.shortcuts_for(edit),
            None => self.action(bindings.platform()).shortcut_list(),
        }
    }

    /// The action, with `platform`'s shortcuts:
    /// - Cut: Ctrl+X and Shift+Delete; ⌘X on macOS.
    /// - Copy: Ctrl+C and Ctrl+Insert; ⌘C on macOS.
    /// - Paste: Ctrl+V and Shift+Insert; ⌘V on macOS.
    /// - Delete: Delete.
    /// - Undo, Redo, Select All and the moves: the keys of `platform`'s
    ///   [`TextKeyBindings`]: Ctrl+Z; Ctrl+Y and Ctrl+Shift+Z; Ctrl+A,
    ///   Ctrl+Left, Ctrl+Right, Home, End. On macOS ⌘Z; ⇧⌘Z; ⌘A, ⌥←, ⌥→,
    ///   Home and ⌘← and ⌃A, End and ⌘→ and ⌃E.
    /// - Focus Next: Tab. Focus Previous: Shift+Tab.
    ///
    /// Without a callback: who uses it sets one.
    pub fn action(self, platform: KeyPlatform) -> Action {
        let mac = platform == KeyPlatform::MacOS;
        let primary = if mac {
            Modifiers::META
        } else {
            Modifiers::CTRL
        };
        let letter = |c| Shortcut::new(primary, Key::Character(c));
        let (title, tooltip, shortcuts) = match self {
            Self::Cut => (
                "Cu&t",
                "Move the selection to the clipboard",
                vec![letter('x'), Shortcut::new(Modifiers::SHIFT, Key::Delete)],
            ),
            Self::Copy => (
                "&Copy",
                "Copy the selection to the clipboard",
                vec![letter('c'), Shortcut::new(Modifiers::CTRL, Key::Insert)],
            ),
            Self::Paste => (
                "&Paste",
                "Insert the clipboard's text",
                vec![letter('v'), Shortcut::new(Modifiers::SHIFT, Key::Insert)],
            ),
            Self::Delete => (
                "&Delete",
                "Delete the selection",
                vec![Shortcut::new(Modifiers::NONE, Key::Delete)],
            ),
            Self::Undo => ("&Undo", "Undo the last edit", vec![]),
            Self::Redo => ("&Redo", "Redo the edit undone last", vec![]),
            Self::SelectAll => ("Select &All", "Select all the text", vec![]),
            Self::ShowPassword => ("&Show Password", "Show the password", vec![]),
            Self::MovePreviousWord => ("Pre&vious Word", "Move to the previous word", vec![]),
            Self::MoveNextWord => ("Next &Word", "Move to the next word", vec![]),
            Self::MoveLineStart => ("&Start of Line", "Move to the start of the line", vec![]),
            Self::MoveLineEnd => ("&End of Line", "Move to the end of the line", vec![]),
            // No mnemonics: the window has these, and a window's action
            // takes Alt and its letter in the whole window (Alt+N, Alt+P),
            // away from the program's widgets. Tab and Shift+Tab it is.
            Self::FocusNext => (
                "Focus Next",
                "Move the focus to the next widget",
                vec![Shortcut::new(Modifiers::NONE, Key::Tab)],
            ),
            Self::FocusPrevious => (
                "Focus Previous",
                "Move the focus to the previous widget",
                vec![Shortcut::new(Modifiers::SHIFT, Key::Tab)],
            ),
        };
        // macOS keyboards have no Insert key, and Shift+Delete is not cut.
        let shortcuts = shortcuts
            .into_iter()
            .enumerate()
            .filter(|(index, _)| !mac || *index == 0)
            .map(|(_, shortcut)| shortcut);
        let action = Action::new(title, self.id())
            .tooltip(tooltip)
            .shortcuts(shortcuts);
        match self.edit_action() {
            Some(edit) => {
                action.shortcuts(TextKeyBindings::for_platform(platform).shortcuts_for(edit))
            }
            None => action,
        }
    }
}
