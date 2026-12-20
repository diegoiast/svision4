// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! An image viewer (svision3's `ImageWidget`): zoom, fit, pan and scroll.

use crate::json::{f32_to_json, JsonName, JsonObject, JsonRead, WidgetLoader};
use crate::{
    impl_widget_any,
    theme::{FrameKind, ImageViewSpec},
    widget::{ArrangeCtx, CursorCtx, EventCtx, MeasureCtx, PaintCtx, Widget},
    CursorShape, Duration, Event, Image, ImageFilter, Instant, Key, MouseButton, Point, Rect,
    Scroller, Size, SizePolicy, SizePolicy2D,
};

/// The smallest and largest zoom.
const MIN_ZOOM: f32 = 1.0 / 32.0;
const MAX_ZOOM: f32 = 32.0;
/// One zoom step from the keys or [`ImageView::zoom_in`].
const ZOOM_STEP: f32 = 1.25;
/// One notch of the wheel.
const WHEEL_ZOOM_STEP: f32 = 1.1;
/// From this zoom on, pixels are drawn as squares by default.
const PIXELATED_FROM: f32 = 2.0;
/// While the scale keeps changing (zooming, or a fit as the window is
/// resized), the image is drawn pixelated, which is fast; smooth drawing
/// resamples the whole image for each new scale. It turns smooth this long
/// after the last change.
const SETTLE: Duration = Duration::from_millis(150);
/// The frame's width: the image stays inside it.
const FRAME: f32 = 1.0;
const MIN_SIZE: Size = Size {
    width: 100.0,
    height: 100.0,
};

/// How large the image is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Zoom {
    /// A fixed scale: 1.0 is one image pixel per screen pixel.
    Fixed(f32),
    /// As large as fits, also enlarging small images; kept while the view
    /// is resized.
    Fit,
    /// As [`Zoom::Fit`], but small images stay at their own size.
    #[default]
    FitDown,
}

type ZoomHandler = Box<dyn FnMut(f32)>;

/// Whether the scale is still changing; see [`SETTLE`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum Settling {
    Settled,
    /// Changed; the next tick sets when it counts as settled.
    Changed,
    Until(Instant),
}

/// Shows an [`Image`], scrolled when larger than the view.
///
/// - the wheel zooms about the pointer; with Alt (or over a scroll bar) it
///   scrolls, and with Alt+Shift sideways;
/// - dragging pans;
/// - arrows, Page Up/Down, Home/End scroll; `+` `-` zoom, `0` shows the
///   actual size, `F` fits.
///
/// Loading is the program's: `ui.image_codecs().load(path)`, then
/// [`ImageView::set_image`].
pub struct ImageView {
    image: Option<Image>,
    /// Whether the image has transparent pixels (worked out once).
    transparent: bool,
    zoom: Zoom,
    /// The scale in effect: [`Zoom::Fixed`]'s, or the fit for the size.
    scale: f32,
    checkerboard: bool,
    filter: Option<ImageFilter>,
    scroller: Scroller,
    bounds: Rect,
    /// The pointer position while dragging the image.
    panning: Option<Point>,
    on_zoom_changed: Option<ZoomHandler>,
    /// Whether this image was shown at a scale yet: its first scale needs
    /// no settling.
    laid_out: bool,
    settling: Settling,
}

impl Default for ImageView {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageView {
    /// Made from Export to JSON ([`crate::json`]). Its image is read again
    /// from the file it was read from; if that fails, a warning says so and
    /// the view is empty.
    pub fn from_json(json: &JsonObject, loader: &WidgetLoader) -> Self {
        let mut view = Self::new();
        if let Some(path) = json.get_str("image") {
            match loader.image_codecs() {
                Some(codecs) => match codecs.load(path) {
                    Ok(image) => view = view.image(image),
                    Err(error) => loader.warn(format!("image {path}: {error}")),
                },
                None => loader.warn(format!("image {path}: no image codecs to read it")),
            }
        }
        match json.get("zoom") {
            Some(zoom) if zoom.as_str() == Some("fit") => view.zoom = Zoom::Fit,
            Some(zoom) if zoom.as_str() == Some("fit-down") => view.zoom = Zoom::FitDown,
            Some(zoom) => {
                if let Some(scale) = zoom.as_f64() {
                    view.zoom = Zoom::Fixed(scale as f32);
                }
            }
            None => {}
        }
        if let Some(show) = json.get_bool("checkerboard") {
            view.checkerboard = show;
        }
        view.filter = json.get_name("filter");
        view
    }

