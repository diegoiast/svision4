//! CPU rasterizer for `svision`, built on tiny-skia + cosmic-text.
//!
//! This is one concrete [`TextRasterizer`](svision_core::TextRasterizer)
//! implementation (which is also a [`Painter`](svision_core::Painter)). Nothing in `svision-core` depends on it; swapping in GDI+,
//! OpenGL, or another drawing engine only requires another implementation of
//! the traits.

mod rasterizer;
mod text;

pub use rasterizer::SoftRasterizer;
pub use text::{CosmicText, GlyphMask, TextSystem, TextSystemEngine};
