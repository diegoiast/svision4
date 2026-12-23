// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::Point;

/// Mouse buttons understood by the widget layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    /// The mouse's side button that goes back (often the thumb's).
    Back,
    /// The mouse's side button that goes forward.
    Forward,
    Other,
}

/// Keyboard keys understood by the widget layer.
///
/// Function keys go from F1 to F20; one that does not exist is a compile
/// error:
///
/// ```compile_fail
/// use svision_core::Key;
///
/// let key = Key::F21;
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    Space,
    Tab,
    Escape,
    Backspace,
    Delete,
    Insert,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    // Function keys, F1 to F20: one variant each, so a key that does not
    // exist (F21) does not compile.
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    F13,
    F14,
    F15,
    F16,
    F17,
    F18,
    F19,
    F20,
    Character(char),
    Other,
}

impl Key {
    /// The function keys, F1 to F20, in order.
    pub const FUNCTION_KEYS: [Key; 20] = [
        Self::F1,
        Self::F2,
        Self::F3,
        Self::F4,
        Self::F5,
        Self::F6,
        Self::F7,
        Self::F8,
        Self::F9,
        Self::F10,
        Self::F11,
        Self::F12,
        Self::F13,
        Self::F14,
        Self::F15,
        Self::F16,
        Self::F17,
        Self::F18,
        Self::F19,
        Self::F20,
    ];

    /// The function key `number` (1 to 20), from a number read at run time
    /// (`Key::function(4)`: F4); `None` for any other number. In code,
    /// write the key itself: `Key::F4`.
    pub fn function(number: u8) -> Option<Key> {
        let index = usize::from(number).checked_sub(1)?;
        Self::FUNCTION_KEYS.get(index).copied()
    }

    /// The number of a function key (F4: 4); `None` for any other key.
    pub fn function_number(self) -> Option<u8> {
        let index = Self::FUNCTION_KEYS.iter().position(|key| *key == self)?;
        u8::try_from(index + 1).ok()
    }
}

/// Which Shift key is held, when the platform says (see [`Modifiers`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShiftSide {
    /// Shift is not held, or the platform does not say which one.
    #[default]
    Unspecified,
    Left,
    Right,
}

/// Modifier state at the time of an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Super / Windows / Command.
    pub meta: bool,
    /// Which Shift key is held, for Ctrl+Shift (text direction, as Windows
    /// does: left Shift is left to right, right Shift is right to left).
    pub shift_side: ShiftSide,
}

impl Modifiers {
    pub const NONE: Self = Self {
        shift: false,
        ctrl: false,
        alt: false,
        meta: false,
        shift_side: ShiftSide::Unspecified,
    };
    pub const SHIFT: Self = Self {
        shift: true,
        ..Self::NONE
    };
    pub const CTRL: Self = Self {
        ctrl: true,
        ..Self::NONE
    };
    pub const ALT: Self = Self {
        alt: true,
        ..Self::NONE
    };
    pub const META: Self = Self {
        meta: true,
        ..Self::NONE
    };
}

/// Distance in pixels the pointer must travel with a button held before a
/// press turns into a drag. Keeps a slightly shaky click a click.
pub const DRAG_THRESHOLD: f32 = 5.0;

// FIXME: how would drag, or touch events work?
/// Platform-independent input event.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    CursorMoved {
        position: Point,
    },
    MouseDown {
        position: Point,
        button: MouseButton,
    },
    MouseUp {
        position: Point,
        button: MouseButton,
    },
    CursorLeft,
    MouseWheel {
        position: Point,
        delta_x: f32,
        delta_y: f32,
    },
    KeyDown {
        key: Key,
        modifiers: Modifiers,
    },
    KeyUp {
        key: Key,
        modifiers: Modifiers,
    },
    TextInput(String),
    /// Shift, Ctrl, Alt or Meta went down or up. The [`Ui`](crate::Ui)
    /// keeps the state, so widgets can read it for mouse events
    /// ([`EventCtx::modifiers`](crate::EventCtx::modifiers)).
    ModifiersChanged(Modifiers),
    /// The window became active. Also sent to the focused widget.
    FocusGained,
    /// The window stopped being active. Also sent to the focused widget.
    FocusLost,
    /// Sent to a widget that just lost the keyboard focus (to another
    /// widget, or to none). Not about the window: see
    /// [`FocusLost`](Self::FocusLost).
    FocusOut,
    /// Sent to a widget that just gained the keyboard focus. Not about the
    /// window: see [`FocusGained`](Self::FocusGained).
    FocusIn,
}

impl Event {
    pub fn position(&self) -> Option<Point> {
        match self {
            Event::CursorMoved { position }
            | Event::MouseDown { position, .. }
            | Event::MouseUp { position, .. }
            | Event::MouseWheel { position, .. } => Some(*position),
            _ => None,
        }
    }

    pub fn is_pointer_event(&self) -> bool {
        matches!(
            self,
            Event::CursorMoved { .. }
                | Event::MouseDown { .. }
                | Event::MouseUp { .. }
                | Event::CursorLeft
                | Event::MouseWheel { .. }
        )
    }
}