    pub fn new() -> Self {
        Self {
            image: None,
            transparent: false,
            zoom: Zoom::default(),
            scale: 1.0,
            checkerboard: true,
            filter: None,
            scroller: Scroller::new(),
            bounds: Rect::ZERO,
            panning: None,
            on_zoom_changed: None,
            laid_out: false,
            settling: Settling::Settled,
        }
    }

    pub fn image(mut self, image: Image) -> Self {
        self.set_image(Some(image));
        self
    }

    pub fn zoom(mut self, zoom: Zoom) -> Self {
        self.set_zoom(zoom);
        self
    }

    /// Whether the view's background is a checkerboard, which also shows
    /// through transparent parts of the image. On by default.
    pub fn checkerboard(mut self, show: bool) -> Self {
        self.checkerboard = show;
        self
    }

    /// Fixes how the image is resampled; `None` (the default) is smooth
    /// below 200% and pixelated from there, so zooming in shows pixels.
    pub fn filter(mut self, filter: Option<ImageFilter>) -> Self {
        self.filter = filter;
        self
    }

    /// Called with the scale in effect whenever it changes (zooming, or a
    /// fit after a resize).
    pub fn on_zoom_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(f32) + 'static,
    {
        self.on_zoom_changed = Some(Box::new(callback));
        self
    }

    /// Shows `image`, scrolled to its top left; the zoom mode is kept.
    pub fn set_image(&mut self, image: Option<Image>) {
        self.transparent = image.as_ref().is_some_and(Image::has_transparency);
        self.image = image;
        self.laid_out = false;
        self.settling = Settling::Settled;
        self.scroller.scroll_to(Point::ZERO);
        self.relayout();
    }

    pub fn current_image(&self) -> Option<&Image> {
        self.image.as_ref()
    }

    pub fn set_zoom(&mut self, zoom: Zoom) {
        self.zoom = match zoom {
            Zoom::Fixed(scale) => Zoom::Fixed(scale.clamp(MIN_ZOOM, MAX_ZOOM)),
            other => other,
        };
        self.relayout();
    }

    pub fn zoom_mode(&self) -> Zoom {
        self.zoom
    }

    /// The scale in effect: 1.0 is one image pixel per screen pixel.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Zooms in a step, keeping the middle of the view in place.
    pub fn zoom_in(&mut self) {
        self.zoom_about(self.scale * ZOOM_STEP, self.scroller.viewport().center());
    }

    pub fn zoom_out(&mut self) {
        self.zoom_about(self.scale / ZOOM_STEP, self.scroller.viewport().center());
    }

    /// One image pixel per screen pixel.
    pub fn actual_size(&mut self) {
        self.zoom_about(1.0, self.scroller.viewport().center());
    }

    /// As large as fits, and kept so while the view is resized.
    pub fn fit(&mut self) {
        self.set_zoom(Zoom::Fit);
    }

    pub fn set_checkerboard(&mut self, show: bool) {
        self.checkerboard = show;
    }

    pub fn has_checkerboard(&self) -> bool {
        self.checkerboard
    }

    pub fn set_filter(&mut self, filter: Option<ImageFilter>) {
        self.filter = filter;
    }

    /// The filter in effect at the current scale.
    pub fn current_filter(&self) -> ImageFilter {
        self.filter.unwrap_or(if self.scale >= PIXELATED_FROM {
            ImageFilter::Pixelated
        } else {
            ImageFilter::Smooth
        })
    }

    /// How far the image is scrolled.
    pub fn scroll_offset(&self) -> Point {
        self.scroller.offset()
    }

    pub fn scroll_to(&mut self, offset: Point) {
        self.scroller.scroll_to(offset);
    }

    /// Where the image is drawn: centred when smaller than the view,
    /// scrolled when larger.
    pub fn image_rect(&self) -> Rect {
        let Some(image) = &self.image else {
            return Rect::ZERO;
        };
        let viewport = self.scroller.viewport();
        let size = Size::new(
            image.width() as f32 * self.scale,
            image.height() as f32 * self.scale,
        );
        let offset = self.scroller.offset();
        let axis = |start: f32, room: f32, length: f32, offset: f32| {
            if length <= room {
                (start + (room - length) / 2.0).round()
            } else {
                start - offset
            }
        };
        Rect::new(
            axis(viewport.x, viewport.width, size.width, offset.x),
            axis(viewport.y, viewport.height, size.height, offset.y),
            size.width,
            size.height,
        )
    }

