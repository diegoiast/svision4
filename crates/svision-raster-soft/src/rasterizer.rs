use std::{
    collections::{HashMap, hash_map::Entry},
    rc::Rc,
};

use fontdue::Font;
use svision_core::{
    Color, FontSpec, Image, ImageFilter, Painter, Point, Rect, Size, TextEngine, TextOrientation,
    TextRasterizer, image::ImageId,
};
use tiny_skia::{
    BlendMode, ColorU8, FillRule, FilterQuality, LineCap, LineJoin, Mask, Paint, Path, PathBuilder,
    Pattern, Pixmap, SpreadMode, Stroke, Transform,
};

use crate::font::{FaceCache, FontdueTextEngine};

/// tiny-skia + fontdue CPU rasterizer.
pub struct SoftRasterizer {
    pixmap: Pixmap,
    faces: Option<Rc<FaceCache>>,
    engine: Option<Rc<FontdueTextEngine>>,
    /// The clips pushed, each already cut to the one before.
    clip_stack: Vec<Clip>,
    /// The innermost clip as a mask, for shapes that cross its edge. It is
    /// built when first needed: rectangles and images are cut to the clip
    /// instead, and shapes wholly inside it need none, which is most of
    /// them. Drawing through a mask is several times slower.
    clip_mask: Option<Mask>,
    /// Whether `clip_mask` is out of date with `clip_stack`.
    clip_mask_stale: bool,
    size: Size,
    /// Device pixels per logical pixel ([`Painter::set_scale`]).
    scale: f32,
    /// Images converted for drawing, kept while they are drawn every frame.
    images: HashMap<ImageId, CachedImage>,
    /// Counts frames, to drop images a frame did not draw.
    frame: u64,
}

/// An [`Image`] as tiny-skia draws it: premultiplied alpha.
struct CachedImage {
    pixmap: Pixmap,
    /// No pixel is transparent: drawing copies instead of blending.
    opaque: bool,
    /// The last frame that drew it.
    drawn: u64,
    /// For smooth drawing at another size: the image resampled to the
    /// size it was last drawn at. Resampling is the costly part, so it is
    /// done once per size, and frames copy the result.
    scaled: Option<ScaledImage>,
}

struct ScaledImage {
    width: u32,
    height: u32,
    filter: ImageFilter,
    pixmap: Pixmap,
}

/// The largest resampled copy kept, in pixels (64 MB): beyond it (a large
/// image zoomed far in) each frame resamples what shows.
const MAX_SCALED_PIXELS: u64 = 16 << 20;

fn quality(filter: ImageFilter) -> FilterQuality {
    match filter {
        ImageFilter::Smooth => FilterQuality::Bicubic,
        ImageFilter::Pixelated => FilterQuality::Nearest,
    }
}

/// Draws `source` stretched over `dest`, each pixel taking the nearest
/// source pixel, only within `area` (whole pixels, inside `target`). This
/// is a lookup per pixel, and a copy per row where rows repeat: many times
/// faster than tiny-skia's pipeline, which works in floating point.
fn draw_nearest(target: &mut Pixmap, source: &Pixmap, opaque: bool, dest: Rect, area: Rect) {
    let target_width = target.width() as usize;
    let (source_width, source_height) = (source.width() as usize, source.height() as usize);
    let (x0, y0) = (area.x as usize, area.y as usize);
    let (width, height) = (area.width as usize, area.height as usize);
    if width == 0 || height == 0 || dest.width <= 0.0 || dest.height <= 0.0 {
        return;
    }
    // The source pixel under the middle of each target pixel.
    let nearest = |at: usize, start: f32, length: f32, count: usize| {
        let position = (at as f32 + 0.5 - start) / length * count as f32;
        (position.max(0.0) as usize).min(count - 1)
    };
    let columns: Vec<usize> = (x0..x0 + width)
        .map(|x| nearest(x, dest.x, dest.width, source_width))
        .collect();
    let source_pixels = source.data().as_chunks::<4>().0;
    let target_pixels = target.data_mut().as_chunks_mut::<4>().0;
    let mut previous: Option<(usize, usize)> = None; // (source row, target start)
    for y in y0..y0 + height {
        let source_row = nearest(y, dest.y, dest.height, source_height);
        let start = y * target_width + x0;
        if opaque
            && let Some((row, from)) = previous
            && row == source_row
        {
            target_pixels.copy_within(from..from + width, start);
            continue;
        }
        let source_line = &source_pixels[source_row * source_width..][..source_width];
        let line = &mut target_pixels[start..start + width];
        if opaque {
            for (out, &column) in line.iter_mut().zip(&columns) {
                *out = source_line[column];
            }
        } else {
            for (out, &column) in line.iter_mut().zip(&columns) {
                *out = source_over(source_line[column], *out);
            }
        }
        previous = Some((source_row, start));
    }
}

