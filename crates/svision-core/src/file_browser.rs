// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The file browser: a folder's entries, shown as icons, as a list, or as a
//! table with size and time; buttons to go back, forward, up and home; and a
//! path field. Activating a folder opens it; activating a file reports its
//! path. Svision3's browser, without the dialog parts (file name, filter, OK
//! and Cancel) yet.

use std::{
    cell::{Cell, RefCell},
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::icons::mimetypes;
use crate::item_model::{Item, ItemModel, Selection};
use crate::table_model::TableModel;
use crate::{
    Align, Button, Column, ComboBox, IconGrid, Input, ListView, MouseButton, Row, Stack, TableView,
    Ui, WidgetHandle, icons,
};

/// One entry of a folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    /// The size of a file in bytes; 0 for a folder.
    pub size: u64,
    pub modified: Option<SystemTime>,
}

/// The entries of the folder `path`: folders first, then by name. Names that
/// start with a dot are hidden unless `show_hidden`.
pub fn read_directory(path: &Path, show_hidden: bool) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for item in fs::read_dir(path)? {
        let Ok(item) = item else {
            continue;
        };
        let name = item.file_name().to_string_lossy().into_owned();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        let metadata = item.metadata().ok();
        let is_dir = metadata.as_ref().is_some_and(|m| m.is_dir());
        let size = metadata
            .as_ref()
            .filter(|m| m.is_file())
            .map_or(0, |m| m.len());
        let modified = metadata.as_ref().and_then(|m| m.modified().ok());
        entries.push(Entry {
            name,
            is_dir,
            size,
            modified,
        });
    }
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

/// The folder a browser starts in: the user's home, else the root.
pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::path::MAIN_SEPARATOR_STR))
}

/// How the entries are shown. The icons are the first and the default, as in
/// svision3.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    Icons,
    List,
    Details,
}

impl ViewMode {
    /// The modes, in the order of the choice and of the pages.
    pub const ALL: [ViewMode; 3] = [ViewMode::Icons, ViewMode::List, ViewMode::Details];

    /// The name shown in the choice.
    pub fn label(self) -> &'static str {
        match self {
            ViewMode::Icons => "Icons",
            ViewMode::List => "List",
            ViewMode::Details => "Details",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|mode| *mode == self).unwrap_or(0)
    }
}

/// The entries of a folder, as a table with name, size and modified time, and
/// as items with their icons for the icon grid and the list.
#[derive(Debug, Default)]
pub struct DirectoryModel {
    entries: RefCell<Vec<Entry>>,
    revision: Cell<u64>,
}

impl DirectoryModel {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the entries, as a folder change does.
    pub fn set_entries(&self, entries: Vec<Entry>) {
        *self.entries.borrow_mut() = entries;
        self.revision.set(self.revision.get() + 1);
    }

    /// The entry in `row`.
    pub fn entry(&self, row: usize) -> Option<Entry> {
        self.entries.borrow().get(row).cloned()
    }

    /// All the entries, in the order shown.
    pub fn entries(&self) -> Vec<Entry> {
        self.entries.borrow().clone()
    }
}

/// The icon of an entry: a folder's or a file's.
fn icon_name(entry: &Entry) -> &'static str {
    if entry.is_dir {
        mimetypes::INODE_DIRECTORY
    } else {
        mimetypes::TEXT_X_GENERIC
    }
}

impl TableModel for DirectoryModel {
    fn row_count(&self) -> usize {
        self.entries.borrow().len()
    }

    fn column_count(&self) -> usize {
        3
    }

    fn header(&self, column: usize) -> String {
        match column {
            0 => "Name",
            1 => "Size",
            2 => "Modified",
            _ => "",
        }
        .to_string()
    }

    fn cell(&self, row: usize, column: usize) -> String {
        let entries = self.entries.borrow();
        let Some(entry) = entries.get(row) else {
            return String::new();
        };
        match column {
            0 => entry.name.clone(),
            1 if entry.is_dir => String::new(),
            1 => format_size(entry.size),
            2 => entry.modified.map(format_time).unwrap_or_default(),
            _ => String::new(),
        }
    }

