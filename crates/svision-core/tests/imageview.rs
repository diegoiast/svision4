// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The image viewer and the scrolling under it.

use std::{cell::RefCell, rc::Rc};

use svision_core::prelude::*;

const GRAY: Color = Color {
    r: 128,
    g: 128,
    b: 128,
    a: 255,
};

fn image(width: u32, height: u32) -> Image {
    Image::filled(width, height, GRAY)
}

/// A window showing only an image view, `size` large (the view is 2 pixels
/// smaller inside its frame).
fn view(size: Size, image: Image, zoom: Zoom) -> (Ui, TypedWidgetHandle<ImageView>) {
    let ui = Ui::new();
    ui.set_size(size);
    let view = ui
        .set_root(ImageView::new().zoom(zoom).image(image))
        .cast::<ImageView>()
        .unwrap();
    ui.layout();
    (ui, view)
}

fn scale(view: &TypedWidgetHandle<ImageView>) -> f32 {
    view.with(|v: &ImageView| v.scale())
}

fn offset(view: &TypedWidgetHandle<ImageView>) -> Point {
    view.with(|v: &ImageView| v.scroll_offset())
}

fn image_rect(view: &TypedWidgetHandle<ImageView>) -> Rect {
    view.with(|v: &ImageView| v.image_rect())
}

fn key(ui: &Ui, view: &TypedWidgetHandle<ImageView>, key: Key) {
    ui.set_focus(Some(view.handle().id()));
    ui.dispatch(Event::KeyDown {
        key,
        modifiers: Modifiers::NONE,
    });
}

#[test]
fn fit_down_shrinks_large_images_only() {
    let (_ui, view) = view(Size::new(202.0, 102.0), image(400, 100), Zoom::FitDown);
    assert_eq!(scale(&view), 0.5, "the width decides");
    let (_ui, view) = view_small();
    assert_eq!(scale(&view), 1.0, "small images keep their size");
}

/// Helper: how thick the default theme's scroll bars are.
fn bar() -> f32 {
    Ui::new().theme().scrollbar_thickness()
}

fn view_small() -> (Ui, TypedWidgetHandle<ImageView>) {
    view(Size::new(202.0, 202.0), image(50, 20), Zoom::FitDown)
}

#[test]
fn fit_enlarges_small_images_too() {
    let (_ui, view) = view(Size::new(202.0, 202.0), image(50, 20), Zoom::Fit);
    assert_eq!(scale(&view), 4.0);
}

#[test]
fn smaller_images_are_centred() {
    let (_ui, view) = view_small();
    assert_eq!(image_rect(&view), Rect::new(76.0, 91.0, 50.0, 20.0));
}

#[test]
fn a_fit_is_kept_as_the_view_is_resized() {
    let (ui, view) = view(Size::new(202.0, 202.0), image(400, 400), Zoom::Fit);
    assert_eq!(scale(&view), 0.5);
    ui.set_size(Size::new(102.0, 102.0));
    ui.layout();
    assert_eq!(scale(&view), 0.25);
}

#[test]
fn the_wheel_scrolls_over_a_scroll_bar() {
    let (ui, view) = view(Size::new(202.0, 202.0), image(400, 400), Zoom::Fixed(1.0));
    // The vertical bar runs down the right edge, inside the frame.
    let bar_centre = 202.0 - ui.theme().scrollbar_thickness() / 2.0;
    ui.dispatch(Event::MouseWheel {
        position: Point::new(bar_centre, 50.0),
        delta_x: 0.0,
        delta_y: -1.0,
    });
    assert_eq!(offset(&view), Point::new(0.0, 40.0));
    assert_eq!(scale(&view), 1.0);
}

#[test]
fn alt_wheel_pans() {
    let (ui, view) = view(Size::new(202.0, 202.0), image(400, 400), Zoom::Fixed(1.0));
    let wheel = |ui: &Ui, shift: bool| {
        ui.dispatch(Event::ModifiersChanged(Modifiers {
            alt: true,
            shift,
            ..Modifiers::NONE
        }));
        ui.dispatch(Event::MouseWheel {
            position: Point::new(50.0, 50.0),
            delta_x: 0.0,
            delta_y: -1.0,
        });
    };
    wheel(&ui, false);
    assert_eq!(offset(&view), Point::new(0.0, 40.0));
    wheel(&ui, true);
    assert_eq!(
        offset(&view),
        Point::new(40.0, 40.0),
        "with Shift, sideways"
    );
    assert_eq!(scale(&view), 1.0);
}

