//! Text layout with DirectWrite, and glyph drawing with GDI+.
//!
//! DirectWrite lays the text out: its runs, bidi order, glyph positions, and
//! the caret and hit-test positions the widgets use. GDI+ draws the glyphs:
//! DirectWrite calls a text renderer with each glyph run, and the run is drawn
//! with `GdipDrawDriverString` at the positions DirectWrite gave.

use std::{ffi::c_void, iter::once, ptr::null_mut};

use svision_core::{FontSpec, Point, Size, TextCluster, TextEngine};
use windows::{
    Win32::{
        Foundation::E_FAIL,
        Graphics::{
            DirectWrite::{
                DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC,
                DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_GLYPH_OFFSET, DWRITE_GLYPH_RUN, DWRITE_GLYPH_RUN_DESCRIPTION,
                DWRITE_HIT_TEST_METRICS, DWRITE_LINE_METRICS, DWRITE_MATRIX, DWRITE_MEASURING_MODE,
                DWRITE_STRIKETHROUGH, DWRITE_TEXT_METRICS, DWRITE_UNDERLINE, DWriteCreateFactory,
                IDWriteFactory, IDWriteGdiInterop, IDWriteInlineObject, IDWritePixelSnapping,
                IDWritePixelSnapping_Impl, IDWriteTextLayout, IDWriteTextRenderer,
                IDWriteTextRenderer_Impl,
            },
            Gdi::{HDC, LOGFONTW},
            GdiPlus::{
                GdipCreateFontFromLogfontW, GdipDeleteFont, GdipDrawDriverString, GpBrush, GpFont,
                GpGraphics, Ok as GdipOk,
            },
        },
    },
    core::{BOOL, IUnknown, PCWSTR, Ref, Result as WinResult, implement},
};

/// The DirectWrite layout engine. It implements [`TextEngine`], so widgets
/// measure and place text the way it is drawn.
pub struct DirectWriteEngine {
    factory: IDWriteFactory,
}

impl DirectWriteEngine {
    pub fn new() -> Option<Self> {
        let factory = unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) };
        factory.ok().map(|factory| Self { factory })
    }

    /// The layout of `text` in `font`, with no wrapping: lines are split only
    /// where the text has line breaks.
    fn layout(&self, text: &str, font: &FontSpec) -> Option<IDWriteTextLayout> {
        let family: Vec<u16> = font
            .family
            .as_deref()
            .unwrap_or("Segoe UI")
            .encode_utf16()
            .chain(once(0))
            .collect();
        let locale: Vec<u16> = "en-us".encode_utf16().chain(once(0)).collect();
        let weight = if font.bold {
            DWRITE_FONT_WEIGHT_BOLD
        } else {
            DWRITE_FONT_WEIGHT_NORMAL
        };
        let style = if font.italic {
            DWRITE_FONT_STYLE_ITALIC
        } else {
            DWRITE_FONT_STYLE_NORMAL
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let format = self
                .factory
                .CreateTextFormat(
                    PCWSTR(family.as_ptr()),
                    None,
                    weight,
                    style,
                    DWRITE_FONT_STRETCH_NORMAL,
                    font.size.max(1.0),
                    PCWSTR(locale.as_ptr()),
                )
                .ok()?;
            self.factory
                .CreateTextLayout(&wide, &format, f32::MAX, f32::MAX)
                .ok()
        }
    }

    /// The natural height of one line of `font`.
    fn line_height(&self, font: &FontSpec) -> f32 {
        self.measure("A", font).height
    }

    /// The baseline of the first line of `text` in `font`, from its top.
    pub fn ascent(&self, text: &str, font: &FontSpec) -> f32 {
        let text = if text.is_empty() { "A" } else { text };
        let Some(layout) = self.layout(text, font) else {
            return font.size * 0.8;
        };
        let mut lines = [DWRITE_LINE_METRICS::default(); 1];
        let mut count = 0u32;
        let ok = unsafe { layout.GetLineMetrics(Some(&mut lines), &mut count) }.is_ok();
        if ok && count > 0 {
            lines[0].baseline
        } else {
            font.size * 0.8
        }
    }

    /// Draws `text` with its top left corner at `origin`, into `graphics`
    /// (a GDI+ graphics on `hdc`) with the GDI+ brush `brush`.
    pub fn draw(
        &self,
        hdc: HDC,
        graphics: *mut GpGraphics,
        brush: *mut GpBrush,
        text: &str,
        origin: Point,
        font: &FontSpec,
    ) {
        let Some(layout) = self.layout(text, font) else {
            return;
        };
        let Ok(interop) = (unsafe { self.factory.GetGdiInterop() }) else {
            return;
        };
        let drawer = GlyphRunDrawer {
            graphics,
            brush,
            hdc,
            interop,
        };
        let renderer: IDWriteTextRenderer = drawer.into();
        let _ = unsafe { layout.Draw(None, &renderer, origin.x, origin.y) };
    }
}

