// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use std::io::Cursor;

use png::{BitDepth, ColorType, Compression, Decoder, Encoder, Transformations};
use svision_core::{
    Image, ImageCodec, ImageError,
    image::{EncodeOptions, FormatSupport, ImageLimits, MediaType},
};

const MIME: &str = "image/png";
const MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Reads and writes PNG, with the `png` crate.
///
/// Every PNG is read as 8-bit RGBA: palettes, grey and transparency chunks
/// are expanded, 16-bit samples reduced. Animated PNGs give their first
/// frame. Writing honours [`EncodeOptions::compression`]; opaque images are
/// written without an alpha channel.
#[derive(Clone, Copy, Debug, Default)]
pub struct PngCodec;

impl ImageCodec for PngCodec {
    fn name(&self) -> &str {
        "png-rs"
    }

    fn formats(&self) -> Vec<FormatSupport> {
        vec![
            FormatSupport::new(MIME)
                .extensions(["png"])
                .decode()
                .encode()
                .priority(crate::PRIORITY),
        ]
    }

    fn sniff(&self, head: &[u8]) -> Option<MediaType> {
        head.starts_with(MAGIC).then(|| MIME.parse().ok())?
    }

    fn decode(
        &self,
        bytes: &[u8],
        _mime: Option<&MediaType>,
        limits: &ImageLimits,
    ) -> Result<Image, ImageError> {
        let invalid = |error: png::DecodingError| ImageError::Invalid(error.to_string());
        let mut decoder = Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(invalid)?;
        let (width, height) = (reader.info().width, reader.info().height);
        limits.check(width, height)?;
        let size = reader
            .output_buffer_size()
            .ok_or(ImageError::TooLarge { width, height })?;
        let mut buffer = vec![0; size];
        let frame = reader.next_frame(&mut buffer).map_err(invalid)?;
        let pixels = to_rgba(&buffer, frame.color_type, frame.line_size, width, height)?;
        Image::new(width, height, pixels)
    }

    fn encode(
        &self,
        image: &Image,
        _mime: &MediaType,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, ImageError> {
        let failed = |error: png::EncodingError| ImageError::Invalid(error.to_string());
        let alpha = image.has_transparency();
        let mut out = Vec::new();
        let mut encoder = Encoder::new(&mut out, image.width(), image.height());
        encoder.set_color(if alpha {
            ColorType::Rgba
        } else {
            ColorType::Rgb
        });
        encoder.set_depth(BitDepth::Eight);
        encoder.set_compression(match options.compression {
            Some(c) if c < 0.25 => Compression::Fastest,
            Some(c) if c < 0.5 => Compression::Fast,
            Some(c) if c >= 0.85 => Compression::High,
            _ => Compression::Balanced,
        });
        let mut writer = encoder.write_header().map_err(failed)?;
        if alpha {
            writer.write_image_data(image.pixels()).map_err(failed)?;
        } else {
            let rgb: Vec<u8> = image
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect();
            writer.write_image_data(&rgb).map_err(failed)?;
        }
        writer.finish().map_err(failed)?;
        Ok(out)
    }
}

/// 8-bit grey, grey + alpha, RGB or RGBA rows (`line_size` bytes each) to
/// tightly packed RGBA.
fn to_rgba(
    buffer: &[u8],
    color: ColorType,
    line_size: usize,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, ImageError> {
    let channels = match color {
        ColorType::Grayscale => 1,
        ColorType::GrayscaleAlpha => 2,
        ColorType::Rgb => 3,
        ColorType::Rgba => 4,
        ColorType::Indexed => {
            return Err(ImageError::Unsupported("PNG palette not expanded".into()));
        }
    };
    let row_bytes = width as usize * channels;
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for row in buffer.chunks(line_size).take(height as usize) {
        for p in row[..row_bytes].chunks_exact(channels) {
            pixels.extend_from_slice(&match channels {
                1 => [p[0], p[0], p[0], 255],
                2 => [p[0], p[0], p[0], p[1]],
                3 => [p[0], p[1], p[2], 255],
                _ => [p[0], p[1], p[2], p[3]],
            });
        }
    }
    Ok(pixels)
}
