// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Themes choose whether scroll bars have arrow buttons.

use std::rc::Rc;

use svision_core::prelude::*;

fn bar(theme: Rc<dyn Theme>) -> (Ui, TypedWidgetHandle<ScrollBar>, Rect) {
    let ui = Ui::new();
    ui.set_theme(theme);
    ui.set_size(Size::new(16.0, 200.0));
    let bar = ui
        .set_root(ScrollBar::vertical())
        .cast::<ScrollBar>()
        .unwrap();
    ui.layout();
    let bounds = Rect::new(0.0, 0.0, 16.0, 200.0);
    (ui, bar, bounds)
}

#[test]
fn without_buttons_the_track_is_the_whole_bar() {
    let (ui, bar, bounds) = bar(Rc::new(GnomeTheme::light()));
    // The bar learns the theme's choice as it paints or handles events.
    ui.dispatch(Event::CursorMoved {
        position: Point::new(8.0, 100.0),
    });
    assert_eq!(bar.with(|b| b.track_rect(bounds)), bounds);
    assert!(bar.with(|b| b.start_button_rect(bounds)).size().is_empty());
    assert!(bar.with(|b| b.end_button_rect(bounds)).size().is_empty());
}

#[test]
fn with_buttons_they_take_the_ends() {
    let (ui, bar, bounds) = bar(Rc::new(PlasmaTheme::light()));
    ui.dispatch(Event::CursorMoved {
        position: Point::new(8.0, 100.0),
    });
    assert_eq!(
        bar.with(|b| b.start_button_rect(bounds)),
        Rect::new(0.0, 0.0, 16.0, 16.0)
    );
    assert_eq!(
        bar.with(|b| b.track_rect(bounds)),
        Rect::new(0.0, 16.0, 16.0, 168.0)
    );
}
