// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A file dialog: a window that asks for one file, as an open dialog does.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

use crate::{
    ComboBox, FileBrowserHandle, Size, Ui, ViewMode, WidgetHandle,
    file_browser::{FileBrowser, home_dir},
    prelude::*,
};

type ChooseCallback = Rc<dyn Fn(&Ui, &Path)>;

/// A named choice of file types: the files with these extensions are listed.
#[derive(Clone)]
struct Filter {
    label: String,
    extensions: Vec<String>,
}

impl Filter {
    /// The label with the globs it lists: `Images (*.png, *.jpg)`, or
    /// `All files (*)`. The extensions match in any case.
    fn display(&self) -> String {
        let globs = if self.extensions.is_empty() {
            "*".to_string()
        } else {
            self.extensions
                .iter()
                .map(|extension| format!("*.{extension}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        format!("{} ({globs})", self.label)
    }
}

/// A file dialog, laid out as an open dialog: the folder's files in a details
/// list, then the file name, Open and Cancel, then the choice of file types.
///
/// Clicking a file puts its name in the file name field; typing a name and
/// pressing Open (or Enter) opens that file, or goes into that folder. A
/// double click on a file opens it at once.
pub struct FileDialog {
    title: String,
    start: PathBuf,
    filters: Vec<Filter>,
    on_choose: Option<ChooseCallback>,
    layout_debug: bool,
}

impl FileDialog {
    /// A dialog titled `title`, starting in the home folder, listing all files.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            start: home_dir(),
            filters: Vec::new(),
            on_choose: None,
            layout_debug: false,
        }
    }

    /// The folder the dialog starts in.
    pub fn start_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.start = path.into();
        self
    }

    /// Adds a file type named `label`, listing the files with these
    /// extensions (without dots, in any case); empty: all files. The first
    /// one added is the one chosen at first. Without any, a single "All
    /// files" type is offered.
    pub fn filter<S: AsRef<str>>(
        mut self,
        label: impl Into<String>,
        extensions: impl IntoIterator<Item = S>,
    ) -> Self {
        self.filters.push(Filter {
            label: label.into(),
            extensions: extensions
                .into_iter()
                .map(|e| e.as_ref().trim_start_matches('.').to_ascii_lowercase())
                .collect(),
        });
        self
    }

    /// Shows the layout's guides over the dialog's widgets, as
    /// [`Ui::set_layout_debug`] does.
    pub fn layout_debug(mut self, on: bool) -> Self {
        self.layout_debug = on;
        self
    }

    /// Runs with the chosen file. The dialog's own [`Ui`] is passed in; the
    /// window closes after the callback returns.
    pub fn on_choose<F>(mut self, callback: F) -> Self
    where
        F: Fn(&Ui, &Path) + 'static,
    {
        self.on_choose = Some(Rc::new(callback));
        self
    }

    /// Opens the dialog in a window of its own.
    pub fn show(self, ui: &Ui) {
        let title = self.title.clone();
        ui.open_window(title, Size::new(760.0, 500.0), move |dialog| {
            self.build(dialog);
        });
    }

    /// Builds the window's widgets.
    fn build(self, dialog: &Ui) {
        // Escape cancels, as the title bar's close button does.
        let cancel = dialog.clone();
        dialog.set_layout_debug(self.layout_debug);
        let root = dialog.set_root(Column::new().spacing(0.0).padding(0.0).margin(0.0).on_key(
            move |_, key, _| {
                if key == Key::Escape {
                    cancel.request_close();
                    return true;
                }
                false
            },
        ));
        let choose = self.on_choose;
        let filters = if self.filters.is_empty() {
            vec![Filter {
                label: "All files".to_string(),
                extensions: Vec::new(),
            }]
        } else {
            self.filters
        };

        // The browser reports its selection before the name field exists:
        // the field is filled in below.
        let name_field: Rc<RefCell<Option<WidgetHandle>>> = Rc::default();

        let activated_ui = dialog.clone();
        let activated_choose = choose.clone();
        let selected_ui = dialog.clone();
        let browser = FileBrowser::new(self.start)
            .view(ViewMode::Details)
            .extensions(filters[0].extensions.clone())
            .on_selection_changed({
                let name_field = name_field.clone();
                move |selected| {
                    let name = selected
                        .and_then(Path::file_name)
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    // Applied after the event: the browser is still in it.
                    if let Some(field) = name_field.borrow().clone() {
                        selected_ui.defer(move |_| {
                            field.edit(|input: &mut Input| input.set_text(name));
                        });
                    }
                }
            })
            .on_file_activated(move |path| {
                finish(&activated_ui, activated_choose.as_ref(), path);
            })
            .add(dialog, &root);

        // The file name: a label and the field.
        let names = dialog.add_child(
            &root,
            Row::new().spacing(8.0).align(Align::Center).margin(0.0),
        );
        dialog.add_child(&names, Label::new("File name:"));
        let field = dialog.add_child(
            &names,
            Input::new().on_submit({
                let browser = browser.clone();
                let ui = dialog.clone();
                let choose = choose.clone();
                move |input, _| activate_name(&ui, &browser, input.text(), choose.as_ref())
            }),
        );
        *name_field.borrow_mut() = Some(field.clone());
        // The name field has the focus at first, as in an open dialog.
        field.request_focus();

        // The file type, then Open and Cancel at the right end of its row.
        let types = dialog.add_child(
            &root,
            Row::new().spacing(8.0).align(Align::Center).margin(0.0),
        );
        dialog.add_child(&types, Label::new("Files of type:"));
        let labels: Vec<String> = filters.iter().map(Filter::display).collect();
        let type_browser = browser.clone();
        dialog.add_child(
            &types,
            ComboBox::new(labels)
                .selected(0)
                .on_change(move |index, _| {
                    if let Some(filter) = filters.get(index) {
                        type_browser.set_extensions(&filter.extensions);
                    }
                }),
        );
        dialog.add_child(&types, Spacer::horizontal_stretch());
        let open_ui = dialog.clone();
        dialog.add_child(
            &types,
            Button::new("Open").on_click({
                let browser = browser.clone();
                let field = field.clone();
                move |_| {
                    let name = field
                        .edit(|input: &mut Input| input.text().to_string())
                        .unwrap_or_default();
                    activate_name(&open_ui, &browser, &name, choose.as_ref());
                }
            }),
        );
        let cancel_ui = dialog.clone();
        dialog.add_child(
            &types,
            Button::new("Cancel").on_click(move |_| cancel_ui.request_close()),
        );
    }
}

/// Opens the file named `name` in the browser's folder, or goes into it when
/// it is a folder. Nothing happens for a name that is neither.
fn activate_name(
    ui: &Ui,
    browser: &FileBrowserHandle,
    name: &str,
    choose: Option<&ChooseCallback>,
) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    let path = browser.path().join(name);
    if path.is_dir() {
        let browser = browser.clone();
        ui.defer(move |_| browser.navigate_to(path));
    } else if path.is_file() {
        finish(ui, choose, &path);
    }
}

/// Reports `path` to the callback, then closes the dialog.
fn finish(ui: &Ui, choose: Option<&ChooseCallback>, path: &Path) {
    if let Some(choose) = choose {
        choose(ui, path);
    }
    ui.request_close();
}
