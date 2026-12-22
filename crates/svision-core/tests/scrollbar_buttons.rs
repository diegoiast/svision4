// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Themes choose whether scroll bars have arrow buttons, and how thick
//! they are.

use std::rc::Rc;

use svision_core::prelude::*;

fn bar(theme: Rc<dyn Theme>) -> (Ui, TypedWidgetHandle<ScrollBar>, Rect) {
    let ui = Ui::new();
    // As thick as the theme makes it.
    let thickness = theme.scrollbar_thickness();
    ui.set_theme(theme);
    ui.set_size(Size::new(thickness, 200.0));
    let bar = ui
        .set_root(ScrollBar::vertical())
        .cast::<ScrollBar>()
        .unwrap();
    ui.layout();
    let bounds = Rect::new(0.0, 0.0, thickness, 200.0);
    (ui, bar, bounds)
}

#[test]
fn without_buttons_the_track_is_the_whole_bar() {
    let (ui, bar, bounds) = bar(Rc::new(GnomeTheme::light()));
    // The bar learns the theme's choice as it paints or handles events.
    ui.dispatch(Event::CursorMoved {
        position: bounds.center(),
    });
    assert_eq!(bar.with(|b| b.track_rect(bounds)), bounds);
    assert!(bar.with(|b| b.start_button_rect(bounds)).size().is_empty());
    assert!(bar.with(|b| b.end_button_rect(bounds)).size().is_empty());
}

#[test]
fn with_buttons_they_take_the_ends() {
    // Windows 11's bars have buttons (Plasma's do not).
    let theme = Rc::new(Windows11Theme::light());
    let thickness = theme.scrollbar_thickness();
    let (ui, bar, bounds) = bar(theme);
    ui.dispatch(Event::CursorMoved {
        position: bounds.center(),
    });
    assert_eq!(
        bar.with(|b| b.start_button_rect(bounds)),
        Rect::new(0.0, 0.0, thickness, thickness)
    );
    assert_eq!(
        bar.with(|b| b.track_rect(bounds)),
        Rect::new(0.0, thickness, thickness, bounds.height - 2.0 * thickness)
    );
}

#[test]
fn the_theme_sets_how_thick_a_bar_is() {
    let themes: [Rc<dyn Theme>; 2] = [Rc::new(GnomeTheme::light()), Rc::new(PlasmaTheme::light())];
    for (theme, thickness) in themes.into_iter().zip([3.0, 12.0]) {
        assert_eq!(theme.scrollbar_thickness(), thickness);
        let ui = Ui::new();
        ui.set_theme(theme);
        ui.set_size(Size::new(300.0, 200.0));
        // In a row, a vertical bar is as wide as it measures.
        let row = ui.set_root(Row::new().padding(0.0).margin(0.0));
        let bar = ui.add_child(&row, ScrollBar::vertical());
        ui.layout();
        assert_eq!(bar.bounds().width, thickness);
    }
}

#[test]
fn the_thumb_is_at_least_twice_the_bar_thick() {
    // 20% of a 100-pixel bar, less its buttons, is under a Windows 95 bar's
    // minimum: the thumb is the minimum.
    let theme = Rc::new(Windows95Theme::light());
    let thickness = theme.scrollbar_thickness();
    let ui = Ui::new();
    ui.set_theme(theme);
    ui.set_size(Size::new(thickness, 100.0));
    let bar = ui
        .set_root(ScrollBar::vertical())
        .cast::<ScrollBar>()
        .unwrap();
    ui.layout();
    let bounds = Rect::new(0.0, 0.0, thickness, 100.0);
    ui.dispatch(Event::CursorMoved {
        position: bounds.center(),
    });
    let thumb = bar.with(|b| b.thumb_rect(bounds));
    assert_eq!(thumb.height, thickness * 2.0);
}
