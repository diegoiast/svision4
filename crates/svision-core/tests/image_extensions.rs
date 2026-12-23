// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The extensions the installed codecs can read: what a file dialog offers.

use std::rc::Rc;

use svision_core::image::{CodecOp, FormatSupport, ImageLimits, MediaType};
use svision_core::{Image, ImageCodec, ImageCodecs, ImageError};

/// Reads PNG only; it can write JPEG, which is not a read.
struct Fake;

impl ImageCodec for Fake {
    fn name(&self) -> &str {
        "fake"
    }

    fn formats(&self) -> Vec<FormatSupport> {
        vec![
            FormatSupport::new("image/png").extensions(["png"]).decode(),
            FormatSupport::new("image/jpeg")
                .extensions(["jpg", "jpeg"])
                .encode(),
        ]
    }

    fn decode(
        &self,
        _bytes: &[u8],
        _mime: Option<&MediaType>,
        _limits: &ImageLimits,
    ) -> Result<Image, ImageError> {
        Err(ImageError::UnknownFormat)
    }
}

#[test]
fn the_decodable_extensions_are_the_installed_read_formats() {
    let codecs = ImageCodecs::new();
    assert!(
        codecs.decodable_extensions().is_empty(),
        "nothing installed"
    );

    codecs.add(Rc::new(Fake));
    assert_eq!(
        codecs.decodable_extensions(),
        ["png"],
        "JPEG is only written"
    );

    assert!(codecs.disable("fake", "image/png"));
    assert!(
        codecs.decodable_extensions().is_empty(),
        "a disabled format is not offered"
    );
    assert!(!codecs.supports("image/png", CodecOp::Decode));
}
