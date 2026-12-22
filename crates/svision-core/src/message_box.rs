// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Message boxes: a message with an icon and buttons, answered in a window
//! of its own, as svision3's and Qt's. [`MessageBox::show`] asks the host to
//! open it; the answer goes to the callback given with
//! [`MessageBox::on_result`].

use std::{cell::Cell, rc::Rc};

use crate::{Align, Button, Column, Key, Label, Row, Size, Spacer, Ui};

/// The icon beside the message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageIcon {
    None,
    Information,
    Warning,
    Error,
    Question,
}

impl MessageIcon {
    /// The icon's name in the desktop's icon theme.
    fn icon_name(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Information => Some("dialog-information"),
            Self::Warning => Some("dialog-warning"),
            Self::Error => Some("dialog-error"),
            Self::Question => Some("dialog-question"),
        }
    }
}

/// The answer: one of the standard buttons, or a custom one ([`MessageBox::add_button`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageResult {
    Ok,
    Cancel,
    Yes,
    No,
    /// The id given to [`MessageBox::add_button`].
    Custom(i32),
}

/// A standard set of buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageButtons {
    Ok,
    OkCancel,
    YesNo,
    YesNoCancel,
    Cancel,
}

impl MessageButtons {
    fn buttons(self) -> Vec<(&'static str, MessageResult)> {
        use MessageResult as R;
        match self {
            Self::Ok => vec![("OK", R::Ok)],
            Self::OkCancel => vec![("OK", R::Ok), ("Cancel", R::Cancel)],
            Self::YesNo => vec![("Yes", R::Yes), ("No", R::No)],
            Self::YesNoCancel => vec![("Yes", R::Yes), ("No", R::No), ("Cancel", R::Cancel)],
            Self::Cancel => vec![("Cancel", R::Cancel)],
        }
    }
}

type ResultCallback = Rc<dyn Fn(&Ui, MessageResult)>;

/// A message box, built with the methods below and shown with
/// [`show`](Self::show).
pub struct MessageBox {
    title: String,
    message: String,
    icon: MessageIcon,
    buttons: Vec<(String, MessageResult)>,
    default: Option<MessageResult>,
    escape: Option<MessageResult>,
    on_result: Option<ResultCallback>,
    /// The buttons are the custom ones, not a standard set.
    custom: bool,
}

impl MessageBox {
    /// A box with the OK button and no icon.
    pub fn new(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
            icon: MessageIcon::None,
            buttons: MessageButtons::Ok
                .buttons()
                .into_iter()
                .map(|(text, result)| (text.to_string(), result))
                .collect(),
            default: None,
            escape: None,
            on_result: None,
            custom: false,
        }
    }

    pub fn icon(mut self, icon: MessageIcon) -> Self {
        self.icon = icon;
        self
    }

    /// A standard set of buttons. Replaces the custom ones.
    pub fn buttons(mut self, buttons: MessageButtons) -> Self {
        self.custom = false;
        self.buttons = buttons
            .buttons()
            .into_iter()
            .map(|(text, result)| (text.to_string(), result))
            .collect();
        self
    }

    /// A custom button, answered with `Custom(id)`. The first one replaces
    /// the standard set; the custom buttons are shown in the order added.
    pub fn add_button(mut self, text: impl Into<String>, id: i32) -> Self {
        if !self.custom {
            self.buttons.clear();
            self.custom = true;
        }
        self.buttons.push((text.into(), MessageResult::Custom(id)));
        self
    }

    /// The button Enter activates (focused, so Space activates it too).
    /// Default: the first button.
    pub fn default_button(mut self, result: MessageResult) -> Self {
        self.default = Some(result);
        self
    }

    /// The answer Escape and the title bar's close button give. Default:
    /// Cancel, then No, then the only button; Cancel when there is none
    /// (as svision3's).
    pub fn escape_button(mut self, result: MessageResult) -> Self {
        self.escape = Some(result);
        self
    }

    /// Runs with the answer, once, when the box is answered. It runs in the
    /// box's window, and may open windows of its own.
    pub fn on_result<F>(mut self, callback: F) -> Self
    where
        F: Fn(&Ui, MessageResult) + 'static,
    {
        self.on_result = Some(Rc::new(callback));
        self
    }

    /// Opens the box in a window of its own. Its answer goes to
    /// [`on_result`](Self::on_result).
    pub fn show(self, ui: &Ui) {
        let title = self.title.clone();
        ui.open_window(title, Size::ZERO, move |dialog| self.build(dialog));
    }

    /// The answer Escape gives: the one set, else Cancel, No, or the only
    /// button, else Cancel.
    fn escape_result(&self) -> MessageResult {
        if let Some(result) = self.escape {
            return result;
        }
        let has = |wanted: MessageResult| self.buttons.iter().any(|(_, r)| *r == wanted);
        if has(MessageResult::Cancel) {
            MessageResult::Cancel
        } else if has(MessageResult::No) {
            MessageResult::No
        } else if let [(_, only)] = self.buttons.as_slice() {
            *only
        } else {
            MessageResult::Cancel
        }
    }

    /// Builds the window's widgets: the icon and the message, then the
    /// buttons at the right end.
    fn build(self, ui: &Ui) {
        let escape = self.escape_result();
        let default = self
            .default
            .or_else(|| self.buttons.first().map(|(_, result)| *result));
        // Answered once: the callback runs, then the window closes.
        let answered = Rc::new(Cell::new(false));
        let on_result = self.on_result.clone();
        let answer: Rc<dyn Fn(&Ui, MessageResult)> = Rc::new(move |ui, result| {
            if answered.replace(true) {
                return;
            }
            if let Some(callback) = &on_result {
                callback(ui, result);
            }
            ui.request_close();
        });
        {
            let answer = answer.clone();
            ui.set_close_handler(Some(Rc::new(move |ui| answer(ui, escape))));
        }

        let root = ui.set_root(Column::new().on_key({
            let answer = answer.clone();
            move |ctx, key, _| match key {
                Key::Enter => {
                    if let Some(result) = default {
                        answer(ctx.ui(), result);
                    }
                    true
                }
                Key::Escape => {
                    answer(ctx.ui(), escape);
                    true
                }
                _ => false,
            }
        }));

        let top = ui.add_child(&root, Row::new().spacing(12.0).align(Align::Center));
        if let Some(name) = self.icon.icon_name() {
            let icon = ui.add_child(
                &top,
                Button::new("").icon(name).flat(true).message_icon(true),
            );
            icon.set_enabled(false);
        }
        ui.add_child(&top, Label::new(self.message.clone()));

        let bottom = ui.add_child(&root, Row::new().spacing(8.0).align(Align::Center));
        ui.add_child(&bottom, Spacer::horizontal_stretch());
        let mut focus = None;
        for (text, result) in self.buttons {
            let answer = answer.clone();
            let button = ui.add_child(
                &bottom,
                Button::new(text).on_click(move |ctx| answer(ctx.ui(), result)),
            );
            if Some(result) == default {
                focus = Some(button.id());
            }
        }
        if let Some(id) = focus {
            ui.set_focus(Some(id));
        }
    }
}
