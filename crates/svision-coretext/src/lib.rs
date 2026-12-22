//! Text on macOS, with CoreText: the layout Cocoa's text system uses.
//!
//! [`CoreText`] is a [`TextSystem`]: it measures and lays text out (bidi,
//! clusters, caret positions), and draws each glyph into an alpha mask with
//! Core Graphics, which the soft rasterizer blends. Use it with
//! `SoftRasterizer::with_text_system`.
//!
//! Only macOS has CoreText; on other systems this crate is empty.

#![cfg(target_os = "macos")]

use std::{cell::RefCell, ffi::c_void, rc::Rc};

use core_foundation::{
    base::{CFType, TCFType},
    dictionary::CFDictionary,
    string::{CFString, CFStringRef},
};
use svision_core::{FontSpec, Size, TextCluster};
use svision_raster_soft::{GlyphMask, TextSystem};

type CTFontRef = *const c_void;
type CTLineRef = *const c_void;
type CTRunRef = *const c_void;
type CFAttributedStringRef = *const c_void;
type CFArrayRef = *const c_void;
type CFDictionaryRef = core_foundation::dictionary::CFDictionaryRef;
type CGContextRef = *mut c_void;
type CGFloat = f64;

/// The family used when a spec names none.
const DEFAULT_FAMILY: &str = "Helvetica";

/// CoreText's symbolic trait bits (`kCTFontItalicTrait`, `kCTFontBoldTrait`).
const ITALIC_TRAIT: u32 = 1 << 0;
const BOLD_TRAIT: u32 = 1 << 1;

