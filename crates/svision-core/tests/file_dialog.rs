// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A file dialog: its list shows the files of the chosen type, a click fills
//! the file name, and Open, Enter or a double click chooses the file.

use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    process,
    rc::Rc,
};

use svision_core::prelude::*;
use svision_core::{ComboBox, FileDialog, Input, TableView, Widget, WidgetHandle};

/// A folder made for one test, removed when it ends: a `sub` folder, then
/// `beta.txt` and `gamma.md`, which is how the details list shows them.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("svision-dialog-{}-{tag}", process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("beta.txt"), "b").unwrap();
        fs::write(root.join("gamma.md"), "g").unwrap();
        Scratch(root)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// An open dialog built for a test: its window, and the parts the tests use.
struct Open {
    dialog: Ui,
    root: WidgetHandle,
    table: WidgetHandle,
    field: WidgetHandle,
    open: WidgetHandle,
    chosen: Rc<RefCell<Vec<PathBuf>>>,
}

/// Opens a dialog on `scratch` with one filter per `(label, extensions)`.
fn open_dialog(scratch: &Scratch, filters: &[(&str, &[&str])]) -> Open {
    let main = Ui::new();
    let chosen: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let log = chosen.clone();
    let mut dialog = FileDialog::new("Open")
        .start_path(scratch.path())
        .on_choose(move |_, path| log.borrow_mut().push(path.to_path_buf()));
    for (label, extensions) in filters {
        dialog = dialog.filter(*label, extensions.iter().copied());
    }
    dialog.show(&main);
    let request = main.take_window_requests().pop().expect("the dialog");

    let dialog = Ui::new();
    dialog.set_size(Size::new(760.0, 500.0));
    (request.build)(&dialog);
    dialog.layout();

    let root = dialog.root().expect("the dialog's root");
    // The root holds the browser, the names row, then the types row. The
    // names row: the File name label and the field. The types row: its
    // label, the choice, a spacer, Open, Cancel.
    let names = root.children()[1].clone();
    let field = names.children()[1].clone();
    let open = root.children()[2].children()[3].clone();
    let table = find::<TableView>(&root).expect("the details list");
    Open {
        dialog,
        root,
        table,
        field,
        open,
        chosen,
    }
}

/// The first widget of type `T` under `handle`, searching depth first.
fn find<T: Widget>(handle: &WidgetHandle) -> Option<WidgetHandle> {
    if handle.edit(|_: &mut T| ()).is_some() {
        return Some(handle.clone());
    }
    handle.children().iter().find_map(|child| find::<T>(child))
}

fn click(ui: &Ui, at: Point) {
    ui.dispatch(Event::MouseDown {
        position: at,
        button: MouseButton::Left,
    });
    ui.dispatch(Event::MouseUp {
        position: at,
        button: MouseButton::Left,
    });
}

fn centre(widget: &WidgetHandle) -> Point {
    let bounds = widget.bounds();
    Point::new(
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    )
}

/// A point on row `index` of the details list: the header is above it.
fn row_point(dialog: &Ui, table: &WidgetHandle, index: usize) -> Point {
    let bounds = table.bounds();
    let item = dialog.theme().list_item_height();
    Point::new(bounds.x + 20.0, bounds.y + item * (1.5 + index as f32))
}

fn click_row(open: &Open, index: usize) {
    click(&open.dialog, row_point(&open.dialog, &open.table, index));
}

fn double_click_row(open: &Open, index: usize) {
    let at = row_point(&open.dialog, &open.table, index);
    click(&open.dialog, at);
    click(&open.dialog, at);
}

fn field_text(open: &Open) -> String {
    open.field
        .edit(|input: &mut Input| input.text().to_string())
        .unwrap_or_default()
}

fn type_name(open: &Open, name: &str) {
    open.field.edit(|input: &mut Input| input.set_text(name));
}

