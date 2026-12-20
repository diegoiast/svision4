// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! An image view saves the file its image was read from, and loads it again.

use std::{path::PathBuf, rc::Rc};

use svision_core::{
    image::{FormatSupport, ImageLimits, MediaType},
    json::WidgetLoader,
    prelude::*,
    ImageCodec, ImageError,
};

// Helpers used by the tests below; not tests themselves.

/// Helper: a codec for a made-up format, `.raw`: its first two bytes are the
/// width and the height, the rest is the RGBA pixels.
struct RawCodec;

impl ImageCodec for RawCodec {
    fn name(&self) -> &str {
        "raw-test"
    }

    fn formats(&self) -> Vec<FormatSupport> {
        vec![FormatSupport {
            mime: "image/x-raw-test".into(),
            extensions: vec!["raw".into()],
            decode: true,
            encode: false,
            priority: 0,
        }]
    }

    fn decode(
        &self,
        bytes: &[u8],
        _mime: Option<&MediaType>,
        _limits: &ImageLimits,
    ) -> Result<Image, ImageError> {
        let [width, height, pixels @ ..] = bytes else {
            return Err(ImageError::Invalid("too short".into()));
        };
        Image::new(u32::from(*width), u32::from(*height), pixels.to_vec())
    }
}

/// Helper: a window with the raw codec, and a file of a 2x1 image in it.
fn window_with_file(name: &str) -> (Ui, PathBuf) {
    let ui = Ui::new();
    ui.image_codecs().add(Rc::new(RawCodec));
    let path = std::env::temp_dir().join(format!("svision-{name}.raw"));
    std::fs::write(&path, [2, 1, 255, 0, 0, 255, 0, 255, 0, 255]).unwrap();
    (ui, path)
}

/// Helper: a loader for a window's JSON, with the raw codec in the window.
fn load(json: &serde_json::Value) -> (Ui, WidgetLoader) {
    let ui = Ui::new();
    ui.image_codecs().add(Rc::new(RawCodec));
    let loader = WidgetLoader::new();
    ui.load_json(json, &loader).expect("loads");
    (ui, loader)
}

/// Helper: a window with one image view showing `path`.
fn window_showing(ui: &Ui, path: &PathBuf) {
    let root = ui.set_root(Column::new());
    let image = ui.image_codecs().load(path).expect("reads the file");
    ui.add_child(&root, ImageView::new().image(image));
    ui.layout();
}

#[test]
fn an_image_view_saves_the_file_its_image_was_read_from() {
    let (ui, path) = window_with_file("saved");
    window_showing(&ui, &path);
    let saved = ui.to_json();
    let view = &saved["root"]["children"][0];
    assert_eq!(view["image"].as_str(), Some(path.to_str().unwrap()));

    let (copy, loader) = load(&saved);
    assert!(loader.warnings().is_empty(), "{:?}", loader.warnings());
    // Loaded again: the view has its image, from the same file.
    let again = copy.to_json();
    assert_eq!(
        again["root"]["children"][0]["image"].as_str(),
        Some(path.to_str().unwrap())
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_file_that_is_gone_warns_and_leaves_the_view_empty() {
    let (ui, path) = window_with_file("gone");
    window_showing(&ui, &path);
    let saved = ui.to_json();
    std::fs::remove_file(&path).unwrap();

    let (copy, loader) = load(&saved);
    assert_eq!(loader.warnings().len(), 1, "{:?}", loader.warnings());
    assert!(loader.warnings()[0].contains("svision-gone.raw"));
    assert!(copy.to_json()["root"]["children"][0].get("image").is_none());
}

#[test]
fn an_image_made_in_memory_is_not_saved() {
    let ui = Ui::new();
    let root = ui.set_root(Column::new());
    let pixels = vec![0, 0, 0, 255];
    let image = Image::new(1, 1, pixels).unwrap();
    ui.add_child(&root, ImageView::new().image(image));
    ui.layout();
    assert!(ui.to_json()["root"]["children"][0].get("image").is_none());
}
