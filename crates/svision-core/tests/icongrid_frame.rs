// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! An icon grid's items stay inside the frame when it is scrolled: their
//! labels are drawn only within the frame's inside, as a list's rows are.

use std::rc::Rc;

use svision_core::prelude::*;
use svision_core::{FrameKind, IconGrid, Item, StandardItemModel};

/// Records the clip in force for each label drawn: the intersection of the
/// clips pushed and not yet popped.
#[derive(Default)]
struct Recorder {
    clips: Vec<Rect>,
    labels: Vec<(String, Option<Rect>)>,
}

impl Recorder {
    fn effective(&self) -> Option<Rect> {
        self.clips
            .iter()
            .try_fold(Rect::new(-1.0e6, -1.0e6, 2.0e6, 2.0e6), |acc, clip| {
                acc.intersect(*clip)
            })
    }
}

impl Painter for Recorder {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
    fn push_clip(&mut self, rect: Rect) {
        self.clips.push(rect);
    }
    fn push_round_clip(&mut self, rect: Rect, _radius: f32) {
        self.clips.push(rect);
    }
    fn pop_clip(&mut self) {
        self.clips.pop();
    }
}

impl TextRasterizer for Recorder {
    fn draw_text(&mut self, text: &str, _origin: Point, _font: &FontSpec, _color: Color) {
        self.labels.push((text.to_string(), self.effective()));
    }
}

#[test]
fn the_labels_of_a_scrolled_grid_are_clipped_to_the_frame() {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 220.0));
    let root = ui.set_root(Column::new().padding(8.0));
    let items: Vec<Item> = (0..60).map(|i| Item::new(format!("Item {i}"))).collect();
    let grid = ui.add_child(&root, IconGrid::new(Rc::new(StandardItemModel::new(items))));
    ui.layout();
    for _ in 0..4 {
        ui.dispatch(Event::MouseWheel {
            position: grid.bounds().center(),
            delta_x: 0.0,
            delta_y: -1.0,
        });
    }
    ui.layout();

    let mut recorder = Recorder::default();
    ui.paint(&mut recorder);
    let inside = ui.theme().frame_inside(grid.bounds(), FrameKind::Normal).0;
    assert!(!recorder.labels.is_empty(), "some labels are drawn");
    for (text, clip) in &recorder.labels {
        let clip = clip.expect("a label is drawn under some clip");
        assert!(
            clip.y >= inside.y - 0.5 && clip.bottom() <= inside.bottom() + 0.5,
            "{text} is clipped to y {}..{}, outside the frame's inside {}..{}",
            clip.y,
            clip.bottom(),
            inside.y,
            inside.bottom()
        );
    }
}

const LONG: &str = "A very long file name that goes on and on and on.txt";

fn long_name_grid() -> (Ui, WidgetHandle) {
    let ui = Ui::new();
    ui.set_size(Size::new(600.0, 300.0));
    let root = ui.set_root(Column::new().padding(8.0));
    let items = vec![Item::new("Short"), Item::new(LONG), Item::new("Other")];
    let grid = ui.add_child(&root, IconGrid::new(Rc::new(StandardItemModel::new(items))));
    ui.layout();
    (ui, grid)
}

/// The centre of item `index`, in window coordinates.
fn centre_of(grid: &WidgetHandle, index: usize) -> Point {
    let bounds = grid.bounds();
    let cell = grid
        .edit(|g: &mut IconGrid| g.cell_rect(index))
        .flatten()
        .expect("item exists");
    let centre = cell.center();
    Point::new(bounds.x + centre.x, bounds.y + centre.y)
}

fn drawn_labels(ui: &Ui) -> Vec<String> {
    let mut recorder = Recorder::default();
    ui.paint(&mut recorder);
    recorder.labels.into_iter().map(|(text, _)| text).collect()
}

#[test]
fn a_long_label_is_cut_short_with_an_ellipsis_unless_selected() {
    let (ui, grid) = long_name_grid();
    let labels = drawn_labels(&ui);
    assert!(labels.iter().any(|text| text.ends_with('\u{2026}')));
    assert!(
        !labels.iter().any(|text| text == LONG),
        "the full name is not drawn"
    );

    let at = centre_of(&grid, 1);
    ui.dispatch(Event::MouseDown {
        position: at,
        button: MouseButton::Left,
    });
    ui.dispatch(Event::MouseUp {
        position: at,
        button: MouseButton::Left,
    });
    let labels = drawn_labels(&ui);
    assert!(
        labels.iter().any(|text| text == LONG),
        "the selected item shows its whole name"
    );
}

#[test]
fn a_cut_label_has_its_whole_name_as_its_tooltip() {
    let (ui, grid) = long_name_grid();
    drawn_labels(&ui);
    ui.dispatch(Event::CursorMoved {
        position: centre_of(&grid, 1),
    });
    assert_eq!(
        grid.edit(|g: &mut IconGrid| g.tooltip()).flatten(),
        Some(LONG.to_string())
    );

    ui.dispatch(Event::CursorMoved {
        position: centre_of(&grid, 0),
    });
    assert_eq!(
        grid.edit(|g: &mut IconGrid| g.tooltip()).flatten(),
        None,
        "a label that fits has none"
    );
}
