// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! GDI+ presentation backend for Windows.
//!
//! This backend draws directly into the window's device context with GDI+.
//! Text is laid out by DirectWrite and its glyphs are drawn by GDI+ (see
//! [`DirectWriteEngine`]), so the caret and the drawn text agree.

#![cfg(windows)]

mod directwrite;
#[cfg(feature = "cosmic-text")]
mod masks;

pub use directwrite::DirectWriteEngine;

/// How the rasterizer draws text: GDI+ draws DirectWrite's glyphs, or, with
/// the `cosmic-text` feature, cosmic-text's glyph masks are drawn as images.
enum TextDrawer {
    #[cfg(not(feature = "cosmic-text"))]
    DirectWrite(Rc<DirectWriteEngine>),
    #[cfg(feature = "cosmic-text")]
    Masks(Rc<std::cell::RefCell<dyn svision_raster_soft::TextSystem>>),
}

use std::{error::Error, ffi::c_void, ptr::null_mut, rc::Rc, sync::Arc, sync::OnceLock};

use svision_core::{
    Color, FontSpec, GraphicsBackend, Painter, Point, Rect, Size, TextEngine, TextOrientation,
    TextRasterizer,
};
use svision_winit::WinitBackend;
use windows::Win32::{
    Foundation::HWND,
    Graphics::{
        Gdi::{GetDC, HDC, ReleaseDC},
        GdiPlus::{
            CombineModeIntersect, FillModeAlternate, GdipAddPathArc, GdipAddPathLine,
            GdipClosePathFigure, GdipCreateFromHDC, GdipCreateMatrix, GdipCreatePath,
            GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteMatrix, GdipDeletePath,
            GdipDeletePen, GdipDrawLine, GdipDrawPath, GdipDrawRectangle, GdipFillEllipse,
            GdipFillPath, GdipFillRectangle, GdipGetWorldTransform, GdipGraphicsClear,
            GdipRestoreGraphics, GdipRotateWorldTransform, GdipSaveGraphics,
            GdipScaleWorldTransform, GdipSetClipRectI, GdipSetSmoothingMode,
            GdipSetTextRenderingHint, GdipSetWorldTransform, GdipTranslateWorldTransform,
            GdiplusStartup, GdiplusStartupInput, GpBrush, GpGraphics, GpPath, GpPen, GpSolidFill,
            Matrix, MatrixOrderAppend, MatrixOrderPrepend, Ok as GdipOk, SmoothingModeAntiAlias,
            TextRenderingHintAntiAliasGridFit, UnitPixel,
        },
    },
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

static STARTUP: OnceLock<Result<(), String>> = OnceLock::new();

fn ensure_gdiplus() -> Result<(), Box<dyn Error>> {
    let result = STARTUP.get_or_init(|| {
        let mut token = 0usize;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let status = unsafe { GdiplusStartup(&mut token, &input, null_mut()) };
        if status == GdipOk {
            Ok(())
        } else {
            Err(format!("GdiplusStartup failed with status {}", status.0))
        }
    });
    match result {
        Ok(()) => Ok(()),
        Err(message) => Err(message.clone().into()),
    }
}

fn argb(color: Color) -> u32 {
    (u32::from(color.a) << 24)
        | (u32::from(color.r) << 16)
        | (u32::from(color.g) << 8)
        | u32::from(color.b)
}

pub struct GdiPlusRasterizer {
    hwnd: HWND,
    hdc: Option<HDC>,
    graphics: Option<*mut GpGraphics>,
    size: Size,
    /// Device pixels per logical pixel ([`Painter::set_scale`]).
    scale: f32,
    clip_states: Vec<Option<u32>>,
    text_engine: Option<Rc<dyn TextEngine>>,
    text_drawer: Option<TextDrawer>,
}

/// The text engine (for layout) and the drawer (for glyphs) of this build:
/// DirectWrite with GDI+ glyphs, or cosmic-text with the `cosmic-text`
/// feature.
fn text_backends() -> (Option<Rc<dyn TextEngine>>, Option<TextDrawer>) {
    #[cfg(feature = "cosmic-text")]
    {
        let system: Rc<std::cell::RefCell<dyn svision_raster_soft::TextSystem>> = Rc::new(
            std::cell::RefCell::new(svision_raster_soft::CosmicText::new()),
        );
        let engine = Rc::new(svision_raster_soft::TextSystemEngine::new(system.clone()));
        (
            Some(engine as Rc<dyn TextEngine>),
            Some(TextDrawer::Masks(system)),
        )
    }
    #[cfg(not(feature = "cosmic-text"))]
    {
        match DirectWriteEngine::new().map(Rc::new) {
            Some(engine) => (
                Some(engine.clone() as Rc<dyn TextEngine>),
                Some(TextDrawer::DirectWrite(engine)),
            ),
            None => (None, None),
        }
    }
}

impl GdiPlusRasterizer {
    fn new(hwnd: HWND) -> Self {
        let (text_engine, text_drawer) = text_backends();
        Self {
            hwnd,
            hdc: None,
            graphics: None,
            size: Size::ZERO,
            scale: 1.0,
            clip_states: Vec::new(),
            text_engine,
            text_drawer,
        }
    }

    fn end_frame(&mut self) {
        self.clip_states.clear();
        if let Some(graphics) = self.graphics.take() {
            unsafe {
                windows::Win32::Graphics::GdiPlus::GdipDeleteGraphics(graphics);
            }
        }
        if let Some(hdc) = self.hdc.take() {
            unsafe {
                ReleaseDC(Some(self.hwnd), hdc);
            }
        }
    }

    fn with_brush(&mut self, color: Color, draw: impl FnOnce(*mut GpGraphics, *mut GpBrush)) {
        let Some(graphics) = self.graphics else {
            return;
        };
        let mut brush: *mut GpSolidFill = null_mut();
        let status = unsafe { GdipCreateSolidFill(argb(color), &mut brush) };
        if status != GdipOk {
            return;
        }
        draw(graphics, brush as *mut GpBrush);
        unsafe {
            GdipDeleteBrush(brush as *mut GpBrush);
        }
    }

    fn with_pen(
        &mut self,
        color: Color,
        width: f32,
        draw: impl FnOnce(*mut GpGraphics, *mut GpPen),
    ) {
        let Some(graphics) = self.graphics else {
            return;
        };
        let mut pen: *mut GpPen = null_mut();
        let status = unsafe { GdipCreatePen1(argb(color), width.max(1.0), UnitPixel, &mut pen) };
        if status != GdipOk {
            return;
        }
        draw(graphics, pen);
        unsafe {
            GdipDeletePen(pen);
        }
    }

    fn rounded_path(rect: Rect, radius: f32) -> Option<*mut GpPath> {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return None;
        }
        let radius = radius.max(0.0).min(rect.width.min(rect.height) * 0.5);
        let mut path: *mut GpPath = null_mut();
        let status = unsafe { GdipCreatePath(FillModeAlternate, &mut path) };
        if status != GdipOk {
            return None;
        }
        let x = rect.x;
        let y = rect.y;
        let w = rect.width;
        let h = rect.height;
        let d = radius * 2.0;
        unsafe {
            if radius <= 0.0 {
                GdipAddPathLine(path, x, y, x + w, y);
                GdipAddPathLine(path, x + w, y, x + w, y + h);
                GdipAddPathLine(path, x + w, y + h, x, y + h);
                GdipAddPathLine(path, x, y + h, x, y);
            } else {
                GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
                GdipAddPathLine(path, x + radius, y, x + w - radius, y);
                GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
                GdipAddPathLine(path, x + w, y + radius, x + w, y + h - radius);
                GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
                GdipAddPathLine(path, x + w - radius, y + h, x + radius, y + h);
                GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
                GdipAddPathLine(path, x, y + h - radius, x, y + radius);
            }
            GdipClosePathFigure(path);
        }
        Some(path)
    }

    fn fill_path(&mut self, path: *mut GpPath, color: Color) {
        self.with_brush(color, |graphics, brush| unsafe {
            GdipFillPath(graphics, brush, path);
        });
    }

    fn stroke_path(&mut self, path: *mut GpPath, color: Color, width: f32) {
        self.with_pen(color, width, |graphics, pen| unsafe {
            GdipDrawPath(graphics, pen, path);
        });
    }

    fn draw_text_inner(&mut self, text: &str, origin: Point, font: &FontSpec, color: Color) {
        let (Some(graphics), Some(drawer)) = (self.graphics, self.text_drawer.as_ref()) else {
            return;
        };
        if text.is_empty() {
            return;
        }
        match drawer {
            #[cfg(not(feature = "cosmic-text"))]
            TextDrawer::DirectWrite(engine) => {
                let Some(hdc) = self.hdc else {
                    return;
                };
                let mut brush: *mut GpSolidFill = null_mut();
                if unsafe { GdipCreateSolidFill(argb(color), &mut brush) } != GdipOk {
                    return;
                }
                engine.draw(hdc, graphics, brush as *mut GpBrush, text, origin, font);
                unsafe {
                    GdipDeleteBrush(brush as *mut GpBrush);
                }
            }
            #[cfg(feature = "cosmic-text")]
            TextDrawer::Masks(system) => {
                masks::draw(system, graphics, text, origin, font, color);
            }
        }
    }
}

