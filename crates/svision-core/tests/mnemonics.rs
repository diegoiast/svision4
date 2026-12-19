// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Mnemonics on buttons, check boxes and radio buttons: Alt and the
//! letter `&` marks activate the widget. A button shows the click: pressed
//! for a moment, then it clicks; and so when its action runs from
//! elsewhere.

use std::{cell::Cell, rc::Rc};

use svision_core::{prelude::*, ManualClock, MnemonicDisplay, Shortcut};

// Helpers used by the tests below; not tests themselves.

/// Helper: a window with a field (focused, to come back from), and its
/// clock.
fn window() -> (Ui, WidgetHandle, Rc<ManualClock>) {
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    ui.set_size(Size::new(300.0, 300.0));
    let column = ui.set_root(Column::new());
    let field = ui.add_child(&column, Input::new());
    ui.layout();
    ui.set_focus(Some(field.id()));
    (ui, column, clock)
}

/// Helper: presses and releases `key` with `modifiers`.
fn press(ui: &Ui, key: Key, modifiers: Modifiers) {
    ui.dispatch(Event::KeyDown { key, modifiers });
    ui.dispatch(Event::KeyUp { key, modifiers });
}

/// Helper: Alt and `letter`.
fn alt(ui: &Ui, letter: char) {
    press(ui, Key::Character(letter), Modifiers::ALT);
}

/// Helper: a counter, and a callback counting into it.
fn counter() -> (Rc<Cell<u32>>, impl FnMut(&mut EventCtx) + 'static) {
    let count = Rc::new(Cell::new(0));
    let counted = count.clone();
    (count, move |_: &mut EventCtx| {
        counted.set(counted.get() + 1)
    })
}

/// Helper: whether `button` is showing a click.
fn animating(button: &WidgetHandle) -> bool {
    button
        .cast::<Button>()
        .unwrap()
        .with(Button::is_animating_click)
}

/// Helper: moves the clock on by `by` and runs the widgets' ticks, as the
/// host does on a redraw.
fn tick(ui: &Ui, clock: &ManualClock, by: Duration) -> Option<Instant> {
    clock.advance(by);
    ui.process_auto_repeat(ui.now())
}

#[test]
fn alt_and_the_mnemonic_click_the_button_after_showing_it_pressed() {
    let (ui, column, clock) = window();
    let (clicks, on_click) = counter();
    let button = ui.add_child(&column, Button::new("&Save").on_click(on_click));
    ui.layout();

    alt(&ui, 's');
    assert_eq!(ui.focused(), Some(button.id()), "focused");
    assert!(animating(&button), "shown pressed");
    assert_eq!(clicks.get(), 0, "not clicked yet");

    let due = tick(&ui, &clock, Duration::ZERO);
    assert_eq!(due, Some(ui.now() + Button::CLICK_ANIMATION));
    tick(&ui, &clock, Button::CLICK_ANIMATION / 2);
    assert_eq!(clicks.get(), 0, "still pressed");
    assert!(animating(&button));

    let due = tick(&ui, &clock, Button::CLICK_ANIMATION);
    assert_eq!(clicks.get(), 1, "clicked once it is over");
    assert!(!animating(&button));
    assert_eq!(due, None, "nothing more to do");
}

#[test]
fn the_mnemonic_is_either_case_and_needs_alt() {
    let (ui, column, clock) = window();
    let (clicks, on_click) = counter();
    ui.add_child(&column, Button::new("&Save").on_click(on_click));
    ui.layout();
    press(&ui, Key::Character('s'), Modifiers::NONE);
    press(&ui, Key::Character('s'), Modifiers::CTRL);
    tick(&ui, &clock, Button::CLICK_ANIMATION);
    assert_eq!(clicks.get(), 0);
    alt(&ui, 'S');
    tick(&ui, &clock, Button::CLICK_ANIMATION);
    assert_eq!(clicks.get(), 1);
}

#[test]
fn the_ampersand_is_not_shown_and_a_double_one_is_plain() {
    let (ui, column, _) = window();
    let marked = ui.add_child(&column, Button::new("&Save"));
    let plain = ui.add_child(&column, Button::new("Save"));
    let doubled = ui.add_child(&column, Button::new("Fish && Chips"));
    ui.layout();
    assert_eq!(marked.bounds().size(), plain.bounds().size());
    let mnemonic = |handle: &WidgetHandle| handle.with(|w| w.mnemonic()).unwrap();
    assert_eq!(mnemonic(&marked), Some('s'));
    assert_eq!(mnemonic(&doubled), None);
}