    fn icon(&self, row: usize, column: usize) -> Option<String> {
        if column != 0 {
            return None;
        }
        let entries = self.entries.borrow();
        entries.get(row).map(|entry| icon_name(entry).to_string())
    }

    fn revision(&self) -> u64 {
        self.revision.get()
    }
}

impl ItemModel for DirectoryModel {
    fn len(&self) -> usize {
        self.entries.borrow().len()
    }

    fn item(&self, index: usize) -> Option<Item> {
        let entries = self.entries.borrow();
        let entry = entries.get(index)?;
        let icon = if entry.is_dir {
            mimetypes::INODE_DIRECTORY
        } else {
            mimetypes::TEXT_X_GENERIC
        };
        Some(Item::new(entry.name.clone()).icon(icon))
    }

    fn revision(&self) -> u64 {
        self.revision.get()
    }
}

/// A size in bytes, in B, KB, MB or GB.
fn format_size(bytes: u64) -> String {
    // FIXME: localization
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// A time as `YYYY-MM-DD HH:MM`, in UTC (the toolkit has no time zones yet).
fn format_time(time: SystemTime) -> String {
    let Ok(since_epoch) = time.duration_since(UNIX_EPOCH) else {
        return String::new();
    };
    let seconds = since_epoch.as_secs() as i64;
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let minutes = seconds.rem_euclid(86_400) / 60;
    // FIXME: localization
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        minutes / 60,
        minutes % 60
    )
}

/// The calendar date of a day count since 1970-01-01 (Howard Hinnant's
/// algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_based = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * march_based + 2) / 5 + 1) as u32;
    let month = if march_based < 10 {
        march_based + 3
    } else {
        march_based - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

type PathCallback = Box<dyn FnMut(&Path)>;
type SelectionCallback = Box<dyn FnMut(Option<&Path>)>;

/// Extensions as the browser keeps them: lowercase, without dots.
fn normalize_extensions<S: AsRef<str>>(extensions: impl IntoIterator<Item = S>) -> Vec<String> {
    extensions
        .into_iter()
        .map(|e| e.as_ref().trim_start_matches('.').to_ascii_lowercase())
        .collect()
}

/// Whether `name` has one of `extensions` (lowercase, without dots).
fn has_extension(name: &str, extensions: &[String]) -> bool {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extensions
                .iter()
                .any(|wanted| wanted.eq_ignore_ascii_case(extension))
        })
}

/// The widgets the browser updates when its folder or view changes.
struct Parts {
    grid: crate::TypedWidgetHandle<IconGrid>,
    list: crate::TypedWidgetHandle<ListView>,
    table: crate::TypedWidgetHandle<TableView>,
    views: crate::TypedWidgetHandle<Stack>,
    view_choice: crate::TypedWidgetHandle<ComboBox>,
    path: crate::TypedWidgetHandle<Input>,
    back: WidgetHandle,
    forward: WidgetHandle,
    up: WidgetHandle,
}

struct State {
    ui: Ui,
    model: Rc<DirectoryModel>,
    path: RefCell<PathBuf>,
    back: RefCell<Vec<PathBuf>>,
    forward: RefCell<Vec<PathBuf>>,
    show_hidden: Cell<bool>,
    /// Only folders are listed: a directory chooser's browser.
    dirs_only: bool,
    view: Cell<ViewMode>,
    on_file_activated: RefCell<Option<PathCallback>>,
    on_path_changed: RefCell<Option<PathCallback>>,
    /// Only files with these extensions are listed; empty: all of them.
    extensions: RefCell<Vec<String>>,
    /// The selected entry's path, when one is selected.
    selected: RefCell<Option<PathBuf>>,
    /// Set while `reload` changes the views.
    reloading: Cell<bool>,
    on_selection_changed: RefCell<Option<SelectionCallback>>,
    parts: RefCell<Option<Parts>>,
}

impl State {
    /// Runs `change`; when it reports a change, applies it: now, or once the
    /// event being delivered is over (`deferred`), since a widget that asks
    /// for it cannot be edited while it is handling the event.
    fn update(self: &Rc<Self>, deferred: bool, change: impl FnOnce(&State) -> bool) {
        if !change(self) {
            return;
        }
        if deferred {
            let weak = Rc::downgrade(self);
            self.ui.defer(move |_| {
                if let Some(state) = weak.upgrade() {
                    state.reload();
                }
            });
        } else {
            self.reload();
        }
    }