/// `kCTFontOrientationDefault`.
const ORIENTATION_DEFAULT: u32 = 0;
/// `kCGImageAlphaOnly`: a bitmap that holds only coverage.
const IMAGE_ALPHA_ONLY: u32 = 7;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGPoint {
    x: CGFloat,
    y: CGFloat,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGSize {
    width: CGFloat,
    height: CGFloat,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CFRange {
    location: isize,
    length: isize,
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    static kCTFontAttributeName: CFStringRef;

    fn CTFontCreateWithName(name: CFStringRef, size: CGFloat, matrix: *const c_void) -> CTFontRef;
    fn CTFontCreateCopyWithSymbolicTraits(
        font: CTFontRef,
        size: CGFloat,
        matrix: *const c_void,
        sym_trait_value: u32,
        sym_trait_mask: u32,
    ) -> CTFontRef;
    fn CTFontGetBoundingRectsForGlyphs(
        font: CTFontRef,
        orientation: u32,
        glyphs: *const u16,
        bounding_rects: *mut CGRect,
        count: isize,
    ) -> CGRect;
    fn CTFontDrawGlyphs(
        font: CTFontRef,
        glyphs: *const u16,
        positions: *const CGPoint,
        count: usize,
        context: CGContextRef,
    );
    fn CTLineCreateWithAttributedString(string: CFAttributedStringRef) -> CTLineRef;
    fn CTLineGetTypographicBounds(
        line: CTLineRef,
        ascent: *mut CGFloat,
        descent: *mut CGFloat,
        leading: *mut CGFloat,
    ) -> f64;
    fn CTLineGetOffsetForStringIndex(
        line: CTLineRef,
        index: isize,
        secondary: *mut CGFloat,
    ) -> CGFloat;
    fn CTLineGetGlyphRuns(line: CTLineRef) -> CFArrayRef;
    fn CTRunGetGlyphCount(run: CTRunRef) -> isize;
    fn CTRunGetGlyphs(run: CTRunRef, range: CFRange, buffer: *mut u16);
    fn CTRunGetPositions(run: CTRunRef, range: CFRange, buffer: *mut CGPoint);
    fn CTRunGetAttributes(run: CTRunRef) -> CFDictionaryRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFAttributedStringCreate(
        allocator: *const c_void,
        string: CFStringRef,
        attributes: CFDictionaryRef,
    ) -> CFAttributedStringRef;
    fn CFArrayGetCount(array: CFArrayRef) -> isize;
    fn CFArrayGetValueAtIndex(array: CFArrayRef, index: isize) -> *const c_void;
    fn CFDictionaryGetValue(dictionary: CFDictionaryRef, key: *const c_void) -> *const c_void;
    fn CFRelease(value: *const c_void);
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        color_space: *const c_void,
        bitmap_info: u32,
    ) -> CGContextRef;
    fn CGContextRelease(context: CGContextRef);
}

/// A CoreText or Core Foundation object we created, released when dropped.
struct Owned(*const c_void);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

/// A font of the spec's family, size, bold and italic.
fn create_font(font: &FontSpec) -> Option<Owned> {
    let family = font.family.as_deref().unwrap_or(DEFAULT_FAMILY);
    let name = CFString::new(family);
    let size = CGFloat::from(font.size.max(1.0));
    let base =
        Owned(unsafe { CTFontCreateWithName(name.as_concrete_TypeRef(), size, std::ptr::null()) });
    if base.0.is_null() {
        return None;
    }
    let mut traits = 0;
    if font.bold {
        traits |= BOLD_TRAIT;
    }
    if font.italic {
        traits |= ITALIC_TRAIT;
    }
    if traits == 0 {
        return Some(base);
    }
    let styled = unsafe {
        CTFontCreateCopyWithSymbolicTraits(base.0, size, std::ptr::null(), traits, traits)
    };
    if styled.is_null() {
        Some(base)
    } else {
        Some(Owned(styled))
    }
}

/// One line of text, laid out by CoreText in one font (fallback fonts are
/// chosen by CoreText for the characters it lacks).
struct Line {
    _font: Owned,
    _attributed: Owned,
    line: Owned,
}

impl Line {
    fn new(text: &str, font: &FontSpec) -> Option<Self> {
        let font = create_font(font)?;
        let string = CFString::new(text);
        let key = unsafe { CFString::wrap_under_get_rule(kCTFontAttributeName) };
        let value = unsafe { CFType::wrap_under_get_rule(font.0) };
        let attributes = CFDictionary::from_CFType_pairs(&[(key.as_CFType(), value)]);
        let attributed = Owned(unsafe {
            CFAttributedStringCreate(
                std::ptr::null(),
                string.as_concrete_TypeRef(),
                attributes.as_concrete_TypeRef(),
            )
        });
        if attributed.0.is_null() {
            return None;
        }
        let line = Owned(unsafe { CTLineCreateWithAttributedString(attributed.0) });
        if line.0.is_null() {
            return None;
        }
        Some(Self {
            _font: font,
            _attributed: attributed,
            line,
        })
    }

    /// The width, ascent, descent and leading of the line.
    fn bounds(&self) -> (f32, f32, f32, f32) {
        let (mut ascent, mut descent, mut leading) = (0.0, 0.0, 0.0);
        let width = unsafe {
            CTLineGetTypographicBounds(self.line.0, &mut ascent, &mut descent, &mut leading)
        };
        (width as f32, ascent as f32, descent as f32, leading as f32)
    }

    /// The natural height of the line: ascent, descent and leading.
    fn height(&self) -> f32 {
        let (_, ascent, descent, leading) = self.bounds();
        ascent + descent + leading
    }

    /// The caret x of the UTF-16 index `index` on this line.
    fn offset(&self, index: usize) -> f32 {
        unsafe {
            CTLineGetOffsetForStringIndex(self.line.0, index as isize, std::ptr::null_mut()) as f32
        }
    }

    /// Each glyph of the line, with its font (CoreText's fallback fonts
    /// included), its glyph id and its pen position from the line's origin.
    fn glyphs(&self) -> Vec<(*const c_void, u16, f32)> {
        let mut out = Vec::new();
        let runs = unsafe { CTLineGetGlyphRuns(self.line.0) };
        if runs.is_null() {
            return out;
        }
        let whole = CFRange {
            location: 0,
            length: 0,
        };
        for index in 0..unsafe { CFArrayGetCount(runs) } {
            let run = unsafe { CFArrayGetValueAtIndex(runs, index) };
            let count = unsafe { CTRunGetGlyphCount(run) }.max(0) as usize;
            let mut glyphs = vec![0u16; count];
            let mut positions = vec![CGPoint { x: 0.0, y: 0.0 }; count];
            unsafe {
                CTRunGetGlyphs(run, whole, glyphs.as_mut_ptr());
                CTRunGetPositions(run, whole, positions.as_mut_ptr());
            }
            let attributes = unsafe { CTRunGetAttributes(run) };
            let font = if attributes.is_null() {
                std::ptr::null()
            } else {
                unsafe { CFDictionaryGetValue(attributes, kCTFontAttributeName as *const c_void) }
            };
            if font.is_null() {
                continue;
            }
            for (glyph, position) in glyphs.into_iter().zip(positions) {
                out.push((font, glyph, position.x as f32));
            }
        }
        out
    }
}

/// The lines of `text`, one per line break.
fn lines(text: &str, font: &FontSpec) -> Vec<Line> {
    text.split('\n')
        .filter_map(|line| Line::new(line, font))
        .collect()
}

/// The glyph mask of one glyph of `font`: its coverage in a bitmap around its
/// bounds. Returns the mask's left edge and top (above the baseline), and the
/// mask.
fn glyph_mask(font: CTFontRef, glyph: u16) -> Option<(i32, i32, u32, u32, Vec<u8>)> {
    let mut rect = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: CGSize {
            width: 0.0,
            height: 0.0,
        },
    };
    let bounds =
        unsafe { CTFontGetBoundingRectsForGlyphs(font, ORIENTATION_DEFAULT, &glyph, &mut rect, 1) };
    if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
        return None;
    }
    let x0 = bounds.origin.x.floor();
    let y0 = bounds.origin.y.floor();
    let width = (bounds.origin.x + bounds.size.width).ceil() - x0;
    let height = (bounds.origin.y + bounds.size.height).ceil() - y0;
    let (width, height) = (width as usize, height as usize);
    let mut pixels = vec![0u8; width * height];
    unsafe {
        let context = CGBitmapContextCreate(
            pixels.as_mut_ptr() as *mut c_void,
            width,
            height,
            8,
            width,
            std::ptr::null(),
            IMAGE_ALPHA_ONLY,
        );
        if context.is_null() {
            return None;
        }
        let position = CGPoint { x: -x0, y: -y0 };
        CTFontDrawGlyphs(font, &glyph, &position, 1, context);
        CGContextRelease(context);
    }
    // The bitmap's first row is its top: the glyph's top edge is `y0 + height`
    // above the baseline.
    Some((
        x0 as i32,
        (y0 + height as f64) as i32,
        width as u32,
        height as u32,
        pixels,
    ))
}