/// Premultiplied `source` over `target`.
fn source_over(source: [u8; 4], target: [u8; 4]) -> [u8; 4] {
    match source[3] {
        255 => source,
        0 => target,
        alpha => {
            let keep = u32::from(255 - alpha);
            let mix = |s: u8, t: u8| (u32::from(s) + mul_255(u32::from(t), keep)).min(255) as u8;
            [
                mix(source[0], target[0]),
                mix(source[1], target[1]),
                mix(source[2], target[2]),
                mix(source[3], target[3]),
            ]
        }
    }
}

/// `x * y / 255`, rounded, without a division.
fn mul_255(x: u32, y: u32) -> u32 {
    let product = x * y + 128;
    (product + (product >> 8)) >> 8
}

/// Draws `source` onto `target` through `transform`, only within `area`
/// (in `target`'s pixels): that is the clip, without a mask.
fn draw_pixmap_in(
    target: &mut Pixmap,
    source: &Pixmap,
    transform: Transform,
    filter: ImageFilter,
    area: Rect,
) {
    let Some(rect) = skia_rect(area) else {
        return;
    };
    let paint = Paint {
        shader: Pattern::new(
            source.as_ref(),
            SpreadMode::Pad,
            quality(filter),
            1.0,
            transform,
        ),
        blend_mode: BlendMode::SourceOver,
        anti_alias: false,
        ..Paint::default()
    };
    target.fill_rect(rect, &paint, Transform::identity(), None);
}

/// Draws `source` onto `target` through `transform`, within `area` (in
/// `target`'s pixels, already cut to the clip's rectangle) and `mask`: an
/// image crossing a rounded clip's corners.
fn draw_pixmap_masked(
    target: &mut Pixmap,
    source: &Pixmap,
    transform: Transform,
    filter: ImageFilter,
    area: Rect,
    mask: Option<&Mask>,
) {
    let Some(rect) = skia_rect(area) else {
        return;
    };
    let paint = Paint {
        shader: Pattern::new(
            source.as_ref(),
            SpreadMode::Pad,
            quality(filter),
            1.0,
            transform,
        ),
        blend_mode: BlendMode::SourceOver,
        anti_alias: false,
        ..Paint::default()
    };
    target.fill_rect(rect, &paint, Transform::identity(), mask);
}

/// Where a shape stands against the clip.
enum ClipTest {
    /// Wholly outside: nothing to draw.
    Outside,
    /// Wholly inside, or there is no clip: draw without a mask.
    Inside,
    /// Crossing its edge: draw through the mask.
    Crossing,
}

/// `image` with its alpha premultiplied, as tiny-skia wants.
fn image_pixmap(image: &Image) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(image.width(), image.height())?;
    let pixels = image.pixels().as_chunks::<4>().0;
    for (out, p) in pixmap.pixels_mut().iter_mut().zip(pixels) {
        *out = ColorU8::from_rgba(p[0], p[1], p[2], p[3]).premultiply();
    }
    Some(pixmap)
}

impl SoftRasterizer {
    pub fn new() -> Self {
        let faces = FaceCache::new().map(Rc::new);
        let engine = faces
            .as_ref()
            .map(|faces| Rc::new(FontdueTextEngine::from_faces(faces.clone())));
        Self {
            pixmap: Pixmap::new(1, 1).expect("1x1 pixmap"),
            faces,
            engine,
            clip_stack: Vec::new(),
            clip_mask: None,
            clip_mask_stale: false,
            size: Size::ZERO,
            scale: 1.0,
            images: HashMap::new(),
            frame: 0,
        }
    }

    pub fn with_font(font: Rc<Font>) -> Self {
        let faces = Rc::new(FaceCache::with_base(font));
        let engine = Rc::new(FontdueTextEngine::from_faces(faces.clone()));
        Self {
            pixmap: Pixmap::new(1, 1).expect("1x1 pixmap"),
            faces: Some(faces),
            engine: Some(engine),
            clip_stack: Vec::new(),
            clip_mask: None,
            clip_mask_stale: false,
            size: Size::ZERO,
            scale: 1.0,
            images: HashMap::new(),
            frame: 0,
        }
    }

    pub fn pixmap(&self) -> &Pixmap {
        &self.pixmap
    }

    /// The default face.
    pub fn font(&self) -> Option<&Font> {
        self.faces.as_deref().map(FaceCache::base)
    }

