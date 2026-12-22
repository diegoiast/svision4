//! Text for the soft rasterizer. A [`TextSystem`] does the work: it finds the
//! fonts, lays the text out (shaping, bidi), and gives each glyph's mask,
//! which the rasterizer blends. [`CosmicText`] is the cosmic-text system;
//! other systems (CoreText on macOS) implement the same trait.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, SwashCache, SwashContent, Weight,
};
use svision_core::{FontSpec, Size, TextCluster, TextEngine, default_face};

/// The most measurements kept; the cache is emptied when it would grow past this.
const CACHE_LIMIT: usize = 4096;

/// One glyph's mask, in device pixels. Positions are relative to the text's
/// top left corner, and the baseline is `baseline` below it. The mask covers
/// `width` by `height` pixels from (`pen_x + left`, `baseline - top`).
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphMask {
    pub pen_x: i32,
    pub baseline: i32,
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    /// One alpha byte per pixel, `width * height` of them.
    pub alpha: Vec<u8>,
}

/// Lays text out and rasterizes its glyphs. Fonts are given in device pixels:
/// the rasterizer scales a logical [`FontSpec`] before asking.
pub trait TextSystem {
    /// The size of `text` in `spec`: the widest line, and one natural line
    /// height per line.
    fn measure(&mut self, text: &str, spec: &FontSpec) -> Size;

    /// The clusters of one line of `text` in `spec`, in logical order, with
    /// their visual edges.
    fn clusters(&mut self, text: &str, spec: &FontSpec) -> Vec<TextCluster>;

    /// The distance from the top of a line of `spec` to its baseline.
    fn ascent(&mut self, spec: &FontSpec) -> f32;

    /// The glyph masks of `text` in `spec`, positioned relative to the text's
    /// top left corner.
    fn glyphs(&mut self, text: &str, spec: &FontSpec) -> Vec<GlyphMask>;
}

/// What a font is asked for, without its size: the family, bold and italic.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct FontKey {
    family: Option<String>,
    bold: bool,
    italic: bool,
    size_bits: u32,
}

/// The cosmic-text text system, with the system's fonts.
pub struct CosmicText {
    fonts: FontSystem,
    swash: SwashCache,
    /// Measurements by text and font; emptied when it grows past [`CACHE_LIMIT`].
    sizes: HashMap<(String, FontKey), Size>,
    /// The natural line height of each font style, in em.
    line_em: HashMap<FontKey, f32>,
}

impl CosmicText {
    pub fn new() -> Self {
        Self {
            fonts: FontSystem::new(),
            swash: SwashCache::new(),
            sizes: HashMap::new(),
            line_em: HashMap::new(),
        }
    }

    /// The key of `spec`. A spec without a family, or without bold or italic,
    /// takes the default face's.
    fn key(spec: &FontSpec) -> FontKey {
        let default = default_face();
        FontKey {
            family: spec.family.clone().or(default.family),
            bold: spec.bold || default.bold,
            italic: spec.italic || default.italic,
            size_bits: spec.size.to_bits(),
        }
    }

    /// The attributes for `key`. A family that is not installed is replaced by
    /// the system's choice, as cosmic-text does.
    fn attrs(key: &FontKey) -> Attrs<'_> {
        let family = key
            .family
            .as_deref()
            .map_or(Family::SansSerif, Family::Name);
        Attrs::new()
            .family(family)
            .weight(if key.bold {
                Weight::BOLD
            } else {
                Weight::NORMAL
            })
            .style(if key.italic {
                Style::Italic
            } else {
                Style::Normal
            })
    }

    /// The natural line height of `key` at `size` pixels, from the ascent,
    /// descent and leading that the font states.
    fn line_height(&mut self, key: &FontKey, size: f32) -> f32 {
        let style = FontKey {
            size_bits: 0,
            ..key.clone()
        };
        let em = match self.line_em.get(&style) {
            Some(em) => *em,
            None => {
                // Shape a probe to learn which font the style resolves to.
                let probe = self.shape(&Self::attrs(key), "Ag", size, size * 1.25);
                let font = probe
                    .layout_runs()
                    .find_map(|run| run.glyphs.first().map(|glyph| glyph.font_id));
                let em = font
                    .and_then(|id| self.fonts.get_font(id, Weight::NORMAL))
                    .map(|font| {
                        let metrics = font.as_swash().metrics(&[]);
                        (metrics.ascent + metrics.descent + metrics.leading)
                            / f32::from(metrics.units_per_em.max(1))
                    })
                    .unwrap_or(1.25);
                self.line_em.insert(style, em);
                em
            }
        };
        size * em
    }

    /// A shaped buffer for `text` at `size` pixels, lines `line_height` apart.
    fn shape(&mut self, attrs: &Attrs, text: &str, size: f32, line_height: f32) -> Buffer {
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, line_height));
        buffer.set_size(None, None);
        buffer.set_text(text, attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }

    /// The shaped buffer for `text` in `spec`.
    fn buffer(&mut self, text: &str, spec: &FontSpec) -> Buffer {
        let size = spec.size.max(1.0);
        let key = Self::key(spec);
        let line_height = self.line_height(&key, size);
        self.shape(&Self::attrs(&key), text, size, line_height)
    }
}