/// The CoreText text system.
#[derive(Clone, Copy, Debug, Default)]
pub struct CoreText;

/// The CoreText system as a shared text system for a soft rasterizer.
pub fn text_system() -> Rc<RefCell<dyn TextSystem>> {
    Rc::new(RefCell::new(CoreText))
}

impl TextSystem for CoreText {
    fn measure(&mut self, text: &str, spec: &FontSpec) -> Size {
        let lines = lines(text, spec);
        let width = lines
            .iter()
            .map(|line| line.bounds().0)
            .fold(0.0f32, f32::max);
        let mut height: f32 = lines.iter().map(Line::height).sum();
        if text.is_empty() || lines.is_empty() {
            height = Line::new("A", spec).map_or(0.0, |line| line.height());
        }
        Size::new(width, height)
    }

    fn clusters(&mut self, text: &str, spec: &FontSpec) -> Vec<TextCluster> {
        let Some(line) = Line::new(text, spec) else {
            return Vec::new();
        };
        let mut clusters = Vec::with_capacity(text.len());
        let mut utf16 = 0usize;
        for (byte, character) in text.char_indices() {
            let units = character.len_utf16();
            let start = line.offset(utf16);
            let end = line.offset(utf16 + units);
            clusters.push(TextCluster {
                start: byte,
                end: byte + character.len_utf8(),
                left: start.min(end),
                right: start.max(end),
                rtl: start > end,
            });
            utf16 += units;
        }
        clusters
    }

    fn ascent(&mut self, spec: &FontSpec) -> f32 {
        Line::new("A", spec).map_or(spec.size * 0.8, |line| line.bounds().1)
    }

    fn glyphs(&mut self, text: &str, spec: &FontSpec) -> Vec<GlyphMask> {
        let mut masks = Vec::new();
        let mut top = 0.0f32;
        for line in lines(text, spec) {
            let ascent = line.bounds().1;
            let baseline = (top + ascent).round() as i32;
            for (font, glyph, pen) in line.glyphs() {
                let Some((left, top_edge, width, height, alpha)) = glyph_mask(font, glyph) else {
                    continue;
                };
                masks.push(GlyphMask {
                    pen_x: pen.round() as i32,
                    baseline,
                    left,
                    top: top_edge,
                    width,
                    height,
                    alpha,
                });
            }
            top += line.height();
        }
        masks
    }
}