impl TextEngine for DirectWriteEngine {
    fn measure(&self, text: &str, font: &FontSpec) -> Size {
        if text.is_empty() {
            return Size::new(0.0, self.line_height(font));
        }
        let Some(layout) = self.layout(text, font) else {
            return Size::ZERO;
        };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        if unsafe { layout.GetMetrics(&mut metrics) }.is_err() {
            return Size::ZERO;
        }
        Size::new(metrics.widthIncludingTrailingWhitespace, metrics.height)
    }

    /// One cluster per character, from DirectWrite's hit test of each
    /// character's position: its visual left edge, its width, and its
    /// bidi level (odd is right to left).
    fn clusters(&self, text: &str, font: &FontSpec) -> Vec<TextCluster> {
        let Some(layout) = self.layout(text, font) else {
            return Vec::new();
        };
        let mut clusters = Vec::with_capacity(text.len());
        let mut utf16 = 0u32;
        for (byte, character) in text.char_indices() {
            let (mut x, mut y) = (0.0f32, 0.0f32);
            let mut metrics = DWRITE_HIT_TEST_METRICS::default();
            let hit =
                unsafe { layout.HitTestTextPosition(utf16, false, &mut x, &mut y, &mut metrics) };
            if hit.is_ok() {
                clusters.push(TextCluster {
                    start: byte,
                    end: byte + character.len_utf8(),
                    left: metrics.left,
                    right: metrics.left + metrics.width,
                    rtl: metrics.bidiLevel % 2 == 1,
                });
            }
            utf16 += character.len_utf16() as u32;
        }
        clusters
    }
}

/// The text renderer DirectWrite calls with each glyph run. Its runs are
/// drawn by GDI+, with the glyph indices DirectWrite chose.
#[implement(IDWriteTextRenderer, IDWritePixelSnapping)]
struct GlyphRunDrawer {
    graphics: *mut GpGraphics,
    brush: *mut GpBrush,
    hdc: HDC,
    interop: IDWriteGdiInterop,
}

