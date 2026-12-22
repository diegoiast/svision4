// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A password field's Show Password action: a toggle when the reveal is
//! sticky, else a peek of 1.3 seconds.

use std::{cell::RefCell, rc::Rc, time::Duration};

use svision_core::prelude::*;

// Helpers used by the tests below; not tests themselves.

/// Helper: a window with a field, focused, and a button to move the focus
/// to.
struct Window {
    ui: Ui,
    clock: Rc<ManualClock>,
    field: TypedWidgetHandle<Input>,
    button: WidgetHandle,
}

fn window(input: Input) -> Window {
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    ui.set_size(Size::new(300.0, 200.0));
    let column = ui.set_root(Column::new());
    let field = ui.add_child(&column, input).cast::<Input>().unwrap();
    let button = ui.add_child(&column, Button::new("OK"));
    ui.layout();
    ui.set_focus(Some(field.id()));
    Window {
        ui,
        clock,
        field,
        button,
    }
}

impl Window {
    /// Helper: moves the clock on by `millis`, running the timers due.
    fn wait(&self, millis: u64) {
        self.clock.advance(Duration::from_millis(millis));
        self.ui.process_timers(self.clock.now());
    }

    fn shown(&self) -> bool {
        self.field.with(|input| input.is_revealed())
    }

    fn action(&self) -> Action {
        self.field.action(StandardAction::SHOW_PASSWORD).unwrap()
    }

    /// Helper: opens the field's menu with a right click.
    fn open_menu(&self) {
        self.ui.dispatch(Event::MouseDown {
            position: self.field.bounds().center(),
            button: MouseButton::Right,
        });
    }

    /// Helper: the ids of the menu's items, `-` for separators.
    fn menu_ids(&self) -> Vec<String> {
        let menu = self.ui.menu().expect("a menu");
        menu.items()
            .iter()
            .map(|item| match item {
                MenuItem::Action(action) => action.id().to_string(),
                MenuItem::Separator => "-".to_string(),
                MenuItem::Submenu(_) => "submenu".to_string(),
            })
            .collect()
    }

    /// Helper: Show Password from the menu, by its mnemonic.
    fn show_from_menu(&self) {
        self.open_menu();
        press(&self.ui, Key::Character('s'));
        assert!(self.ui.menu().is_none());
    }

    /// The reveal button's centre.
    fn reveal_button(&self) -> Point {
        let theme = self.ui.theme();
        let bounds = self.field.bounds();
        let rect = self.field.with(|input| {
            input
                .button_rects(bounds, theme.as_ref(), false)
                .into_iter()
                .find(|(kind, _)| *kind == InputButtonKind::Reveal)
                .map(|(_, rect)| rect)
        });
        rect.expect("a reveal button").center()
    }

    fn mouse(&self, down: bool, position: Point) {
        let button = MouseButton::Left;
        self.ui.dispatch(if down {
            Event::MouseDown { position, button }
        } else {
            Event::MouseUp { position, button }
        });
    }
}

/// Helper: presses `key`, a key down then a key up.
fn press(ui: &Ui, key: Key) {
    let modifiers = Modifiers::NONE;
    ui.dispatch(Event::KeyDown { key, modifiers });
    ui.dispatch(Event::KeyUp { key, modifiers });
}

fn password() -> Input {
    Input::with_text("secret").password(true)
}

#[test]
fn only_password_fields_offer_it() {
    let w = window(Input::with_text("plain"));
    w.open_menu();
    assert!(
        !w.menu_ids()
            .contains(&StandardAction::SHOW_PASSWORD.to_string())
    );
    // Select All comes before a separator and the two submenus (text
    // direction, Unicode).
    assert_eq!(
        w.menu_ids().iter().rev().nth(3),
        Some(&StandardAction::SELECT_ALL.to_string())
    );

    let w = window(password());
    w.open_menu();
    // A password field has no Unicode submenu; the direction one is last.
    assert_eq!(
        w.menu_ids()[w.menu_ids().len() - 5..],
        [
            StandardAction::SELECT_ALL,
            "-",
            StandardAction::SHOW_PASSWORD,
            "-",
            "submenu"
        ]
    );

    let w = window(password().reveal_button(false));
    w.open_menu();
    assert!(
        !w.menu_ids()
            .contains(&StandardAction::SHOW_PASSWORD.to_string()),
        "not where the password may not show"
    );
}