#[test]
fn the_wheel_zooms_about_the_pointer() {
    let (ui, view) = view(Size::new(202.0, 202.0), image(400, 400), Zoom::Fixed(1.0));
    let pointer = Point::new(51.0, 31.0); // image pixel (50, 30)
    ui.dispatch(Event::MouseWheel {
        position: pointer,
        delta_x: 0.0,
        delta_y: 1.0,
    });
    let scale = scale(&view);
    assert!((scale - 1.1).abs() < 1e-4, "{scale}");
    let rect = image_rect(&view);
    let under = Point::new((pointer.x - rect.x) / scale, (pointer.y - rect.y) / scale);
    assert!(
        (under.x - 50.0).abs() < 0.01 && (under.y - 30.0).abs() < 0.01,
        "{under:?}"
    );
    assert_eq!(view.with(|v: &ImageView| v.zoom_mode()), Zoom::Fixed(scale));
}

#[test]
fn dragging_pans_the_image() {
    let (ui, view) = view(Size::new(202.0, 202.0), image(400, 400), Zoom::Fixed(1.0));
    let start = Point::new(100.0, 100.0);
    ui.dispatch(Event::CursorMoved { position: start });
    assert_eq!(ui.cursor_shape(), CursorShape::Grab);
    ui.dispatch(Event::MouseDown {
        position: start,
        button: MouseButton::Left,
    });
    let end = Point::new(70.0, 50.0);
    ui.dispatch(Event::CursorMoved { position: end });
    assert_eq!(ui.cursor_shape(), CursorShape::Grabbing);
    ui.dispatch(Event::MouseUp {
        position: end,
        button: MouseButton::Left,
    });
    assert_eq!(offset(&view), Point::new(30.0, 50.0));
    assert_eq!(ui.cursor_shape(), CursorShape::Grab);
}

#[test]
fn an_image_that_fits_cannot_be_grabbed() {
    let (ui, _view) = view_small();
    ui.dispatch(Event::CursorMoved {
        position: Point::new(100.0, 100.0),
    });
    assert_eq!(ui.cursor_shape(), CursorShape::Default);
}

#[test]
fn keys_zoom_and_fit() {
    let (ui, view) = view(Size::new(202.0, 202.0), image(400, 400), Zoom::FitDown);
    assert_eq!(scale(&view), 0.5);
    key(&ui, &view, Key::Character('0'));
    assert_eq!(scale(&view), 1.0);
    key(&ui, &view, Key::Character('+'));
    assert_eq!(scale(&view), 1.25);
    key(&ui, &view, Key::Character('-'));
    assert_eq!(scale(&view), 1.0);
    key(&ui, &view, Key::Character('f'));
    assert_eq!(view.with(|v: &ImageView| v.zoom_mode()), Zoom::Fit);
    assert_eq!(scale(&view), 0.5);
}

#[test]
fn zooming_in_keeps_the_middle_in_place() {
    let (_ui, view) = view(Size::new(202.0, 202.0), image(400, 400), Zoom::Fixed(1.0));
    view.edit(|v| v.scroll_to(Point::new(100.0, 100.0)));
    // Inside the frame, less both scroll bars, from x = 1.
    let shown = 200.0 - bar();
    let middle = 1.0 + shown / 2.0;
    let before = (middle - image_rect(&view).x) / scale(&view);
    assert_eq!(before, 100.0 + shown / 2.0);
    view.edit(|v| v.zoom_in());
    let after = (middle - image_rect(&view).x) / scale(&view);
    assert!((after - before).abs() < 0.01, "{after}");
}

#[test]
fn zooming_in_far_shows_pixels() {
    let (_ui, view) = view_small();
    assert_eq!(
        view.with(|v: &ImageView| v.current_filter()),
        ImageFilter::Smooth
    );
    view.edit(|v| v.set_zoom(Zoom::Fixed(4.0)));
    assert_eq!(
        view.with(|v: &ImageView| v.current_filter()),
        ImageFilter::Pixelated
    );
    view.edit(|v| v.set_filter(Some(ImageFilter::Smooth)));
    assert_eq!(
        view.with(|v: &ImageView| v.current_filter()),
        ImageFilter::Smooth,
        "the program's choice"
    );
}

#[test]
fn the_zoom_is_reported() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let ui = Ui::new();
    ui.set_size(Size::new(202.0, 202.0));
    let view = ui
        .set_root(
            ImageView::new()
                .image(image(400, 400))
                .on_zoom_changed(move |scale| log.borrow_mut().push(scale)),
        )
        .cast::<ImageView>()
        .unwrap();
    ui.layout();
    view.edit(|v| v.actual_size());
    assert_eq!(*seen.borrow(), [0.5, 1.0]);
}

