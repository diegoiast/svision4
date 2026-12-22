// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Actions: shortcuts, mnemonics, and the text field's editing actions.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use svision_core::{action::parse_mnemonic, prelude::*};

// Helpers used by the tests below; not tests themselves.

/// Helper: presses `key` with `modifiers`, a key down then a key up.
fn press(ui: &Ui, key: Key, modifiers: Modifiers) {
    ui.dispatch(Event::KeyDown { key, modifiers });
    ui.dispatch(Event::KeyUp { key, modifiers });
}

/// Helper: a focused text field with Linux keys holding `text`, all
/// selected.
fn field(text: &str) -> (Ui, TypedWidgetHandle<Input>) {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 100.0));
    let column = ui.set_root(Column::new());
    let input = ui
        .add_child(
            &column,
            Input::with_text(text).key_bindings(TextKeyBindings::for_platform(KeyPlatform::Linux)),
        )
        .cast::<Input>()
        .unwrap();
    ui.layout();
    ui.set_focus(Some(input.id()));
    press(&ui, Key::Character('a'), Modifiers::CTRL);
    (ui, input)
}

/// Helper: the field's text.
fn text(input: &TypedWidgetHandle<Input>) -> String {
    input.with(|input| input.text().to_string())
}

/// Helper: Ctrl and Shift held together.
const CTRL_SHIFT: Modifiers = Modifiers {
    ctrl: true,
    shift: true,
    alt: false,
    meta: false,
    ..Modifiers::NONE
};

#[test]
fn shortcuts_parse() {
    assert_eq!(
        Shortcut::parse("Ctrl+Shift+Z"),
        Some(Shortcut::new(CTRL_SHIFT, Key::Character('z')))
    );
    assert_eq!(
        Shortcut::parse("shift+insert"),
        Some(Shortcut::new(Modifiers::SHIFT, Key::Insert))
    );
    assert_eq!(
        Shortcut::parse("Cmd+C"),
        Some(Shortcut::new(Modifiers::META, Key::Character('c')))
    );
    assert_eq!(
        Shortcut::parse("Delete"),
        Some(Shortcut::new(Modifiers::NONE, Key::Delete))
    );
    assert_eq!(
        Shortcut::parse("Ctrl++"),
        Some(Shortcut::new(Modifiers::CTRL, Key::Character('+')))
    );
    assert_eq!(Shortcut::parse("Hyper+C"), None);
    assert_eq!(Shortcut::parse("Ctrl+Nothing"), None);
}

#[test]
fn letters_match_in_either_case_but_modifiers_exactly() {
    let redo = Shortcut::parse("Ctrl+Shift+Z").unwrap();
    assert!(redo.matches(Key::Character('Z'), CTRL_SHIFT));
    assert!(redo.matches(Key::Character('z'), CTRL_SHIFT));
    assert!(!redo.matches(Key::Character('z'), Modifiers::CTRL));
}

#[test]
fn shortcuts_are_written_as_each_platform_does() {
    let redo = Shortcut::parse("Ctrl+Shift+Z").unwrap();
    assert_eq!(redo.text(KeyPlatform::Linux), "Ctrl+Shift+Z");
    let copy = Shortcut::parse("Cmd+C").unwrap();
    assert_eq!(copy.text(KeyPlatform::MacOS), "⌘C");
    let redo = Shortcut::parse("Cmd+Shift+Z").unwrap();
    assert_eq!(redo.text(KeyPlatform::MacOS), "⇧⌘Z");
}

#[test]
fn mnemonics_are_marked_with_an_ampersand() {
    assert_eq!(
        parse_mnemonic("&Copy"),
        ("Copy".to_string(), Some((0, 'c')))
    );
    assert_eq!(parse_mnemonic("Cu&t"), ("Cut".to_string(), Some((2, 't'))));
    assert_eq!(parse_mnemonic("Fish && &Chips").0, "Fish & Chips");
    assert_eq!(parse_mnemonic("Fish && &Chips").1, Some((7, 'c')));
    assert_eq!(parse_mnemonic("Plain"), ("Plain".to_string(), None));

    let copy = Action::new("&Copy", "copy");
    assert_eq!(copy.label(), "Copy");
    assert_eq!(copy.mnemonic(), Some('c'));
    assert!(copy.matches_mnemonic(Key::Character('C'), Modifiers::ALT));
    assert!(!copy.matches_mnemonic(Key::Character('c'), Modifiers::CTRL));
}

