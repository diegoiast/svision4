// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The image abstraction: `Image`, media types and the codec registry,
//! exercised with fake codecs.

use std::{cell::RefCell, rc::Rc};

use svision_core::{
    image::{CodecEntry, CodecOp, EncodeOptions, FormatSupport, ImageLimits, MediaType},
    Color, Image, ImageCodec, ImageCodecs, ImageError, Ui,
};

// A toy format, "image/x-tst": "TST" magic, width, height (one byte each),
// RGBA pixels. "image/x-raw" is the same without the magic, so it cannot be
// sniffed (like a Windows clipboard bitmap).
const TST: &str = "image/x-tst";
const RAW: &str = "image/x-raw";

fn tst_bytes(width: u8, height: u8, color: [u8; 4]) -> Vec<u8> {
    let mut bytes = b"TST".to_vec();
    bytes.extend([width, height]);
    for _ in 0..(width as usize * height as usize) {
        bytes.extend(color);
    }
    bytes
}

/// Who decoded or encoded what, for checking which codec was chosen.
type Log = Rc<RefCell<Vec<String>>>;

struct Fake {
    name: &'static str,
    formats: Vec<FormatSupport>,
    sniffs: bool,
    fails: bool,
    log: Log,
}

impl Fake {
    fn new(name: &'static str, log: &Log) -> Self {
        Self {
            name,
            formats: Vec::new(),
            sniffs: true,
            fails: false,
            log: log.clone(),
        }
    }

    fn format(mut self, format: FormatSupport) -> Self {
        self.formats.push(format);
        self
    }

    /// Reads and writes TST (sniffable) and RAW, at `priority`.
    fn tst(self, priority: i32) -> Self {
        self.format(
            FormatSupport::new(TST)
                .extensions(["tst"])
                .decode()
                .encode()
                .priority(priority),
        )
        .format(FormatSupport::new(RAW).decode().priority(priority))
    }

    fn failing(mut self) -> Self {
        self.fails = true;
        self
    }

    fn not_sniffing(mut self) -> Self {
        self.sniffs = false;
        self
    }
}

impl ImageCodec for Fake {
    fn name(&self) -> &str {
        self.name
    }

    fn formats(&self) -> Vec<FormatSupport> {
        self.formats.clone()
    }

    fn sniff(&self, head: &[u8]) -> Option<MediaType> {
        (self.sniffs && head.starts_with(b"TST")).then(|| TST.parse().unwrap())
    }

    fn decode(
        &self,
        bytes: &[u8],
        mime: Option<&MediaType>,
        limits: &ImageLimits,
    ) -> Result<Image, ImageError> {
        let mime = mime.map(|m| m.essence().to_string()).unwrap_or_default();
        self.log
            .borrow_mut()
            .push(format!("{} decode {mime}", self.name));
        if self.fails {
            return Err(ImageError::Invalid(format!("{} failed", self.name)));
        }
        let body = if mime == RAW { bytes } else { &bytes[3..] };
        let (width, height) = (body[0] as u32, body[1] as u32);
        limits.check(width, height)?;
        Image::new(width, height, body[2..].to_vec())
    }

