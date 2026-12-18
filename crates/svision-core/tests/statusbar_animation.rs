// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Status bar effects repaint at their own pace, not on every redraw.

use std::time::Duration;

use svision_core::prelude::*;

fn spinning() -> (Ui, Instant) {
    let ui = Ui::new();
    ui.set_size(Size::new(400.0, 30.0));
    let mut bar = StatusBar::new();
    bar.add_section("work", "Processing")
        .spinner(Duration::from_millis(100));
    ui.set_root(bar);
    ui.layout();
    let start = ui.now();
    ui.process_auto_repeat(start);
    ui.take_dirty();
    (ui, start)
}

#[test]
fn a_redraw_before_the_next_frame_does_not_ask_for_another() {
    let (ui, start) = spinning();
    let soon = start + Duration::from_millis(10);
    assert_eq!(
        ui.process_auto_repeat(soon),
        Some(start + Duration::from_millis(100)),
        "the frame already planned"
    );
    assert!(!ui.take_dirty(), "nothing to repaint yet");
}

#[test]
fn the_next_frame_repaints_and_plans_the_one_after() {
    let (ui, start) = spinning();
    let due = start + Duration::from_millis(100);
    assert_eq!(
        ui.process_auto_repeat(due),
        Some(due + Duration::from_millis(100))
    );
    assert!(ui.take_dirty());
}
