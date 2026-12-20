// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Widgets drawing items inside a frame clip them to the frame's inside,
//! its corners rounded ([`Theme::frame_inside`]): a list view's rows, an
//! image view's image.

use svision_core::{FrameKind, prelude::*};

// Helpers used by the tests below; not tests themselves.

/// Helper: one clip call.
#[derive(Clone, Debug, PartialEq)]
enum Clip {
    Rect(Rect),
    Round(Rect, f32),
    Pop,
}

/// Helper: records the clip calls.
#[derive(Default)]
struct Clips {
    calls: Vec<Clip>,
}

impl Painter for Clips {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
    fn push_clip(&mut self, rect: Rect) {
        self.calls.push(Clip::Rect(rect));
    }
    fn push_round_clip(&mut self, rect: Rect, radius: f32) {
        self.calls.push(Clip::Round(rect, radius));
    }
    fn pop_clip(&mut self) {
        self.calls.push(Clip::Pop);
    }
}

impl TextRasterizer for Clips {
    fn draw_text(&mut self, _text: &str, _origin: Point, _font: &FontSpec, _color: Color) {}
}

/// Helper: records the clip calls, leaving rounded clips to the trait's
/// default.
#[derive(Default)]
struct PlainClips {
    calls: Vec<Clip>,
}

impl Painter for PlainClips {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
    fn push_clip(&mut self, rect: Rect) {
        self.calls.push(Clip::Rect(rect));
    }
    fn pop_clip(&mut self) {
        self.calls.push(Clip::Pop);
    }
}

impl TextRasterizer for PlainClips {
    fn draw_text(&mut self, _text: &str, _origin: Point, _font: &FontSpec, _color: Color) {}
}

/// Helper: `widget` filling a window in `style`.
fn window(style: Style, widget: impl Widget + 'static) -> (Ui, WidgetHandle) {
    let ui = Ui::new();
    ui.set_theme(style.theme(false));
    ui.set_size(Size::new(300.0, 200.0));
    let root = ui.set_root(Column::new().padding(10.0));
    let handle = ui.add_child(&root, widget);
    ui.layout();
    (ui, handle)
}

/// Helper: a list view filling a window in `style`.
fn list(style: Style) -> (Ui, WidgetHandle) {
    let items: Vec<String> = (0..30).map(|i| format!("Item {i}")).collect();
    window(style, ListView::new(items))
}

/// Helper: an image view, zoomed in past its edges, filling a window in
/// `style`.
fn image_view(style: Style) -> (Ui, WidgetHandle) {
    let image = Image::filled(8, 8, Color::BLACK);
    window(style, ImageView::new().image(image).zoom(Zoom::Fixed(40.0)))
}

/// Helper: asserts `calls` clip to the inside of `widget`'s frame, then
/// within it, and pop every clip they push.
fn assert_clipped_inside(calls: &[Clip], ui: &Ui, widget: &WidgetHandle, style: Style) {
    let (inside, radius) = ui.theme().frame_inside(widget.bounds(), FrameKind::Normal);
    let round = Clip::Round(inside, radius);
    let at = calls.iter().rposition(|call| *call == round);
    let at = at.unwrap_or_else(|| panic!("{style:?}: {calls:?}"));
    assert!(
        matches!(calls[at + 1], Clip::Rect(_)),
        "{style:?}: then the viewport"
    );
    let pushes = calls.iter().filter(|call| **call != Clip::Pop).count();
    let pops = calls.iter().filter(|call| **call == Clip::Pop).count();
    assert_eq!(pushes, pops, "{style:?}: every clip popped");
}

#[test]
fn the_rows_are_clipped_to_the_frames_rounded_inside() {
    for style in Style::ALL {
        let (ui, list) = list(style);
        let mut clips = Clips::default();
        ui.paint(&mut clips);
        assert_clipped_inside(&clips.calls, &ui, &list, style);
    }
}

#[test]
fn the_image_is_clipped_to_the_frames_rounded_inside() {
    for style in Style::ALL {
        let (ui, view) = image_view(style);
        let mut clips = Clips::default();
        ui.paint(&mut clips);
        assert_clipped_inside(&clips.calls, &ui, &view, style);
    }
}

#[test]
fn the_image_views_viewport_is_filled_inside_the_frame() {
    // The theme's own drawing: the checkerboard and the background over
    // the viewport, before the image.
    for style in Style::ALL {
        let (ui, view) = image_view(style);
        let (inside, radius) = ui.theme().frame_inside(view.bounds(), FrameKind::Normal);
        let mut clips = Clips::default();
        ui.paint(&mut clips);
        let rounds = clips
            .calls
            .iter()
            .filter(|call| **call == Clip::Round(inside, radius))
            .count();
        assert_eq!(rounds, 2, "{style:?}: the theme's, then the image's");
    }
}

#[test]
fn the_frames_inside_is_rounded_as_the_frame() {
    let rect = Rect::new(10.0, 10.0, 100.0, 80.0);
    for style in Style::ALL {
        let theme = style.theme(false);
        let (inside, radius) = theme.frame_inside(rect, FrameKind::Normal);
        assert!(rect.contains_rect(inside), "{style:?}");
        assert!(inside.width < rect.width, "{style:?}: inside the line");
        assert!(radius <= theme.radius(), "{style:?}");
        assert_eq!(radius == 0.0, theme.radius() <= 1.0, "{style:?}");
    }
    let windows95 = Style::Windows95.theme(false);
    let (inside, _) = windows95.frame_inside(rect, FrameKind::Normal);
    assert_eq!(inside, rect.inset_all(2.0), "two lines");
    let (inside, _) = windows95.frame_inside(rect, FrameKind::Default);
    assert_eq!(inside, rect.inset_all(3.0), "three lines");
}

#[test]
fn a_painter_without_rounded_clips_clips_to_the_rectangle() {
    let (ui, list) = list(Style::Gnome);
    let mut clips = PlainClips::default();
    ui.paint(&mut clips);
    let (rect, _) = ui.theme().frame_inside(list.bounds(), FrameKind::Normal);
    let inside = Clip::Rect(rect);
    assert!(clips.calls.contains(&inside), "{:?}", clips.calls);
    let pushes = clips
        .calls
        .iter()
        .filter(|call| **call != Clip::Pop)
        .count();
    let pops = clips
        .calls
        .iter()
        .filter(|call| **call == Clip::Pop)
        .count();
    assert_eq!(pushes, pops);
}