#[test]
fn tooltips_show_the_shortcut() {
    let copy = StandardAction::Copy.action(KeyPlatform::Linux);
    assert_eq!(
        copy.display_tooltip(KeyPlatform::Linux),
        "Copy the selection to the clipboard (Ctrl+C)"
    );
    let plain = Action::new("E&xit", "x");
    assert_eq!(plain.display_tooltip(KeyPlatform::Linux), "Exit");
}

#[test]
fn standard_actions_have_each_platforms_shortcuts() {
    let linux = StandardAction::Copy.action(KeyPlatform::Linux);
    assert_eq!(
        linux.shortcut_list(),
        [
            Shortcut::parse("Ctrl+C").unwrap(),
            Shortcut::parse("Ctrl+Insert").unwrap()
        ]
    );
    let mac = StandardAction::Paste.action(KeyPlatform::MacOS);
    assert_eq!(mac.shortcut_list(), [Shortcut::parse("Cmd+V").unwrap()]);
    let cut = StandardAction::Cut.action(KeyPlatform::Windows);
    assert!(cut.matches_shortcut(Key::Delete, Modifiers::SHIFT));
}

#[test]
fn a_field_lists_its_actions_enabled_as_they_can_run() {
    let (_, input) = field("text");
    let enabled = |input: &TypedWidgetHandle<Input>| -> Vec<(&'static str, bool)> {
        input
            .actions()
            .iter()
            .map(|action| {
                let standard = StandardAction::from_id(action.id()).expect("a standard action");
                (standard.id(), action.is_enabled())
            })
            .collect()
    };
    assert_eq!(
        enabled(&input),
        [
            (StandardAction::UNDO, false),
            (StandardAction::REDO, false),
            (StandardAction::CUT, true),
            (StandardAction::COPY, true),
            (StandardAction::PASTE, true),
            (StandardAction::DELETE, true),
            (StandardAction::SELECT_ALL, true),
            (StandardAction::SHOW_PASSWORD, true),
            (StandardAction::MOVE_PREVIOUS_WORD, true),
            (StandardAction::MOVE_NEXT_WORD, true),
            (StandardAction::MOVE_LINE_START, true),
            (StandardAction::MOVE_LINE_END, true),
        ]
    );
    input.edit(|input| input.set_readonly(true));
    assert_eq!(
        enabled(&input),
        [
            (StandardAction::UNDO, false),
            (StandardAction::REDO, false),
            (StandardAction::CUT, false),
            (StandardAction::COPY, true),
            (StandardAction::PASTE, false),
            (StandardAction::DELETE, false),
            (StandardAction::SELECT_ALL, true),
            (StandardAction::SHOW_PASSWORD, true),
            (StandardAction::MOVE_PREVIOUS_WORD, true),
            (StandardAction::MOVE_NEXT_WORD, true),
            (StandardAction::MOVE_LINE_START, true),
            (StandardAction::MOVE_LINE_END, true),
        ]
    );
}

#[test]
fn nothing_selected_nothing_to_cut_copy_or_delete() {
    let (ui, input) = field("text");
    press(&ui, Key::End, Modifiers::NONE);
    let enabled: Vec<bool> = input
        .actions()
        .iter()
        .map(|action| action.is_enabled())
        .collect();
    // Undo, Redo, Cut, Copy, Paste, Delete, Select All, Show Password
    // (hidden here), the four moves.
    assert_eq!(
        enabled,
        [
            false, false, false, false, true, false, true, true, true, true, true, true
        ]
    );
}