impl Painter for GdiPlusRasterizer {
    fn set_scale(&mut self, scale: f32) {
        self.scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
    }

    fn begin_frame(&mut self, size: Size) {
        self.end_frame();
        self.size = size;

        let hdc = unsafe { GetDC(Some(self.hwnd)) };
        if hdc.0.is_null() {
            return;
        }
        let mut graphics: *mut GpGraphics = null_mut();
        let status = unsafe { GdipCreateFromHDC(hdc, &mut graphics) };
        if status != GdipOk {
            unsafe {
                ReleaseDC(Some(self.hwnd), hdc);
            }
            return;
        }
        unsafe {
            let _ = GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
            let _ = GdipSetTextRenderingHint(graphics, TextRenderingHintAntiAliasGridFit);
            // Logical pixels: everything drawn is scaled to the screen.
            // Logical pixels: everything drawn is scaled to the screen.
            let _ = GdipScaleWorldTransform(graphics, self.scale, self.scale, MatrixOrderPrepend);
        }
        self.hdc = Some(hdc);
        self.graphics = Some(graphics);
    }

    fn clear(&mut self, color: Color) {
        if let Some(graphics) = self.graphics {
            unsafe {
                let _ = GdipGraphicsClear(graphics, argb(color));
            }
        }
    }

    fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.with_brush(color, |graphics, brush| unsafe {
            let _ = GdipFillRectangle(graphics, brush, rect.x, rect.y, rect.width, rect.height);
        });
    }

    fn stroke_rect(&mut self, rect: Rect, color: Color, width: f32) {
        let inset = (width * 0.5).max(0.0);
        let rect = rect.inset_all(inset);
        self.with_pen(color, width, |graphics, pen| unsafe {
            let _ = GdipDrawRectangle(graphics, pen, rect.x, rect.y, rect.width, rect.height);
        });
    }

    fn fill_round_rect(&mut self, rect: Rect, radius: f32, color: Color) {
        if let Some(path) = Self::rounded_path(rect, radius) {
            self.fill_path(path, color);
            unsafe {
                GdipDeletePath(path);
            }
        }
    }

    fn stroke_round_rect(&mut self, rect: Rect, radius: f32, color: Color, width: f32) {
        let inset = (width * 0.5).max(0.0);
        if let Some(path) = Self::rounded_path(rect.inset_all(inset), radius) {
            self.stroke_path(path, color, width);
            unsafe {
                GdipDeletePath(path);
            }
        }
    }

    fn fill_ellipse(&mut self, rect: Rect, color: Color) {
        self.with_brush(color, |graphics, brush| unsafe {
            let _ = GdipFillEllipse(graphics, brush, rect.x, rect.y, rect.width, rect.height);
        });
    }

    fn draw_line(&mut self, from: Point, to: Point, color: Color, width: f32) {
        self.with_pen(color, width, |graphics, pen| unsafe {
            let _ = GdipDrawLine(graphics, pen, from.x, from.y, to.x, to.y);
        });
    }

    fn push_clip(&mut self, rect: Rect) {
        let Some(graph) = self.graphics else {
            self.clip_states.push(None);
            return;
        };
        let mut state = 0u32;
        let status = unsafe { GdipSaveGraphics(graph, &mut state) };
        if status != GdipOk {
            self.clip_states.push(None);
            return;
        }
        let status = unsafe {
            GdipSetClipRectI(
                graph,
                rect.x.floor() as i32,
                rect.y.floor() as i32,
                rect.width.ceil() as i32,
                rect.height.ceil() as i32,
                CombineModeIntersect,
            )
        };
        if status != GdipOk {
            unsafe {
                GdipRestoreGraphics(graph, state);
            }
            self.clip_states.push(None);
            return;
        }
        self.clip_states.push(Some(state));
    }

    fn pop_clip(&mut self) {
        let Some(Some(state)) = self.clip_states.pop() else {
            return;
        };
        if let Some(graphics) = self.graphics {
            unsafe {
                GdipRestoreGraphics(graphics, state);
            }
        }
    }
}