#[test]
fn a_click_fills_the_name_and_open_chooses_it() {
    let scratch = Scratch::new("open");
    let open = open_dialog(&scratch, &[("Text", &["txt"])]);
    // Folders come first: sub, then beta.txt.
    click_row(&open, 1);
    assert_eq!(field_text(&open), "beta.txt");
    click(&open.dialog, centre(&open.open));
    assert_eq!(*open.chosen.borrow(), [scratch.path().join("beta.txt")]);
    assert!(
        open.dialog.take_close_request(),
        "the dialog closes after a choice"
    );
}

#[test]
fn a_double_click_on_a_file_chooses_it() {
    let scratch = Scratch::new("activate");
    let open = open_dialog(&scratch, &[("Text", &["md", "txt"])]);
    double_click_row(&open, 1);
    assert_eq!(*open.chosen.borrow(), [scratch.path().join("beta.txt")]);
}

#[test]
fn a_typed_name_is_chosen_on_enter() {
    let scratch = Scratch::new("enter");
    let open = open_dialog(&scratch, &[("Text", &["txt"])]);
    type_name(&open, "beta.txt");
    open.field.request_focus();
    open.dialog.dispatch(Event::KeyDown {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    });
    assert_eq!(*open.chosen.borrow(), [scratch.path().join("beta.txt")]);
}

#[test]
fn a_typed_folder_name_goes_into_the_folder() {
    let scratch = Scratch::new("folder");
    let open = open_dialog(&scratch, &[("Text", &["txt"])]);
    type_name(&open, "sub");
    click(&open.dialog, centre(&open.open));
    assert!(open.chosen.borrow().is_empty(), "a folder is not chosen");
    let path = find::<Input>(&open.root).expect("the path field");
    let shown = path.edit(|input: &mut Input| input.text().to_string());
    assert_eq!(
        shown,
        Some(scratch.path().join("sub").display().to_string())
    );
}

#[test]
fn a_name_left_behind_by_a_folder_is_cleared() {
    let scratch = Scratch::new("navigate");
    let open = open_dialog(&scratch, &[]);
    click_row(&open, 1);
    assert_eq!(field_text(&open), "beta.txt");
    double_click_row(&open, 0);
    assert_eq!(field_text(&open), "", "the new folder has no selection");
    click(&open.dialog, centre(&open.open));
    assert!(open.chosen.borrow().is_empty());
}

#[test]
fn the_file_type_choice_changes_the_files_listed() {
    let scratch = Scratch::new("filter");
    let open = open_dialog(&scratch, &[("Markdown", &["md"]), ("All files", &[])]);
    // Markdown first: sub, then gamma.md.
    // The root's third child is the types row: its label, then the choice.
    let combo = open.root.children()[2].children()[1].clone();
    assert!(combo.edit(|_: &mut ComboBox| ()).is_some());
    combo.request_focus();
    open.dialog.dispatch(Event::KeyDown {
        key: Key::Down,
        modifiers: Modifiers::default(),
    });
    // All files: sub, beta.txt, gamma.md.
    double_click_row(&open, 1);
    assert_eq!(*open.chosen.borrow(), [scratch.path().join("beta.txt")]);
}

#[test]
fn escape_cancels_the_dialog_without_a_choice() {
    let scratch = Scratch::new("escape");
    let open = open_dialog(&scratch, &[]);
    open.dialog.dispatch(Event::KeyDown {
        key: Key::Escape,
        modifiers: Modifiers::default(),
    });
    assert!(open.dialog.take_close_request(), "Escape closes the dialog");
    assert!(open.chosen.borrow().is_empty());
}

#[test]
fn escape_cancels_when_the_name_field_has_the_focus() {
    let scratch = Scratch::new("escape-field");
    let open = open_dialog(&scratch, &[]);
    open.field.request_focus();
    open.dialog.dispatch(Event::KeyDown {
        key: Key::Escape,
        modifiers: Modifiers::default(),
    });
    assert!(open.dialog.take_close_request(), "Escape closes the dialog");
}
