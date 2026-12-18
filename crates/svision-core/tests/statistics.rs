// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Frame statistics: collected while enabled, logged once a second.

use std::rc::Rc;

use svision_core::{Duration, FrameStatistics, ManualClock, Ui};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn ui_with_clock() -> (Ui, Rc<ManualClock>) {
    let ui = Ui::new();
    let clock = Rc::new(ManualClock::new());
    ui.set_clock(clock.clone());
    (ui, clock)
}

#[test]
fn statistics_are_off_by_default() {
    let (ui, _) = ui_with_clock();
    assert!(!ui.statistics_enabled());
    ui.record_frame(ms(1), ms(1));
    assert_eq!(ui.frame_statistics(), None);
    assert_eq!(ui.next_timer_due(), None, "no timer either");
}

#[test]
fn redraws_are_averaged() {
    let (ui, clock) = ui_with_clock();
    ui.set_statistics_enabled(true);
    ui.record_frame(ms(2), ms(1));
    clock.advance(ms(100));
    ui.record_frame(ms(4), ms(3));
    clock.advance(ms(300));
    ui.record_frame(ms(6), ms(5));

    let stats = ui.frame_statistics().unwrap();
    assert_eq!(stats.redraws, 3);
    assert_eq!(stats.period, ms(400));
    assert_eq!(stats.interval, Some(ms(200)), "100 and 300 ms apart");
    assert_eq!(stats.paint, Some(ms(4)));
    assert_eq!(stats.blit, Some(ms(3)));
    assert_eq!(stats.total, 3);
}

#[test]
fn each_second_starts_a_new_period() {
    let (ui, clock) = ui_with_clock();
    ui.set_statistics_enabled(true);
    ui.record_frame(ms(1), ms(1));
    clock.advance(ms(1000));
    ui.process_timers(ui.now()); // logs, then restarts

    let stats = ui.frame_statistics().unwrap();
    assert_eq!(stats.redraws, 0);
    assert_eq!(stats.total, 1, "the total is kept");

    // The gap is measured from the last redraw, even in an earlier period:
    // a redraw every 1.25 s still shows.
    clock.advance(ms(250));
    ui.record_frame(ms(1), ms(1));
    assert_eq!(ui.frame_statistics().unwrap().interval, Some(ms(1250)));
    clock.advance(ms(50));
    ui.record_frame(ms(1), ms(1));
    assert_eq!(ui.frame_statistics().unwrap().interval, Some(ms(650)));
}

#[test]
fn logging_does_not_cause_redraws() {
    let (ui, clock) = ui_with_clock();
    ui.set_statistics_enabled(true);
    ui.take_dirty();
    clock.advance(ms(1000));
    ui.process_timers(ui.now());
    assert!(!ui.take_dirty());
    assert_eq!(
        ui.next_timer_due(),
        Some(ui.now() + ms(1000)),
        "next log in a second"
    );
}

#[test]
fn turning_statistics_off_stops_the_timer() {
    let (ui, _) = ui_with_clock();
    ui.set_statistics_enabled(true);
    ui.set_statistics_enabled(true); // no second timer
    ui.set_statistics_enabled(false);
    assert!(!ui.statistics_enabled());
    assert_eq!(ui.next_timer_due(), None);
    assert_eq!(ui.frame_statistics(), None);

    ui.set_statistics_enabled(true);
    assert_eq!(ui.frame_statistics().unwrap().total, 0, "starts afresh");
}

#[test]
fn statistics_read_as_a_log_line() {
    let busy = FrameStatistics {
        redraws: 12,
        period: ms(1000),
        interval: Some(Duration::from_micros(83_400)),
        paint: Some(Duration::from_micros(2_310)),
        blit: Some(Duration::from_micros(410)),
        total: 40,
    };
    assert_eq!(
        busy.to_string(),
        "12 redraws in 1.0 s, 83.4 ms apart; blit 0.41 ms, paint 2.31 ms (averages; 40 in all)"
    );
    let idle = FrameStatistics {
        redraws: 0,
        period: ms(1000),
        interval: None,
        paint: None,
        blit: None,
        total: 40,
    };
    assert_eq!(idle.to_string(), "no redraws in 1.0 s (40 in all)");
}