/// Records where images and checkerboards are drawn.
#[derive(Default)]
struct ImageRecorder {
    images: Vec<(Rect, ImageFilter)>,
    checkerboards: Vec<Rect>,
    fills: Vec<Rect>,
}

impl Painter for ImageRecorder {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, rect: Rect, _color: Color) {
        self.fills.push(rect);
    }
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, rect: Rect, _radius: f32, _color: Color) {
        self.fills.push(rect);
    }
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
    fn push_clip(&mut self, _rect: Rect) {}
    fn pop_clip(&mut self) {}
    fn draw_image(&mut self, _image: &Image, dest: Rect, filter: ImageFilter) {
        self.images.push((dest, filter));
    }
    fn fill_checkerboard(
        &mut self,
        area: Rect,
        _origin: Point,
        _square: f32,
        _light: Color,
        _dark: Color,
    ) {
        self.checkerboards.push(area);
    }
}

impl TextRasterizer for ImageRecorder {
    fn draw_text(&mut self, _text: &str, _origin: Point, _font: &FontSpec, _color: Color) {}
}

#[test]
fn the_image_is_painted_where_it_shows() {
    let (ui, view) = view_small();
    let mut painter = ImageRecorder::default();
    ui.paint(&mut painter);
    assert_eq!(painter.images, [(image_rect(&view), ImageFilter::Smooth)]);
}

#[test]
fn scroll_bars_appear_only_when_needed() {
    let mut scroller = Scroller::new();
    // As a theme would say.
    scroller.set_scrollbar_thickness(28.0);
    scroller.set_content_size(Size::new(100.0, 100.0));
    scroller.arrange(Rect::new(0.0, 0.0, 200.0, 200.0));
    assert_eq!(scroller.scrollbar_rects(), (None, None));
    assert_eq!(scroller.viewport(), Rect::new(0.0, 0.0, 200.0, 200.0));

    // Taller: a vertical bar, which takes width from the content.
    scroller.set_content_size(Size::new(165.0, 400.0));
    let (vertical, horizontal) = scroller.scrollbar_rects();
    assert!(vertical.is_some() && horizontal.is_none());
    assert_eq!(scroller.viewport(), Rect::new(0.0, 0.0, 172.0, 200.0));

    // Now too wide for what is left: both bars.
    scroller.set_content_size(Size::new(185.0, 400.0));
    let (vertical, horizontal) = scroller.scrollbar_rects();
    assert!(vertical.is_some() && horizontal.is_some());
    assert_eq!(scroller.viewport(), Rect::new(0.0, 0.0, 172.0, 172.0));
}

#[test]
fn scrolling_stays_within_the_content() {
    let mut scroller = Scroller::new();
    scroller.arrange(Rect::new(0.0, 0.0, 200.0, 200.0));
    scroller.set_content_size(Size::new(100.0, 1000.0));
    assert!(scroller.scroll_to(Point::new(50.0, 5000.0)));
    assert_eq!(scroller.offset(), Point::new(0.0, 800.0));
    assert!(!scroller.scroll_by(0.0, 10.0), "already at the end");

    assert!(scroller.scroll_into_view(Rect::new(0.0, 100.0, 10.0, 50.0)));
    assert_eq!(scroller.offset(), Point::new(0.0, 100.0));
    assert!(scroller.scroll_into_view(Rect::new(0.0, 350.0, 10.0, 50.0)));
    assert_eq!(scroller.offset(), Point::new(0.0, 200.0), "bottom aligned");

    // Shrinking the content pulls the offset back.
    scroller.set_content_size(Size::new(100.0, 300.0));
    assert_eq!(scroller.offset(), Point::new(0.0, 100.0));
}

fn checkerboards(image: Image, zoom: Zoom) -> Vec<Rect> {
    let (ui, _view) = view(Size::new(202.0, 202.0), image, zoom);
    let mut painter = ImageRecorder::default();
    ui.paint(&mut painter);
    painter.checkerboards
}

#[test]
fn no_checkerboard_under_an_opaque_image() {
    // Filling the view: none at all.
    assert_eq!(checkerboards(image(400, 400), Zoom::Fixed(1.0)), []);
    // Centred: the bands around it.
    let around = checkerboards(image(50, 20), Zoom::FitDown);
    assert_eq!(
        around,
        [
            Rect::new(1.0, 1.0, 200.0, 90.0),
            Rect::new(1.0, 111.0, 200.0, 90.0),
            Rect::new(1.0, 91.0, 75.0, 20.0),
            Rect::new(126.0, 91.0, 75.0, 20.0),
        ]
    );
}

