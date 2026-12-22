// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A forced text direction reaches the layout: neutral characters, which have
//! no direction of their own, take the forced one.

use std::{cell::Cell, rc::Rc};

use svision_core::prelude::*;
use svision_core::{FontSpec, TextDirection, Ui};
use svision_raster_soft::TextSystemEngine;

fn ui() -> Ui {
    let ui = Ui::new();
    ui.set_text_engine(Rc::new(TextSystemEngine::cosmic().expect("the engine")));
    ui
}

#[test]
fn a_forced_direction_lays_neutral_text_out_that_way() {
    let ui = ui();
    let spec = FontSpec::new(24.0);
    let auto = ui.text_clusters_in("!!", &spec, TextDirection::Auto);
    let forced = ui.text_clusters_in("!!", &spec, TextDirection::RightToLeft);
    assert!(
        auto.iter().all(|c| !c.rtl),
        "neutral text is left to right by default"
    );
    assert!(forced.iter().all(|c| c.rtl), "the forced direction applies");
}

#[test]
fn the_mark_does_not_shift_the_text_or_its_indices() {
    let ui = ui();
    let spec = FontSpec::new(24.0);
    let plain = ui.text_clusters("ab", &spec);
    let forced = ui.text_clusters_in("ab", &spec, TextDirection::RightToLeft);
    assert_eq!(forced.len(), plain.len());
    assert_eq!(forced.first().map(|c| c.start), Some(0));
    assert_eq!(forced.last().map(|c| c.end), Some(2));
    let left = forced.iter().map(|c| c.left).fold(f32::MAX, f32::min);
    assert!(
        left.abs() < 0.5,
        "the text starts at the origin, not after the mark"
    );
}

fn click_at_left_edge(ui: &Ui, input: &TypedWidgetHandle<Input>) {
    let bounds = input.bounds();
    let at = Point::new(bounds.x + 6.0, bounds.y + bounds.height * 0.5);
    ui.dispatch(Event::MouseDown {
        position: at,
        button: MouseButton::Left,
    });
    ui.dispatch(Event::MouseUp {
        position: at,
        button: MouseButton::Left,
    });
}

#[test]
fn right_to_left_text_sits_at_the_right_edge_of_the_field() {
    // Hebrew text in a wide field is right-aligned: the left edge of the
    // field is past its end, so a click there places the caret at the end of
    // the text (the text's first visual character is its last logical one).
    let ui = ui();
    ui.set_size(Size::new(300.0, 200.0));
    let root = ui.set_root(Column::new());
    let input = ui
        .add_child(&root, Input::with_text("שלום"))
        .cast::<Input>()
        .unwrap();
    ui.layout();
    ui.set_focus(Some(input.id()));
    input.edit(|i: &mut Input| i.set_direction(TextDirection::RightToLeft));
    ui.layout();
    click_at_left_edge(&ui, &input);
    let cursor = Rc::new(Cell::new(0usize));
    let sink = cursor.clone();
    input.edit(move |i: &mut Input| sink.set(i.cursor()));
    assert_eq!(cursor.get(), "שלום".len());
}