    /// The face `font` asks for (see [`FaceCache::face`]).
    fn face_for(&self, font: &FontSpec) -> Option<Rc<Font>> {
        self.faces.as_ref().map(|faces| faces.face(font))
    }

    /// Where `bounds` (what a shape may touch) stands against the clip;
    /// builds the mask when it is needed.
    fn clip_test(&mut self, bounds: Rect) -> ClipTest {
        let Some(clip) = self.clip_stack.last() else {
            return ClipTest::Inside;
        };
        if clip.rect.contains_rect(bounds) && clip.clear_of_corners(bounds) {
            return ClipTest::Inside;
        }
        if bounds.intersect(clip.rect).is_none() {
            return ClipTest::Outside;
        }
        self.build_clip_mask();
        ClipTest::Crossing
    }

    /// Builds the mask of the innermost clip, unless it is up to date.
    fn build_clip_mask(&mut self) {
        if !self.clip_mask_stale {
            return;
        }
        if let Some(clip) = self.clip_stack.last() {
            let (width, height) = (self.pixmap.width(), self.pixmap.height());
            self.clip_mask = Some(clip_mask(width, height, clip));
        }
        self.clip_mask_stale = false;
    }

    /// A logical rectangle, in device pixels.
    fn device_rect(&self, rect: Rect) -> Rect {
        let scale = self.scale;
        Rect::new(
            rect.x * scale,
            rect.y * scale,
            rect.width * scale,
            rect.height * scale,
        )
    }

    /// A logical point, in device pixels.
    fn device_point(&self, point: Point) -> Point {
        Point::new(point.x * self.scale, point.y * self.scale)
    }

    fn fill_path(&mut self, path: &Path, color: Color) {
        // One pixel more, for antialiasing.
        let mask = match self.clip_test(path_bounds(path, 1.0)) {
            ClipTest::Outside => return,
            ClipTest::Inside => None,
            ClipTest::Crossing => self.clip_mask.as_ref(),
        };
        let paint = solid_paint(color);
        self.pixmap
            .fill_path(path, &paint, FillRule::Winding, Transform::identity(), mask);
    }

