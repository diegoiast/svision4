// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Frame statistics: how long it takes to put a frame on screen, and how
//! often that happens (as svision3's window statistics).

use std::fmt;

use crate::time::{Duration, Instant};

/// The redraws of one period, by default a second: see
/// [`Ui::set_statistics_enabled`](crate::Ui::set_statistics_enabled).
///
/// An idle window should show no redraws at all: a window that redraws on
/// its own while nothing changes is wasting power.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameStatistics {
    /// Redraws in the period.
    pub redraws: u64,
    /// How long the period was.
    pub period: Duration,
    /// The average time between two redraws (`None` without two of them).
    pub interval: Option<Duration>,
    /// The average time the widgets took to paint a frame.
    pub paint: Option<Duration>,
    /// The average time the backend took to put a painted frame on screen.
    pub blit: Option<Duration>,
    /// Redraws since the statistics were enabled.
    pub total: u64,
}

impl fmt::Display for FrameStatistics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let period = self.period.as_secs_f64();
        if self.redraws == 0 {
            return write!(f, "no redraws in {period:.1} s ({} in all)", self.total);
        }
        write!(f, "{} redraws in {period:.1} s", self.redraws)?;
        if let Some(interval) = self.interval {
            write!(f, ", {:.1} ms apart", ms(interval))?;
        }
        if let Some(blit) = self.blit {
            write!(f, "; blit {:.2} ms", ms(blit))?;
        }
        if let Some(paint) = self.paint {
            write!(f, ", paint {:.2} ms", ms(paint))?;
        }
        write!(f, " (averages; {} in all)", self.total)
    }
}

/// What the [`Ui`](crate::Ui) collects while statistics are enabled.
#[derive(Debug)]
pub(crate) struct StatisticsState {
    period_start: Instant,
    redraws: u64,
    paint: Duration,
    blit: Duration,
    intervals: u64,
    interval: Duration,
    /// When the last redraw was, across periods.
    last_redraw: Option<Instant>,
    total: u64,
}

impl StatisticsState {
    pub(crate) fn new(now: Instant) -> Self {
        Self {
            period_start: now,
            redraws: 0,
            paint: Duration::ZERO,
            blit: Duration::ZERO,
            intervals: 0,
            interval: Duration::ZERO,
            last_redraw: None,
            total: 0,
        }
    }

    pub(crate) fn record(&mut self, now: Instant, paint: Duration, blit: Duration) {
        self.redraws += 1;
        self.total += 1;
        self.paint += paint;
        self.blit += blit;
        if let Some(last) = self.last_redraw {
            self.intervals += 1;
            self.interval += now.saturating_duration_since(last);
        }
        self.last_redraw = Some(now);
    }

    pub(crate) fn snapshot(&self, now: Instant) -> FrameStatistics {
        let average = |sum: Duration, count: u64| {
            (count > 0).then(|| sum / u32::try_from(count).unwrap_or(u32::MAX))
        };
        FrameStatistics {
            redraws: self.redraws,
            period: now.saturating_duration_since(self.period_start),
            interval: average(self.interval, self.intervals),
            paint: average(self.paint, self.redraws),
            blit: average(self.blit, self.redraws),
            total: self.total,
        }
    }

    /// Starts a new period; the last redraw's time is kept, so the next
    /// interval spans the two periods.
    pub(crate) fn restart(&mut self, now: Instant) {
        *self = Self {
            last_redraw: self.last_redraw,
            total: self.total,
            ..Self::new(now)
        };
    }
}
