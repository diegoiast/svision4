// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use std::io::Cursor;

use jpeg_encoder::{ColorType, Encoder};
use svision_core::{
    Image, ImageCodec, ImageError,
    image::{EncodeOptions, FormatSupport, ImageLimits, MediaType},
};
use zune_jpeg::{
    JpegDecoder,
    zune_core::{colorspace::ColorSpace, options::DecoderOptions},
};

const MIME: &str = "image/jpeg";
const MAGIC: &[u8] = &[0xFF, 0xD8, 0xFF];
/// Used when [`EncodeOptions::quality`] is not set.
const DEFAULT_QUALITY: f32 = 0.9;

/// Reads JPEG with `zune-jpeg` and writes it with `jpeg-encoder`.
///
/// JPEG has no transparency: writing an image that has some needs
/// [`EncodeOptions::background`] to blend it onto, else it is refused.
/// Writing honours [`EncodeOptions::quality`] (0.9 when unset) and the extra
/// option `"jpeg.progressive" = "true"`.
#[derive(Clone, Copy, Debug, Default)]
pub struct JpegCodec;

impl ImageCodec for JpegCodec {
    fn name(&self) -> &str {
        "jpeg-rs"
    }

    fn formats(&self) -> Vec<FormatSupport> {
        vec![
            FormatSupport::new(MIME)
                .extensions(["jpg", "jpeg", "jpe", "jfif"])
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
        let invalid =
            |error: zune_jpeg::errors::DecodeErrors| ImageError::Invalid(error.to_string());
        let options = DecoderOptions::default()
            .jpeg_set_out_colorspace(ColorSpace::RGBA)
            .set_max_width(limits.max_width as usize)
            .set_max_height(limits.max_height as usize);
        let mut decoder = JpegDecoder::new_with_options(Cursor::new(bytes), options);
        decoder.decode_headers().map_err(invalid)?;
        let info = decoder
            .info()
            .ok_or_else(|| ImageError::Invalid("no JPEG header".into()))?;
        let (width, height) = (info.width as u32, info.height as u32);
        limits.check(width, height)?;
        let pixels = decoder.decode().map_err(invalid)?;
        Image::new(width, height, pixels)
    }

    fn encode(
        &self,
        image: &Image,
        _mime: &MediaType,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, ImageError> {
        let (Ok(width), Ok(height)) = (u16::try_from(image.width()), u16::try_from(image.height()))
        else {
            return Err(ImageError::Unsupported(
                "JPEG images are at most 65535 pixels a side".into(),
            ));
        };
        let rgb: Vec<u8> = image
            .for_opaque_format(options)?
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        let quality = options.quality.unwrap_or(DEFAULT_QUALITY).clamp(0.0, 1.0);
        let mut out = Vec::new();
        let mut encoder = Encoder::new(&mut out, (quality * 99.0).round() as u8 + 1);
        encoder.set_progressive(options.extra("jpeg.progressive") == Some("true"));
        encoder
            .encode(&rgb, width, height, ColorType::Rgb)
            .map_err(|error| ImageError::Invalid(error.to_string()))?;
        Ok(out)
    }
}