    fn encode(
        &self,
        image: &Image,
        mime: &MediaType,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, ImageError> {
        self.log.borrow_mut().push(format!(
            "{} encode {} quality={:?}",
            self.name,
            mime.essence(),
            options.quality
        ));
        if self.fails {
            return Err(ImageError::Unsupported(format!("{} failed", self.name)));
        }
        let mut bytes = b"TST".to_vec();
        bytes.extend([image.width() as u8, image.height() as u8]);
        bytes.extend(image.pixels());
        Ok(bytes)
    }
}

fn log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

fn taken(log: &Log) -> Vec<String> {
    log.borrow_mut().drain(..).collect()
}

// ---- Image ----

#[test]
fn images_check_their_pixel_count() {
    assert!(Image::new(2, 1, vec![0; 8]).is_ok());
    assert!(matches!(
        Image::new(2, 1, vec![0; 7]),
        Err(ImageError::Invalid(_))
    ));
    assert!(Image::new(0, 0, Vec::new()).is_ok());
}

#[test]
fn images_give_their_pixels() {
    let image = Image::new(2, 1, vec![1, 2, 3, 255, 5, 6, 7, 128]).unwrap();
    assert_eq!(
        image.pixel(1, 0),
        Some(Color {
            r: 5,
            g: 6,
            b: 7,
            a: 128
        })
    );
    assert_eq!(image.pixel(2, 0), None);
    assert!(image.has_transparency());
    let opaque = Image::filled(
        3,
        2,
        Color {
            r: 9,
            g: 9,
            b: 9,
            a: 255,
        },
    );
    assert_eq!(opaque.pixels().len(), 24);
    assert!(!opaque.has_transparency());
}

#[test]
fn clones_share_the_id_new_images_do_not() {
    let a = Image::filled(
        1,
        1,
        Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
    );
    let b = Image::filled(
        1,
        1,
        Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
    );
    assert_eq!(a.clone().id(), a.id());
    assert_ne!(a.id(), b.id());
}

#[test]
fn limits_reject_huge_sizes() {
    let limits = ImageLimits {
        max_width: 100,
        max_height: 100,
        max_pixels: 1000,
    };
    assert!(limits.check(100, 10).is_ok());
    assert!(limits.check(101, 1).is_err());
    assert!(limits.check(50, 50).is_err(), "too many pixels");
    assert!(ImageLimits::default().check(100_000, 100_000).is_err());
}

// ---- MediaType ----

#[test]
fn media_types_parse() {
    let png: MediaType = " Image/PNG ".parse().unwrap();
    assert_eq!(png.essence(), "image/png");
    assert!(png.is("IMAGE/png"));
    assert_eq!(png.to_string(), "image/png");

    let svg: MediaType = "image/svg+xml; charset=\"utf-8\" ; Q=1".parse().unwrap();
    assert_eq!(svg.param("CHARSET"), Some("utf-8"));
    assert_eq!(svg.param("q"), Some("1"));
    assert_eq!(svg.to_string(), "image/svg+xml; charset=utf-8; q=1");

    for bad in ["", "png", "image/", "/png", "image/png; charset", "a b/c"] {
        assert!(
            matches!(
                bad.parse::<MediaType>(),
                Err(ImageError::InvalidMediaType(_))
            ),
            "{bad:?}"
        );
    }
}

// ---- Choosing a format ----

#[test]
fn an_empty_registry_knows_nothing() {
    let codecs = ImageCodecs::new();
    assert!(matches!(
        codecs.decode(&tst_bytes(1, 1, [0; 4]), None),
        Err(ImageError::UnknownFormat)
    ));
    assert!(matches!(
        codecs.decode(b"..", Some("image/png")),
        Err(ImageError::NoCodec {
            op: CodecOp::Decode,
            ..
        })
    ));
    let image = Image::filled(
        1,
        1,
        Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
    );
    assert!(matches!(
        codecs.encode(&image, "image/png", &EncodeOptions::default()),
        Err(ImageError::NoCodec {
            op: CodecOp::Encode,
            ..
        })
    ));
    assert!(codecs.entries().is_empty());
}

#[test]
fn bytes_of_unknown_type_are_sniffed() {
    let log = log();
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("a", &log).tst(0)));
    let image = codecs.decode(&tst_bytes(2, 1, [1, 2, 3, 4]), None).unwrap();
    assert_eq!((image.width(), image.height()), (2, 1));
    assert_eq!(taken(&log), ["a decode image/x-tst"]);
}

#[test]
fn a_declared_type_the_bytes_contradict_is_overruled() {
    let log = log();
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("a", &log).tst(0)));
    codecs
        .decode(&tst_bytes(1, 1, [0; 4]), Some("image/png"))
        .unwrap();
    assert_eq!(taken(&log), ["a decode image/x-tst"], "a misnamed file");
}

