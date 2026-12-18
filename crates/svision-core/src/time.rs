// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Time, as the toolkit sees it.
//!
//! The toolkit never reads the system time itself: it asks the [`Ui`]'s
//! [`Clock`] ([`Ui::now`], [`EventCtx::now`]), which the host sets
//! ([`Ui::set_clock`]). That lets a platform provide its own time, and tests
//! control it ([`ManualClock`]).
//!
//! All toolkit code takes its time types from here, so a platform with
//! another `Instant` needs a change in this one place.
//!
//! [`Ui`]: crate::Ui
//! [`Ui::now`]: crate::Ui::now
//! [`Ui::set_clock`]: crate::Ui::set_clock
//! [`EventCtx::now`]: crate::EventCtx::now

use std::cell::Cell;

// TODO: on wasm32-unknown-unknown, `std::time::Instant::now` panics: use
// `web_time::{Duration, Instant}` there (the same API, from
// `performance.now()`).
pub use std::time::{Duration, Instant};

/// Where the toolkit gets the current time from.
///
/// Toolkit code never calls `std::time::Instant::now()` itself; it asks the
/// [`Ui`](crate::Ui)'s clock ([`Ui::now`](crate::Ui::now),
/// [`EventCtx::now`](crate::EventCtx::now)). Why:
///
/// 1. **Tests can control time.** With the system clock a test can only
///    wait: "two clicks that are not a double click" meant sleeping 450 ms,
///    and on a slow machine "two quick clicks" could turn out slow. A
///    [`ManualClock`] moves when told, so timing (double clicks, timers,
///    auto-repeat, animations) is tested exactly and instantly.
/// 2. **Not every platform has that clock.** In the browser
///    (`wasm32-unknown-unknown`) `Instant::now()` panics; a platform may
///    also want its own time (event timestamps, a clock that stops while the
///    app is suspended). As with the clipboard, the platform provides it and
///    the toolkit asks.
/// 3. **One event, one time.** Reading the system clock several times while
///    handling one event gives slightly different answers; asking the `Ui`
///    keeps the source in one place.
pub trait Clock {
    fn now(&self) -> Instant;
}

/// The system's monotonic clock; the default.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// A clock that only moves when told to: for tests, and for replaying
/// recorded input.
///
/// ```
/// use std::rc::Rc;
/// use svision_core::{Duration, ManualClock, Ui};
///
/// let clock = Rc::new(ManualClock::new());
/// let ui = Ui::new();
/// ui.set_clock(clock.clone());
/// let start = ui.now();
/// clock.advance(Duration::from_millis(250));
/// assert_eq!(ui.now() - start, Duration::from_millis(250));
/// ```
#[derive(Debug)]
pub struct ManualClock {
    now: Cell<Instant>,
}

impl ManualClock {
    /// A clock stopped at the current system time.
    pub fn new() -> Self {
        Self::starting_at(Instant::now())
    }

    pub fn starting_at(now: Instant) -> Self {
        Self {
            now: Cell::new(now),
        }
    }

    /// Moves the clock forward by `by`.
    pub fn advance(&self, by: Duration) {
        self.now.set(self.now.get() + by);
    }

    /// Sets the time; it may not go back.
    pub fn set(&self, now: Instant) {
        self.now.set(now.max(self.now.get()));
    }
}

impl Default for ManualClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Instant {
        self.now.get()
    }
}
