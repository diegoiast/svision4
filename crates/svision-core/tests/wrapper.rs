// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Widgets made from others (`WidgetWrapper`): a text field with an action
//! of its own, and a text field's context menu with items added.

use std::{cell::Cell, rc::Rc};

use svision_core::prelude::*;

/// A text field with an Open Link action: Ctrl+Enter, and in its menu.
struct UrlField {
    input: Input,
    open: Action,
    /// Links opened.
    opened: Rc<Cell<u32>>,
}

impl UrlField {
    const OPEN: &'static str = "url.open";

    fn new(text: &str) -> Self {
        let opened = Rc::new(Cell::new(0));
        let count = opened.clone();
        let open = Action::new("&Open Link", Self::OPEN)
            .shortcut(Shortcut::parse("Ctrl+Enter").unwrap())
            .on_trigger(move |ctx| {
                // The wrapper, from the action's context.
                let text =
                    ctx.with_widget(|field: &mut UrlField, _| field.input.text().to_string());
                assert!(text.unwrap().starts_with("http"));
                count.set(count.get() + 1);
            });
        let in_menu = open.clone();
        let input = Input::with_text(text)
            .key_bindings(TextKeyBindings::for_platform(KeyPlatform::Linux))
            .on_context_menu(move |_, menu| menu.separator().action(in_menu.clone()));
        Self {
            input,
            open,
            opened,
        }
    }
}

impl WidgetWrapper for UrlField {
    fn inner(&self) -> &dyn Widget {
        &self.input
    }

    fn inner_mut(&mut self) -> &mut dyn Widget {
        &mut self.input
    }

    fn actions(&self) -> Vec<Action> {
        self.open.set_enabled(!self.input.text().is_empty());
        let mut actions = self.input.actions();
        actions.push(self.open.clone());
        actions
    }
}

/// A text field that Escape clears: overrides `event` only.
struct ClearingField {
    input: Input,
}

impl WidgetWrapper for ClearingField {
    fn inner(&self) -> &dyn Widget {
        &self.input
    }

    fn inner_mut(&mut self) -> &mut dyn Widget {
        &mut self.input
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if let Event::KeyDown {
            key: Key::Escape, ..
        } = event
        {
            self.input.set_text("");
            ctx.invalidate();
            return true;
        }
        self.input.event(ctx, event)
    }
}

// Helpers used by the tests below; not tests themselves.

/// Helper: presses `key` with `modifiers`, a key down then a key up.
fn press(ui: &Ui, key: Key, modifiers: Modifiers) {
    ui.dispatch(Event::KeyDown { key, modifiers });
    ui.dispatch(Event::KeyUp { key, modifiers });
}

/// Helper: a window with `widget`, focused, under a plain field.
fn window_with(widget: impl Widget) -> (Ui, WidgetHandle, WidgetHandle) {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let column = ui.set_root(Column::new());
    let plain = ui.add_child(&column, Input::new());
    let wrapped = ui.add_child(&column, widget);
    ui.layout();
    ui.set_focus(Some(wrapped.id()));
    (ui, plain, wrapped)
}

/// Helper: the text of the field in (or wrapped by) `handle`.
fn text(handle: &WidgetHandle) -> String {
    let input = handle.cast::<Input>().expect("an input inside");
    input.with(|input| input.text().to_string())
}

/// Helper: the opened count of the `UrlField` in `handle`.
fn opened(handle: &WidgetHandle) -> u32 {
    let field = handle.cast::<UrlField>().unwrap();
    field.with(|field| field.opened.get())
}

#[test]
fn a_wrapper_lays_out_and_types_as_its_field() {
    let (ui, plain, wrapped) = window_with(UrlField::new(""));
    assert_eq!(plain.bounds().size(), wrapped.bounds().size());
    ui.dispatch(Event::TextInput("http://x".to_string()));
    assert_eq!(text(&wrapped), "http://x");
}

