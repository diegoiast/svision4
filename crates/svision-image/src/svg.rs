// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use resvg::{tiny_skia, usvg};
use svision_core::{
    Image, ImageCodec, ImageError,
    image::{EncodeOptions, FormatSupport, ImageLimits, MediaType},
};

const MIME: &str = "image/svg+xml";

/// Reads SVG, rendered at the size the file declares, with `resvg`. The
/// icon themes of KDE Plasma (Breeze) and GNOME are SVG.
#[derive(Clone, Copy, Debug, Default)]
pub struct SvgCodec;

impl ImageCodec for SvgCodec {
    fn name(&self) -> &str {
        "svg-resvg"
    }

    fn formats(&self) -> Vec<FormatSupport> {
        vec![
            FormatSupport::new(MIME)
                .extensions(["svg"])
                .decode()
                .priority(crate::PRIORITY),
        ]
    }

    fn sniff(&self, head: &[u8]) -> Option<MediaType> {
        // An SVG file has its `<svg` element near the top, after an optional
        // XML declaration and comments.
        head.windows(4)
            .any(|window| window == b"<svg")
            .then(|| MIME.parse().ok())?
    }

    fn decode(
        &self,
        bytes: &[u8],
        mime: Option<&MediaType>,
        limits: &ImageLimits,
    ) -> Result<Image, ImageError> {
        self.decode_at(bytes, mime, limits, None)
    }

    fn decode_at(
        &self,
        bytes: &[u8],
        _mime: Option<&MediaType>,
        limits: &ImageLimits,
        longest: Option<u32>,
    ) -> Result<Image, ImageError> {
        let invalid = |error: usvg::Error| ImageError::Invalid(error.to_string());
        let tree = usvg::Tree::from_data(
            bytes,
            &usvg::Options::default(),
            &usvg::Resolvers::default(),
        )
        .map_err(invalid)?;
        let size = tree.size();
        // Drawn at the wanted size, so it is not scaled up when shown.
        let scale = match longest {
            Some(longest) if size.width().max(size.height()) > 0.0 => {
                longest as f32 / size.width().max(size.height())
            }
            _ => 1.0,
        };
        let width = (size.width() * scale).ceil() as u32;
        let height = (size.height() * scale).ceil() as u32;
        limits.check(width, height)?;
        let mut pixmap =
            tiny_skia::Pixmap::new(width, height).ok_or(ImageError::TooLarge { width, height })?;
        let transform = tiny_skia::Transform::from_scale(scale, scale);
        resvg::render(&tree, transform, &mut pixmap.as_mut());
        // The pixmap is premultiplied; an Image holds straight RGBA.
        let mut pixels = Vec::with_capacity(pixmap.pixels().len() * 4);
        for pixel in pixmap.pixels() {
            let color = pixel.demultiply();
            pixels.extend([color.red(), color.green(), color.blue(), color.alpha()]);
        }
        Image::new(width, height, pixels)
    }

    fn encode(
        &self,
        _image: &Image,
        _mime: &MediaType,
        _options: &EncodeOptions,
    ) -> Result<Vec<u8>, ImageError> {
        Err(ImageError::Unsupported(
            "SVG is read, not written".to_string(),
        ))
    }
}