#[test]
fn a_declared_type_without_magic_is_trusted() {
    let log = log();
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("a", &log).tst(0)));
    let raw = [1, 1, 9, 9, 9, 255];
    codecs.decode(&raw, Some(RAW)).unwrap();
    assert_eq!(taken(&log), ["a decode image/x-raw"]);
    assert!(matches!(
        codecs.decode(&raw, None),
        Err(ImageError::UnknownFormat)
    ));
}

#[test]
fn the_declared_type_keeps_its_parameters() {
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("a", &log()).tst(0)));
    let format = codecs
        .identify(&tst_bytes(1, 1, [0; 4]), Some("image/x-tst; v=2"))
        .unwrap();
    assert_eq!(format.param("v"), Some("2"));
}

#[test]
fn extensions_map_to_formats() {
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("a", &log()).tst(0)));
    assert_eq!(
        codecs
            .format_for_extension(".TST")
            .map(|m| m.to_string())
            .as_deref(),
        Some(TST)
    );
    assert_eq!(codecs.format_for_extension("png"), None);
}

// ---- Choosing a codec ----

#[test]
fn priority_is_per_format() {
    let log = log();
    let codecs = ImageCodecs::new();
    // "a" is preferred for TST, "b" for RAW.
    codecs.add(Rc::new(
        Fake::new("a", &log)
            .format(FormatSupport::new(TST).decode().priority(10))
            .format(FormatSupport::new(RAW).decode().priority(0)),
    ));
    codecs.add(Rc::new(
        Fake::new("b", &log)
            .format(FormatSupport::new(TST).decode().priority(0))
            .format(FormatSupport::new(RAW).decode().priority(10)),
    ));
    assert_eq!(codecs.chosen(TST, CodecOp::Decode), ["a", "b"]);
    assert_eq!(codecs.chosen(RAW, CodecOp::Decode), ["b", "a"]);
    codecs.decode(&tst_bytes(1, 1, [0; 4]), None).unwrap();
    codecs.decode(&[1, 1, 0, 0, 0, 0], Some(RAW)).unwrap();
    assert_eq!(
        taken(&log),
        ["a decode image/x-tst", "b decode image/x-raw"]
    );
}

#[test]
fn among_equal_priorities_the_last_added_wins() {
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("first", &log()).tst(5)));
    codecs.add(Rc::new(Fake::new("second", &log()).tst(5)));
    assert_eq!(codecs.chosen(TST, CodecOp::Decode), ["second", "first"]);
}

#[test]
fn set_changes_one_format_and_operation() {
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("a", &log()).tst(10)));
    codecs.add(Rc::new(Fake::new("b", &log()).tst(0)));
    assert!(codecs.set("b", "Image/X-TST", CodecOp::Decode, Some(20)));
    assert_eq!(codecs.chosen(TST, CodecOp::Decode), ["b", "a"]);
    assert_eq!(
        codecs.chosen(TST, CodecOp::Encode),
        ["a", "b"],
        "encoding unchanged"
    );
    assert_eq!(
        codecs.chosen(RAW, CodecOp::Decode),
        ["a", "b"],
        "other formats unchanged"
    );
    assert!(
        !codecs.set("b", "image/png", CodecOp::Decode, Some(1)),
        "b has no png"
    );
    assert!(!codecs.set("nobody", TST, CodecOp::Decode, Some(1)));
}

#[test]
fn disable_removes_a_codec_from_one_format() {
    let log = log();
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("a", &log).tst(10)));
    codecs.add(Rc::new(Fake::new("b", &log).tst(0)));
    assert!(codecs.disable("a", TST));
    assert_eq!(codecs.chosen(TST, CodecOp::Decode), ["b"]);
    assert_eq!(codecs.chosen(TST, CodecOp::Encode), ["b"]);
    assert_eq!(codecs.chosen(RAW, CodecOp::Decode), ["a", "b"]);
    codecs.decode(&tst_bytes(1, 1, [0; 4]), None).unwrap();
    assert_eq!(taken(&log), ["b decode image/x-tst"]);
    assert!(codecs.entries().contains(&CodecEntry {
        codec: "a".into(),
        format: TST.into(),
        op: CodecOp::Decode,
        priority: None,
    }));

    assert!(codecs.disable("b", TST));
    assert!(!codecs.supports(TST, CodecOp::Decode));
    assert!(matches!(
        codecs.decode(&tst_bytes(1, 1, [0; 4]), None),
        Err(ImageError::NoCodec { .. })
    ));
}

