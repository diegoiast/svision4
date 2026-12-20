// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Keyboard bindings for editing text, with presets for each platform.

use crate::{Key, Modifiers};

/// Something a key press does to an edited line of text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditAction {
    MoveLeft,
    MoveRight,
    /// To the start of the word before the cursor.
    MoveWordLeft,
    /// To the next word boundary after the cursor; which one is
    /// [`TextKeyBindings::word_forward_stop`].
    MoveWordRight,
    MoveLineStart,
    MoveLineEnd,
    DeleteBackward,
    DeleteForward,
    DeleteWordBackward,
    DeleteWordForward,
    DeleteToLineStart,
    DeleteToLineEnd,
    SelectAll,
    Undo,
    Redo,
}

impl EditAction {
    /// Whether the action moves the cursor, so Shift extends the selection
    /// with it.
    pub fn moves(self) -> bool {
        matches!(
            self,
            Self::MoveLeft
                | Self::MoveRight
                | Self::MoveWordLeft
                | Self::MoveWordRight
                | Self::MoveLineStart
                | Self::MoveLineEnd
        )
    }

    /// Whether the action deletes text (with a selection: just that).
    pub fn deletes(self) -> bool {
        matches!(
            self,
            Self::DeleteBackward
                | Self::DeleteForward
                | Self::DeleteWordBackward
                | Self::DeleteWordForward
                | Self::DeleteToLineStart
                | Self::DeleteToLineEnd
        )
    }

    /// Whether the action changes the text (refused when read-only).
    pub fn edits(self) -> bool {
        self.deletes() || matches!(self, Self::Undo | Self::Redo)
    }
}

/// Where moving (or deleting) one word forward stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordStop {
    /// At the end of the word (macOS, GTK).
    End,
    /// At the start of the next word (Windows).
    NextStart,
}

/// Whose keyboard conventions a set of bindings follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPlatform {
    Windows,
    MacOS,
    Linux,
}

