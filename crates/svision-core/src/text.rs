use std::rc::Rc;

use crate::{Color, Point, Size, painter::Painter};

/// Description of a font request.
///
/// The built-in software text rasterizer currently resolves all requests to the
/// platform UI font; family/bold/italic are retained so richer rasterizers can
/// honour them.
#[derive(Clone, Debug)]
pub struct FontSpec {
    pub family: Option<String>,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
}

impl FontSpec {
    /// The same font at `scale` times its size: the size it is drawn at on a
    /// screen of that scale.
    pub fn scaled(&self, scale: f32) -> FontSpec {
        FontSpec {
            size: self.size * scale,
            ..self.clone()
        }
    }

    pub fn new(size: f32) -> Self {
        Self {
            family: None,
            size,
            bold: false,
            italic: false,
        }
    }

    pub fn family(mut self, family: impl Into<String>) -> Self {
        self.family = Some(family.into());
        self
    }

    pub fn bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }

    pub fn italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }
}

/// Pluggable text measurement used during layout.
///
/// A graphics backend can provide a real implementation (see
/// `svision-raster-soft::CosmicTextEngine`) through
/// [`TextRasterizer::text_engine`](crate::TextRasterizer::text_engine).
pub trait TextEngine {
    fn measure(&self, text: &str, font: &FontSpec) -> Size;

    /// The clusters of one line of `text` at `font`, in logical order, with
    /// their visual edges (see [`TextCluster`]). Engines that shape text
    /// report the real positions; the default lays characters out one after
    /// another from the left, using `measure`.
    fn clusters(&self, text: &str, font: &FontSpec) -> Vec<TextCluster> {
        let mut clusters = Vec::new();
        let mut boundaries: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
        boundaries.push(text.len());
        for pair in boundaries.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            let left = self.measure(&text[..start], font).width;
            let right = self.measure(&text[..end], font).width;
            clusters.push(TextCluster {
                start,
                end,
                left,
                right,
                rtl: false,
            });
        }
        clusters
    }
}

/// One cluster of a line of text: the bytes `start..end`, drawn between the
/// visual edges `left` and `right` (in logical pixels, from the line's left
/// edge). `rtl` is set when the cluster runs right to left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextCluster {
    pub start: usize,
    pub end: usize,
    pub left: f32,
    pub right: f32,
    pub rtl: bool,
}

/// Dependency-free approximation, used until a backend supplies a real engine.
#[derive(Clone, Copy, Debug, Default)]
pub struct ApproxTextEngine;

impl TextEngine for ApproxTextEngine {
    fn measure(&self, text: &str, font: &FontSpec) -> Size {
        let size = font.size.max(1.0);
        let mut max_chars = 0usize;
        let mut lines = 0usize;
        for line in text.lines() {
            lines += 1;
            max_chars = max_chars.max(line.chars().count());
        }
        if lines == 0 {
            lines = 1;
        }
        let char_width = size * if font.bold { 0.58 } else { 0.54 };
        Size::new(max_chars as f32 * char_width, lines as f32 * size * 1.25)
    }
}

/// Orientation of rendered text.
///
/// Text orientations supported by the rasterizer for vertical tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextOrientation {
    #[default]
    Horizontal,
    /// Text rotated 90° counter-clockwise (West tabs).
    VerticalCCW,
    /// Text rotated 90° clockwise (East tabs).
    VerticalCW,
}

/// Text drawing capability layered on top of a [`Painter`].
///
/// Implementations rasterize glyphs into the underlying painting surface via
/// [`TextRasterizer::draw_text`]. The optional [`TextEngine`] supplies real
/// text metrics for layout.
pub trait TextRasterizer: Painter {
    /// Draws text with its top-left corner at `origin`.
    fn draw_text(&mut self, text: &str, origin: Point, font: &FontSpec, color: Color);

    /// The distance from the top of a line of `font` to its baseline.
    /// Backends that know the font's metrics should override this; the
    /// default is a rough guess.
    // FIXME: 0.8 of the size is a guess; make this required, so each backend
    // answers from its font's metrics.
    fn ascent(&self, font: &FontSpec) -> f32 {
        font.size * 0.8
    }