#[test]
fn a_bound_action_runs_once_after_the_click_shows() {
    let (ui, column, clock) = window();
    let runs = Rc::new(Cell::new(0));
    let counted = runs.clone();
    let action =
        Action::new("file.save", "Save").on_trigger(move |_| counted.set(counted.get() + 1));
    let button = ui.add_child(&column, Button::new("&Save").action(action));
    ui.layout();
    alt(&ui, 's');
    tick(&ui, &clock, Duration::ZERO);
    assert_eq!(runs.get(), 0);
    tick(&ui, &clock, Button::CLICK_ANIMATION);
    assert_eq!(runs.get(), 1);
    // Its own click shows no second one.
    tick(&ui, &clock, Duration::ZERO);
    assert!(!animating(&button));
    tick(&ui, &clock, Button::CLICK_ANIMATION);
    assert_eq!(runs.get(), 1);
}

#[test]
fn the_action_triggered_elsewhere_shows_a_click_on_its_buttons() {
    let (ui, column, clock) = window();
    let runs = Rc::new(Cell::new(0));
    let counted = runs.clone();
    let action = Action::new("count.increase", "Increase")
        .shortcut(Shortcut::new(Modifiers::NONE, Key::F4))
        .on_trigger(move |_| counted.set(counted.get() + 1));
    ui.add_action(action.clone());
    let button = ui.add_child(&column, Button::new("Increase").action(action.clone()));
    let tool = ui.add_child(&column, ToolButton::new(action.clone()));
    ui.layout();
    tick(&ui, &clock, Duration::ZERO);
    assert!(!animating(&button), "nothing ran yet");

    // Its shortcut.
    press(&ui, Key::F4, Modifiers::NONE);
    assert_eq!(runs.get(), 1);
    assert!(ui.take_dirty(), "a redraw is asked for");
    let due = tick(&ui, &clock, Duration::ZERO);
    assert!(animating(&button), "the button shows it");
    assert!(animating(&tool), "and the tool button");
    assert_eq!(due, Some(ui.now() + Button::CLICK_ANIMATION));
    tick(&ui, &clock, Button::CLICK_ANIMATION);
    assert!(!animating(&button));
    assert!(!animating(&tool));
    assert_eq!(runs.get(), 1, "shown, not run again");

    // From the program.
    assert!(ui.trigger_action("count.increase"));
    tick(&ui, &clock, Duration::ZERO);
    assert!(animating(&button));
    tick(&ui, &clock, Button::CLICK_ANIMATION);
    assert_eq!(runs.get(), 2);
}

#[test]
fn a_pointer_click_shows_no_second_click() {
    let (ui, column, clock) = window();
    let action = Action::new("file.save", "Save");
    let button = ui.add_child(&column, Button::new("Save").action(action));
    ui.layout();
    let position = button.bounds().center();
    ui.dispatch(Event::MouseDown {
        position,
        button: MouseButton::Left,
    });
    ui.dispatch(Event::MouseUp {
        position,
        button: MouseButton::Left,
    });
    tick(&ui, &clock, Duration::ZERO);
    assert!(!animating(&button));
}

#[test]
fn a_disabled_button_takes_no_mnemonic() {
    let (ui, column, clock) = window();
    let (clicks, on_click) = counter();
    let disabled = ui.add_child(&column, Button::new("&Save").on_click(on_click));
    disabled.set_enabled(false);
    let action = Action::new("file.save", "Save");
    action.set_enabled(false);
    let unbound = ui.add_child(&column, Button::new("&Save").action(action));
    let (others, on_other) = counter();
    ui.add_child(&column, Button::new("&Send").on_click(on_other));
    ui.layout();
    alt(&ui, 's');
    tick(&ui, &clock, Duration::ZERO);
    assert!(!animating(&unbound));
    tick(&ui, &clock, Button::CLICK_ANIMATION);
    assert_eq!(clicks.get(), 0);
    assert_eq!(others.get(), 1, "the next one with the letter takes it");
}