#[test]
fn a_password_is_neither_cut_nor_copied() {
    let (_, input) = field("secret");
    input.edit(|input| input.set_password(true));
    assert!(!input.trigger_action(StandardAction::COPY));
    assert!(!input.trigger_action(StandardAction::CUT));
    assert_eq!(text(&input), "secret");
}

#[test]
fn ctrl_insert_copies_and_shift_insert_pastes() {
    let (ui, input) = field("abc");
    press(&ui, Key::Insert, Modifiers::CTRL);
    assert_eq!(ui.clipboard().text().as_deref(), Some("abc"));
    press(&ui, Key::End, Modifiers::NONE);
    press(&ui, Key::Insert, Modifiers::SHIFT);
    assert_eq!(text(&input), "abcabc");
}

#[test]
fn shift_delete_cuts() {
    let (ui, input) = field("abc");
    press(&ui, Key::Delete, Modifiers::SHIFT);
    assert_eq!(text(&input), "");
    assert_eq!(ui.clipboard().text().as_deref(), Some("abc"));
}

#[test]
fn delete_deletes_the_selection_or_else_the_next_character() {
    let (ui, input) = field("abc");
    press(&ui, Key::Delete, Modifiers::NONE);
    assert_eq!(text(&input), "", "the selection");

    let (ui, input) = field("abc");
    press(&ui, Key::Home, Modifiers::NONE);
    press(&ui, Key::Delete, Modifiers::NONE);
    assert_eq!(text(&input), "bc", "no selection: the Delete action is off");
}

#[test]
fn a_widgets_mnemonics_leave_alt_to_the_program() {
    let (ui, _) = field("abc");
    let runs = counted(&ui, Action::new("&Close", "file.close"));
    press(&ui, Key::Character('c'), Modifiers::ALT);
    assert_eq!(runs.get(), 1, "the program's &Close, not the field's &Copy");
    assert_eq!(ui.clipboard().text(), None);
    press(&ui, Key::Character('t'), Modifiers::ALT);
    assert_eq!(ui.clipboard().text(), None, "Cu&t is for menus");
}

#[test]
fn a_menu_triggers_a_widgets_action() {
    let (ui, input) = field("abc");
    assert!(input.trigger_action(StandardAction::CUT));
    assert_eq!(ui.clipboard().text().as_deref(), Some("abc"));
    assert!(input.trigger_action(StandardAction::PASTE));
    assert_eq!(text(&input), "abc");
    assert!(!input.trigger_action("no.such.action"));
}

/// Helper: adds `action` to the program, counting its runs.
fn counted(ui: &Ui, action: Action) -> Rc<Cell<u32>> {
    let runs = Rc::new(Cell::new(0));
    let counter = runs.clone();
    ui.add_action(action.on_trigger(move |_| counter.set(counter.get() + 1)));
    runs
}

#[test]
fn a_program_action_runs_by_its_shortcut_mnemonic_or_trigger() {
    let (ui, _) = field("abc");
    let save = Action::new("&Save", "file.save").shortcut(Shortcut::parse("Ctrl+S").unwrap());
    let runs = counted(&ui, save);
    press(&ui, Key::Character('s'), Modifiers::CTRL);
    press(&ui, Key::Character('s'), Modifiers::ALT);
    assert!(ui.trigger_action("file.save"));
    assert_eq!(runs.get(), 3);

    ui.set_action_enabled("file.save", false);
    press(&ui, Key::Character('s'), Modifiers::CTRL);
    assert!(!ui.trigger_action("file.save"));
    assert_eq!(runs.get(), 3, "disabled");

    ui.remove_action("file.save");
    assert!(!ui.actions().iter().any(|action| action.id() == "file.save"));
}