    fn stroke_path(&mut self, path: &Path, color: Color, width: f32) {
        let paint = solid_paint(color);
        let stroke = Stroke {
            width: width.max(0.01),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        // Half the width out, and a pixel for antialiasing.
        let mask = match self.clip_test(path_bounds(path, stroke.width / 2.0 + 1.0)) {
            ClipTest::Outside => return,
            ClipTest::Inside => None,
            ClipTest::Crossing => self.clip_mask.as_ref(),
        };
        self.pixmap
            .stroke_path(path, &paint, &stroke, Transform::identity(), mask);
    }

    /// An opaque checkerboard, written straight into the frame: whole
    /// pixels, `area` already cut to the clip.
    fn copy_checkerboard(
        &mut self,
        area: Rect,
        origin: Point,
        side: u32,
        light: Color,
        dark: Color,
    ) {
        let frame_width = self.pixmap.width() as i64;
        let frame_height = self.pixmap.height() as i64;
        let x0 = (area.x.round() as i64).clamp(0, frame_width);
        let x1 = (area.right().round() as i64).clamp(0, frame_width);
        let y0 = (area.y.round() as i64).clamp(0, frame_height);
        let y1 = (area.bottom().round() as i64).clamp(0, frame_height);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (ox, oy) = (origin.x.round() as i64, origin.y.round() as i64);
        let side = i64::from(side);
        let light = ColorU8::from_rgba(light.r, light.g, light.b, 255).premultiply();
        let dark = ColorU8::from_rgba(dark.r, dark.g, dark.b, 255).premultiply();
        // The row for even bands of squares, and for odd ones.
        let rows: [Vec<_>; 2] = [0, 1].map(|band| {
            (x0..x1)
                .map(|x| {
                    if ((x - ox).div_euclid(side) + band).rem_euclid(2) == 1 {
                        dark
                    } else {
                        light
                    }
                })
                .collect()
        });
        let pixels = self.pixmap.pixels_mut();
        for y in y0..y1 {
            let band = (y - oy).div_euclid(side).rem_euclid(2) as usize;
            let start = (y * frame_width + x0) as usize;
            pixels[start..start + rows[band].len()].copy_from_slice(&rows[band]);
        }
    }

    /// The clip changed: the mask is rebuilt when next needed.
    fn clip_changed(&mut self) {
        self.clip_mask = None;
        self.clip_mask_stale = !self.clip_stack.is_empty();
    }

    fn blend_glyph(
        &mut self,
        origin: (i32, i32),
        width: usize,
        height: usize,
        bitmap: &[u8],
        color: Color,
        clip: Option<&Clip>,
        rotation: TextOrientation,
    ) {
        let (x0, y0) = origin;
        let pixmap_width = self.pixmap.width() as i32;
        let pixmap_height = self.pixmap.height() as i32;
        let color_alpha = color.a as f32 / 255.0;
        if color_alpha <= 0.0 {
            return;
        }

        let data = self.pixmap.data_mut();

        for row in 0..height as i32 {
            for col in 0..width as i32 {
                let (px, py) = match rotation {
                    TextOrientation::Horizontal => (x0 + col, y0 + row),
                    // Rotate glyph bitmaps counter-clockwise around the origin.
                    TextOrientation::VerticalCCW => (x0 + row, y0 - col),
                    // Rotate glyph bitmaps clockwise around the origin.
                    TextOrientation::VerticalCW => (x0 - row, y0 + col),
                };
                if px < 0 || px >= pixmap_width || py < 0 || py >= pixmap_height {
                    continue;
                }
                if let Some(clip) = clip {
                    if !clip.contains(Point::new(px as f32 + 0.5, py as f32 + 0.5)) {
                        continue;
                    }
                }

                let coverage = bitmap[row as usize * width + col as usize] as f32 / 255.0;
                let alpha = coverage * color_alpha;
                if alpha <= 0.0 {
                    continue;
                }

                let index = ((py * pixmap_width + px) * 4) as usize;
                let inverse = 1.0 - alpha;
                let destination = [
                    data[index] as f32 * inverse,
                    data[index + 1] as f32 * inverse,
                    data[index + 2] as f32 * inverse,
                    data[index + 3] as f32 * inverse,
                ];
                data[index] = (color.r as f32 * alpha + destination[0])
                    .round()
                    .clamp(0.0, 255.0) as u8;
                data[index + 1] = (color.g as f32 * alpha + destination[1])
                    .round()
                    .clamp(0.0, 255.0) as u8;
                data[index + 2] = (color.b as f32 * alpha + destination[2])
                    .round()
                    .clamp(0.0, 255.0) as u8;
                data[index + 3] = (255.0 * alpha + destination[3]).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

impl SoftRasterizer {
    /// Pushes a clip whose rectangle is in device pixels: cut to the clip
    /// before it.
    fn push_device_clip(&mut self, rect: Rect) {
        let clip = match self.clip_stack.last() {
            Some(current) => Clip {
                rect: current.rect.intersect(rect).unwrap_or(Rect::ZERO),
                rounded: current.rounded.clone(),
            },
            None => Clip {
                rect,
                rounded: Vec::new(),
            },
        };
        self.clip_stack.push(clip);
        self.clip_changed();
    }

    /// [`fill_checkerboard`](Painter::fill_checkerboard) with everything in
    /// device pixels.
    fn fill_device_checkerboard(
        &mut self,
        area: Rect,
        origin: Point,
        square: f32,
        light: Color,
        dark: Color,
    ) {
        let (area, masked) = match self.clip_stack.last() {
            Some(clip) => match area.intersect(clip.rect) {
                Some(area) => (area, !clip.clear_of_corners(area)),
                None => return,
            },
            None => (area, false),
        };
        let side = square.round().max(1.0) as u32;
        if light.a == 255 && dark.a == 255 && !masked {
            self.copy_checkerboard(area, origin, side, light, dark);
            return;
        }
        let (Some(rect), Some(mut tile)) = (skia_rect(area), Pixmap::new(side * 2, side * 2))
        else {
            return;
        };
        tile.fill(skia_color(light));
        let paint = solid_paint(dark);
        for (x, y) in [(side, 0), (0, side)] {
            let square = tiny_skia::Rect::from_xywh(x as f32, y as f32, side as f32, side as f32);
            if let Some(square) = square {
                tile.fill_rect(square, &paint, Transform::identity(), None);
            }
        }
        let paint = Paint {
            shader: Pattern::new(
                tile.as_ref(),
                SpreadMode::Repeat,
                FilterQuality::Nearest,
                1.0,
                Transform::from_translate(origin.x.round(), origin.y.round()),
            ),
            anti_alias: false,
            ..Paint::default()
        };
        if masked {
            self.build_clip_mask();
        }
        let mask = if masked {
            self.clip_mask.as_ref()
        } else {
            None
        };
        self.pixmap
            .fill_rect(rect, &paint, Transform::identity(), mask);
    }
}

impl Default for SoftRasterizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Painter for SoftRasterizer {
    fn set_scale(&mut self, scale: f32) {
        self.scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
    }

    fn begin_frame(&mut self, size: Size) {
        // The size is logical: the frame is that many device pixels.
        let device = Size::new(size.width * self.scale, size.height * self.scale);
        let width = device.width.max(1.0).round() as u32;
        let height = device.height.max(1.0).round() as u32;
        if self.pixmap.width() != width || self.pixmap.height() != height {
            if let Some(pixmap) = Pixmap::new(width, height) {
                self.pixmap = pixmap;
            }
        }
        self.size = size;
        self.clip_stack.clear();
        self.clip_changed();
        // Keep the images the last frame drew: the next one likely draws
        // them again.
        let last = self.frame;
        self.images.retain(|_, image| image.drawn == last);
        self.frame += 1;
    }

    fn clear(&mut self, color: Color) {
        self.pixmap.fill(skia_color(color));
    }

    fn fill_rect(&mut self, rect: Rect, color: Color) {
        let rect = self.device_rect(rect);
        // Cut to the clip rather than masked, unless it crosses a rounded
        // clip's corner.
        let rect = match self.clip_stack.last() {
            Some(clip) => match rect.intersect(clip.rect) {
                Some(cut) if clip.clear_of_corners(cut) => cut,
                Some(cut) => {
                    if let Some(path) = rounded_rect_path(cut, 0.0) {
                        self.fill_path(&path, color);
                    }
                    return;
                }
                None => return,
            },
            None => rect,
        };
        let Some(skia_rect) = skia_rect(rect) else {
            return;
        };
        let paint = solid_paint(color);
        self.pixmap
            .fill_rect(skia_rect, &paint, Transform::identity(), None);
    }

    fn stroke_rect(&mut self, rect: Rect, color: Color, width: f32) {
        let (rect, width) = (self.device_rect(rect), width * self.scale);
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let inset = (width * 0.5).max(0.0);
        let Some(path) = rounded_rect_path(rect.inset_all(inset), 0.0) else {
            return;
        };
        self.stroke_path(&path, color, width);
    }

    fn fill_round_rect(&mut self, rect: Rect, radius: f32, color: Color) {
        let (rect, radius) = (self.device_rect(rect), radius * self.scale);
        let Some(path) = rounded_rect_path(rect, radius) else {
            return;
        };
        self.fill_path(&path, color);
    }

    fn stroke_round_rect(&mut self, rect: Rect, radius: f32, color: Color, width: f32) {
        let (rect, radius, width) = (
            self.device_rect(rect),
            radius * self.scale,
            width * self.scale,
        );
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let inset = (width * 0.5).max(0.0);
        let Some(path) = rounded_rect_path(rect.inset_all(inset), radius) else {
            return;
        };
        self.stroke_path(&path, color, width);
    }

    fn fill_ellipse(&mut self, rect: Rect, color: Color) {
        let rect = self.device_rect(rect);
        let Some(skia_rect) = skia_rect(rect) else {
            return;
        };
        let Some(path) = PathBuilder::from_oval(skia_rect) else {
            return;
        };
        self.fill_path(&path, color);
    }

    fn draw_line(&mut self, from: Point, to: Point, color: Color, width: f32) {
        let (from, to) = (self.device_point(from), self.device_point(to));
        let width = width * self.scale;
        let mut builder = PathBuilder::new();
        builder.move_to(from.x, from.y);
        builder.line_to(to.x, to.y);
        let Some(path) = builder.finish() else {
            return;
        };
        self.stroke_path(&path, color, width);
    }

    fn push_clip(&mut self, rect: Rect) {
        let rect = self.device_rect(rect);
        self.push_device_clip(rect);
    }

    fn push_round_clip(&mut self, rect: Rect, radius: f32) {
        let (rect, radius) = (self.device_rect(rect), radius * self.scale);
        self.push_device_clip(rect);
        if radius > 0.0
            && let Some(clip) = self.clip_stack.last_mut()
        {
            clip.rounded.push((rect, radius));
        }
    }

    fn pop_clip(&mut self) {
        self.clip_stack.pop();
        self.clip_changed();
    }

    /// Opaque colours: the two rows the pattern alternates are made once
    /// and copied into the frame row by row. Otherwise one fill repeating a
    /// two-by-two-square tile. Either way cut to the clip.
    fn fill_checkerboard(
        &mut self,
        area: Rect,
        origin: Point,
        square: f32,
        light: Color,
        dark: Color,
    ) {
        let (area, origin, square) = (
            self.device_rect(area),
            self.device_point(origin),
            square * self.scale,
        );
        self.fill_device_checkerboard(area, origin, square, light, dark);
    }

    fn draw_image(&mut self, image: &Image, dest: Rect, filter: ImageFilter) {
        let dest = self.device_rect(dest);
        if dest.width <= 0.0 || dest.height <= 0.0 {
            return;
        }
        // Only where it shows: the clip, the window, in whole pixels.
        let window = Rect::new(
            0.0,
            0.0,
            self.pixmap.width() as f32,
            self.pixmap.height() as f32,
        );
        let clip = self.clip_stack.last().map_or(window, |clip| clip.rect);
        let Some(area) = dest.intersect(clip).and_then(|area| area.intersect(window)) else {
            return;
        };
        // Across a rounded clip's corner: through the mask.
        let corners = self
            .clip_stack
            .last()
            .is_some_and(|clip| !clip.clear_of_corners(area));
        if corners {
            self.build_clip_mask();
        }
        let frame = self.frame;
        let cached = match self.images.entry(image.id()) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let Some(pixmap) = image_pixmap(image) else {
                    return; // empty
                };
                entry.insert(CachedImage {
                    pixmap,
                    opaque: !image.has_transparency(),
                    drawn: frame,
                    scaled: None,
                })
            }
        };
        cached.drawn = frame;
        let (width, height) = (dest.width.round() as u32, dest.height.round() as u32);
        let within_cache = u64::from(width) * u64::from(height) <= MAX_SCALED_PIXELS;
        let resample = filter == ImageFilter::Smooth
            && (width, height) != (image.width(), image.height())
            && within_cache;
        // Across a rounded clip's corner: through the mask. A smooth image
        // is drawn from its resampled copy, so the mask costs no resampling.
        if corners {
            let mask = self.clip_mask.as_ref();
            if resample {
                ensure_scaled(cached, image, width, height, filter);
                if let Some(scaled) = cached
                    .scaled
                    .as_ref()
                    .filter(|s| (s.width, s.height) == (width, height))
                {
                    let placed = Transform::from_translate(dest.x.round(), dest.y.round());
                    draw_pixmap_masked(
                        &mut self.pixmap,
                        &scaled.pixmap,
                        placed,
                        ImageFilter::Pixelated,
                        area,
                        mask,
                    );
                    return;
                }
            }
            let transform = Transform::from_row(
                dest.width / image.width() as f32,
                0.0,
                0.0,
                dest.height / image.height() as f32,
                dest.x,
                dest.y,
            );
            let source = &cached.pixmap;
            draw_pixmap_masked(&mut self.pixmap, source, transform, filter, area, mask);
            return;
        }
        let (x0, y0) = (area.x.round(), area.y.round());
        let area = Rect::new(
            x0,
            y0,
            area.right().round() - x0,
            area.bottom().round() - y0,
        );

        // Pixelated at any size, or one to one: straight from the image.
        if filter == ImageFilter::Pixelated || (width, height) == (image.width(), image.height()) {
            draw_nearest(&mut self.pixmap, &cached.pixmap, cached.opaque, dest, area);
            return;
        }
        // Smooth, too large to keep resampled: resampled each frame, only
        // where it shows.
        if !within_cache {
            let transform = Transform::from_row(
                dest.width / image.width() as f32,
                0.0,
                0.0,
                dest.height / image.height() as f32,
                dest.x,
                dest.y,
            );
            draw_pixmap_in(&mut self.pixmap, &cached.pixmap, transform, filter, area);
            return;
        }
        // Smooth: resampled once per size, then copied.
        ensure_scaled(cached, image, width, height, filter);
        if let Some(scaled) = cached
            .scaled
            .as_ref()
            .filter(|s| (s.width, s.height, s.filter) == (width, height, filter))
        {
            let placed = Rect::new(dest.x.round(), dest.y.round(), width as f32, height as f32);
            draw_nearest(
                &mut self.pixmap,
                &scaled.pixmap,
                cached.opaque,
                placed,
                area,
            );
        }
    }
}

/// Resamples `cached` to `width` by `height`, unless its copy at that size
/// is current.
fn ensure_scaled(
    cached: &mut CachedImage,
    image: &Image,
    width: u32,
    height: u32,
    filter: ImageFilter,
) {
    let current = cached
        .scaled
        .as_ref()
        .is_some_and(|s| (s.width, s.height, s.filter) == (width, height, filter));
    if current {
        return;
    }
    let Some(mut pixmap) = Pixmap::new(width, height) else {
        return;
    };
    let scale = Transform::from_scale(
        width as f32 / image.width() as f32,
        height as f32 / image.height() as f32,
    );
    let whole = Rect::new(0.0, 0.0, width as f32, height as f32);
    draw_pixmap_in(&mut pixmap, &cached.pixmap, scale, filter, whole);
    cached.scaled = Some(ScaledImage {
        width,
        height,
        filter,
        pixmap,
    });
}

impl TextRasterizer for SoftRasterizer {
    fn ascent(&self, font: &FontSpec) -> f32 {
        // Measured in device pixels, returned in logical ones.
        let px = (font.size * self.scale).max(1.0);
        let device = self
            .face_for(font)
            .and_then(|face| face.horizontal_line_metrics(px))
            .map(|metrics| metrics.ascent)
            .unwrap_or(px * 0.8);
        device / self.scale
    }

    fn draw_text(&mut self, text: &str, origin: Point, font: &FontSpec, color: Color) {
        let Some(face) = self.face_for(font) else {
            return;
        };
        let origin = self.device_point(origin);
        let px = (font.size * self.scale).max(1.0);
        let metrics = face.horizontal_line_metrics(px);
        let ascent = metrics
            .as_ref()
            .map(|metrics| metrics.ascent)
            .unwrap_or(px * 0.8);
        let line_height = metrics
            .as_ref()
            .map(|metrics| metrics.new_line_size)
            .unwrap_or(px * 1.25)
            .max(px * 0.5);
        let clip = self.clip_stack.last().cloned();

        let mut baseline = origin.y + ascent;
        for line in text.lines() {
            let mut pen_x = origin.x;
            for character in line.chars() {
                let (glyph, bitmap) = face.rasterize(character, px);
                if glyph.width > 0 && glyph.height > 0 {
                    let x = pen_x + glyph.xmin as f32;
                    let y = baseline - glyph.ymin as f32 - glyph.height as f32;
                    self.blend_glyph(
                        (x.round() as i32, y.round() as i32),
                        glyph.width,
                        glyph.height,
                        &bitmap,
                        color,
                        clip.as_ref(),
                        TextOrientation::Horizontal,
                    );
                }
                pen_x += glyph.advance_width;
            }
            baseline += line_height;
        }
    }

    fn draw_text_oriented(
        &mut self,
        text: &str,
        baseline: Point,
        font: &FontSpec,
        color: Color,
        orientation: TextOrientation,
    ) {
        if orientation == TextOrientation::Horizontal {
            self.draw_text(
                text,
                Point::new(baseline.x, baseline.y - font.size * 0.8),
                font,
                color,
            );
            return;
        }

        let Some(face) = self.face_for(font) else {
            return;
        };
        let baseline = self.device_point(baseline);
        let px = (font.size * self.scale).max(1.0);
        let clip = self.clip_stack.last().cloned();

        let mut pen = match orientation {
            TextOrientation::VerticalCCW => baseline.y,
            TextOrientation::VerticalCW => baseline.y,
            TextOrientation::Horizontal => unreachable!(),
        };

        for character in text.chars() {
            let (glyph, bitmap) = face.rasterize(character, px);
            if glyph.width > 0 && glyph.height > 0 {
                // Glyph bitmaps are rasterized for horizontal text. Rotate them
                // around the baseline point used by the tab renderer.
                let glyph_x = glyph.xmin as f32;
                let glyph_y = -glyph.ymin as f32 - glyph.height as f32;
                let (origin_x, origin_y) = match orientation {
                    TextOrientation::VerticalCCW => (
                        (baseline.x + glyph_y).round() as i32,
                        (pen - glyph_x).round() as i32,
                    ),
                    TextOrientation::VerticalCW => (
                        (baseline.x - glyph_y).round() as i32,
                        (pen + glyph_x).round() as i32,
                    ),
                    TextOrientation::Horizontal => unreachable!(),
                };
                self.blend_glyph(
                    (origin_x, origin_y),
                    glyph.width,
                    glyph.height,
                    &bitmap,
                    color,
                    clip.as_ref(),
                    orientation,
                );
            }
            pen += match orientation {
                TextOrientation::VerticalCCW => -glyph.advance_width,
                TextOrientation::VerticalCW => glyph.advance_width,
                TextOrientation::Horizontal => unreachable!(),
            };
        }
    }

    fn text_engine(&self) -> Option<Rc<dyn TextEngine>> {
        self.engine
            .clone()
            .map(|engine| engine as Rc<dyn TextEngine>)
    }
}

fn solid_paint(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(skia_color(color));
    paint.anti_alias = true;
    paint
}

fn skia_color(color: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(color.r, color.g, color.b, color.a)
}

fn skia_rect(rect: Rect) -> Option<tiny_skia::Rect> {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return None;
    }
    tiny_skia::Rect::from_xywh(rect.x, rect.y, rect.width, rect.height)
}

/// What `path` may touch, `margin` beyond its outline.
fn path_bounds(path: &Path, margin: f32) -> Rect {
    let bounds = path.bounds();
    Rect::new(
        bounds.left() - margin,
        bounds.top() - margin,
        bounds.width() + 2.0 * margin,
        bounds.height() + 2.0 * margin,
    )
}

fn clip_mask(width: u32, height: u32, clip: &Clip) -> Mask {
    let mut mask = Mask::new(width, height).expect("clip mask allocation");
    let rect = clip.rect;
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return mask;
    }
    if let Some(path) = rounded_rect_path(rect, 0.0) {
        mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
    }
    for (rect, radius) in &clip.rounded {
        if let Some(path) = rounded_rect_path(*rect, *radius) {
            mask.intersect_path(&path, FillRule::Winding, true, Transform::identity());
        }
    }
    mask
}

/// A clip: the rectangle the clips pushed so far leave, and the rounded
/// ones among them, whose corners cut it further.
#[derive(Clone, Debug)]
struct Clip {
    rect: Rect,
    rounded: Vec<(Rect, f32)>,
}

impl Clip {
    /// Whether `area` stays clear of the rounded clips' corners: then the
    /// clip's rectangle is all that cuts it.
    fn clear_of_corners(&self, area: Rect) -> bool {
        self.rounded.iter().all(|(rect, radius)| {
            corner_squares(*rect, *radius)
                .iter()
                .all(|corner| !overlaps(*corner, area))
        })
    }