#[test]
fn prefer_puts_codecs_first_in_order() {
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("a", &log()).tst(50)));
    codecs.add(Rc::new(Fake::new("b", &log()).tst(0)));
    codecs.add(Rc::new(Fake::new("c", &log()).tst(-5)));
    codecs.add(Rc::new(Fake::new("d", &log()).tst(7)));
    codecs.disable("c", TST);
    codecs.prefer(TST, &["c", "b", "png-only"]);
    assert_eq!(codecs.chosen(TST, CodecOp::Decode), ["c", "b", "a", "d"]);
    assert_eq!(codecs.chosen(TST, CodecOp::Encode), ["c", "b", "a", "d"]);
    assert_eq!(
        codecs.chosen(RAW, CodecOp::Decode),
        ["a", "d", "b", "c"],
        "c's RAW untouched"
    );
}

#[test]
fn adding_a_codec_again_replaces_it_and_remove_drops_it() {
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("a", &log()).tst(0)));
    codecs.add(Rc::new(
        Fake::new("a", &log()).format(FormatSupport::new("image/png").decode()),
    ));
    assert!(!codecs.supports(TST, CodecOp::Decode));
    assert!(codecs.supports("image/png", CodecOp::Decode));
    assert!(codecs.remove("a"));
    assert!(!codecs.remove("a"));
    assert!(codecs.entries().is_empty());
}

#[test]
fn entries_list_every_format_best_first() {
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("a", &log()).tst(1)));
    codecs.add(Rc::new(Fake::new("b", &log()).tst(2)));
    let lines: Vec<String> = codecs
        .entries()
        .iter()
        .map(|e| format!("{} {} {} {:?}", e.format, e.op, e.codec, e.priority))
        .collect();
    assert_eq!(
        lines,
        [
            "image/x-raw decode b Some(2)",
            "image/x-raw decode a Some(1)",
            "image/x-tst decode b Some(2)",
            "image/x-tst decode a Some(1)",
            "image/x-tst encode b Some(2)",
            "image/x-tst encode a Some(1)",
        ]
    );
}

// ---- Decoding and encoding ----

#[test]
fn a_failed_decode_falls_back_to_the_next_codec() {
    let log = log();
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("good", &log).tst(0)));
    codecs.add(Rc::new(Fake::new("broken", &log).tst(10).failing()));
    codecs.decode(&tst_bytes(1, 1, [0; 4]), None).unwrap();
    assert_eq!(
        taken(&log),
        ["broken decode image/x-tst", "good decode image/x-tst"]
    );
}

#[test]
fn when_every_codec_fails_the_best_ones_error_is_returned() {
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("second", &log()).tst(0).failing()));
    codecs.add(Rc::new(Fake::new("first", &log()).tst(10).failing()));
    let error = codecs.decode(&tst_bytes(1, 1, [0; 4]), None).unwrap_err();
    assert_eq!(error.to_string(), "invalid image: first failed");
}

#[test]
fn sniffing_needs_only_one_codec_that_recognizes_the_bytes() {
    let log = log();
    let codecs = ImageCodecs::new();
    // "reader" cannot recognize TST, but reads it once another codec has.
    codecs.add(Rc::new(Fake::new("reader", &log).tst(10).not_sniffing()));
    codecs.add(Rc::new(
        Fake::new("sniffer", &log).format(FormatSupport::new("image/other").decode()),
    ));
    codecs.decode(&tst_bytes(1, 1, [0; 4]), None).unwrap();
    assert_eq!(taken(&log), ["reader decode image/x-tst"]);
}