#[test]
fn a_button_taking_no_focus_leaves_it() {
    let (ui, column, clock) = window();
    let focused = ui.focused();
    let (clicks, on_click) = counter();
    ui.add_child(
        &column,
        Button::new("&Bold").takes_focus(false).on_click(on_click),
    );
    ui.layout();
    alt(&ui, 'b');
    tick(&ui, &clock, Button::CLICK_ANIMATION);
    assert_eq!(ui.focused(), focused);
    assert_eq!(clicks.get(), 1);
}

#[test]
fn alt_and_the_mnemonic_toggle_the_check_box() {
    let (ui, column, _) = window();
    let changes = Rc::new(Cell::new(None));
    let changed = changes.clone();
    let check = ui.add_child(
        &column,
        Checkbox::new("&Wrap lines").on_change(move |state, _| changed.set(Some(state))),
    );
    ui.layout();
    alt(&ui, 'w');
    assert_eq!(ui.focused(), Some(check.id()));
    assert_eq!(changes.get(), Some(CheckState::Checked));
    assert!(check.cast::<Checkbox>().unwrap().with(Checkbox::is_checked));
    alt(&ui, 'w');
    assert_eq!(changes.get(), Some(CheckState::Unchecked));
}

#[test]
fn alt_and_the_mnemonic_select_the_radio_button() {
    let (ui, column, _) = window();
    let chosen = Rc::new(std::cell::RefCell::new(None));
    let record = chosen.clone();
    let group = ui.add_child(
        &column,
        RadioButtonGroup::new().on_change(move |id| *record.borrow_mut() = Some(id)),
    );
    ui.add_child(&group, RadioButton::new("&Red").selected(true));
    let green = ui.add_child(&group, RadioButton::new("&Green"));
    ui.layout();
    alt(&ui, 'g');
    ui.layout();
    assert_eq!(ui.focused(), Some(green.id()));
    assert_eq!(
        chosen.borrow().as_deref(),
        Some("Green"),
        "the id is the shown label"
    );
    let selected = group
        .cast::<RadioButtonGroup>()
        .unwrap()
        .with(|group| group.selected_id().map(str::to_string));
    assert_eq!(selected.as_deref(), Some("Green"));
}

/// Helper: records the 1 pixel high rectangles filled: underlines.
#[derive(Default)]
struct Underlines {
    lines: Vec<Rect>,
}

impl Painter for Underlines {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, rect: Rect, _color: Color) {
        if rect.height == 1.0 {
            self.lines.push(rect);
        }
    }
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
    fn push_clip(&mut self, _rect: Rect) {}
    fn pop_clip(&mut self) {}
}

impl TextRasterizer for Underlines {
    fn draw_text(&mut self, _text: &str, _origin: Point, _font: &FontSpec, _color: Color) {}
}

#[test]
fn the_mnemonics_are_underlined_in_every_theme_that_shows_them() {
    for style in Style::ALL {
        let ui = Ui::new();
        ui.set_theme(style.theme(false));
        ui.set_size(Size::new(300.0, 300.0));
        let column = ui.set_root(Column::new());
        let widgets = [
            ui.add_child(&column, Button::new("&Save")),
            ui.add_child(&column, Button::new("&Bold").flat(true)),
            ui.add_child(&column, Checkbox::new("&Wrap")),
            ui.add_child(&column, RadioButton::new("&Red")),
        ];
        let disabled = ui.add_child(&column, Button::new("&Off"));
        disabled.set_enabled(false);
        ui.layout();
        let shown = match ui.theme().menu_metrics().mnemonics {
            MnemonicDisplay::Always => true,
            MnemonicDisplay::WithAlt | MnemonicDisplay::Never => false,
        };
        let mut painter = Underlines::default();
        ui.paint(&mut painter);
        for widget in widgets.iter().chain([&disabled]) {
            let under = painter
                .lines
                .iter()
                .filter(|line| widget.bounds().contains_rect(**line))
                .count();
            if shown {
                assert!(under >= 1, "{style:?}: {widget:?} underlined");
            } else {
                assert_eq!(under, 0, "{style:?}: {widget:?} not underlined");
            }
        }
    }
}