#[test]
fn the_checkerboard_shows_through_transparent_images() {
    let clear = Image::filled(400, 400, Color::TRANSPARENT);
    let shown = 200.0 - bar();
    assert_eq!(
        checkerboards(clear, Zoom::Fixed(1.0)),
        [Rect::new(1.0, 1.0, shown, shown)]
    );
}

#[test]
fn no_background_is_painted_under_the_image() {
    let (ui, view) = view(Size::new(202.0, 202.0), image(400, 400), Zoom::Fixed(1.0));
    let viewport = view
        .with(|v: &ImageView| v.image_rect())
        .intersect(Rect::new(1.0, 1.0, 200.0 - bar(), 200.0 - bar()))
        .unwrap();
    let mut painter = ImageRecorder::default();
    ui.paint(&mut painter);
    let mut inside = 0.0;
    for fill in &painter.fills {
        if let Some(overlap) = fill.intersect(viewport) {
            inside += overlap.width * overlap.height;
        }
    }
    // Only the rounded corners' circles reach in, a few pixels each.
    assert!(inside < 4.0 * 12.0 * 12.0, "{inside} square pixels");
    assert!(!painter.fills.is_empty(), "the frame's ring is painted");
}

#[test]
fn without_a_checkerboard_the_background_fills_around_the_image() {
    let ui = Ui::new();
    ui.set_size(Size::new(202.0, 202.0));
    ui.set_root(ImageView::new().checkerboard(false).image(image(50, 20)));
    ui.layout();
    let mut painter = ImageRecorder::default();
    ui.paint(&mut painter);
    assert!(painter.checkerboards.is_empty());
    // The four bands around the centred image.
    for band in [
        Rect::new(1.0, 1.0, 200.0, 90.0),
        Rect::new(1.0, 111.0, 200.0, 90.0),
        Rect::new(1.0, 91.0, 75.0, 20.0),
        Rect::new(126.0, 91.0, 75.0, 20.0),
    ] {
        assert!(
            painter.fills.contains(&band),
            "{band:?} in {:?}",
            painter.fills
        );
    }
}

/// The filter the view paints with.
fn painted_filter(ui: &Ui) -> ImageFilter {
    let mut painter = ImageRecorder::default();
    ui.paint(&mut painter);
    painter.images[0].1
}

#[test]
fn zooming_draws_pixelated_until_the_zoom_settles() {
    let (ui, view) = view(Size::new(202.0, 202.0), image(400, 400), Zoom::Fixed(1.0));
    assert_eq!(painted_filter(&ui), ImageFilter::Smooth, "the first scale");
    view.edit(|v| v.zoom_in());
    assert!(view.with(|v: &ImageView| v.is_settling()));
    assert_eq!(painted_filter(&ui), ImageFilter::Pixelated);

    let start = ui.now();
    let settled = start + Duration::from_millis(150);
    assert_eq!(ui.process_auto_repeat(start), Some(settled));
    // Zooming again restarts the wait.
    view.edit(|v| v.zoom_in());
    let later = start + Duration::from_millis(100);
    assert_eq!(
        ui.process_auto_repeat(later),
        Some(later + Duration::from_millis(150))
    );
    ui.take_dirty();
    assert_eq!(
        ui.process_auto_repeat(later + Duration::from_millis(150)),
        None
    );
    assert!(ui.take_dirty(), "repainted smooth");
    assert!(!view.with(|v: &ImageView| v.is_settling()));
    assert_eq!(painted_filter(&ui), ImageFilter::Smooth);
}

#[test]
fn resizing_a_fitted_view_settles_too() {
    let (ui, view) = view(Size::new(202.0, 202.0), image(400, 400), Zoom::Fit);
    assert!(!view.with(|v: &ImageView| v.is_settling()));
    ui.set_size(Size::new(152.0, 152.0));
    ui.layout();
    assert!(view.with(|v: &ImageView| v.is_settling()));
}

#[test]
fn a_new_image_shows_smooth_at_once() {
    let (ui, view) = view(Size::new(202.0, 202.0), image(400, 400), Zoom::Fit);
    view.edit(|v| v.set_image(Some(image(300, 100))));
    ui.layout();
    assert!(!view.with(|v: &ImageView| v.is_settling()));
    assert_eq!(painted_filter(&ui), ImageFilter::Smooth);
}
