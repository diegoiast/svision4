// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The scroll position and bars of a widget's content, as the list and the
//! icon grid use them.

use svision_core::{Point, Rect, Scroller, Size};

/// A scroller for content of `content` in a widget of `bounds`, with bars
/// of `thickness`.
fn scroller(bounds: Rect, content: Size, thickness: f32) -> Scroller {
    let mut scroller = Scroller::new();
    scroller.set_scrollbar_thickness(thickness);
    scroller.set_content_size(content);
    scroller.arrange(bounds);
    scroller
}

#[test]
fn no_bar_shows_when_the_content_fits() {
    let scroller = scroller(
        Rect::new(0.0, 0.0, 100.0, 100.0),
        Size::new(50.0, 50.0),
        8.0,
    );
    assert_eq!(scroller.scrollbar_rects(), (None, None));
    assert_eq!(scroller.viewport(), Rect::new(0.0, 0.0, 100.0, 100.0));
}

#[test]
fn a_tall_content_shows_a_vertical_bar_beside_the_viewport() {
    let scroller = scroller(
        Rect::new(0.0, 0.0, 100.0, 100.0),
        Size::new(50.0, 300.0),
        8.0,
    );
    let (vertical, horizontal) = scroller.scrollbar_rects();
    assert!(vertical.is_some(), "the content is taller than the widget");
    assert!(horizontal.is_none(), "it is not wider");
    assert_eq!(
        scroller.viewport().width,
        92.0,
        "the bar takes its thickness"
    );
    assert_eq!(scroller.viewport().height, 100.0);
}

#[test]
fn scroll_into_view_shows_an_item_below_the_viewport_at_its_bottom() {
    let mut scroller = scroller(
        Rect::new(0.0, 0.0, 100.0, 100.0),
        Size::new(90.0, 300.0),
        8.0,
    );
    let item = Rect::new(0.0, 250.0, 100.0, 20.0);
    assert!(scroller.scroll_into_view(item), "it moved");
    assert_eq!(
        scroller.offset().y,
        270.0 - 100.0,
        "the item's bottom at the viewport's"
    );
    assert!(!scroller.scroll_into_view(item), "already in view: no move");
}

#[test]
fn scroll_into_view_shows_an_item_above_the_viewport_at_its_top() {
    let mut scroller = scroller(
        Rect::new(0.0, 0.0, 100.0, 100.0),
        Size::new(90.0, 300.0),
        8.0,
    );
    scroller.scroll_to(Point::new(0.0, 200.0));
    assert!(scroller.scroll_into_view(Rect::new(0.0, 40.0, 100.0, 20.0)));
    assert_eq!(scroller.offset().y, 40.0);
}

#[test]
fn scrolling_stops_at_the_content_ends() {
    let mut scroller = scroller(
        Rect::new(0.0, 0.0, 100.0, 100.0),
        Size::new(90.0, 300.0),
        8.0,
    );
    assert!(scroller.scroll_to(Point::new(0.0, 1000.0)));
    assert_eq!(scroller.offset().y, scroller.max_offset().y);
    assert_eq!(scroller.max_offset().y, 300.0 - 100.0);
    assert!(!scroller.scroll_by(0.0, 50.0), "already at the end");
    assert!(scroller.scroll_by(0.0, -10_000.0), "back to the start");
    assert_eq!(scroller.offset(), Point::ZERO);
}
