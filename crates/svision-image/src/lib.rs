// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Image codecs for svision, in pure Rust: [`PngCodec`] (the `png` crate)
//! and [`JpegCodec`] (`zune-jpeg` to read, `jpeg-encoder` to write). Each is
//! behind a cargo feature of the same name; none is on by default, so a
//! program depends only on the formats it asks for:
//!
//! ```toml
//! svision-image = { version = "…", features = ["png"] }
//! ```
//!
//! Install the ones you want in the [`Ui`](svision_core::Ui)'s codecs:
//!
//! ```
//! # #[cfg(all(feature = "png", feature = "jpeg"))] {
//! use std::rc::Rc;
//! use svision_core::{image::CodecOp, Ui};
//! use svision_image::{JpegCodec, PngCodec};
//!
//! let ui = Ui::new();
//! ui.image_codecs().add(Rc::new(PngCodec));
//! ui.image_codecs().add(Rc::new(JpegCodec));
//! assert!(ui.image_codecs().supports("image/jpeg", CodecOp::Decode));
//! # }
//! ```

#[cfg(feature = "jpeg")]
mod jpeg;
#[cfg(feature = "png")]
mod png;
mod svg;

#[cfg(feature = "jpeg")]
pub use jpeg::JpegCodec;
#[cfg(feature = "png")]
pub use png::PngCodec;
pub use svg::SvgCodec;

/// The priority these codecs suggest for their formats: above the
/// platform's general-purpose codecs (0).
pub const PRIORITY: i32 = 10;
