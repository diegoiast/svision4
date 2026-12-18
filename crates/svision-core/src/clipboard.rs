// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Text clipboard access, provided by the host.

use std::cell::RefCell;

/// A place to copy text to and paste it from. The host installs the system
/// clipboard with [`Ui::set_clipboard`](crate::Ui::set_clipboard) (the winit
/// host does); until then a [`MemoryClipboard`] keeps text inside the
/// program.
pub trait Clipboard {
    /// The text on the clipboard, if it holds any.
    fn text(&self) -> Option<String>;
    /// Puts `text` on the clipboard.
    fn set_text(&self, text: &str);
}

/// A clipboard that only lives in this program: for tests, and hosts
/// without a system clipboard.
#[derive(Debug, Default)]
pub struct MemoryClipboard {
    text: RefCell<Option<String>>,
}

impl Clipboard for MemoryClipboard {
    fn text(&self) -> Option<String> {
        self.text.borrow().clone()
    }

    fn set_text(&self, text: &str) {
        *self.text.borrow_mut() = Some(text.to_string());
    }
}