#[test]
fn sticky_it_is_a_toggle() {
    let w = window(password().reveal_sticky(true));
    w.show_from_menu();
    assert!(w.shown());
    assert!(w.action().is_checkable());
    assert!(w.action().is_checked());
    w.wait(5000);
    assert!(w.shown(), "until hidden again");
    w.show_from_menu();
    assert!(!w.shown());
    assert!(!w.action().is_checked());
}

#[test]
fn sticky_the_button_goes_through_the_action() {
    let w = window(password().reveal_sticky(true));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let record = seen.clone();
    w.action()
        .connect(move |ctx| record.borrow_mut().push(ctx.checked));
    let at = w.reveal_button();
    w.mouse(true, at);
    w.mouse(false, at);
    assert!(w.shown());
    assert!(w.action().is_checked(), "the menu shows it checked");
    w.mouse(true, at);
    w.mouse(false, at);
    assert!(!w.shown());
    assert_eq!(*seen.borrow(), [Some(true), Some(false)]);

    // The program showing it: checked, no callbacks.
    w.field.edit(|input| input.set_revealed(true));
    w.open_menu();
    assert!(w.action().is_checked());
    assert_eq!(seen.borrow().len(), 2);
}

#[test]
fn not_sticky_it_peeks_for_1300_ms() {
    let w = window(password());
    assert!(!w.action().is_checkable(), "no check that clears itself");
    w.show_from_menu();
    assert!(w.shown());
    w.wait(1299);
    assert!(w.shown());
    w.wait(1);
    assert!(!w.shown());
}

#[test]
fn peeking_again_starts_the_peek_over() {
    let w = window(password());
    w.action().trigger(&w.ui, Some(w.field.handle()));
    w.wait(800);
    w.action().trigger(&w.ui, Some(w.field.handle()));
    w.wait(800);
    assert!(w.shown(), "1.6 s after the first, 0.8 s after the second");
    w.wait(500);
    assert!(!w.shown());
}

#[test]
fn holding_the_button_outlasts_a_peek() {
    let w = window(password());
    w.show_from_menu();
    let at = w.reveal_button();
    w.mouse(true, at);
    w.wait(2000);
    assert!(w.shown(), "the peek ended, the button is still held");
    w.mouse(false, at);
    assert!(!w.shown());

    // And releasing the button does not end a peek.
    w.mouse(true, at);
    w.show_from_menu();
    w.mouse(false, at);
    assert!(w.shown());
}

#[test]
fn a_peek_ends_when_the_focus_goes() {
    let w = window(password());
    w.show_from_menu();
    w.ui.set_focus(Some(w.button.id()));
    assert!(!w.shown());
}

#[test]
fn a_peek_ends_when_the_window_is_left() {
    let w = window(password());
    w.show_from_menu();
    w.ui.dispatch(Event::FocusLost);
    assert!(!w.shown());
}

#[test]
fn a_sticky_reveal_stays_when_the_focus_goes() {
    let w = window(password().reveal_sticky(true));
    w.show_from_menu();
    w.ui.set_focus(Some(w.button.id()));
    assert!(w.shown(), "the user chose to show it");
}

#[test]
fn an_old_peeks_timer_does_not_end_a_new_one() {
    let w = window(password());
    w.show_from_menu();
    w.wait(500);
    w.field.edit(|input| input.set_password(true));
    assert!(!w.shown(), "masked again");
    // The first peek's timer fires at 1.3 s; this one's at 1.8 s.
    w.show_from_menu();
    w.wait(900);
    assert!(
        w.shown(),
        "the first peek's timer has fired: not this one's"
    );
    w.wait(400);
    assert!(!w.shown());
}

#[test]
fn the_peek_can_be_longer() {
    let w = window(password().reveal_peek(Duration::from_secs(3)));
    w.show_from_menu();
    w.wait(2900);
    assert!(w.shown());
    w.wait(100);
    assert!(!w.shown());
}

#[test]
fn making_it_sticky_makes_the_action_a_toggle() {
    let w = window(password());
    w.field.edit(|input| input.set_reveal_sticky(true));
    w.show_from_menu();
    assert!(w.action().is_checked());
    w.field.edit(|input| input.set_reveal_sticky(false));
    assert!(!w.shown(), "turning sticky off masks it");
    w.open_menu();
    assert!(!w.action().is_checkable());
}