    /// Moves to `path`; `record` keeps the folder just left in the history.
    fn set_path(&self, path: PathBuf, record: bool) -> bool {
        if *self.path.borrow() == path {
            return false;
        }
        let previous = self.path.replace(path);
        if record {
            self.back.borrow_mut().push(previous);
            self.forward.borrow_mut().clear();
        }
        true
    }

    fn go_back(&self) -> bool {
        let Some(previous) = self.back.borrow_mut().pop() else {
            return false;
        };
        let current = self.path.replace(previous);
        self.forward.borrow_mut().push(current);
        true
    }

    fn go_forward(&self) -> bool {
        let Some(next) = self.forward.borrow_mut().pop() else {
            return false;
        };
        let current = self.path.replace(next);
        self.back.borrow_mut().push(current);
        true
    }

    fn go_up(&self) -> bool {
        let parent = self.path.borrow().parent().map(Path::to_path_buf);
        parent.is_some_and(|parent| self.set_path(parent, true))
    }

    /// Shows `mode`: now, or deferred as `set_view` asks.
    fn set_view(self: &Rc<Self>, mode: ViewMode, deferred: bool) {
        if deferred {
            let weak = Rc::downgrade(self);
            self.ui.defer(move |_| {
                if let Some(state) = weak.upgrade() {
                    state.show(mode);
                }
            });
        } else {
            self.show(mode);
        }
    }

    fn show(&self, mode: ViewMode) {
        self.view.set(mode);
        if let Some(parts) = self.parts.borrow().as_ref() {
            parts
                .views
                .edit(|views: &mut Stack| views.set_current(mode.index()));
            parts
                .view_choice
                .edit(|choice: &mut ComboBox| choice.set_selected(Some(mode.index())));
        }
        // The new view's own selection is the browser's.
        self.select(self.view_selection(mode));
    }

    /// The row selected in `mode`'s view, if any.
    fn view_selection(&self, mode: ViewMode) -> Option<usize> {
        let parts = self.parts.borrow();
        let parts = parts.as_ref()?;
        match mode {
            ViewMode::Icons => parts
                .grid
                .edit(|grid: &mut IconGrid| grid.selection().indices().iter().next().copied()),
            ViewMode::List => parts.list.edit(|list: &mut ListView| list.selected_index()),
            ViewMode::Details => parts
                .table
                .edit(|table: &mut TableView| table.selected_row()),
        }
    }

    /// A view reports its selection. While the browser reloads, the views
    /// report the clearing they get from inside their own changes: those are
    /// ignored, and `reload` reports the cleared selection itself.
    fn select_from_view(&self, row: Option<usize>) {
        if !self.reloading.get() {
            self.select(row);
        }
    }

    /// The entry at `row` is selected (or none): remembered and reported.
    fn select(&self, row: Option<usize>) {
        let path = row
            .and_then(|row| self.model.entry(row))
            .map(|entry| self.path.borrow().join(&entry.name));
        *self.selected.borrow_mut() = path.clone();
        if let Some(callback) = self.on_selection_changed.borrow_mut().as_mut() {
            callback(path.as_deref());
        }
    }

    /// Reads the folder again and shows it in every view and widget.
    fn reload(&self) {
        let path = self.path.borrow().clone();
        let mut entries = read_directory(&path, self.show_hidden.get()).unwrap_or_default();
        if self.dirs_only {
            entries.retain(|entry| entry.is_dir);
        }
        let extensions = self.extensions.borrow();
        if !extensions.is_empty() {
            entries.retain(|entry| entry.is_dir || has_extension(&entry.name, &extensions));
        }
        let names: Vec<String> = entries.iter().map(|entry| entry.name.clone()).collect();
        self.model.set_entries(entries);
        self.reloading.set(true);
        if let Some(parts) = self.parts.borrow().as_ref() {
            parts.table.edit(|table: &mut TableView| {
                table.set_selected_row(None);
                table.refresh();
            });
            parts.list.edit(|list: &mut ListView| list.set_items(names));
            parts
                .grid
                .edit(|grid: &mut IconGrid| grid.set_selection(Selection::new()));
            parts
                .path
                .edit(|input: &mut Input| input.set_text(path.display().to_string()));
            parts.back.set_enabled(!self.back.borrow().is_empty());
            parts.forward.set_enabled(!self.forward.borrow().is_empty());
            parts.up.set_enabled(path.parent().is_some());
        }
        self.reloading.set(false);
        self.select(None);
        if let Some(callback) = self.on_path_changed.borrow_mut().as_mut() {
            callback(&path);
        }
    }