impl Default for CosmicText {
    fn default() -> Self {
        Self::new()
    }
}

impl TextSystem for CosmicText {
    fn measure(&mut self, text: &str, spec: &FontSpec) -> Size {
        let size = spec.size.max(1.0);
        let cache_key = (text.to_string(), Self::key(spec));
        if let Some(found) = self.sizes.get(&cache_key) {
            return *found;
        }
        let line_height = self.line_height(&cache_key.1, size);
        let buffer = self.buffer(text, spec);
        let width = buffer
            .layout_runs()
            .map(|run| run.line_w)
            .fold(0.0f32, f32::max);
        let lines = text.split('\n').count().max(1) as f32;
        let measured = Size::new(width, lines * line_height);
        if self.sizes.len() >= CACHE_LIMIT {
            self.sizes.clear();
        }
        self.sizes.insert(cache_key, measured);
        measured
    }

    fn ascent(&mut self, spec: &FontSpec) -> f32 {
        let size = spec.size.max(1.0);
        let buffer = self.buffer("H", spec);
        buffer
            .layout_runs()
            .next()
            .map(|run| run.line_y)
            .unwrap_or(size * 0.8)
    }

    fn clusters(&mut self, text: &str, spec: &FontSpec) -> Vec<TextCluster> {
        let buffer = self.buffer(text, spec);
        let mut glyphs: Vec<TextCluster> = buffer
            .layout_runs()
            .flat_map(|run| run.glyphs.iter())
            .map(|glyph| TextCluster {
                start: glyph.start,
                end: glyph.end,
                left: glyph.x,
                right: glyph.x + glyph.w,
                rtl: glyph.level.is_rtl(),
            })
            .collect();
        glyphs.sort_by_key(|c| (c.start, c.end));
        // Glyphs that share a byte range (a cluster of several glyphs) are one.
        let mut clusters: Vec<TextCluster> = Vec::with_capacity(glyphs.len());
        for glyph in glyphs {
            match clusters.last_mut() {
                Some(last) if last.start == glyph.start && last.end == glyph.end => {
                    last.left = last.left.min(glyph.left);
                    last.right = last.right.max(glyph.right);
                }
                _ => clusters.push(glyph),
            }
        }
        clusters
    }

    fn glyphs(&mut self, text: &str, spec: &FontSpec) -> Vec<GlyphMask> {
        let buffer = self.buffer(text, spec);
        let mut glyphs = Vec::new();
        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                // The run's baseline is the glyph's offset within the text.
                let physical = glyph.physical((0.0, run.line_y), 1.0);
                let Some(image) = self
                    .swash
                    .get_image(&mut self.fonts, physical.cache_key)
                    .as_ref()
                else {
                    continue;
                };
                let (width, height) = (image.placement.width, image.placement.height);
                if width == 0 || height == 0 {
                    continue;
                }
                let alpha = alpha_of(image.content, &image.data, (width * height) as usize);
                if alpha.is_empty() {
                    continue;
                }
                glyphs.push(GlyphMask {
                    pen_x: physical.x,
                    baseline: physical.y,
                    left: image.placement.left,
                    top: image.placement.top,
                    width,
                    height,
                    alpha,
                });
            }
        }
        glyphs
    }
}

/// The alpha of a glyph image: a mask is its own alpha; a subpixel mask takes
/// its strongest channel; a colour image (an emoji) takes its alpha channel.
/// Empty if the image data does not hold `pixels` pixels.
fn alpha_of(content: SwashContent, data: &[u8], pixels: usize) -> Vec<u8> {
    if pixels == 0 || data.len() < pixels {
        return Vec::new();
    }
    let stride = data.len() / pixels;
    match content {
        SwashContent::Mask => data[..pixels].to_vec(),
        SwashContent::SubpixelMask => data
            .chunks_exact(stride)
            .map(|pixel| pixel.iter().take(3).copied().max().unwrap_or(0))
            .collect(),
        SwashContent::Color => data
            .chunks_exact(stride)
            .map(|pixel| pixel.last().copied().unwrap_or(0))
            .collect(),
    }
}

/// The [`TextEngine`] of a [`TextSystem`]: it measures text the way the
/// rasterizer draws it, at logical sizes.
#[derive(Clone)]
pub struct TextSystemEngine {
    system: Rc<RefCell<dyn TextSystem>>,
}

impl TextSystemEngine {
    pub fn new(system: Rc<RefCell<dyn TextSystem>>) -> Self {
        Self { system }
    }

    /// The engine of the cosmic-text system.
    pub fn cosmic() -> Option<Self> {
        let system: Rc<RefCell<dyn TextSystem>> = Rc::new(RefCell::new(CosmicText::new()));
        Some(Self::new(system))
    }
}

impl TextEngine for TextSystemEngine {
    fn measure(&self, text: &str, font: &FontSpec) -> Size {
        self.system.borrow_mut().measure(text, font)
    }

    fn clusters(&self, text: &str, font: &FontSpec) -> Vec<TextCluster> {
        self.system.borrow_mut().clusters(text, font)
    }
}
