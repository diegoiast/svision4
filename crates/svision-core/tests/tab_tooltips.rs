// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A tab's tooltip: shown while the pointer rests on the tab, saved with
//! the tab, and loaded again.

use std::{rc::Rc, time::Duration};

use svision_core::{
    json::{WidgetLoader, serde_json::Value},
    prelude::*,
};

// Helpers used by the tests below; not tests themselves.

/// Helper: a window with a tab widget of three tabs, the second with a
/// tooltip.
fn window() -> (Ui, Rc<ManualClock>, TypedWidgetHandle<TabWidget>) {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 200.0));
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    let root = ui.set_root(Column::new());
    let tabs = ui
        .add_child(
            &root,
            TabWidget::new(["One", "Two", "Three"]).with_tab_tooltip(1, "The second tab"),
        )
        .cast::<TabWidget>()
        .unwrap();
    ui.layout();
    (ui, clock, tabs)
}

/// Helper: the pointer rests on tab `index` long enough for its tooltip.
fn rest_on(ui: &Ui, clock: &ManualClock, tabs: &TypedWidgetHandle<TabWidget>, index: usize) {
    let at = tabs.with(|tabs| tabs.tab_rect(index).expect("a tab").center());
    ui.dispatch(Event::CursorMoved { position: at });
    clock.advance(Duration::from_secs(2));
    ui.process_tooltip(ui.now());
}

#[test]
fn the_tooltip_of_the_tab_under_the_pointer_is_shown() {
    let (ui, clock, tabs) = window();
    rest_on(&ui, &clock, &tabs, 1);
    assert_eq!(
        ui.tooltip().map(|tip| tip.text),
        Some("The second tab".into())
    );
}

#[test]
fn a_tab_without_a_tooltip_shows_none() {
    let (ui, clock, tabs) = window();
    rest_on(&ui, &clock, &tabs, 0);
    assert!(ui.tooltip().is_none());
}

#[test]
fn a_tooltip_is_set_and_removed_per_tab() {
    let (_, _, tabs) = window();
    tabs.edit(|tabs| {
        assert!(tabs.set_tab_tooltip(0, Some("First".into())));
        assert!(tabs.set_tab_tooltip(1, None));
        assert!(!tabs.set_tab_tooltip(9, Some("none".into())));
    });
    tabs.with(|tabs| {
        assert_eq!(tabs.tab_tooltip(0).as_deref(), Some("First"));
        assert_eq!(tabs.tab_tooltip(1), None);
    });
}

#[test]
fn tab_tooltips_round_trip_through_json() {
    let (ui, _, _) = window();
    let saved = ui.to_json();
    let tabs: &Value = &saved["root"]["children"][0]["tabs"];
    assert_eq!(tabs[1]["tooltip"], "The second tab");
    assert!(tabs[0].get("tooltip").is_none());

    let copy = Ui::new();
    let loader = WidgetLoader::new();
    copy.load_json(&saved, &loader).expect("loads");
    assert!(loader.warnings().is_empty(), "{:?}", loader.warnings());
    assert_eq!(copy.to_json()["root"]["children"][0]["tabs"], *tabs);
}

#[test]
fn a_tooltip_is_not_shown_once_the_pointer_is_on_the_page() {
    let (ui, clock, tabs) = window();
    rest_on(&ui, &clock, &tabs, 1);
    assert!(ui.tooltip().is_some());
    // Down onto the page, below the tabs.
    let page = Point::new(200.0, 150.0);
    ui.dispatch(Event::CursorMoved { position: page });
    clock.advance(Duration::from_secs(2));
    ui.process_tooltip(ui.now());
    assert!(ui.tooltip().is_none(), "the tab under the pointer is gone");
}

#[test]
fn a_tab_colour_and_tooltip_are_both_exported() {
    let ui = Ui::new();
    let root = ui.set_root(Column::new());
    ui.add_child(
        &root,
        TabWidget::new(["Main", "Inputs"])
            .with_tab_background(0, Color::rgb(255, 165, 0))
            .with_tab_tooltip(0, "The main tab"),
    );
    ui.layout();
    let saved = ui.to_json();
    let tab = &saved["root"]["children"][0]["tabs"][0];
    assert_eq!(tab["background"], "#ffa500");
    assert_eq!(tab["tooltip"], "The main tab");
}