#[test]
fn the_registry_enforces_its_limits() {
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("a", &log()).tst(0)));
    codecs.set_limits(ImageLimits {
        max_width: 2,
        max_height: 2,
        max_pixels: 4,
    });
    assert!(codecs.decode(&tst_bytes(2, 2, [0; 4]), None).is_ok());
    assert!(matches!(
        codecs.decode(&tst_bytes(3, 1, [0; 4]), None),
        Err(ImageError::TooLarge {
            width: 3,
            height: 1
        })
    ));
}

#[test]
fn encoding_uses_the_best_encoder_only() {
    let log = log();
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("good", &log).tst(0)));
    codecs.add(Rc::new(Fake::new("broken", &log).tst(10).failing()));
    let image = Image::filled(
        1,
        1,
        Color {
            r: 1,
            g: 2,
            b: 3,
            a: 255,
        },
    );
    let options = EncodeOptions {
        quality: Some(0.5),
        ..EncodeOptions::default()
    };
    assert!(matches!(
        codecs.encode(&image, TST, &options),
        Err(ImageError::Unsupported(_))
    ));
    assert_eq!(
        taken(&log),
        ["broken encode image/x-tst quality=Some(0.5)"],
        "no fallback"
    );

    codecs.disable("broken", TST);
    let bytes = codecs.encode(&image, TST, &options).unwrap();
    assert_eq!(bytes, tst_bytes(1, 1, [1, 2, 3, 255]));
    assert!(
        matches!(
            codecs.encode(&image, RAW, &options),
            Err(ImageError::NoCodec {
                op: CodecOp::Encode,
                ..
            })
        ),
        "RAW is read-only"
    );
}

#[test]
fn encode_options_carry_codec_specific_settings() {
    let options = EncodeOptions {
        extra: vec![("jpeg.progressive".into(), "true".into())],
        ..EncodeOptions::default()
    };
    assert_eq!(options.extra("jpeg.progressive"), Some("true"));
    assert_eq!(options.extra("png.filter"), None);
}

