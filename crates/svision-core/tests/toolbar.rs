// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Toolbars: tool buttons showing actions, separators, other widgets.

use std::{cell::Cell, rc::Rc};

use svision_core::prelude::*;

// Helpers used by the tests below; not tests themselves.

/// Helper: an action counting its triggers.
fn counted(id: &'static str, title: &str) -> (Action, Rc<Cell<u32>>) {
    let runs = Rc::new(Cell::new(0));
    let counter = runs.clone();
    let action = Action::new(title, id).on_trigger(move |_| counter.set(counter.get() + 1));
    (action, runs)
}

/// Helper: a window with a toolbar over a text field.
struct Window {
    ui: Ui,
    bar: WidgetHandle,
    field: WidgetHandle,
}

fn window() -> Window {
    let ui = Ui::new();
    ui.set_size(Size::new(500.0, 300.0));
    let root = ui.set_root(Column::new().spacing(0.0).padding(0.0).margin(0.0));
    let bar = ui.add_child(&root, ToolBar::new());
    let field = ui.add_child(&root, Input::with_text("text"));
    Window { ui, bar, field }
}

impl Window {
    fn add(&self, widget: impl Widget) -> WidgetHandle {
        let handle = self.ui.add_child(&self.bar, widget);
        self.ui.layout();
        handle
    }

    fn click(&self, widget: &WidgetHandle) {
        let position = widget.bounds().center();
        let button = MouseButton::Left;
        self.ui.dispatch(Event::MouseDown { position, button });
        self.ui.dispatch(Event::MouseUp { position, button });
    }
}

#[test]
fn a_tool_button_triggers_its_action() {
    let w = window();
    let (save, runs) = counted("file.save", "&Save");
    let button = w.add(ToolButton::new(save));
    w.click(&button);
    assert_eq!(runs.get(), 1);
}

#[test]
fn a_tool_button_leaves_the_focus_where_it_was() {
    let w = window();
    let (save, _) = counted("file.save", "&Save");
    let button = w.add(ToolButton::new(save));
    w.ui.set_focus(Some(w.field.id()));
    w.click(&button);
    assert_eq!(w.ui.focused(), Some(w.field.id()));
    assert!(
        !button.with(|widget| widget.focusable()).unwrap(),
        "Tab skips it"
    );
}

#[test]
fn it_shows_the_actions_title_and_tooltip() {
    let w = window();
    let save = Action::new("&Save", "file.save")
        .tooltip("Save the file")
        .shortcut(Shortcut::parse("Ctrl+S").unwrap());
    let button = w.add(ToolButton::new(save.clone()));
    let text = button
        .cast::<Button>()
        .unwrap()
        .with(|b| b.text().to_string());
    assert_eq!(text, "Save", "without the mnemonic marker");
    let tooltip = button.with(|widget| widget.tooltip()).unwrap();
    let expected = save.display_tooltip(KeyPlatform::native());
    assert_eq!(tooltip.as_deref(), Some(expected.as_str()));

    // On the next layout: actions do not tell of changes yet.
    save.set_title("Save &As");
    w.ui.set_size(Size::new(501.0, 300.0));
    w.ui.layout();
    let text = button
        .cast::<Button>()
        .unwrap()
        .with(|b| b.text().to_string());
    assert_eq!(text, "Save As", "follows the action");
}

#[test]
fn a_disabled_action_is_not_triggered() {
    let w = window();
    let (save, runs) = counted("file.save", "&Save");
    save.set_enabled(false);
    let button = w.add(ToolButton::new(save.clone()));
    w.click(&button);
    assert_eq!(runs.get(), 0);
    save.set_enabled(true);
    w.click(&button);
    assert_eq!(runs.get(), 1);
}

#[test]
fn a_checkable_action_toggles() {
    let w = window();
    let wrap = Action::new("&Wrap", "view.wrap").checkable();
    let button = w.add(ToolButton::new(wrap.clone()));
    w.click(&button);
    assert!(wrap.is_checked());
    w.click(&button);
    assert!(!wrap.is_checked());
}

#[test]
fn a_button_and_a_tool_button_share_an_action() {
    let w = window();
    let (count, runs) = counted("demo.count", "Increase count");
    let tool = w.add(ToolButton::new(count.clone()));
    let button = w.ui.add_child(
        &w.ui.root().unwrap(),
        Button::new("Auto repeat").action(count.clone()),
    );
    w.ui.layout();
    w.click(&tool);
    w.click(&button);
    assert_eq!(runs.get(), 2);
    count.set_enabled(false);
    w.click(&button);
    assert_eq!(runs.get(), 2, "the button follows the action's state");
}

#[test]
fn a_stretch_pushes_the_rest_to_the_end() {
    let w = window();
    let (ok, _) = counted("demo.ok", "OK");
    let first = w.add(ToolButton::new(ok));
    w.add(ToolSeparator::new());
    w.add(Spacer::horizontal_stretch());
    let combo = w.add(ComboBox::new(["One", "Two"]));
    assert!(first.bounds().x < 20.0);
    let gap = w.bar.bounds().right() - combo.bounds().right();
    assert!(gap < 20.0, "the combo is at the right end: {gap}");
}

#[test]
fn the_bar_keeps_its_height_and_lines_up_its_items() {
    let w = window();
    let (ok, _) = counted("demo.ok", "OK");
    let button = w.add(ToolButton::new(ok));
    let separator = w.add(ToolSeparator::new());
    assert!(w.bar.bounds().height < 60.0, "{:?}", w.bar.bounds());
    assert!(w.field.bounds().y >= w.bar.bounds().bottom());
    assert_eq!(separator.bounds().height, button.bounds().height);
}