    /// An entry was activated: a folder opens, a file is reported. `deferred`
    /// when a widget asks, as its event is still being delivered.
    fn activate(self: &Rc<Self>, row: usize, deferred: bool) {
        let Some(entry) = self.model.entry(row) else {
            return;
        };
        let target = self.path.borrow().join(&entry.name);
        if entry.is_dir {
            self.update(deferred, move |state| state.set_path(target, true));
        } else if let Some(callback) = self.on_file_activated.borrow_mut().as_mut() {
            callback(&target);
        }
    }
}

/// Builds a file browser: its folder, its view, and what it reports.
pub struct FileBrowser {
    start: PathBuf,
    view: ViewMode,
    show_hidden: bool,
    dirs_only: bool,
    extensions: Vec<String>,
    on_file_activated: Option<PathCallback>,
    on_path_changed: Option<PathCallback>,
    on_selection_changed: Option<SelectionCallback>,
}

impl FileBrowser {
    /// A browser that starts in `start`, in the icon view.
    pub fn new(start: impl Into<PathBuf>) -> Self {
        Self {
            start: start.into(),
            view: ViewMode::default(),
            show_hidden: false,
            dirs_only: false,
            extensions: Vec::new(),
            on_file_activated: None,
            on_path_changed: None,
            on_selection_changed: None,
        }
    }

    /// The view the browser starts in.
    pub fn view(mut self, mode: ViewMode) -> Self {
        self.view = mode;
        self
    }

    /// Lists only folders, as a directory chooser does: files are not shown.
    pub fn directories_only(mut self, on: bool) -> Self {
        self.dirs_only = on;
        self
    }

    /// Lists only files with these extensions (folders are always listed):
    /// without dots, in any case. Empty: all files.
    pub fn extensions<S: AsRef<str>>(mut self, extensions: impl IntoIterator<Item = S>) -> Self {
        self.extensions = normalize_extensions(extensions);
        self
    }

    /// Runs with the selected entry's path, a file or a folder, or `None`
    /// when nothing is selected, each time the selection changes.
    pub fn on_selection_changed(mut self, callback: impl FnMut(Option<&Path>) + 'static) -> Self {
        self.on_selection_changed = Some(Box::new(callback));
        self
    }

    /// Shows the hidden entries too.
    pub fn show_hidden(mut self, show: bool) -> Self {
        self.show_hidden = show;
        self
    }

    /// Runs with the path of a file when it is activated.
    pub fn on_file_activated(mut self, callback: impl FnMut(&Path) + 'static) -> Self {
        self.on_file_activated = Some(Box::new(callback));
        self
    }

    /// Runs with the folder each time it changes.
    pub fn on_path_changed(mut self, callback: impl FnMut(&Path) + 'static) -> Self {
        self.on_path_changed = Some(Box::new(callback));
        self
    }