    /// Repeats a held scroll bar arrow, and turns the drawing smooth once
    /// the zoom settles. Returns when to call again.
    pub fn auto_repeat_tick(&mut self, ctx: &mut EventCtx, now: Instant) -> Option<Instant> {
        let repeat = self.scroller.auto_repeat_tick(ctx, now);
        let settle = match self.settling {
            Settling::Settled => None,
            Settling::Changed => {
                let until = now + SETTLE;
                self.settling = Settling::Until(until);
                Some(until)
            }
            Settling::Until(until) if now >= until => {
                self.settling = Settling::Settled;
                ctx.invalidate();
                None
            }
            Settling::Until(until) => Some(until),
        };
        [repeat, settle].into_iter().flatten().min()
    }

    /// Whether the scale changed lately, so the image is drawn pixelated.
    pub fn is_settling(&self) -> bool {
        self.settling != Settling::Settled
    }

    /// The filter to draw with now: pixelated while settling.
    fn drawing_filter(&self) -> ImageFilter {
        if self.is_settling() {
            ImageFilter::Pixelated
        } else {
            self.current_filter()
        }
    }

    /// Zooms to `scale`, keeping the image point under `anchor` (a point in
    /// the view) where it is.
    fn zoom_about(&mut self, scale: f32, anchor: Point) {
        let scale = scale.clamp(MIN_ZOOM, MAX_ZOOM);
        let before = self.image_rect();
        let old = self.scale;
        self.zoom = Zoom::Fixed(scale);
        self.relayout();
        if self.image.is_none() || old <= 0.0 {
            return;
        }
        // The image point under the anchor, in image pixels.
        let x = (anchor.x - before.x) / old;
        let y = (anchor.y - before.y) / old;
        let viewport = self.scroller.viewport();
        self.scroller.scroll_to(Point::new(
            viewport.x - anchor.x + x * scale,
            viewport.y - anchor.y + y * scale,
        ));
    }

    /// The scale a fit mode gives for `room`.
    fn fit_scale(&self, room: Size) -> f32 {
        let Some(image) = &self.image else {
            return 1.0;
        };
        let fit = (room.width / image.width() as f32)
            .min(room.height / image.height() as f32)
            .max(MIN_ZOOM);
        match self.zoom {
            Zoom::Fixed(scale) => scale,
            Zoom::Fit => fit,
            Zoom::FitDown => fit.min(1.0),
        }
    }

    /// Works out the scale and the scrolling for the current bounds.
    fn relayout(&mut self) {
        let inner = self.bounds.inset_all(FRAME);
        let scale = self.fit_scale(inner.size());
        let content = self.image.as_ref().map_or(Size::ZERO, |image| {
            Size::new(image.width() as f32 * scale, image.height() as f32 * scale)
        });
        self.scroller.set_content_size(content);
        self.scroller.arrange(inner);
        if scale != self.scale {
            self.scale = scale;
            if self.laid_out {
                self.settling = Settling::Changed;
            }
            if let Some(callback) = &mut self.on_zoom_changed {
                callback(scale);
            }
        }
        if self.image.is_some() && !inner.size().is_empty() {
            self.laid_out = true;
        }
    }

    /// Whether the image is larger than the view, so dragging moves it.
    fn can_pan(&self) -> bool {
        self.scroller.max_offset() != Point::ZERO
    }