impl KeyPlatform {
    /// The platform the program was built for. Others count as Linux.
    pub fn native() -> Self {
        if cfg!(target_os = "macos") || cfg!(target_os = "ios") {
            Self::MacOS
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

/// Maps key presses to [`EditAction`]s.
///
/// Start from a platform preset and change what you need:
///
/// ```
/// use svision_core::prelude::*;
///
/// // Windows keys, plus Ctrl+U deleting to the line start.
/// let bindings = TextKeyBindings::for_platform(KeyPlatform::Windows)
///     .bind(Key::Character('u'), Modifiers::CTRL, EditAction::DeleteToLineStart);
/// assert_eq!(
///     bindings.action(Key::Left, Modifiers::CTRL),
///     Some(EditAction::MoveWordLeft)
/// );
/// ```
///
/// Modifiers must match exactly, Shift included (Ctrl+Shift+Z can redo while
/// Ctrl+Z undoes). One exception: with Shift held and no binding for it, a
/// [moving](EditAction::moves) binding without Shift is used, and extends
/// the selection, so Shift+Ctrl+Left selects a word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextKeyBindings {
    bindings: Vec<(Key, Modifiers, EditAction)>,
    word_forward_stop: WordStop,
    platform: KeyPlatform,
}

impl TextKeyBindings {
    /// The bindings: each key, its modifiers, and the action.
    pub(crate) fn bindings(&self) -> &[(Key, Modifiers, EditAction)] {
        &self.bindings
    }

    /// No bindings at all.
    pub fn empty() -> Self {
        Self {
            bindings: Vec::new(),
            word_forward_stop: WordStop::End,
            platform: KeyPlatform::native(),
        }
    }

    /// The bindings of the platform the program was built for.
    pub fn native() -> Self {
        Self::for_platform(KeyPlatform::native())
    }

    /// A platform's usual bindings for a single-line field.
    ///
    /// All platforms: arrows, Home/End, Backspace/Delete.
    /// - Windows, Linux: Ctrl+Left/Right move a word, Ctrl+Backspace/Delete
    ///   delete one, Ctrl+A selects all, Ctrl+Z undoes, Ctrl+Y and
    ///   Ctrl+Shift+Z redo. Forward stops at the next word's start on Windows, at
    ///   the word's end on Linux (as GTK does).
    /// - macOS: Option+Left/Right move a word, Option+Backspace/Delete delete
    ///   one, Command+Left/Right go to the line ends, Command+Backspace
    ///   deletes to the line start, Command+A selects all, Command+Z undoes,
    ///   Command+Shift+Z redoes, and the Emacs keys Ctrl+A/E/K.
    pub fn for_platform(platform: KeyPlatform) -> Self {
        use EditAction::*;
        let none = Modifiers::NONE;
        let mut bindings = Self::empty()
            .bind(Key::Left, none, MoveLeft)
            .bind(Key::Right, none, MoveRight)
            .bind(Key::Home, none, MoveLineStart)
            .bind(Key::End, none, MoveLineEnd)
            .bind(Key::Backspace, none, DeleteBackward)
            .bind(Key::Delete, none, DeleteForward);
        match platform {
            KeyPlatform::Windows | KeyPlatform::Linux => {
                let ctrl = Modifiers::CTRL;
                bindings = bindings
                    .bind(Key::Left, ctrl, MoveWordLeft)
                    .bind(Key::Right, ctrl, MoveWordRight)
                    .bind(Key::Backspace, ctrl, DeleteWordBackward)
                    .bind(Key::Delete, ctrl, DeleteWordForward)
                    .bind(Key::Character('a'), ctrl, SelectAll)
                    .bind(Key::Character('z'), ctrl, Undo)
                    .bind(Key::Character('y'), ctrl, Redo)
                    .bind(Key::Character('z'), ctrl_shift(), Redo);
                bindings.word_forward_stop = if platform == KeyPlatform::Windows {
                    WordStop::NextStart
                } else {
                    WordStop::End
                };
            }
            KeyPlatform::MacOS => {
                let (alt, cmd, ctrl) = (Modifiers::ALT, Modifiers::META, Modifiers::CTRL);
                bindings = bindings
                    .bind(Key::Left, alt, MoveWordLeft)
                    .bind(Key::Right, alt, MoveWordRight)
                    .bind(Key::Backspace, alt, DeleteWordBackward)
                    .bind(Key::Delete, alt, DeleteWordForward)
                    .bind(Key::Left, cmd, MoveLineStart)
                    .bind(Key::Right, cmd, MoveLineEnd)
                    .bind(Key::Backspace, cmd, DeleteToLineStart)
                    .bind(Key::Character('a'), cmd, SelectAll)
                    .bind(Key::Character('z'), cmd, Undo)
                    .bind(Key::Character('z'), cmd_shift(), Redo)
                    .bind(Key::Character('a'), ctrl, MoveLineStart)
                    .bind(Key::Character('e'), ctrl, MoveLineEnd)
                    .bind(Key::Character('k'), ctrl, DeleteToLineEnd);
                bindings.word_forward_stop = WordStop::End;
            }
        }
        bindings.platform = platform;
        bindings
    }

    /// Binds `key` with exactly `modifiers` to `action`, replacing what it
    /// did before.
    pub fn bind(mut self, key: Key, modifiers: Modifiers, action: EditAction) -> Self {
        let key = Self::normal_key(key);
        self.bindings
            .retain(|(k, m, _)| !(*k == key && *m == modifiers));
        self.bindings.push((key, modifiers, action));
        self
    }

    /// Removes the binding of `key` with `modifiers`.
    pub fn unbind(mut self, key: Key, modifiers: Modifiers) -> Self {
        let key = Self::normal_key(key);
        self.bindings
            .retain(|(k, m, _)| !(*k == key && *m == modifiers));
        self
    }

    /// Sets where moving a word forward stops.
    pub fn with_word_forward_stop(mut self, stop: WordStop) -> Self {
        self.word_forward_stop = stop;
        self
    }

    pub fn word_forward_stop(&self) -> WordStop {
        self.word_forward_stop
    }

    /// Whose conventions the bindings follow; widgets give their commands
    /// (Copy, Paste, ..) that platform's shortcuts. The program's own for
    /// [`empty`](Self::empty).
    pub fn platform(&self) -> KeyPlatform {
        self.platform
    }

    /// The keys bound to `action`, in the order they were bound; for the
    /// shortcuts of the matching [`StandardAction`](crate::StandardAction).
    pub fn shortcuts_for(&self, action: EditAction) -> Vec<crate::Shortcut> {
        self.bindings
            .iter()
            .filter(|(_, _, bound)| *bound == action)
            .map(|(key, modifiers, _)| crate::Shortcut::new(*modifiers, *key))
            .collect()
    }

    /// What pressing `key` with `modifiers` does, if anything.
    pub fn action(&self, key: Key, modifiers: Modifiers) -> Option<EditAction> {
        let key = Self::normal_key(key);
        let find = |modifiers: Modifiers| {
            self.bindings
                .iter()
                .find(|(k, m, _)| *k == key && *m == modifiers)
                .map(|(_, _, action)| *action)
        };
        find(modifiers).or_else(|| {
            let unshifted = Modifiers {
                shift: false,
                ..modifiers
            };
            modifiers
                .shift
                .then(|| find(unshifted))
                .flatten()
                .filter(|action| action.moves())
        })
    }

    /// Letters are bound lower case: Shift+Z arrives as 'Z'.
    fn normal_key(key: Key) -> Key {
        match key {
            Key::Character(c) => Key::Character(c.to_ascii_lowercase()),
            other => other,
        }
    }
}

fn ctrl_shift() -> Modifiers {
    Modifiers {
        shift: true,
        ..Modifiers::CTRL
    }
}

fn cmd_shift() -> Modifiers {
    Modifiers {
        shift: true,
        ..Modifiers::META
    }
}

impl Default for TextKeyBindings {
    fn default() -> Self {
        Self::native()
    }
}

/// How characters group into words.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CharClass {
    Space,
    Word,
    Punctuation,
}

fn class_of(c: char) -> CharClass {
    if c.is_whitespace() {
        CharClass::Space
    } else if c.is_alphanumeric() || c == '_' {
        CharClass::Word
    } else {
        CharClass::Punctuation
    }
}

/// Byte index of the start of the word before `cursor`: skips spaces, then
/// a run of one kind of character (letters and digits, or punctuation).
pub fn prev_word_start(text: &str, cursor: usize) -> usize {
    let mut chars = text[..cursor].char_indices().rev().peekable();
    while chars
        .next_if(|(_, c)| class_of(*c) == CharClass::Space)
        .is_some()
    {}
    let Some(&(_, first)) = chars.peek() else {
        return 0;
    };
    let class = class_of(first);
    let mut start = cursor;
    while let Some((i, _)) = chars.next_if(|(_, c)| class_of(*c) == class) {
        start = i;
    }
    start.min(cursor)
}

/// Byte index of the next word boundary after `cursor`.
pub fn next_word_boundary(text: &str, cursor: usize, stop: WordStop) -> usize {
    let rest = &text[cursor..];
    let mut chars = rest.char_indices().peekable();
    let end_of = |chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>| {
        chars.peek().map(|(i, _)| cursor + i).unwrap_or(text.len())
    };
    match stop {
        WordStop::End => {
            while chars
                .next_if(|(_, c)| class_of(*c) == CharClass::Space)
                .is_some()
            {}
            if let Some(&(_, first)) = chars.peek() {
                let class = class_of(first);
                while chars.next_if(|(_, c)| class_of(*c) == class).is_some() {}
            }
            end_of(&mut chars)
        }
        WordStop::NextStart => {
            if let Some(&(_, first)) = chars.peek() {
                let class = class_of(first);
                if class != CharClass::Space {
                    while chars.next_if(|(_, c)| class_of(*c) == class).is_some() {}
                }
            }
            while chars
                .next_if(|(_, c)| class_of(*c) == CharClass::Space)
                .is_some()
            {}
            end_of(&mut chars)
        }
    }
}