    /// Adds the browser under `parent` and shows its folder.
    pub fn add(self, ui: &Ui, parent: &WidgetHandle) -> FileBrowserHandle {
        let state = Rc::new(State {
            ui: ui.clone(),
            model: Rc::new(DirectoryModel::new()),
            path: RefCell::new(self.start),
            back: RefCell::new(Vec::new()),
            forward: RefCell::new(Vec::new()),
            show_hidden: Cell::new(self.show_hidden),
            dirs_only: self.dirs_only,
            extensions: RefCell::new(self.extensions),
            selected: RefCell::new(None),
            reloading: Cell::new(false),
            on_selection_changed: RefCell::new(self.on_selection_changed),
            view: Cell::new(self.view),
            on_file_activated: RefCell::new(self.on_file_activated),
            on_path_changed: RefCell::new(self.on_path_changed),
            parts: RefCell::new(None),
        });
        // The callbacks hold the state strongly: the browser lives as long
        // as its widgets, even when the caller drops the handle. The cycle
        // (state, widgets, callbacks) lasts as long as the window does.
        let weak = state.clone();
        // The side buttons of a mouse go back and forward, wherever the
        // pointer is over the browser: a press the views do not use reaches here.
        let press_state = state.clone();
        let column = ui.add_child(
            parent,
            Column::new()
                .spacing(8.0)
                .padding(0.0)
                .margin(0.0)
                .on_press(move |_, button| match button {
                    MouseButton::Back => {
                        press_state.update(true, |s| s.go_back());
                        true
                    }
                    MouseButton::Forward => {
                        press_state.update(true, |s| s.go_forward());
                        true
                    }
                    _ => false,
                }),
        );

        // The button strip has no padding or margin: its buttons run to the
        // edges of the browser.
        let bar = ui.add_child(
            &column,
            Row::new()
                .spacing(6.0)
                .align(Align::Center)
                .padding(0.0)
                .margin(0.0),
        );
        // Each button runs its change on the browser, once the click is done.
        // The toolbar's buttons are icons only: each has its tooltip below.
        let button = |icon: &str, step: fn(&State) -> bool| {
            let weak = weak.clone();
            Button::new("").icon(icon).on_click(move |_| {
                let state = weak.clone();
                state.update(true, step);
            })
        };
        let back = ui.add_child(&bar, button(icons::actions::GO_PREVIOUS, State::go_back));
        let forward = ui.add_child(&bar, button(icons::actions::GO_NEXT, State::go_forward));
        let up = ui.add_child(&bar, button(icons::actions::GO_UP, State::go_up));
        let home = ui.add_child(
            &bar,
            Button::new("").icon(icons::actions::GO_HOME).on_click({
                let weak = weak.clone();
                move |_| {
                    let state = weak.clone();
                    let home = home_dir();
                    state.update(true, move |s| s.set_path(home, true));
                }
            }),
        );
        back.set_tooltip("Go back");
        forward.set_tooltip("Go forward");
        up.set_tooltip("Up one level");
        home.set_tooltip("Go to the home folder");
        let path = ui.add_child(
            &bar,
            Input::with_text(state.path.borrow().display().to_string()).on_submit({
                let weak = weak.clone();
                move |input: &Input, _| {
                    {
                        let state = weak.clone();
                        // A folder that exists opens; anything else keeps the
                        // folder, and reloading puts the path back in the field.
                        let typed = PathBuf::from(input.text());
                        state.update(true, move |s| {
                            let target = s.path.borrow().join(&typed);
                            if target.is_dir() {
                                s.set_path(target, true)
                            } else {
                                true
                            }
                        });
                    }
                }
            }),
        );
        let view_choice = ui.add_child(
            &bar,
            ComboBox::new(ViewMode::ALL.map(ViewMode::label))
                .selected(self.view.index())
                .on_change({
                    let weak = weak.clone();
                    move |index, _| {
                        let state = weak.clone();
                        state.set_view(ViewMode::ALL[index], true);
                    }
                }),
        );
        view_choice.set_tooltip("How the entries are shown");

        let views = ui.add_child(&column, Stack::new().current(self.view.index()));
        let grid = ui.add_child(
            &views,
            IconGrid::new(state.model.clone())
                .on_item_activated({
                    let weak = weak.clone();
                    move |row| {
                        let state = weak.clone();
                        state.activate(row, true);
                    }
                })
                .on_selection_changed({
                    let weak = weak.clone();
                    move |selected| weak.select_from_view(selected.iter().next().copied())
                }),
        );
        let list = ui.add_child(
            &views,
            ListView::new(Vec::<String>::new())
                .alternating(true)
                .on_activate({
                    let weak = weak.clone();
                    move |row| {
                        let state = weak.clone();
                        state.activate(row, true);
                    }
                })
                .on_selection_changed({
                    let weak = weak.clone();
                    move |row| weak.select_from_view(row)
                }),
        );
        let table = ui.add_child(
            &views,
            TableView::new(state.model.clone())
                .alternating(true)
                .on_activate({
                    let weak = weak.clone();
                    move |row| {
                        let state = weak.clone();
                        state.activate(row, true);
                    }
                })
                .on_selection_changed({
                    let weak = weak.clone();
                    move |row| weak.select_from_view(row)
                }),
        );

        *state.parts.borrow_mut() = Some(Parts {
            grid: grid.cast::<IconGrid>().expect("icon grid"),
            list: list.cast::<ListView>().expect("list view"),
            table: table.cast::<TableView>().expect("table view"),
            views: views.cast::<Stack>().expect("views"),
            view_choice: view_choice.cast::<ComboBox>().expect("view choice"),
            path: path.cast::<Input>().expect("path field"),
            back,
            forward,
            up,
        });
        state.reload();
        FileBrowserHandle { state }
    }
}