    fn key(&mut self, key: Key) -> bool {
        let line = 40.0;
        let page = self.scroller.viewport().size();
        let max = self.scroller.max_offset();
        let offset = self.scroller.offset();
        match key {
            Key::Left => self.scroller.scroll_by(-line, 0.0),
            Key::Right => self.scroller.scroll_by(line, 0.0),
            Key::Up => self.scroller.scroll_by(0.0, -line),
            Key::Down => self.scroller.scroll_by(0.0, line),
            Key::PageUp => self.scroller.scroll_by(0.0, -page.height),
            Key::PageDown => self.scroller.scroll_by(0.0, page.height),
            Key::Home => self.scroller.scroll_to(Point::new(offset.x, 0.0)),
            Key::End => self.scroller.scroll_to(Point::new(offset.x, max.y)),
            Key::Character('+' | '=') => {
                self.zoom_in();
                true
            }
            Key::Character('-') => {
                self.zoom_out();
                true
            }
            Key::Character('0') => {
                self.actual_size();
                true
            }
            Key::Character('f' | 'F') => {
                self.fit();
                true
            }
            _ => return false,
        };
        true
    }
}

impl Widget for ImageView {
    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        let zoom = match self.zoom {
            Zoom::Fixed(scale) => f32_to_json(scale),
            Zoom::Fit => "fit".into(),
            Zoom::FitDown => "fit-down".into(),
        };
        json.insert("zoom".into(), zoom);
        json.insert("checkerboard".into(), self.checkerboard.into());
        if let Some(filter) = self.filter {
            json.insert("filter".into(), filter.json_name().into());
        }
        // The file it was read from, not its pixels: an image made in
        // memory is not saved.
        if let Some(path) = self.image.as_ref().and_then(Image::source) {
            json.insert("image".into(), path.to_string_lossy().into_owned().into());
        }
        json
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Expanding)
    }

    fn measure(&mut self, _ctx: &mut MeasureCtx, available: Size) -> Size {
        let pick = |room: f32, least: f32| {
            if room.is_finite() {
                room.max(least)
            } else {
                least
            }
        };
        Size::new(
            pick(available.width, MIN_SIZE.width),
            pick(available.height, MIN_SIZE.height),
        )
    }

    fn min_size(&mut self, _ctx: &mut MeasureCtx, _available: Size) -> Size {
        MIN_SIZE
    }

    fn arrange(&mut self, ctx: &mut ArrangeCtx, bounds: Rect) {
        self.bounds = bounds;
        let thickness = ctx.theme().scrollbar_thickness();
        self.scroller.set_scrollbar_thickness(thickness);
        self.relayout();
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        let viewport = self.scroller.viewport();
        let image_rect = self.image_rect();
        let spec = ImageViewSpec {
            viewport,
            image: image_rect,
            checkerboard: self.checkerboard,
            image_opaque: self.image.is_some() && !self.transparent,
        };
        theme.draw_image_view(&mut *ctx.rasterizer, ctx.bounds, &spec);
        // Inside the frame, its corners rounded as the frame's: the image
        // and the scroll bars do not paint over them.
        let (inside, radius) = theme.frame_inside(ctx.bounds, FrameKind::Normal);
        ctx.rasterizer.push_round_clip(inside, radius);
        if let Some(image) = &self.image {
            ctx.rasterizer.push_clip(viewport);
            ctx.rasterizer
                .draw_image(image, image_rect, self.drawing_filter());
            ctx.rasterizer.pop_clip();
        }
        self.scroller.paint(ctx);
        ctx.rasterizer.pop_clip();
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled {
            return false;
        }
        // The wheel zooms about the pointer; with Alt or over a scroll bar,
        // the scroller scrolls.
        if let Event::MouseWheel {
            position, delta_y, ..
        } = event
            && ctx.bounds.contains(*position)
            && !ctx.modifiers().alt
            && !self.scroller.is_over_scrollbar(*position)
        {
            if *delta_y != 0.0 && self.image.is_some() {
                self.zoom_about(self.scale * WHEEL_ZOOM_STEP.powf(*delta_y), *position);
                ctx.invalidate();
            }
            return true;
        }
        if self.panning.is_none() && self.scroller.event(ctx, event) {
            return true;
        }
        match event {
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if ctx.bounds.contains(*position) => {
                ctx.request_focus();
                self.panning = Some(*position);
                true
            }
            Event::CursorMoved { position } if self.panning.is_some() => {
                if let Some(last) = self.panning.replace(*position)
                    && self
                        .scroller
                        .scroll_by(last.x - position.x, last.y - position.y)
                {
                    ctx.invalidate();
                }
                true
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } if self.panning.is_some() => {
                self.panning = None;
                true
            }
            Event::KeyDown { key, .. } if ctx.state.focused => {
                let used = self.key(*key);
                if used {
                    ctx.invalidate();
                }
                used
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    /// A hand while the image can be dragged, a closed one while it is.
    fn cursor_shape(&self, ctx: &CursorCtx) -> Option<CursorShape> {
        if self.panning.is_some() {
            Some(CursorShape::Grabbing)
        } else if self.scroller.is_over_scrollbar(ctx.position) || !self.can_pan() {
            Some(CursorShape::Default)
        } else {
            Some(CursorShape::Grab)
        }
    }

    impl_widget_any!();
}

impl std::fmt::Debug for ImageView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageView")
            .field(
                "image",
                &self.image.as_ref().map(|i| (i.width(), i.height())),
            )
            .field("zoom", &self.zoom)
            .field("scale", &self.scale)
            .field("offset", &self.scroller.offset())
            .finish()
    }
}