#[test]
fn files_are_saved_and_loaded_by_extension() {
    let codecs = ImageCodecs::new();
    codecs.add(Rc::new(Fake::new("a", &log()).tst(0)));
    let dir = std::env::temp_dir().join(format!("svision-images-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let image = Image::new(2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]).unwrap();

    let path = dir.join("picture.tst");
    codecs
        .save(&image, &path, &EncodeOptions::default())
        .unwrap();
    let loaded = codecs.load(&path).unwrap();
    assert_eq!(loaded.pixels(), image.pixels());

    // The content decides: a TST file with another name still loads.
    let misnamed = dir.join("picture.png");
    std::fs::copy(&path, &misnamed).unwrap();
    assert!(codecs.load(&misnamed).is_ok());

    assert!(matches!(
        codecs.save(&image, dir.join("picture.xyz"), &EncodeOptions::default()),
        Err(ImageError::UnknownFormat)
    ));
    assert!(matches!(
        codecs.load(dir.join("missing.tst")),
        Err(ImageError::Io(_))
    ));
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---- Ui ----

#[test]
fn a_ui_starts_without_codecs_and_can_share_them() {
    let ui = Ui::new();
    assert!(ui.image_codecs().entries().is_empty());
    ui.image_codecs()
        .add(Rc::new(Fake::new("a", &log()).tst(0)));
    assert!(ui.image_codecs().supports(TST, CodecOp::Decode));

    let other = Ui::new();
    other.set_image_codecs(ui.image_codecs());
    assert!(other.image_codecs().supports(TST, CodecOp::Decode));
}

#[test]
fn platform_codecs_are_installed_only_when_asked() {
    let codecs = ImageCodecs::new();
    assert!(codecs.entries().is_empty(), "nothing by default");
    codecs.add(Rc::new(Fake::new("a", &log()).tst(0)));
    codecs.add_platform();
    assert_eq!(
        codecs.chosen(TST, CodecOp::Decode),
        ["a"],
        "keeps what was added"
    );
}

#[test]
fn flattening_blends_onto_the_background() {
    let image = Image::new(2, 1, vec![255, 0, 0, 255, 255, 0, 0, 0]).unwrap();
    let white = Color {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    let flat = image.flatten(white);
    assert_eq!(flat.pixels(), [255, 0, 0, 255, 255, 255, 255, 255]);

    assert!(matches!(
        image.for_opaque_format(&EncodeOptions::default()),
        Err(ImageError::Unsupported(_))
    ));
    let options = EncodeOptions {
        background: Some(white),
        ..EncodeOptions::default()
    };
    assert_eq!(
        image.for_opaque_format(&options).unwrap().pixels(),
        flat.pixels()
    );
    let opaque = Image::filled(1, 1, white);
    assert_eq!(
        opaque
            .for_opaque_format(&EncodeOptions::default())
            .unwrap()
            .id(),
        opaque.id(),
        "opaque images pass through"
    );
}

/// The system codecs (GDI+ on Windows, ImageIO on macOS, libpng and libjpeg
/// on Linux): they can only run there.
#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
mod platform {
    use super::*;

    fn platform() -> ImageCodecs {
        let codecs = ImageCodecs::new();
        codecs.add_platform();
        codecs
    }

    fn picture() -> Image {
        let mut pixels = Vec::new();
        for y in 0..4u8 {
            for x in 0..6u8 {
                pixels.extend([x * 40, y * 60, 128, if x == 0 { 0 } else { 255 }]);
            }
        }
        Image::new(6, 4, pixels).unwrap()
    }

    #[test]
    fn png_and_jpeg_are_read_and_written() {
        let codecs = platform();
        let formats: &[&str] = if cfg!(target_os = "linux") {
            &["image/png", "image/jpeg"]
        } else {
            &["image/png", "image/jpeg", "image/gif", "image/tiff"]
        };
        for &format in formats {
            assert!(codecs.supports(format, CodecOp::Decode), "{format}");
            assert!(codecs.supports(format, CodecOp::Encode), "{format}");
        }
        assert_eq!(
            codecs
                .format_for_extension("jpg")
                .map(|m| m.to_string())
                .as_deref(),
            Some("image/jpeg")
        );
    }

    #[test]
    fn png_round_trips_exactly() {
        let codecs = platform();
        let image = picture();
        let bytes = codecs
            .encode(&image, "image/png", &EncodeOptions::default())
            .unwrap();
        assert!(bytes.starts_with(b"\x89PNG"));
        let back = codecs.decode(&bytes, None).unwrap();
        assert_eq!((back.width(), back.height()), (6, 4));
        // Fully transparent pixels may come back with any color.
        for (a, b) in back.pixels().chunks(4).zip(image.pixels().chunks(4)) {
            assert_eq!(a[3], b[3]);
            if b[3] == 255 {
                assert_eq!(a, b);
            }
        }
    }

    #[test]
    fn jpeg_needs_a_background_for_transparency() {
        let codecs = platform();
        assert!(matches!(
            codecs.encode(&picture(), "image/jpeg", &EncodeOptions::default()),
            Err(ImageError::Unsupported(_))
        ));
        let options = EncodeOptions {
            background: Some(Color {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            }),
            quality: Some(0.95),
            ..EncodeOptions::default()
        };
        let bytes = codecs.encode(&picture(), "image/jpeg", &options).unwrap();
        assert!(bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
        let back = codecs.decode(&bytes, Some("image/jpeg")).unwrap();
        assert_eq!((back.width(), back.height()), (6, 4));
        assert!(!back.has_transparency());
    }

    #[test]
    fn jpeg_quality_changes_the_size() {
        let codecs = platform();
        let image = Image::filled(
            64,
            64,
            Color {
                r: 10,
                g: 200,
                b: 30,
                a: 255,
            },
        )
        .flatten(Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        });
        let size = |quality| {
            let options = EncodeOptions {
                quality: Some(quality),
                ..EncodeOptions::default()
            };
            codecs.encode(&image, "image/jpeg", &options).unwrap().len()
        };
        assert!(size(0.1) <= size(1.0));
    }

    #[test]
    fn formats_are_recognized_from_the_bytes() {
        let codecs = platform();
        let png = codecs
            .encode(&picture(), "image/png", &EncodeOptions::default())
            .unwrap();
        assert_eq!(codecs.identify(&png, None).unwrap().essence(), "image/png");
        assert!(matches!(
            codecs.decode(b"not an image at all", None),
            Err(ImageError::UnknownFormat)
        ));
    }

    #[test]
    fn oversized_images_are_refused() {
        let codecs = platform();
        let png = codecs
            .encode(&picture(), "image/png", &EncodeOptions::default())
            .unwrap();
        codecs.set_limits(ImageLimits {
            max_width: 2,
            max_height: 2,
            max_pixels: 4,
        });
        assert!(matches!(
            codecs.decode(&png, None),
            Err(ImageError::TooLarge { .. })
        ));
    }

    /// Linux's codecs, by name, as a program would refer to them.
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_uses_libpng_and_libjpeg() {
        let codecs = platform();
        assert_eq!(codecs.chosen("image/png", CodecOp::Decode), ["libpng"]);
        assert_eq!(codecs.chosen("image/jpeg", CodecOp::Encode), ["libjpeg"]);
    }

    /// libjpeg reports errors by unwinding out of the library: a damaged
    /// file must be an error, and the codec must still work afterwards.
    #[test]
    fn damaged_files_are_errors() {
        let codecs = platform();
        let damaged_jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x02, 0xFF, 0x00, 0x13];
        assert!(matches!(
            codecs.decode(&damaged_jpeg, Some("image/jpeg")),
            Err(ImageError::Invalid(_))
        ));
        let mut damaged_png = codecs
            .encode(&picture(), "image/png", &EncodeOptions::default())
            .unwrap();
        damaged_png[20] ^= 0xFF; // in the header, its checksum now wrong
        assert!(codecs.decode(&damaged_png, Some("image/png")).is_err());

        let opaque = picture().flatten(Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        });
        let jpeg = codecs
            .encode(&opaque, "image/jpeg", &EncodeOptions::default())
            .unwrap();
        assert!(codecs.decode(&jpeg, None).is_ok(), "still works");
    }

    #[test]
    fn jpeg_colors_come_back_close() {
        let codecs = platform();
        let image = Image::filled(
            16,
            16,
            Color {
                r: 200,
                g: 40,
                b: 90,
                a: 255,
            },
        );
        let options = EncodeOptions {
            quality: Some(1.0),
            ..EncodeOptions::default()
        };
        let bytes = codecs.encode(&image, "image/jpeg", &options).unwrap();
        let back = codecs.decode(&bytes, None).unwrap();
        assert_eq!((back.width(), back.height()), (16, 16));
        for (a, b) in back.pixels().iter().zip(image.pixels()) {
            assert!(a.abs_diff(*b) <= 4, "{a} vs {b}");
        }
    }

    #[test]
    fn progressive_jpeg_is_written_on_request() {
        let codecs = platform();
        let image = Image::filled(
            32,
            32,
            Color {
                r: 1,
                g: 2,
                b: 3,
                a: 255,
            },
        );
        let options = EncodeOptions {
            extra: vec![("jpeg.progressive".into(), "true".into())],
            ..EncodeOptions::default()
        };
        let bytes = codecs.encode(&image, "image/jpeg", &options).unwrap();
        // SOF2 (progressive) rather than SOF0 (baseline).
        assert!(bytes.windows(2).any(|w| w == [0xFF, 0xC2]));
        assert!(codecs.decode(&bytes, None).is_ok());
    }

    #[test]
    fn oversized_jpegs_are_refused() {
        let codecs = platform();
        let image = Image::filled(
            8,
            8,
            Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
        );
        let jpeg = codecs
            .encode(&image, "image/jpeg", &EncodeOptions::default())
            .unwrap();
        codecs.set_limits(ImageLimits {
            max_width: 4,
            max_height: 4,
            max_pixels: 16,
        });
        assert!(matches!(
            codecs.decode(&jpeg, None),
            Err(ImageError::TooLarge { .. })
        ));
    }
}