    /// Whether the clip keeps `point`.
    fn contains(&self, point: Point) -> bool {
        self.rect.contains(point)
            && self
                .rounded
                .iter()
                .all(|(rect, radius)| in_round_rect(*rect, *radius, point))
    }
}

/// The radius `rect` can have: at most half its shorter side.
fn fitted_radius(rect: Rect, radius: f32) -> f32 {
    radius.min(rect.width * 0.5).min(rect.height * 0.5).max(0.0)
}

/// The squares at `rect`'s corners that its rounding cuts into.
fn corner_squares(rect: Rect, radius: f32) -> [Rect; 4] {
    let r = fitted_radius(rect, radius);
    [
        Rect::new(rect.x, rect.y, r, r),
        Rect::new(rect.right() - r, rect.y, r, r),
        Rect::new(rect.x, rect.bottom() - r, r, r),
        Rect::new(rect.right() - r, rect.bottom() - r, r, r),
    ]
}

/// Whether `a` and `b` share some area (touching edges do not).
fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// Whether `point` is inside `rect` rounded by `radius`.
fn in_round_rect(rect: Rect, radius: f32, point: Point) -> bool {
    if !rect.contains(point) {
        return false;
    }
    let r = fitted_radius(rect, radius);
    // The nearest corner's centre, if the point is in its square.
    let cx = if point.x < rect.x + r {
        rect.x + r
    } else if point.x > rect.right() - r {
        rect.right() - r
    } else {
        return true;
    };
    let cy = if point.y < rect.y + r {
        rect.y + r
    } else if point.y > rect.bottom() - r {
        rect.bottom() - r
    } else {
        return true;
    };
    let (dx, dy) = (point.x - cx, point.y - cy);
    dx * dx + dy * dy <= r * r
}

fn rounded_rect_path(rect: Rect, radius: f32) -> Option<Path> {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return None;
    }

