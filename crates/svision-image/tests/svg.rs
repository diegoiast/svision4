// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! SVG is read with resvg: an icon theme's file decodes to its declared
//! size, with its shape drawn.

use std::path::Path;

use svision_core::{ImageCodec, image::ImageLimits};
use svision_image::SvgCodec;

/// An icon of the demo's bundled icon theme, at 16 pixels: in the repository,
/// so it is there on every platform.
const ICON_16: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../svision-demo/icons/win11/16/actions/document-open.svg"
);

#[test]
fn an_icon_theme_file_decodes_to_its_size_with_its_shape_drawn() {
    let bytes = std::fs::read(Path::new(ICON_16)).expect("the demo's icon is in the repository");
    let image = SvgCodec
        .decode(&bytes, None, &ImageLimits::default())
        .expect("the SVG decodes");
    assert_eq!((image.width(), image.height()), (16, 16));
    let drawn = image.pixels().chunks(4).filter(|p| p[3] > 0).count();
    assert!(drawn > 20, "only {drawn} pixels drawn");
}

#[test]
fn an_icon_is_drawn_at_the_size_asked_for_not_its_declared_one() {
    let bytes = std::fs::read(Path::new(ICON_16)).expect("the demo's icon is in the repository");
    let declared = SvgCodec
        .decode(&bytes, None, &ImageLimits::default())
        .expect("the SVG decodes");
    let wanted = SvgCodec
        .decode_at(&bytes, None, &ImageLimits::default(), Some(32))
        .expect("the SVG decodes at 32");
    assert_eq!(
        (declared.width(), declared.height()),
        (16, 16),
        "the file declares its size"
    );
    assert_eq!((wanted.width(), wanted.height()), (32, 32));
    let drawn = wanted.pixels().chunks(4).filter(|p| p[3] > 0).count();
    assert!(
        drawn > 4 * 20,
        "the shape is drawn at 32, not scaled: {drawn}"
    );
}

#[test]
fn an_svg_is_sniffed_from_its_head() {
    let head = b"<?xml version=\"1.0\"?>\n<!-- icon -->\n<svg width=\"16\"/>";
    assert!(SvgCodec.sniff(head).is_some());
    assert!(SvgCodec.sniff(b"\x89PNG\r\n\x1a\n").is_none());
}
