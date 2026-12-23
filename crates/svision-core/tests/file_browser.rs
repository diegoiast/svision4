// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The file browser: a folder's entries, its history, and what activating an
//! entry does. The folders are scratch ones, removed after each test.

use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    process,
    rc::Rc,
};

use svision_core::prelude::*;
use svision_core::{
    FileBrowser, FileBrowserHandle, IconGrid, Input, ViewMode, Widget, WidgetHandle, read_directory,
};

/// A folder made for one test, removed when it ends.
struct Scratch(PathBuf);

impl Scratch {
    /// The folder `tag`, with `alpha/` and `Zeta/` folders, `beta.txt` (2 KiB)
    /// and a hidden `.hidden` file; `Zeta/` holds `inner.txt`.
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("svision-browser-{}-{tag}", process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("alpha")).unwrap();
        fs::create_dir_all(root.join("Zeta")).unwrap();
        fs::write(root.join("Zeta").join("inner.txt"), "x").unwrap();
        fs::write(root.join("beta.txt"), vec![b'b'; 2048]).unwrap();
        fs::write(root.join(".hidden"), "h").unwrap();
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

fn names(entries: &[svision_core::Entry]) -> Vec<String> {
    entries.iter().map(|entry| entry.name.clone()).collect()
}

/// A window with a browser on `start`.
fn browser(start: &Path) -> (Ui, FileBrowserHandle) {
    let ui = Ui::new();
    ui.set_size(Size::new(500.0, 400.0));
    let root = ui.set_root(Column::new());
    let handle = FileBrowser::new(start).add(&ui, &root);
    (ui, handle)
}

#[test]
fn folders_come_first_by_name_and_dot_files_are_hidden_unless_asked() {
    let scratch = Scratch::new("reader");
    let shown = read_directory(scratch.path(), false).unwrap();
    assert_eq!(names(&shown), ["Zeta", "alpha", "beta.txt"]);
    let all = read_directory(scratch.path(), true).unwrap();
    assert_eq!(names(&all), ["Zeta", "alpha", ".hidden", "beta.txt"]);
}

#[test]
fn a_file_has_its_size_and_a_folder_none() {
    let scratch = Scratch::new("sizes");
    let entries = read_directory(scratch.path(), false).unwrap();
    let beta = entries.iter().find(|e| e.name == "beta.txt").unwrap();
    assert_eq!(beta.size, 2048);
    assert!(!beta.is_dir);
    let zeta = entries.iter().find(|e| e.name == "Zeta").unwrap();
    assert!(zeta.is_dir);
}

#[test]
fn the_browser_starts_in_its_folder() {
    let scratch = Scratch::new("start");
    let (_ui, browser) = browser(scratch.path());
    assert_eq!(browser.path(), scratch.path());
    assert_eq!(names(&browser.entries()), ["Zeta", "alpha", "beta.txt"]);
}

#[test]
fn the_history_goes_back_and_forward_and_up() {
    let scratch = Scratch::new("history");
    let (_ui, browser) = browser(scratch.path());
    let zeta = scratch.path().join("Zeta");
    browser.navigate_to(&zeta);
    assert_eq!(browser.path(), zeta);
    assert_eq!(names(&browser.entries()), ["inner.txt"]);
    browser.back();
    assert_eq!(browser.path(), scratch.path());
    browser.forward();
    assert_eq!(browser.path(), zeta);
    browser.up();
    assert_eq!(browser.path(), scratch.path());
}

#[test]
fn opening_a_folder_enters_it_and_opening_a_file_reports_it() {
    let scratch = Scratch::new("open");
    let reported = Rc::new(RefCell::new(Vec::new()));
    let seen = reported.clone();
    let ui = Ui::new();
    ui.set_size(Size::new(500.0, 400.0));
    let root = ui.set_root(Column::new());
    let browser = FileBrowser::new(scratch.path())
        .on_file_activated(move |path| seen.borrow_mut().push(path.to_path_buf()))
        .add(&ui, &root);

    let beta = browser
        .entries()
        .iter()
        .position(|entry| entry.name == "beta.txt")
        .unwrap();
    browser.open(beta);
    assert_eq!(*reported.borrow(), [scratch.path().join("beta.txt")]);
    assert_eq!(
        browser.path(),
        scratch.path(),
        "a file does not move the browser"
    );

    let zeta = browser
        .entries()
        .iter()
        .position(|entry| entry.name == "Zeta")
        .unwrap();
    browser.open(zeta);
    assert_eq!(browser.path(), scratch.path().join("Zeta"));
}

#[test]
fn hidden_entries_appear_when_shown() {
    let scratch = Scratch::new("hidden");
    let (_ui, browser) = browser(scratch.path());
    assert!(!names(&browser.entries()).contains(&".hidden".to_string()));
    browser.set_show_hidden(true);
    assert!(names(&browser.entries()).contains(&".hidden".to_string()));
}

#[test]
fn the_path_callback_runs_on_each_change_of_folder() {
    let scratch = Scratch::new("callback");
    let changes = Rc::new(RefCell::new(0));
    let count = changes.clone();
    let ui = Ui::new();
    ui.set_size(Size::new(500.0, 400.0));
    let root = ui.set_root(Column::new());
    let browser = FileBrowser::new(scratch.path())
        .on_path_changed(move |_| *count.borrow_mut() += 1)
        .add(&ui, &root);
    assert_eq!(*changes.borrow(), 1, "the starting folder is shown");
    browser.navigate_to(scratch.path().join("Zeta"));
    assert_eq!(*changes.borrow(), 2);
}

/// A press and release at `at`, as a click.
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

/// A window of `width` by `height` with a browser on `start`, in `mode`.
fn window(start: &Path, mode: ViewMode, width: f32, height: f32) -> (Ui, FileBrowserHandle) {
    let ui = Ui::new();
    ui.set_size(Size::new(width, height));
    let root = ui.set_root(Column::new().padding(16.0));
    let browser = FileBrowser::new(start).view(mode).add(&ui, &root);
    ui.layout();
    (ui, browser)
}

#[test]
fn the_views_and_the_path_field_fill_the_window_and_follow_its_size() {
    let scratch = Scratch::new("layout");
    let (ui, browser) = window(scratch.path(), ViewMode::Details, 800.0, 600.0);
    let table = browser.view_widget(ViewMode::Details).unwrap();
    let small = table.bounds();
    assert!(small.height > 300.0, "the table is {} tall", small.height);
    assert!(small.width > 700.0, "the table is {} wide", small.width);
    let path = browser.path_field().unwrap().bounds();
    assert!(path.width > 200.0, "the path field is {} wide", path.width);

    ui.set_size(Size::new(1000.0, 700.0));
    ui.layout();
    let big = table.bounds();
    assert!(big.width > small.width, "the table grows with the window");
    assert!(big.height > small.height, "the table grows with the window");
    assert!(browser.path_field().unwrap().bounds().width > path.width);
}

#[test]
fn a_double_click_on_a_folder_in_the_list_opens_it() {
    let scratch = Scratch::new("list-click");
    let (ui, browser) = window(scratch.path(), ViewMode::List, 800.0, 600.0);
    let list = browser.view_widget(ViewMode::List).unwrap();
    let bounds = list.bounds();
    // The first row is Zeta/, the folder that sorts first.
    let row = Point::new(
        bounds.x + 20.0,
        bounds.y + ui.theme().list_item_height() * 0.5,
    );
    click(&ui, row);
    assert_eq!(browser.path(), scratch.path(), "one click only selects");
    click(&ui, row);
    assert_eq!(browser.path(), scratch.path().join("Zeta"));
}

#[test]
fn a_double_click_on_a_folder_in_the_details_table_opens_it() {
    let scratch = Scratch::new("table-click");
    let (ui, browser) = window(scratch.path(), ViewMode::Details, 800.0, 600.0);
    let table = browser.view_widget(ViewMode::Details).unwrap();
    let bounds = table.bounds();
    // The header is the first row; Zeta/ is the first row under it.
    let item = ui.theme().list_item_height();
    let row = Point::new(bounds.x + 20.0, bounds.y + item * 1.5);
    click(&ui, row);
    click(&ui, row);
    assert_eq!(browser.path(), scratch.path().join("Zeta"));
}

#[test]
fn the_back_button_goes_back_when_clicked() {
    let scratch = Scratch::new("back-click");
    let (ui, browser) = window(scratch.path(), ViewMode::Icons, 800.0, 600.0);
    browser.navigate_to(scratch.path().join("Zeta"));
    let back = browser.back_button().unwrap();
    assert!(back.is_enabled());
    click(&ui, centre(&back));
    assert_eq!(browser.path(), scratch.path());
}

/// Types `text` into the path field and presses Enter in it.
fn type_path_and_enter(ui: &Ui, browser: &FileBrowserHandle, text: &str) {
    let field = browser.path_field().unwrap();
    field.request_focus();
    field.edit(|input: &mut Input| input.set_text(text));
    ui.dispatch(Event::KeyDown {
        key: Key::Enter,
        modifiers: Modifiers::NONE,
    });
}

#[test]
fn a_folder_typed_in_the_path_field_opens_on_enter() {
    let scratch = Scratch::new("typed");
    let (ui, browser) = window(scratch.path(), ViewMode::Icons, 800.0, 600.0);
    let zeta = scratch.path().join("Zeta");
    type_path_and_enter(&ui, &browser, &zeta.display().to_string());
    assert_eq!(browser.path(), zeta);
    assert_eq!(names(&browser.entries()), ["inner.txt"]);
    browser.back();
    assert_eq!(
        browser.path(),
        scratch.path(),
        "a typed folder is a history step"
    );
}

#[test]
fn a_relative_path_is_taken_from_the_current_folder() {
    let scratch = Scratch::new("relative");
    let (ui, browser) = window(scratch.path(), ViewMode::Icons, 800.0, 600.0);
    type_path_and_enter(&ui, &browser, "Zeta");
    assert_eq!(browser.path(), scratch.path().join("Zeta"));
}

#[test]
fn a_path_that_is_not_a_folder_keeps_the_folder_and_restores_the_field() {
    let scratch = Scratch::new("missing");
    let (ui, browser) = window(scratch.path(), ViewMode::Icons, 800.0, 600.0);
    let missing = scratch.path().join("no-such-folder");
    type_path_and_enter(&ui, &browser, &missing.display().to_string());
    assert_eq!(browser.path(), scratch.path());
    let shown = browser
        .path_field()
        .unwrap()
        .edit(|input: &mut Input| input.text().to_string());
    assert_eq!(shown, Some(scratch.path().display().to_string()));
}

#[test]
fn a_double_click_on_a_folder_icon_opens_it() {
    let scratch = Scratch::new("icon-click");
    let (ui, browser) = window(scratch.path(), ViewMode::Icons, 800.0, 600.0);
    let grid = browser.view_widget(ViewMode::Icons).unwrap();
    let cell = grid
        .edit(|grid: &mut IconGrid| grid.cell_rect(0))
        .flatten()
        .expect("Zeta has a cell");
    let origin = grid.bounds();
    let centre = Point::new(
        origin.x + cell.x + cell.width / 2.0,
        origin.y + cell.y + cell.height / 2.0,
    );
    click(&ui, centre);
    assert_eq!(browser.path(), scratch.path(), "one click only selects");
    click(&ui, centre);
    assert_eq!(browser.path(), scratch.path().join("Zeta"));
}

/// The first widget of type `T` under `handle`, searching depth first.
fn find<T: Widget>(handle: &WidgetHandle) -> Option<WidgetHandle> {
    if handle.edit(|_: &mut T| ()).is_some() {
        return Some(handle.clone());
    }
    handle.children().iter().find_map(|child| find::<T>(child))
}

#[test]
fn the_browser_works_when_its_handle_is_dropped_as_the_demo_drops_it() {
    // The demo keeps no handle: the browser must live on in its widgets.
    let scratch = Scratch::new("dropped");
    let ui = Ui::new();
    ui.set_size(Size::new(800.0, 600.0));
    let root = ui.set_root(Column::new().padding(16.0));
    let _ = FileBrowser::new(scratch.path()).add(&ui, &root);
    ui.layout();

    let grid = find::<IconGrid>(&root).expect("the icon grid");
    let field = find::<Input>(&root).expect("the path field");
    let cell = grid
        .edit(|grid: &mut IconGrid| grid.cell_rect(0))
        .flatten()
        .expect("Zeta has a cell");
    let bounds = grid.bounds();
    let centre = Point::new(
        bounds.x + cell.x + cell.width / 2.0,
        bounds.y + cell.y + cell.height / 2.0,
    );
    click(&ui, centre);
    click(&ui, centre);
    let shown = field.edit(|input: &mut Input| input.text().to_string());
    assert_eq!(
        shown,
        Some(scratch.path().join("Zeta").display().to_string())
    );
}

/// A press and release of `button` at `at`.
fn press_with(ui: &Ui, at: Point, button: MouseButton) {
    ui.dispatch(Event::MouseDown {
        position: at,
        button,
    });
    ui.dispatch(Event::MouseUp {
        position: at,
        button,
    });
}

#[test]
fn the_side_buttons_go_back_and_forward_over_the_views() {
    for mode in [ViewMode::Icons, ViewMode::Details] {
        let scratch = Scratch::new("side-buttons");
        let (ui, browser) = window(scratch.path(), mode, 800.0, 600.0);
        let zeta = scratch.path().join("Zeta");
        browser.navigate_to(&zeta);
        let view = browser.view_widget(mode).unwrap();
        let over_view = centre(&view);

        press_with(&ui, over_view, MouseButton::Back);
        assert_eq!(browser.path(), scratch.path(), "{mode:?}: back");
        press_with(&ui, over_view, MouseButton::Forward);
        assert_eq!(browser.path(), zeta, "{mode:?}: forward");
    }
}

#[test]
fn a_right_click_does_not_move_the_browser() {
    let scratch = Scratch::new("right-click");
    let (ui, browser) = window(scratch.path(), ViewMode::Details, 800.0, 600.0);
    browser.navigate_to(scratch.path().join("Zeta"));
    let view = browser.view_widget(ViewMode::Details).unwrap();
    press_with(&ui, centre(&view), MouseButton::Right);
    assert_eq!(browser.path(), scratch.path().join("Zeta"));
}

#[test]
fn a_directories_only_browser_lists_folders_and_opens_them() {
    let scratch = Scratch::new("dirs-only");
    let ui = Ui::new();
    ui.set_size(Size::new(800.0, 600.0));
    let root = ui.set_root(Column::new().padding(16.0));
    let browser = FileBrowser::new(scratch.path())
        .directories_only(true)
        .add(&ui, &root);
    assert_eq!(names(&browser.entries()), ["Zeta", "alpha"]);
    browser.open(0);
    assert_eq!(browser.path(), scratch.path().join("Zeta"));
    // Zeta holds only a file, which this browser does not list.
    assert!(browser.entries().is_empty());
}

/// The names of the entries a browser on `start` lists with `extensions`.
fn names_with(start: &Path, extensions: &[&str]) -> Vec<String> {
    let ui = Ui::new();
    ui.set_size(Size::new(800.0, 600.0));
    let root = ui.set_root(Column::new().padding(16.0));
    let browser = FileBrowser::new(start)
        .extensions(extensions.iter().copied())
        .add(&ui, &root);
    browser
        .entries()
        .into_iter()
        .map(|entry| entry.name)
        .collect()
}

#[test]
fn extensions_list_the_matching_files_and_every_folder() {
    let scratch = Scratch::new("extensions");
    // Folders come first, as the browser always lists them.
    assert_eq!(names_with(scratch.path(), &["md"]), ["Zeta", "alpha"]);
    assert_eq!(
        names_with(scratch.path(), &["TXT"]),
        ["Zeta", "alpha", "beta.txt"],
        "the extension matches in any case"
    );
    assert_eq!(
        names_with(scratch.path(), &[]),
        ["Zeta", "alpha", "beta.txt"],
        "no extensions: every file"
    );
}

#[test]
fn the_selection_is_reported_and_cleared_when_the_folder_changes() {
    let scratch = Scratch::new("selection");
    let reported: Rc<RefCell<Vec<Option<PathBuf>>>> = Rc::default();
    let ui = Ui::new();
    ui.set_size(Size::new(800.0, 600.0));
    let root = ui.set_root(Column::new().padding(16.0));
    let log = reported.clone();
    let browser = FileBrowser::new(scratch.path())
        .on_selection_changed(move |path| log.borrow_mut().push(path.map(Path::to_path_buf)))
        .add(&ui, &root);
    ui.layout();

    let grid = browser.view_widget(ViewMode::Icons).unwrap();
    // Folders come first: beta.txt is the third icon.
    let cell = grid
        .edit(|grid: &mut IconGrid| grid.cell_rect(2))
        .flatten()
        .expect("beta.txt has a cell");
    let origin = grid.bounds();
    click(
        &ui,
        Point::new(
            origin.x + cell.x + cell.width / 2.0,
            origin.y + cell.y + cell.height / 2.0,
        ),
    );
    assert_eq!(browser.selected(), Some(scratch.path().join("beta.txt")));

    browser.open(0);
    assert_eq!(browser.selected(), None, "a new folder has no selection");
    assert_eq!(reported.borrow().last(), Some(&None));
}

#[test]
fn set_extensions_changes_the_listed_files_after_the_event() {
    let scratch = Scratch::new("set-extensions");
    let ui = Ui::new();
    ui.set_size(Size::new(800.0, 600.0));
    let root = ui.set_root(Column::new().padding(16.0));
    let browser = FileBrowser::new(scratch.path())
        .extensions(["txt"])
        .add(&ui, &root);
    assert_eq!(
        names_with(scratch.path(), &["txt"]),
        ["Zeta", "alpha", "beta.txt"]
    );

    browser.set_extensions(["md"]);
    // The change waits for the event being handled: any event runs it.
    ui.dispatch(Event::CursorLeft);
    let names: Vec<String> = browser.entries().into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["Zeta", "alpha"]);
}

#[test]
fn the_view_choice_keeps_its_width_when_the_window_is_narrow() {
    let scratch = Scratch::new("view-choice");
    let (wide, browser) = window(scratch.path(), ViewMode::Icons, 800.0, 600.0);
    wide.layout();
    let natural = browser
        .view_choice()
        .expect("the view choice")
        .bounds()
        .width;

    let (narrow, browser) = window(scratch.path(), ViewMode::Icons, 220.0, 600.0);
    narrow.layout();
    let shrunk = browser
        .view_choice()
        .expect("the view choice")
        .bounds()
        .width;
    assert!(
        shrunk >= natural,
        "the view choice is {shrunk} wide in a narrow window, {natural} in a wide one"
    );
}