impl GlyphRunDrawer_Impl {
    /// Draws one run whose baseline starts at (`x`, `y`).
    unsafe fn draw_run(&self, x: f32, y: f32, run: &DWRITE_GLYPH_RUN) -> WinResult<()> {
        let count = run.glyphCount as usize;
        if count == 0 || run.glyphIndices.is_null() || run.glyphAdvances.is_null() {
            return Ok(());
        }
        let Some(face) = &*run.fontFace else {
            return Ok(());
        };

        // GDI+ needs the same font as DirectWrite: the GDI description of the
        // face. Its height is the em size, given as a negative value.
        let mut logfont = LOGFONTW::default();
        unsafe {
            self.interop.ConvertFontFaceToLOGFONT(face, &mut logfont)?;
        }
        logfont.lfHeight = -(run.fontEmSize.round().max(1.0) as i32);
        let mut font: *mut GpFont = null_mut();
        if unsafe { GdipCreateFontFromLogfontW(self.hdc, &logfont, &mut font) } != GdipOk {
            return Ok(());
        }

        let indices = unsafe { std::slice::from_raw_parts(run.glyphIndices, count) };
        let advances = unsafe { std::slice::from_raw_parts(run.glyphAdvances, count) };
        let offsets: Option<&[DWRITE_GLYPH_OFFSET]> = if run.glyphOffsets.is_null() {
            None
        } else {
            Some(unsafe { std::slice::from_raw_parts(run.glyphOffsets, count) })
        };
        let mut pen = x;
        let mut positions = Vec::with_capacity(count);
        for (i, advance) in advances.iter().enumerate() {
            let (dx, dy) =
                offsets.map_or((0.0, 0.0), |o| (o[i].advanceOffset, o[i].ascenderOffset));
            positions.push(windows::Win32::Graphics::GdiPlus::PointF {
                X: pen + dx,
                Y: y - dy,
            });
            pen += advance;
        }
        // Flags 0: the text is glyph indices, not characters.
        unsafe {
            GdipDrawDriverString(
                self.graphics,
                indices.as_ptr(),
                count as i32,
                font,
                self.brush,
                positions.as_ptr(),
                0,
                null_mut(),
            );
            GdipDeleteFont(font);
        }
        Ok(())
    }
}

impl IDWritePixelSnapping_Impl for GlyphRunDrawer_Impl {
    fn IsPixelSnappingDisabled(&self, _context: *const c_void) -> WinResult<BOOL> {
        Ok(BOOL(0))
    }

    fn GetCurrentTransform(
        &self,
        _context: *const c_void,
        transform: *mut DWRITE_MATRIX,
    ) -> WinResult<()> {
        unsafe {
            *transform = DWRITE_MATRIX {
                m11: 1.0,
                m12: 0.0,
                m21: 0.0,
                m22: 1.0,
                dx: 0.0,
                dy: 0.0,
            };
        }
        Ok(())
    }

    fn GetPixelsPerDip(&self, _context: *const c_void) -> WinResult<f32> {
        // Layout is in logical pixels, which GDI+ draws one to one.
        Ok(1.0)
    }
}

impl IDWriteTextRenderer_Impl for GlyphRunDrawer_Impl {
    fn DrawGlyphRun(
        &self,
        _context: *const c_void,
        baselineoriginx: f32,
        baselineoriginy: f32,
        _measuringmode: DWRITE_MEASURING_MODE,
        glyphrun: *const DWRITE_GLYPH_RUN,
        _glyphrundescription: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _clientdrawingeffect: Ref<IUnknown>,
    ) -> WinResult<()> {
        if glyphrun.is_null() {
            return Err(E_FAIL.into());
        }
        unsafe { self.draw_run(baselineoriginx, baselineoriginy, &*glyphrun) }
    }

    // Underlines and strikethrough are not part of the widgets' text.
    fn DrawUnderline(
        &self,
        _context: *const c_void,
        _baselineoriginx: f32,
        _baselineoriginy: f32,
        _underline: *const DWRITE_UNDERLINE,
        _clientdrawingeffect: Ref<IUnknown>,
    ) -> WinResult<()> {
        Ok(())
    }

    fn DrawStrikethrough(
        &self,
        _context: *const c_void,
        _baselineoriginx: f32,
        _baselineoriginy: f32,
        _strikethrough: *const DWRITE_STRIKETHROUGH,
        _clientdrawingeffect: Ref<IUnknown>,
    ) -> WinResult<()> {
        Ok(())
    }

    fn DrawInlineObject(
        &self,
        _context: *const c_void,
        _originx: f32,
        _originy: f32,
        _inlineobject: Ref<IDWriteInlineObject>,
        _issideways: BOOL,
        _isrighttoleft: BOOL,
        _clientdrawingeffect: Ref<IUnknown>,
    ) -> WinResult<()> {
        Ok(())
    }
}
