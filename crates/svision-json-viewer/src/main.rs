// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Shows a window saved with Export to JSON ([`svision_core::json`]):
//! `svision-json-viewer window.json`.
//!
//! The window opens at the document's `"size"`, titled with its `"title"`
//! and in its `"style"` (`"Plasma"`, `"Windows 95"`) and `"dark"`, when it
//! has them. A loaded window has no code of its own: its actions log their
//! ids when triggered.

use std::{error::Error, path::Path, process::ExitCode};

use svision_backend_softbuffer::SoftbufferBackend;
use svision_core::{
    json::{serde_json, JsonObject, JsonRead, Value, WidgetLoader},
    prelude::*,
};
use svision_winit::{run, WindowConfig};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [path] = args.as_slice() else {
        eprintln!("usage: svision-json-viewer <file.json>");
        return ExitCode::FAILURE;
    };
    match view(Path::new(path)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("svision-json-viewer: {path}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn view(path: &Path) -> Result<(), Box<dyn Error>> {
    let text = std::fs::read_to_string(path)?;
    let document: Value = serde_json::from_str(&text)?;
    // Before opening a window: a document that cannot load says so here.
    Ui::new().load_json(&document, &WidgetLoader::new())?;
    let window = document.as_object().cloned().unwrap_or_default();

    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    let title = window.get_str("title").unwrap_or(&file_name).to_string();
    let size = window.get_object("size").cloned().unwrap_or_default();
    let width = size.get_f32("width").unwrap_or(800.0);
    let height = size.get_f32("height").unwrap_or(600.0);
    let config = WindowConfig::default().title(title).size(width, height);
    run::<SoftbufferBackend, _>(config, move |ui| show(ui, &window))
}

fn show(ui: &Ui, window: &JsonObject) {
    let style = window
        .get_str("style")
        .and_then(|name| Style::ALL.into_iter().find(|style| style.name() == name));
    if let Some(style) = style {
        ui.set_theme(style.theme(window.get_bool("dark").unwrap_or(false)));
    }
    let loader = WidgetLoader::new().on_trigger(|id, _ctx| {
        eprintln!("[viewer] action triggered: {id}");
    });
    if let Err(error) = ui.load_json(&Value::Object(window.clone()), &loader) {
        // Loaded once already: only if the file changed meanwhile.
        eprintln!("[viewer] {error}");
    }
    for warning in loader.warnings() {
        eprintln!("[viewer] {warning}");
    }
}
