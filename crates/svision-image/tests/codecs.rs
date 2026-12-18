// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The PNG and JPEG codecs, used through an `ImageCodecs` registry.

use std::rc::Rc;

use svision_core::{
    image::{CodecOp, EncodeOptions, ImageLimits},
    Color, Image, ImageCodecs, ImageError,
};
use svision_image::{JpegCodec, PngCodec};

fn codecs() -> ImageCodecs {
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(PngCodec));
    codecs.add(Rc::new(JpegCodec));
    codecs
}

const RED: Color = Color {
    r: 255,
    g: 0,
    b: 0,
    a: 255,
};

/// A gradient with some transparency.
fn picture(width: u32, height: u32, alpha: bool) -> Image {
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let a = if alpha && x == 0 { 0 } else { 255 };
            pixels.extend([(x * 40) as u8, (y * 40) as u8, 128, a]);
        }
    }
    Image::new(width, height, pixels).unwrap()
}

fn close(a: &Image, b: &Image, tolerance: u8) -> bool {
    a.width() == b.width()
        && a.height() == b.height()
        && a.pixels()
            .iter()
            .zip(b.pixels())
            .all(|(x, y)| x.abs_diff(*y) <= tolerance)
}

#[test]
fn both_formats_are_registered_with_their_extensions() {
    let codecs = codecs();
    for format in ["image/png", "image/jpeg"] {
        assert!(codecs.supports(format, CodecOp::Decode), "{format}");
        assert!(codecs.supports(format, CodecOp::Encode), "{format}");
    }
    let format = |ext: &str| codecs.format_for_extension(ext).map(|m| m.to_string());
    assert_eq!(format("PNG").as_deref(), Some("image/png"));
    assert_eq!(format("jpg").as_deref(), Some("image/jpeg"));
    assert_eq!(format("jpeg").as_deref(), Some("image/jpeg"));
}

#[test]
fn png_round_trips_exactly() {
    let codecs = codecs();
    for alpha in [true, false] {
        let image = picture(5, 3, alpha);
        let bytes = codecs
            .encode(&image, "image/png", &EncodeOptions::default())
            .unwrap();
        assert!(bytes.starts_with(b"\x89PNG"));
        let back = codecs.decode(&bytes, None).unwrap();
        assert_eq!(back.pixels(), image.pixels(), "alpha: {alpha}");
    }
}

#[test]
fn png_grey_and_palette_images_become_rgba() {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[10, 200]).unwrap();
    }
    let image = codecs().decode(&bytes, Some("image/png")).unwrap();
    assert_eq!(image.pixels(), [10, 10, 10, 255, 200, 200, 200, 255]);

    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_palette(vec![255, 0, 0, 0, 0, 255]);
        encoder.set_trns(vec![255, 0]);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0, 1]).unwrap();
    }
    let image = codecs().decode(&bytes, None).unwrap();
    assert_eq!(image.pixels(), [255, 0, 0, 255, 0, 0, 255, 0]);
}

#[test]
fn png_compression_trades_size() {
    let codecs = codecs();
    let image = picture(64, 64, false);
    let size = |compression| {
        let options = EncodeOptions {
            compression: Some(compression),
            ..EncodeOptions::default()
        };
        codecs.encode(&image, "image/png", &options).unwrap().len()
    };
    assert!(size(1.0) <= size(0.0));
}

#[test]
fn jpeg_round_trips_closely() {
    let codecs = codecs();
    let image = Image::filled(16, 16, RED);
    let bytes = codecs
        .encode(&image, "image/jpeg", &EncodeOptions::default())
        .unwrap();
    assert!(bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
    let back = codecs.decode(&bytes, None).unwrap();
    assert!(close(&back, &image, 8), "lossy, but near");
    assert!(!back.has_transparency());
}

#[test]
fn jpeg_quality_trades_size() {
    let codecs = codecs();
    let image = picture(64, 64, false);
    let size = |quality| {
        let options = EncodeOptions {
            quality: Some(quality),
            ..EncodeOptions::default()
        };
        codecs.encode(&image, "image/jpeg", &options).unwrap().len()
    };
    assert!(size(0.1) < size(1.0));
}

#[test]
fn jpeg_needs_a_background_for_transparency() {
    let codecs = codecs();
    let image = Image::new(1, 1, vec![0, 0, 0, 0]).unwrap();
    assert!(matches!(
        codecs.encode(&image, "image/jpeg", &EncodeOptions::default()),
        Err(ImageError::Unsupported(_))
    ));
    let options = EncodeOptions {
        background: Some(RED),
        ..EncodeOptions::default()
    };
    let bytes = codecs.encode(&image, "image/jpeg", &options).unwrap();
    let back = codecs.decode(&bytes, Some("image/jpeg")).unwrap();
    assert!(close(&back, &Image::filled(1, 1, RED), 8), "red, not black");
}

#[test]
fn jpeg_can_be_progressive() {
    let codecs = codecs();
    let image = picture(32, 32, false);
    let options = EncodeOptions {
        extra: vec![("jpeg.progressive".into(), "true".into())],
        ..EncodeOptions::default()
    };
    let bytes = codecs.encode(&image, "image/jpeg", &options).unwrap();
    // A progressive JPEG has an SOF2 marker.
    assert!(bytes.windows(2).any(|w| w == [0xFF, 0xC2]));
    assert!(codecs.decode(&bytes, None).is_ok());
}

#[test]
fn the_content_decides_not_the_declared_type() {
    let codecs = codecs();
    let png = codecs
        .encode(
            &picture(2, 2, false),
            "image/png",
            &EncodeOptions::default(),
        )
        .unwrap();
    assert!(codecs.decode(&png, Some("image/jpeg")).is_ok(), "misnamed");
}

#[test]
fn oversized_images_are_refused_before_decoding() {
    let codecs = codecs();
    let png = codecs
        .encode(
            &picture(8, 8, false),
            "image/png",
            &EncodeOptions::default(),
        )
        .unwrap();
    let jpeg = codecs
        .encode(
            &picture(8, 8, false),
            "image/jpeg",
            &EncodeOptions::default(),
        )
        .unwrap();
    codecs.set_limits(ImageLimits {
        max_width: 4,
        max_height: 100,
        max_pixels: 1000,
    });
    assert!(codecs.decode(&png, None).is_err());
    assert!(codecs.decode(&jpeg, None).is_err());
}

#[test]
fn garbage_is_an_error_not_a_panic() {
    let codecs = codecs();
    let mut broken = b"\x89PNG\r\n\x1a\n".to_vec();
    broken.extend([0; 20]);
    assert!(codecs.decode(&broken, None).is_err());
    assert!(codecs.decode(&[0xFF, 0xD8, 0xFF, 0, 1, 2], None).is_err());
    assert!(matches!(
        codecs.decode(b"hello", None),
        Err(ImageError::UnknownFormat)
    ));
}
