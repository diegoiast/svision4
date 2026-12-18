// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Changing a widget that is not on screen does not redraw the window.

use svision_core::prelude::*;

/// A tab widget with a progress bar on each of its two pages, laid out with
/// the first page showing.
fn two_pages() -> (
    Ui,
    TypedWidgetHandle<TabWidget>,
    [TypedWidgetHandle<ProgressBar>; 2],
) {
    let ui = Ui::new();
    ui.set_size(Size::new(300.0, 200.0));
    let tabs = ui
        .set_root(TabWidget::new(["One", "Two"]))
        .cast::<TabWidget>()
        .unwrap();
    let bars = [0, 1].map(|_| {
        let page = ui.add_child(&tabs.handle(), Column::new());
        ui.add_child(&page, ProgressBar::new())
            .cast::<ProgressBar>()
            .unwrap()
    });
    ui.layout();
    ui.take_dirty();
    (ui, tabs, bars)
}

#[test]
fn a_widget_is_shown_when_it_and_its_parents_are_visible() {
    let (_ui, _tabs, [shown, hidden]) = two_pages();
    assert!(shown.is_shown());
    assert!(hidden.is_visible(), "its own flag is set...");
    assert!(!hidden.is_shown(), "...but its page is hidden");
}

#[test]
fn editing_a_hidden_widget_does_not_redraw() {
    let (ui, _tabs, [_, hidden]) = two_pages();
    hidden.edit(|bar| bar.set_value(0.5));
    assert!(!ui.take_dirty());
    assert_eq!(
        hidden.edit(|bar| bar.current_value()),
        0.5,
        "but it changed"
    );
}

#[test]
fn editing_a_shown_widget_redraws() {
    let (ui, _tabs, [shown, _]) = two_pages();
    shown.edit(|bar| bar.set_value(0.5));
    assert!(ui.take_dirty());
}

#[test]
fn a_page_shows_its_changes_when_selected() {
    let (ui, tabs, [shown, hidden]) = two_pages();
    hidden.edit(|bar| bar.set_value(0.5));
    tabs.edit(|tabs| tabs.set_selected(1));
    assert!(ui.take_dirty(), "selecting the page redraws");
    ui.layout();
    assert!(hidden.is_shown());
    assert!(!shown.is_shown());
    assert_eq!(hidden.edit(|bar| bar.current_value()), 0.5);
}