#[test]
fn the_program_can_close_the_window() {
    let w = window();
    let exit = Action::new("Exit", "demo.exit").on_trigger(|ctx| ctx.ui.request_close());
    let button = w.add(ToolButton::new(exit));
    assert!(!w.ui.take_close_request());
    w.click(&button);
    assert!(w.ui.take_close_request());
    assert!(!w.ui.take_close_request(), "once");
}

#[test]
fn a_press_on_a_widget_taking_no_focus_keeps_it() {
    let w = window();
    w.ui.set_focus(Some(w.field.id()));
    let button = w.add(Button::new("No focus").takes_focus(false));
    w.click(&button);
    assert_eq!(w.ui.focused(), Some(w.field.id()));
    let focusing = w.add(Button::new("Focus"));
    w.click(&focusing);
    assert_eq!(w.ui.focused(), Some(focusing.id()));
}

#[test]
fn a_combo_box_keeps_its_widest_items_width() {
    let w = window();
    let spacer = w.add(Spacer::horizontal_stretch());
    let combo = w.add(ComboBox::new(["A", "A much longer item"]).selected(0));
    let width = combo.bounds().width;
    let bar = w.bar.bounds().width;
    assert!(
        spacer.bounds().width > 0.0 && width + spacer.bounds().width <= bar,
        "the spacer takes the free space: {} and {width} of {bar}",
        spacer.bounds().width
    );

    combo
        .cast::<ComboBox>()
        .unwrap()
        .edit(|combo| combo.set_selected(Some(1)));
    w.ui.layout();
    assert_eq!(combo.bounds().width, width, "the same for every item");

    let short = w.add(ComboBox::new(["A"]).selected(0));
    assert!(
        short.bounds().width < width,
        "sized to its items, no fixed floor"
    );
}

#[test]
fn the_first_layout_uses_the_toolbar_metrics() {
    for style in Style::ALL {
        let ui = Ui::new();
        ui.set_theme(style.theme(false));
        ui.set_size(Size::new(500.0, 300.0));
        let root = ui.set_root(Column::new().spacing(0.0).padding(0.0).margin(0.0));
        let bar = ui.add_child(&root, ToolBar::new());
        let ok = ui.add_child(&bar, ToolButton::new(Action::new("OK", "ok")));
        let exit = ui.add_child(&bar, ToolButton::new(Action::new("Exit", "exit")));
        ui.layout();

        let metrics = ui.theme().toolbar_metrics();
        let (bar, ok, exit) = (bar.bounds(), ok.bounds(), exit.bounds());
        let tall = ok.height + 2.0 * metrics.padding.height;
        assert_eq!(bar.height, tall, "{style:?}: the bar fits its buttons");
        assert_eq!(ok.x, metrics.padding.width, "{style:?}");
        assert_eq!(exit.x - ok.right(), metrics.spacing, "{style:?}");
        let text = ui.measure_text("OK", &FontSpec::new(ui.theme().font_size()));
        let padding = metrics.button_padding;
        let space = if metrics.button_text_spaces {
            ui.measure_text(" ", &FontSpec::new(ui.theme().font_size()))
                .width
        } else {
            0.0
        };
        let wide = text.width + 2.0 * (padding.width + space);
        assert_eq!(ok.width, wide, "{style:?}");
        let tall = (text.height + 2.0 * padding.height).max(metrics.button_min_height);
        assert_eq!(ok.height, tall, "{style:?}");
    }
}

#[test]
fn plasma_tool_buttons_get_a_space_either_side_as_qt_does() {
    let ui = Ui::new();
    ui.set_theme(Style::Plasma.theme(false));
    let font = FontSpec::new(ui.theme().font_size());
    let space = ui.measure_text(" ", &font).width;
    assert!(space > 0.0, "a space has a width");
    assert!(ui.theme().toolbar_metrics().button_text_spaces);
    for style in Style::ALL {
        if style != Style::Plasma {
            let metrics = style.theme(false).toolbar_metrics();
            assert!(!metrics.button_text_spaces, "{style:?}");
        }
    }
}

#[test]
fn plasma_tool_buttons_are_two_pixels_taller_than_push_buttons() {
    let ui = Ui::new();
    ui.set_theme(Style::Plasma.theme(false));
    ui.set_size(Size::new(500.0, 300.0));
    let root = ui.set_root(Column::new().spacing(0.0).padding(0.0).margin(0.0));
    let bar = ui.add_child(&root, ToolBar::new());
    let ok = ui.add_child(&bar, ToolButton::new(Action::new("OK", "ok")));
    let separator = ui.add_child(&bar, ToolSeparator::new());
    let push = ui.add_child(&root, Button::new("Push"));
    ui.layout();
    let tall = push.bounds().height;
    assert!(tall >= Button::DEFAULT_MIN_HEIGHT);
    // A tool button is as tall as a push button, plus the difference between
    // the toolbar's button padding and the push button's, above and below.
    let theme = ui.theme();
    let extra = theme.toolbar_metrics().button_padding.height - theme.button_padding().top;
    let tool = tall + 2.0 * extra;
    assert_eq!(ok.bounds().height, tool);
    assert_eq!(separator.bounds().height, tool);
    let padding = theme.toolbar_metrics().padding.height;
    assert_eq!(bar.bounds().height, tool + 2.0 * padding);
}