#[test]
fn the_focused_widgets_action_comes_first() {
    let (ui, input) = field("abc");
    let other = Action::new("Other", "other.copy").shortcut(Shortcut::parse("Ctrl+C").unwrap());
    let runs = counted(&ui, other);
    press(&ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(ui.clipboard().text().as_deref(), Some("abc"));
    assert_eq!(runs.get(), 0);

    // Nothing selected: the field's Copy is off, so the program's runs.
    press(&ui, Key::End, Modifiers::NONE);
    press(&ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(runs.get(), 1);
    let _ = input;
}

#[test]
fn keys_no_action_takes_still_type() {
    let (ui, input) = field("abc");
    let runs = counted(
        &ui,
        Action::new("&Exit", "x").shortcut(Shortcut::parse("Ctrl+Q").unwrap()),
    );
    press(&ui, Key::End, Modifiers::NONE);
    press(&ui, Key::Character('d'), Modifiers::NONE);
    assert_eq!(text(&input), "abcd");
    assert_eq!(runs.get(), 0);
}

#[test]
fn triggering_an_action_calls_its_callback() {
    let ui = Ui::new();
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    let action = Action::new("&Count", "count").on_trigger(move |ctx| {
        assert!(ctx.widget.is_none(), "not a widget's");
        counter.set(counter.get() + 1);
    });
    assert!(action.trigger(&ui, None));
    assert_eq!(calls.get(), 1);

    // A clone is the same action: disabling it disables both.
    action.clone().set_enabled(false);
    assert!(!action.is_enabled());
    assert!(!action.trigger(&ui, None));
    assert!(!Action::new("No callback", "none").trigger(&ui, None));
    assert_eq!(calls.get(), 1);
}

#[test]
fn a_widgets_action_gets_its_widget() {
    let (ui, input) = field("abc");
    let copy = input
        .actions()
        .into_iter()
        .find(|action| action.id() == StandardAction::COPY)
        .unwrap();
    // As a menu would: the action, with its widget.
    assert!(copy.trigger(&ui, Some(input.handle())));
    assert_eq!(ui.clipboard().text().as_deref(), Some("abc"));
}

#[test]
fn select_all_selects_the_text() {
    let (ui, input) = field("abc");
    press(&ui, Key::End, Modifiers::NONE);
    assert!(input.trigger_action(StandardAction::SELECT_ALL));
    assert_eq!(input.with(|input| input.selection()), Some(0..3));

    press(&ui, Key::End, Modifiers::NONE);
    press(&ui, Key::Character('a'), Modifiers::CTRL);
    assert_eq!(input.with(|input| input.selection()), Some(0..3));
}

#[test]
fn an_empty_field_has_nothing_to_select() {
    let (_, input) = field("");
    let select_all = input
        .actions()
        .into_iter()
        .find(|action| action.id() == StandardAction::SELECT_ALL)
        .unwrap();
    assert!(!select_all.is_enabled());
}

#[test]
fn tab_moves_the_focus_through_actions() {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let column = ui.set_root(Column::new());
    let first = ui.add_child(&column, Input::new());
    let second = ui.add_child(&column, Input::new());
    ui.layout();
    ui.set_focus(Some(first.id()));

    let ids: Vec<String> = ui
        .actions()
        .iter()
        .map(|action| action.id().to_string())
        .collect();
    assert_eq!(
        ids,
        [StandardAction::FOCUS_NEXT, StandardAction::FOCUS_PREVIOUS]
    );

    press(&ui, Key::Tab, Modifiers::NONE);
    assert_eq!(ui.focused(), Some(second.id()));
    press(&ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(ui.focused(), Some(first.id()));
    assert!(ui.trigger_action(StandardAction::FOCUS_NEXT));
    assert_eq!(ui.focused(), Some(second.id()));
}

#[test]
fn the_program_can_take_tab_over() {
    let ui = Ui::new();
    let runs = counted(
        &ui,
        Action::new("Mine", StandardAction::FOCUS_NEXT).shortcut(Shortcut::parse("Tab").unwrap()),
    );
    press(&ui, Key::Tab, Modifiers::NONE);
    assert_eq!(runs.get(), 1, "replaced the Ui's own");
}

#[test]
fn an_action_calls_all_its_callbacks_in_order() {
    let ui = Ui::new();
    let log = Rc::new(RefCell::new(Vec::new()));
    let action = Action::new("A", "a");
    for name in ["first", "second", "third"] {
        let log = log.clone();
        action.connect(move |_| log.borrow_mut().push(name));
    }
    assert_eq!(action.callback_count(), 3);
    assert!(action.trigger(&ui, None));
    assert_eq!(*log.borrow(), ["first", "second", "third"]);
}

#[test]
fn a_callback_can_be_disconnected() {
    let ui = Ui::new();
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    let action = Action::new("A", "a");
    let id = action.connect(move |_| counter.set(counter.get() + 1));
    assert!(action.disconnect(id));
    assert!(!action.disconnect(id), "already gone");
    assert!(!action.trigger(&ui, None), "no callback left");
    assert_eq!(calls.get(), 0);
}

#[test]
fn a_callback_is_forgotten_with_its_owner() {
    let ui = Ui::new();
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    let action = Action::new("A", "a");
    let owner = Rc::new(());
    action.connect_with_owner(&owner, move |_| counter.set(counter.get() + 1));
    assert!(action.trigger(&ui, None));
    drop(owner);
    assert!(!action.trigger(&ui, None));
    assert_eq!(calls.get(), 1);
    assert_eq!(action.callback_count(), 0);
}

#[test]
fn a_widget_owns_a_callback_until_it_is_removed() {
    let (ui, input) = field("abc");
    let label = ui.add_child(&ui.root().unwrap(), Label::new("owner"));
    let copy = input.action(StandardAction::COPY).unwrap();
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    copy.connect_with_owner(&label, move |_| counter.set(counter.get() + 1));

    press(&ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(calls.get(), 1);
    label.remove();
    press(&ui, Key::Character('c'), Modifiers::CTRL);
    assert_eq!(calls.get(), 1, "forgotten with the label");
    assert_eq!(
        ui.clipboard().text().as_deref(),
        Some("abc"),
        "the field still copies"
    );
}

#[test]
fn the_program_hooks_into_a_fields_actions() {
    let (ui, input) = field("abc");
    let cut = input.action(StandardAction::CUT).unwrap();
    let seen = Rc::new(RefCell::new(String::new()));
    let log = seen.clone();
    // The field comes in the callback's context: capturing its handle would
    // keep the Ui alive from inside it.
    cut.connect(move |ctx| {
        let now = ctx.with_widget(|input: &mut Input, _| input.text().to_string());
        *log.borrow_mut() = now.unwrap();
    });

    // The shortcut, a menu and the handle all call both callbacks: the
    // field's, which cuts, then the program's.
    press(&ui, Key::Character('x'), Modifiers::CTRL);
    assert_eq!(ui.clipboard().text().as_deref(), Some("abc"));
    assert_eq!(*seen.borrow(), "", "called after the cut");

    seen.borrow_mut().push('-');
    input.edit(|input| input.set_text("xyz"));
    press(&ui, Key::Character('a'), Modifiers::CTRL);
    assert!(input.trigger_action(StandardAction::CUT));
    assert_eq!(*seen.borrow(), "");
}

#[test]
fn actions_can_be_hooked_before_the_field_is_added() {
    let ui = Ui::new();
    let column = ui.set_root(Column::new());
    let input = Input::with_text("abc");
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    input
        .action(StandardAction::SelectAll)
        .unwrap()
        .connect(move |_| counter.set(counter.get() + 1));
    let input = ui.add_child(&column, input);
    ui.set_focus(Some(input.id()));
    assert!(input.trigger_action(StandardAction::SELECT_ALL));
    assert_eq!(calls.get(), 1);
}

#[test]
fn the_fields_actions_follow_its_key_bindings() {
    let input = Input::new().key_bindings(TextKeyBindings::for_platform(KeyPlatform::MacOS));
    let copy = input.action(StandardAction::Copy).unwrap();
    assert_eq!(copy.shortcut_list(), [Shortcut::parse("Cmd+C").unwrap()]);
}

/// Helper: the field's cursor.
fn cursor(input: &TypedWidgetHandle<Input>) -> usize {
    input.with(|input| input.cursor())
}

#[test]
fn move_actions_move_the_cursor() {
    let (_, input) = field("one two three");
    assert!(input.trigger_action(StandardAction::MOVE_LINE_START));
    assert_eq!(cursor(&input), 0);
    assert_eq!(input.with(|input| input.selection()), None, "collapsed");
    assert!(input.trigger_action(StandardAction::MOVE_NEXT_WORD));
    assert_eq!(cursor(&input), 3, "Linux stops at the word's end");
    assert!(input.trigger_action(StandardAction::MOVE_LINE_END));
    assert_eq!(cursor(&input), 13);
    assert!(input.trigger_action(StandardAction::MOVE_PREVIOUS_WORD));
    assert_eq!(cursor(&input), 8);
}

#[test]
fn move_keys_go_through_the_actions() {
    let (ui, input) = field("one two");
    let moves = Rc::new(Cell::new(0));
    for standard in [
        StandardAction::MoveLineStart,
        StandardAction::MoveNextWord,
        StandardAction::MovePreviousWord,
        StandardAction::MoveLineEnd,
    ] {
        let counter = moves.clone();
        input
            .handle()
            .action(standard.id())
            .unwrap()
            .connect(move |_| counter.set(counter.get() + 1));
    }
    press(&ui, Key::Home, Modifiers::NONE);
    press(&ui, Key::Right, Modifiers::CTRL);
    press(&ui, Key::Left, Modifiers::CTRL);
    press(&ui, Key::End, Modifiers::NONE);
    assert_eq!(moves.get(), 4);
    assert_eq!(cursor(&input), 7);

    // Shift extends the selection, through the key bindings.
    press(&ui, Key::Home, Modifiers::SHIFT);
    assert_eq!(input.with(|input| input.selection()), Some(0..7));
    assert_eq!(moves.get(), 4);
}

#[test]
fn move_shortcuts_are_the_key_bindings_keys() {
    let shortcuts = |platform, standard: StandardAction| {
        Input::new()
            .key_bindings(TextKeyBindings::for_platform(platform))
            .action(standard)
            .unwrap()
            .shortcut_list()
    };
    let parse = |text: &str| Shortcut::parse(text).unwrap();
    assert_eq!(
        shortcuts(KeyPlatform::Linux, StandardAction::MoveNextWord),
        [parse("Ctrl+Right")]
    );
    assert_eq!(
        shortcuts(KeyPlatform::MacOS, StandardAction::MovePreviousWord),
        [parse("Alt+Left")]
    );
    assert_eq!(
        shortcuts(KeyPlatform::MacOS, StandardAction::MoveLineEnd),
        [parse("End"), parse("Cmd+Right"), parse("Ctrl+E")]
    );

    // Rebinding a key changes the shortcut a menu shows.
    let bindings = TextKeyBindings::for_platform(KeyPlatform::Linux)
        .unbind(Key::Home, Modifiers::NONE)
        .bind(
            Key::Character('b'),
            Modifiers::ALT,
            EditAction::MoveLineStart,
        );
    let input = Input::new().key_bindings(bindings);
    let start = input.action(StandardAction::MoveLineStart).unwrap();
    assert_eq!(start.shortcut_list(), [parse("Alt+B")]);
}

#[test]
fn every_standard_action_is_found_by_its_id() {
    for standard in StandardAction::ALL {
        assert_eq!(StandardAction::from_id(standard.id()), Some(standard));
    }
    assert_eq!(StandardAction::from_id("no.such"), None);
}

#[test]
fn undo_and_redo_keys_go_through_the_actions() {
    let (ui, input) = field("abc");
    let calls = Rc::new(Cell::new(0));
    for id in [StandardAction::UNDO, StandardAction::REDO] {
        let counter = calls.clone();
        input
            .action(id)
            .unwrap()
            .connect(move |_| counter.set(counter.get() + 1));
    }
    press(&ui, Key::Character('x'), Modifiers::CTRL);
    press(&ui, Key::Character('z'), Modifiers::CTRL);
    assert_eq!(text(&input), "abc");
    press(&ui, Key::Character('y'), Modifiers::CTRL);
    assert_eq!(text(&input), "");
    press(&ui, Key::Character('z'), Modifiers::CTRL);
    press(&ui, Key::Character('Z'), CTRL_SHIFT);
    assert_eq!(text(&input), "");
    assert_eq!(calls.get(), 4);
}

#[test]
fn undo_and_redo_shortcuts_follow_the_bindings() {
    let shortcuts = |platform, standard: StandardAction| {
        Input::new()
            .key_bindings(TextKeyBindings::for_platform(platform))
            .action(standard)
            .unwrap()
            .shortcut_list()
    };
    let parse = |text: &str| Shortcut::parse(text).unwrap();
    assert_eq!(
        shortcuts(KeyPlatform::Linux, StandardAction::Undo),
        [parse("Ctrl+Z")]
    );
    assert_eq!(
        shortcuts(KeyPlatform::Windows, StandardAction::Redo),
        [parse("Ctrl+Y"), parse("Ctrl+Shift+Z")]
    );
    assert_eq!(
        shortcuts(KeyPlatform::MacOS, StandardAction::Redo),
        [parse("Cmd+Shift+Z")]
    );
}

#[test]
fn an_action_is_not_checkable_until_made_so() {
    let plain = Action::new("&Reload", "view.reload");
    assert!(!plain.is_checkable());
    assert!(!plain.is_checked());

    let wrap = Action::new("&Word Wrap", "view.wrap").checkable();
    assert!(wrap.is_checkable());
    assert!(!wrap.is_checked());

    let bar = Action::new("Show &Toolbar", "view.bar").checked(true);
    assert!(bar.is_checkable(), "checked makes it checkable");
    assert!(bar.is_checked());
    bar.set_checkable(true);
    assert!(
        bar.is_checked(),
        "making it checkable again keeps its state"
    );
    bar.set_checkable(false);
    assert!(!bar.is_checkable());
    assert!(!bar.is_checked());
}

#[test]
fn triggering_toggles_then_calls_back_with_the_state() {
    let ui = Ui::new();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let record = seen.clone();
    let wrap = Action::new("&Word Wrap", "view.wrap")
        .checkable()
        .on_trigger(move |ctx| record.borrow_mut().push(ctx.checked));
    assert!(wrap.trigger(&ui, None));
    assert!(wrap.is_checked());
    assert!(wrap.trigger(&ui, None));
    assert!(!wrap.is_checked());
    assert_eq!(*seen.borrow(), [Some(true), Some(false)]);

    let plain_seen = Rc::new(Cell::new(Some(true)));
    let record = plain_seen.clone();
    let plain =
        Action::new("&Reload", "view.reload").on_trigger(move |ctx| record.set(ctx.checked));
    plain.trigger(&ui, None);
    assert_eq!(plain_seen.get(), None, "not checkable");
}

#[test]
fn a_disabled_action_does_not_toggle() {
    let ui = Ui::new();
    let wrap = Action::new("&Word Wrap", "view.wrap")
        .checked(true)
        .enabled(false);
    assert!(!wrap.trigger(&ui, None));
    assert!(wrap.is_checked());
}

#[test]
fn setting_the_state_calls_no_callbacks() {
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    let wrap = Action::new("&Word Wrap", "view.wrap")
        .checkable()
        .on_trigger(move |_| counter.set(counter.get() + 1));
    wrap.set_checked(true);
    assert!(wrap.is_checked());
    assert_eq!(calls.get(), 0);
}

#[test]
fn clones_share_the_state_and_shortcuts_toggle() {
    let ui = Ui::new();
    let wrap = Action::new("&Word Wrap", "view.wrap")
        .checkable()
        .shortcut(Shortcut::parse("Ctrl+W").unwrap());
    let menu_copy = wrap.clone();
    ui.add_action(wrap.clone());
    press(&ui, Key::Character('w'), Modifiers::CTRL);
    assert!(menu_copy.is_checked());
    press(&ui, Key::Character('w'), Modifiers::CTRL);
    assert!(!wrap.is_checked());
}

#[test]
fn a_hidden_action_takes_no_keys_but_can_be_triggered() {
    let ui = Ui::new();
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    let save = Action::new("&Save", "file.save")
        .shortcut(Shortcut::parse("Ctrl+S").unwrap())
        .visible(false)
        .on_trigger(move |_| counter.set(counter.get() + 1));
    ui.add_action(save.clone());
    press(&ui, Key::Character('s'), Modifiers::CTRL);
    press(&ui, Key::Character('s'), Modifiers::ALT);
    assert_eq!(calls.get(), 0, "neither its shortcut nor its mnemonic");
    assert!(save.trigger(&ui, None));
    assert_eq!(calls.get(), 1);
    save.set_visible(true);
    press(&ui, Key::Character('s'), Modifiers::CTRL);
    assert_eq!(calls.get(), 2);
}

#[test]
fn function_keys_parse_up_to_f20() {
    let parse = |text| Shortcut::parse(text);
    assert_eq!(parse("F1"), Some(Shortcut::new(Modifiers::NONE, Key::F1)));
    assert_eq!(parse("f12"), Some(Shortcut::new(Modifiers::NONE, Key::F12)));
    assert_eq!(
        parse("Ctrl+F5"),
        Some(Shortcut::new(Modifiers::CTRL, Key::F5))
    );
    assert_eq!(
        parse("Shift+F20"),
        Some(Shortcut::new(Modifiers::SHIFT, Key::F20))
    );
    assert_eq!(parse("F21"), None);
    assert_eq!(parse("F0"), None);
    assert_eq!(parse("Fx"), None);
    assert_eq!(
        parse("Ctrl+F"),
        Some(Shortcut::new(Modifiers::CTRL, Key::Character('f'))),
        "a lone F is the letter"
    );
}

#[test]
fn function_keys_are_written_as_f_and_their_number() {
    let shortcut = Shortcut::new(Modifiers::NONE, Key::F4);
    assert_eq!(shortcut.text(KeyPlatform::Linux), "F4");
    assert_eq!(shortcut.text(KeyPlatform::MacOS), "F4");
    let with_ctrl = Shortcut::new(Modifiers::CTRL, Key::F11);
    assert_eq!(with_ctrl.text(KeyPlatform::Windows), "Ctrl+F11");
    assert_eq!(
        Shortcut::parse(&with_ctrl.text(KeyPlatform::Linux)),
        Some(with_ctrl)
    );
}

#[test]
fn a_function_key_triggers_its_action() {
    let ui = Ui::new();
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    ui.add_action(
        Action::new("Increase count", "demo.count")
            .shortcut(Shortcut::new(Modifiers::NONE, Key::F4))
            .on_trigger(move |_| counter.set(counter.get() + 1)),
    );
    press(&ui, Key::F4, Modifiers::NONE);
    press(&ui, Key::F5, Modifiers::NONE);
    press(&ui, Key::F4, Modifiers::SHIFT);
    assert_eq!(calls.get(), 1, "F4 alone");
}

#[test]
fn function_keys_from_and_to_their_numbers() {
    assert_eq!(Key::function(1), Some(Key::F1));
    assert_eq!(Key::function(20), Some(Key::F20));
    assert_eq!(Key::function(0), None);
    assert_eq!(Key::function(21), None);
    assert_eq!(Key::F7.function_number(), Some(7));
    assert_eq!(Key::Home.function_number(), None);
    for (index, key) in Key::FUNCTION_KEYS.iter().enumerate() {
        assert_eq!(key.function_number(), Some(index as u8 + 1));
    }
}

#[test]
fn an_unnamed_action_gets_its_own_running_id() {
    let first = Action::unnamed("&First");
    let second = Action::unnamed("Second");
    assert!(first.id().starts_with("action."));
    assert_ne!(first.id(), second.id(), "each one gets its own id");
    assert_eq!(first.label(), "First");
    let hits = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = hits.clone();
    let third = Action::unnamed("Third").on_trigger(move |_| count.set(count.get() + 1));
    third.trigger(&Ui::new(), None);
    assert_eq!(hits.get(), 1);
}
