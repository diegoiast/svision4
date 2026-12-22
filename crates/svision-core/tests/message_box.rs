// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Message boxes: the window they ask for, and how they are answered.

use std::{cell::RefCell, rc::Rc};

use svision_core::prelude::*;
use svision_core::{MessageBox, MessageButtons, MessageResult, Ui};

/// Shows `message` on a Ui, then builds the window it asked for, and
/// returns that window's Ui and the answers it gives.
fn open(message: MessageBox) -> (Ui, Rc<RefCell<Vec<MessageResult>>>) {
    let host = Ui::new();
    message.show(&host);
    let mut requests = host.take_window_requests();
    assert_eq!(requests.len(), 1, "the box asks for one window");
    let request = requests.pop().unwrap();
    let dialog = Ui::new();
    dialog.set_size(Size::new(400.0, 200.0));
    (request.build)(&dialog);
    dialog.layout();
    (dialog, Rc::new(RefCell::new(Vec::new())))
}

fn key(ui: &Ui, key: Key) {
    ui.dispatch(Event::KeyDown {
        key,
        modifiers: Modifiers::NONE,
    });
}

/// The box with `buttons`, answers recorded in `answers`.
fn boxed(buttons: MessageButtons, answers: Rc<RefCell<Vec<MessageResult>>>) -> MessageBox {
    MessageBox::new("Question", "Are you sure?")
        .icon(svision_core::MessageIcon::Question)
        .buttons(buttons)
        .on_result(move |_, result| answers.borrow_mut().push(result))
}

#[test]
fn a_box_asks_the_host_for_a_window_with_its_title() {
    let host = Ui::new();
    MessageBox::new("Save changes?", "Save?").show(&host);
    let requests = host.take_window_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].title, "Save changes?");
    assert!(requests[0].size.is_empty(), "fitted to its widgets");
}

#[test]
fn enter_answers_the_first_button_of_a_yes_no_box() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let (dialog, _) = open(boxed(MessageButtons::YesNo, answers.clone()));
    key(&dialog, Key::Enter);
    assert_eq!(*answers.borrow(), [MessageResult::Yes]);
    assert!(dialog.take_close_request(), "the box closes once answered");
}

#[test]
fn escape_answers_no_in_a_yes_no_box() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let (dialog, _) = open(boxed(MessageButtons::YesNo, answers.clone()));
    key(&dialog, Key::Escape);
    assert_eq!(*answers.borrow(), [MessageResult::No]);
}

#[test]
fn escape_answers_cancel_in_a_yes_no_cancel_box() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let (dialog, _) = open(boxed(MessageButtons::YesNoCancel, answers.clone()));
    key(&dialog, Key::Escape);
    assert_eq!(*answers.borrow(), [MessageResult::Cancel]);
}

#[test]
fn the_title_bar_close_is_escape() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let (dialog, _) = open(boxed(MessageButtons::YesNoCancel, answers.clone()));
    dialog.user_close();
    assert_eq!(*answers.borrow(), [MessageResult::Cancel]);
    assert!(dialog.take_close_request());
}

#[test]
fn a_box_answers_once() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let (dialog, _) = open(boxed(MessageButtons::OkCancel, answers.clone()));
    key(&dialog, Key::Escape);
    key(&dialog, Key::Enter);
    dialog.user_close();
    assert_eq!(*answers.borrow(), [MessageResult::Cancel]);
}

#[test]
fn a_custom_default_and_escape_are_used() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let message = boxed(MessageButtons::YesNo, answers.clone())
        .default_button(MessageResult::No)
        .escape_button(MessageResult::Yes);
    let (dialog, _) = open(message);
    key(&dialog, Key::Enter);
    assert_eq!(*answers.borrow(), [MessageResult::No]);

    let answers = Rc::new(RefCell::new(Vec::new()));
    let message = boxed(MessageButtons::YesNo, answers.clone()).escape_button(MessageResult::Yes);
    let (dialog, _) = open(message);
    key(&dialog, Key::Escape);
    assert_eq!(*answers.borrow(), [MessageResult::Yes]);
}

#[test]
fn a_custom_button_answers_with_its_id() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let message = MessageBox::new("Pick", "Which?")
        .add_button("First", 7)
        .on_result({
            let answers = answers.clone();
            move |_, result| answers.borrow_mut().push(result)
        });
    let (dialog, _) = open(message);
    key(&dialog, Key::Enter);
    assert_eq!(*answers.borrow(), [MessageResult::Custom(7)]);
}