impl TextRasterizer for GdiPlusRasterizer {
    fn draw_text(&mut self, text: &str, origin: Point, font: &FontSpec, color: Color) {
        self.draw_text_inner(text, origin, font, color);
    }

    fn ascent(&self, font: &FontSpec) -> f32 {
        match &self.text_drawer {
            #[cfg(not(feature = "cosmic-text"))]
            Some(TextDrawer::DirectWrite(engine)) => engine.ascent("", font),
            #[cfg(feature = "cosmic-text")]
            Some(TextDrawer::Masks(system)) => system.borrow_mut().ascent(font),
            None => font.size * 0.8,
        }
    }

    fn draw_text_oriented(
        &mut self,
        text: &str,
        origin: Point,
        font: &FontSpec,
        color: Color,
        orientation: TextOrientation,
    ) {
        if orientation == TextOrientation::Horizontal || text.is_empty() {
            self.draw_text(text, origin, font, color);
            return;
        }
        let Some(graphics) = self.graphics else {
            return;
        };

        unsafe {
            // GDI+ fills a matrix the caller creates.
            let mut previous: *mut Matrix = null_mut();
            if GdipCreateMatrix(&mut previous) != GdipOk {
                return;
            }
            if GdipGetWorldTransform(graphics, previous) != GdipOk {
                let _ = GdipDeleteMatrix(previous);
                return;
            }

            // GDI+ uses a Y-down coordinate system: negative rotation is
            // counter-clockwise, positive rotation is clockwise.
            let angle = match orientation {
                TextOrientation::VerticalCCW => -90.0,
                TextOrientation::VerticalCW => 90.0,
                TextOrientation::Horizontal => unreachable!(),
            };
            let _ = GdipTranslateWorldTransform(graphics, origin.x, origin.y, MatrixOrderAppend);
            let _ = GdipRotateWorldTransform(graphics, angle, MatrixOrderAppend);

            // Match Cairo/GDI+ rasterized text placement: the supplied point is
            // the rotated baseline, and the bitmap starts one ascent above it.
            let ascent = TextRasterizer::ascent(self, font);
            self.draw_text_inner(text, Point::new(0.0, -ascent), font, color);

            let _ = GdipSetWorldTransform(graphics, previous);
            let _ = GdipDeleteMatrix(previous);
        }
    }

    fn text_engine(&self) -> Option<Rc<dyn TextEngine>> {
        self.text_engine.clone()
    }
}

impl Drop for GdiPlusRasterizer {
    fn drop(&mut self) {
        self.end_frame();
    }
}

pub struct GdiPlusBackend {
    _window: Arc<dyn Window>,
    rasterizer: GdiPlusRasterizer,
    size: Size,
}

impl GdiPlusBackend {
    fn hwnd(window: &dyn Window) -> Result<HWND, Box<dyn Error>> {
        let handle = window.window_handle()?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err("svision-backend-gdiplus requires a Win32 window".into());
        };
        Ok(HWND(handle.hwnd.get() as *mut c_void))
    }
}

impl WinitBackend for GdiPlusBackend {
    fn create(window: Arc<dyn Window>) -> Result<Self, Box<dyn Error>> {
        ensure_gdiplus()?;
        let hwnd = Self::hwnd(window.as_ref())?;
        let inner = window.surface_size();
        let size = Size::new(inner.width as f32, inner.height as f32);
        Ok(Self {
            _window: window,
            rasterizer: GdiPlusRasterizer::new(hwnd),
            size,
        })
    }
}

impl GraphicsBackend for GdiPlusBackend {
    fn name(&self) -> &str {
        "GDI+"
    }

    fn resize(&mut self, size: Size) {
        self.size = size;
    }

    fn rasterizer(&mut self) -> &mut dyn TextRasterizer {
        &mut self.rasterizer
    }

    fn present(&mut self) -> Result<(), Box<dyn Error>> {
        self.rasterizer.end_frame();
        Ok(())
    }

    fn size(&self) -> Size {
        self.size
    }
}