#[test]
fn the_wrapped_fields_actions_still_work() {
    let (ui, _, wrapped) = window_with(UrlField::new("http://example.org"));
    press(&ui, Key::Character('a'), Modifiers::CTRL);
    press(&ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(ui.clipboard().text().as_deref(), Some("http://example.org"));
    press(&ui, Key::Character('x'), Modifiers::CTRL);
    assert_eq!(text(&wrapped), "");
    press(&ui, Key::Character('z'), Modifiers::CTRL);
    assert_eq!(text(&wrapped), "http://example.org");
}

#[test]
fn the_wrappers_own_action_works_by_its_shortcut() {
    let (ui, _, wrapped) = window_with(UrlField::new("http://example.org"));
    press(&ui, Key::Enter, Modifiers::CTRL);
    assert_eq!(opened(&wrapped), 1);
    assert!(wrapped.trigger_action(UrlField::OPEN));
    assert_eq!(opened(&wrapped), 2);
}

#[test]
fn the_wrappers_action_follows_its_state() {
    let (ui, _, wrapped) = window_with(UrlField::new(""));
    press(&ui, Key::Enter, Modifiers::CTRL);
    assert_eq!(opened(&wrapped), 0, "disabled: nothing to open");
    assert!(!wrapped.action(UrlField::OPEN).unwrap().is_enabled());
}

#[test]
fn a_handle_casts_to_the_wrapper_and_to_its_field() {
    let (_, plain, wrapped) = window_with(UrlField::new("x"));
    assert!(wrapped.cast::<UrlField>().is_some());
    assert!(wrapped.cast::<Input>().is_some());
    assert!(plain.cast::<UrlField>().is_none());
    let ids: Vec<String> = wrapped
        .actions()
        .iter()
        .map(|action| action.id().to_string())
        .collect();
    assert_eq!(ids.first().map(String::as_str), Some(StandardAction::UNDO));
    assert_eq!(ids.last().map(String::as_str), Some(UrlField::OPEN));
}

#[test]
fn the_menu_has_the_added_items() {
    let (ui, _, wrapped) = window_with(UrlField::new("http://example.org"));
    let at = wrapped.bounds().center();
    ui.dispatch(Event::MouseDown {
        position: at,
        button: MouseButton::Right,
    });
    let menu = ui.menu().expect("a menu");
    let titles: Vec<String> = menu
        .items()
        .iter()
        .map(|item| match item {
            MenuItem::Action(action) => action.title(),
            MenuItem::Separator => "-".to_string(),
            MenuItem::Submenu(submenu) => submenu.label(),
        })
        .collect();
    assert_eq!(&titles[titles.len() - 2..], ["-", "&Open Link"]);
    // O, its mnemonic.
    press(&ui, Key::Character('o'), Modifiers::NONE);
    assert_eq!(opened(&wrapped), 1);
}

#[test]
fn a_plain_field_menu_can_be_extended() {
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    let search = Action::new("Searc&h", "text.search").on_trigger(move |ctx| {
        let text = ctx.with_widget(|input: &mut Input, _| input.text().to_string());
        assert_eq!(text.as_deref(), Some("rust"));
        counter.set(counter.get() + 1);
    });
    let input = Input::with_text("rust").on_context_menu(move |input, menu| {
        // The hook gets the field.
        assert_eq!(input.text(), "rust");
        menu.separator().action(search.clone())
    });
    let (ui, _, field) = window_with(input);
    ui.dispatch(Event::MouseDown {
        position: field.bounds().center(),
        button: MouseButton::Right,
    });
    press(&ui, Key::Character('h'), Modifiers::NONE);
    assert_eq!(calls.get(), 1);
}

#[test]
fn a_wrapper_can_change_one_thing() {
    let (ui, _, wrapped) = window_with(ClearingField {
        input: Input::with_text("abc"),
    });
    press(&ui, Key::Escape, Modifiers::NONE);
    assert_eq!(text(&wrapped), "");
    press(&ui, Key::Character('q'), Modifiers::NONE);
    assert_eq!(text(&wrapped), "q", "the rest is the field's");
}

/// A wrapper of a wrapper.
struct Outer {
    url: UrlField,
}

impl WidgetWrapper for Outer {
    fn inner(&self) -> &dyn Widget {
        &self.url
    }

    fn inner_mut(&mut self) -> &mut dyn Widget {
        &mut self.url
    }
}

#[test]
fn wrappers_nest() {
    let (ui, _, wrapped) = window_with(Outer {
        url: UrlField::new("http://example.org"),
    });
    assert!(wrapped.cast::<Outer>().is_some());
    assert!(wrapped.cast::<UrlField>().is_some());
    press(&ui, Key::Character('a'), Modifiers::CTRL);
    press(&ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(ui.clipboard().text().as_deref(), Some("http://example.org"));
    press(&ui, Key::Enter, Modifiers::CTRL);
    assert_eq!(opened(&wrapped), 1);
}