/// A browser in a window: where it is, and how to move it.
#[derive(Clone)]
pub struct FileBrowserHandle {
    state: Rc<State>,
}

impl FileBrowserHandle {
    /// The folder shown.
    pub fn path(&self) -> PathBuf {
        self.state.path.borrow().clone()
    }

    /// The selected entry's path, a file or a folder, if one is selected.
    pub fn selected(&self) -> Option<PathBuf> {
        self.state.selected.borrow().clone()
    }

    /// Lists only files with these extensions from now on, as
    /// [`FileBrowser::extensions`] does; empty: all files. Applied once the
    /// event being handled is over, so a widget can call it.
    pub fn set_extensions<S: AsRef<str>>(&self, extensions: impl IntoIterator<Item = S>) {
        let extensions = normalize_extensions(extensions);
        let state = self.state.clone();
        self.state.ui.defer(move |_| {
            *state.extensions.borrow_mut() = extensions;
            state.reload();
        });
    }

    /// The view shown.
    pub fn view(&self) -> ViewMode {
        self.state.view.get()
    }

    /// Shows the entries in `mode`.
    pub fn set_view(&self, mode: ViewMode) {
        self.state.set_view(mode, false);
    }

    /// Opens `path` as a new step of the history.
    pub fn navigate_to(&self, path: impl Into<PathBuf>) {
        let path = path.into();
        self.state
            .update(false, move |state| state.set_path(path, true));
    }

    /// Goes back in the history, if there is a step.
    pub fn back(&self) {
        self.state.update(false, |state| state.go_back());
    }

    /// Goes forward in the history, if there is a step.
    pub fn forward(&self) {
        self.state.update(false, |state| state.go_forward());
    }

    /// Goes to the parent folder, if there is one.
    pub fn up(&self) {
        self.state.update(false, |state| state.go_up());
    }

    /// The widget that shows the entries in `mode`, to place or inspect it.
    pub fn view_widget(&self, mode: ViewMode) -> Option<WidgetHandle> {
        let parts = self.state.parts.borrow();
        let parts = parts.as_ref()?;
        Some(match mode {
            ViewMode::Icons => parts.grid.handle(),
            ViewMode::List => parts.list.handle(),
            ViewMode::Details => parts.table.handle(),
        })
    }

    /// The Back button.
    pub fn back_button(&self) -> Option<WidgetHandle> {
        self.state
            .parts
            .borrow()
            .as_ref()
            .map(|parts| parts.back.clone())
    }

    /// The Up button.
    pub fn up_button(&self) -> Option<WidgetHandle> {
        self.state
            .parts
            .borrow()
            .as_ref()
            .map(|parts| parts.up.clone())
    }

    /// The choice of the view.
    pub fn view_choice(&self) -> Option<WidgetHandle> {
        self.state
            .parts
            .borrow()
            .as_ref()
            .map(|parts| parts.view_choice.handle())
    }

    /// The path field.
    pub fn path_field(&self) -> Option<WidgetHandle> {
        self.state
            .parts
            .borrow()
            .as_ref()
            .map(|parts| parts.path.handle())
    }

    /// The entries shown, in order.
    pub fn entries(&self) -> Vec<Entry> {
        self.state.model.entries()
    }

    /// Opens the entry in `row` as if it were activated: a folder opens, a
    /// file is reported to `on_file_activated`.
    pub fn open(&self, row: usize) {
        self.state.activate(row, false);
    }

    /// Shows the hidden entries, or not.
    pub fn set_show_hidden(&self, show: bool) {
        self.state.show_hidden.set(show);
        self.state.reload();
    }
}