    let radius = radius.max(0.0).min(rect.width * 0.5).min(rect.height * 0.5);

    if radius <= 0.0 {
        return Some(PathBuilder::from_rect(skia_rect(rect)?));
    }

    let x0 = rect.x;
    let y0 = rect.y;
    let x1 = rect.right();
    let y1 = rect.bottom();
    let control = radius * 0.552_284_8;

    let mut builder = PathBuilder::new();
    builder.move_to(x0 + radius, y0);
    builder.line_to(x1 - radius, y0);
    builder.cubic_to(
        x1 - radius + control,
        y0,
        x1,
        y0 + radius - control,
        x1,
        y0 + radius,
    );
    builder.line_to(x1, y1 - radius);
    builder.cubic_to(
        x1,
        y1 - radius + control,
        x1 - radius + control,
        y1,
        x1 - radius,
        y1,
    );
    builder.line_to(x0 + radius, y1);
    builder.cubic_to(
        x0 + radius - control,
        y1,
        x0,
        y1 - radius + control,
        x0,
        y1 - radius,
    );
    builder.line_to(x0, y0 + radius);
    builder.cubic_to(
        x0,
        y0 + radius - control,
        x0 + radius - control,
        y0,
        x0 + radius,
        y0,
    );
    builder.close();
    builder.finish()
}