    /// Draws text at a baseline point with an explicit orientation.
    ///
    /// Backends with rotated glyph support should override this; the default
    /// stacks characters so the trait remains usable by simple backends.
    fn draw_text_oriented(
        &mut self,
        text: &str,
        baseline: Point,
        font: &FontSpec,
        color: Color,
        orientation: TextOrientation,
    ) {
        match orientation {
            TextOrientation::Horizontal => self.draw_text(
                text,
                Point::new(baseline.x, baseline.y - font.size * 0.8),
                font,
                color,
            ),
            TextOrientation::VerticalCCW | TextOrientation::VerticalCW => {
                let step = font.size.max(1.0);
                for (index, character) in text.chars().enumerate() {
                    let offset = index as f32 * step;
                    let origin = match orientation {
                        TextOrientation::VerticalCCW => {
                            Point::new(baseline.x - font.size * 0.4, baseline.y - offset)
                        }
                        _ => Point::new(baseline.x - font.size * 0.4, baseline.y + offset),
                    };
                    self.draw_text(&character.to_string(), origin, font, color);
                }
            }
        }
    }

    /// Optional real text metrics implementation for layout.
    fn text_engine(&self) -> Option<Rc<dyn TextEngine>> {
        None
    }
}

/// The direction of a paragraph of text.
///
/// `Auto` follows the text: a paragraph runs right to left when its first
/// strong character (a letter of a right-to-left script) is one. The other
/// two force the direction, as Windows does when the keyboard's direction
/// changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextDirection {
    #[default]
    Auto,
    LeftToRight,
    RightToLeft,
}

impl TextDirection {
    /// Whether a paragraph of `text` runs right to left in this direction.
    pub fn is_rtl(self, text: &str) -> bool {
        match self {
            TextDirection::Auto => first_strong_is_rtl(text),
            TextDirection::LeftToRight => false,
            TextDirection::RightToLeft => true,
        }
    }

    /// The invisible mark that sets this direction for a text engine: a
    /// strong character at the start of the text decides the paragraph's
    /// direction. Empty for `Auto`, which the engine detects itself.
    pub fn mark(self) -> &'static str {
        match self {
            TextDirection::Auto => "",
            TextDirection::LeftToRight => "\u{200E}",
            TextDirection::RightToLeft => "\u{200F}",
        }
    }
}

/// Whether the first strong character of `text` is of a right-to-left script
/// (Unicode's rule for paragraph direction, P2). Neutral characters (spaces,
/// digits, punctuation) are skipped.
pub fn first_strong_is_rtl(text: &str) -> bool {
    for character in text.chars() {
        if is_rtl_script(character) {
            return true;
        }
        if character.is_alphabetic() {
            return false;
        }
    }
    false
}

/// Characters of right-to-left scripts: Hebrew, Arabic, Syriac, Thaana, N'Ko
/// and their presentation forms, and the Hebrew and Arabic supplements.
fn is_rtl_script(character: char) -> bool {
    matches!(
        character as u32,
        0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_follows_the_first_strong_character() {
        assert!(!TextDirection::Auto.is_rtl("hello שלום"));
        assert!(TextDirection::Auto.is_rtl("  123 שלום hello"));
        assert!(TextDirection::Auto.is_rtl("مرحبا"));
        assert!(!TextDirection::Auto.is_rtl("123 !?"));
    }

    #[test]
    fn a_forced_direction_ignores_the_text() {
        assert!(TextDirection::RightToLeft.is_rtl("hello"));
        assert!(!TextDirection::LeftToRight.is_rtl("שלום"));
    }

    #[test]
    fn the_marks_are_strong_characters_of_their_direction() {
        assert_eq!(TextDirection::RightToLeft.mark(), "\u{200F}");
        assert_eq!(TextDirection::LeftToRight.mark(), "\u{200E}");
        assert_eq!(TextDirection::Auto.mark(), "");
    }
}
