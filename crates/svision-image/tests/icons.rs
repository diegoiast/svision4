// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Action icons: found by the host's icon finder, loaded by the codecs, and
//! shown by buttons beside their text.

use std::{path::PathBuf, rc::Rc};

use svision_core::{Action, Button, Row, Size, Ui, icons, json};
use svision_image::SvgCodec;

/// The demo's bundled icon, at 16 pixels: in the repository, so it is there
/// on every platform.
fn bundled_icon() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../svision-demo/icons/win11/16/actions/document-open.svg")
}

fn ui_with_finder() -> Ui {
    let path = bundled_icon();
    assert!(path.exists(), "missing {path:?}");
    let ui = Ui::new();
    ui.image_codecs().add(Rc::new(SvgCodec));
    ui.set_icon_finder(Some(Rc::new(move |name: &str, _size: u16| {
        (name == icons::actions::DOCUMENT_OPEN).then(|| path.clone())
    })));
    ui.set_size(Size::new(400.0, 100.0));
    ui
}

#[test]
fn the_finder_names_the_icon_and_the_codecs_load_it() {
    let ui = ui_with_finder();
    let icon = ui
        .icon(icons::actions::DOCUMENT_OPEN, 16)
        .expect("found and loaded");
    assert_eq!((icon.width(), icon.height()), (16, 16));
    assert!(ui.icon("no-such-icon", 16).is_none());
}

#[test]
fn a_button_with_an_icon_is_wider_by_the_icon_and_its_gap() {
    let ui = ui_with_finder();
    let plain = Action::new("Open", "open");
    let with_icon = Action::new("Open", "open-icon").icon(icons::actions::DOCUMENT_OPEN);
    // A row, not a column: a column stretches its children to its width.
    let root = ui.set_root(Row::new().spacing(0.0).padding(0.0).margin(0.0));
    let a = ui.add_child(&root, Button::new("Open").action(plain));
    let b = ui.add_child(&root, Button::new("Open").action(with_icon));
    ui.layout();
    let gap = ui.theme().icon_gap();
    let extra = b.bounds().width - a.bounds().width;
    let icon = f32::from(ui.theme().icon_size());
    assert!((extra - (icon + gap)).abs() < 0.01, "extra width {extra}");
}

#[test]
fn an_action_keeps_its_icon_name_in_json() {
    let action = Action::new("Open", "open").icon("my-own-icon");
    assert_eq!(action.icon_name().as_deref(), Some("my-own-icon"));
    let value = json::action_to_json(&action);
    assert_eq!(
        value.get("icon").and_then(|icon| icon.as_str()),
        Some("my-own-icon")
    );
}

#[test]
fn every_demo_icon_decodes_at_16_and_22_pixels() {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../svision-demo/icons/win11");
    let ui = Ui::new();
    ui.image_codecs().add(Rc::new(SvgCodec));
    let mut count = 0;
    for size in [16u32, 22] {
        for entry in std::fs::read_dir(folder.join(format!("{size}/actions"))).unwrap() {
            let path = entry.unwrap().path();
            let image = ui.image_codecs().load(&path).expect("decodes");
            assert_eq!((image.width(), image.height()), (size, size), "{path:?}");
            let drawn = image
                .pixels()
                .chunks(4)
                .filter(|pixel| pixel[3] > 0)
                .count();
            assert!(drawn > 10, "{path:?} draws {drawn} pixels");
            count += 1;
        }
    }
    assert_eq!(count, 46);
}
