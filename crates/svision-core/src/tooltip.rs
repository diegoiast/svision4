// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Tooltips: a widget's text, shown near the pointer once it rests on the
//! widget.
//!
//! The [`Ui`](crate::Ui) decides when a tooltip shows and hides; the host
//! shows it, in a window of its own (see [`Ui::tooltip`](crate::Ui::tooltip)).
//!
//! - Resting on a widget with a tooltip for [`DELAY`] shows it. Moving to
//!   another widget within [`QUICK_AFTER`] of one hiding shows the next
//!   after only [`QUICK_DELAY`], as when sweeping along a toolbar.
//! - A widget without a tooltip shows its nearest parent's. Widgets may
//!   give their own, such as a progress bar its percentage and a spin box
//!   its value ([`Widget::tooltip`](crate::Widget::tooltip)); it follows
//!   their changes while it shows.
//! - Pressing a button, turning the wheel or typing hides it, and it stays
//!   hidden until the pointer moves to another widget. Leaving the window
//!   or the window losing focus hides it.
//! - The tooltip stays where it appeared while the pointer moves within the
//!   widget; changing the widget's text updates it in place.

use crate::{Duration, Instant, Point, Rect, Size, WidgetId};

/// How long the pointer rests on a widget before its tooltip shows.
pub const DELAY: Duration = Duration::from_millis(600);

/// The delay instead of [`DELAY`] just after a tooltip hid.
pub const QUICK_DELAY: Duration = Duration::from_millis(100);

/// How long after a tooltip hides the next shows after [`QUICK_DELAY`].
pub const QUICK_AFTER: Duration = Duration::from_millis(500);

/// The height of the pointer, in logical pixels, which the tooltip goes
/// below so the pointer does not cover it.
const POINTER_SIZE: f32 = 24.0;

/// A tooltip to show: its text, and the rectangle to place it next to, in
/// the window's coordinates (around the pointer).
///
/// Place it below the anchor, or above when there is no room below; see
/// [`place`].
#[derive(Clone, Debug, PartialEq)]
pub struct Tooltip {
    pub text: String,
    pub anchor: Rect,
}

/// Where a tooltip of `size` goes, next to `anchor`, kept within `screen`:
/// below the anchor, starting at its left edge; above when it does not fit
/// below; and slid sideways to stay on the screen. All rectangles are in
/// the same coordinates (the screen's, for a host placing a window).
pub fn place(anchor: Rect, size: Size, screen: Rect) -> Point {
    let mut y = anchor.bottom();
    if y + size.height > screen.bottom() && anchor.y - size.height >= screen.y {
        y = anchor.y - size.height;
    }
    let x = anchor.x.min(screen.right() - size.width).max(screen.x);
    let y = y.min(screen.bottom() - size.height).max(screen.y);
    Point::new(x, y)
}

/// The [`Ui`](crate::Ui)'s tooltip bookkeeping.
#[derive(Debug, Default)]
pub(crate) struct TooltipState {
    /// The widget whose tooltip the pointer is over: the one under it, or
    /// its nearest parent with a tooltip.
    owner: Option<WidgetId>,
    /// The owner's text.
    text: Option<String>,
    /// Where the pointer is, for placing the tooltip when it shows.
    pointer: Point,
    /// When the pending tooltip shows.
    due: Option<Instant>,
    shown: Option<Tooltip>,
    /// Hidden by a press or a key: nothing shows until the pointer moves to
    /// another widget.
    suppressed: bool,
    /// When a tooltip last hid, for the quick delay.
    hidden_at: Option<Instant>,
}

impl TooltipState {
    /// The pointer moved to `pointer`, over the tooltip of `owner` (the
    /// widget and its text), or over none.
    pub(crate) fn pointer_over(
        &mut self,
        owner: Option<(WidgetId, String)>,
        pointer: Point,
        now: Instant,
    ) {
        let id = owner.as_ref().map(|(id, _)| *id);
        if id == self.owner {
            self.pointer = pointer;
            if let Some((_, text)) = owner {
                self.text_changed(text);
            }
            return;
        }
        self.hide(now);
        self.suppressed = false;
        self.pointer = pointer;
        match owner {
            Some((id, text)) => {
                let quick = self
                    .hidden_at
                    .is_some_and(|hidden| now.duration_since(hidden) < QUICK_AFTER);
                self.owner = Some(id);
                self.text = Some(text);
                self.due = Some(now + if quick { QUICK_DELAY } else { DELAY });
            }
            None => {
                self.owner = None;
                self.text = None;
            }
        }
    }

    /// A press, the wheel or a key: hide, and show nothing more until the
    /// pointer moves to another widget.
    pub(crate) fn dismiss(&mut self, now: Instant) {
        self.hide(now);
        self.suppressed = true;
    }

    /// The pointer left the window, or the window lost focus.
    pub(crate) fn reset(&mut self, now: Instant) {
        self.hide(now);
        self.owner = None;
        self.text = None;
        self.suppressed = false;
    }

    /// The tooltip of `owner` changed to `text` (empty: none).
    pub(crate) fn set_text(&mut self, owner: WidgetId, text: &str) {
        if self.owner != Some(owner) {
            return;
        }
        if text.is_empty() {
            self.shown = None;
            self.due = None;
            self.text = None;
        } else {
            self.text_changed(text.to_string());
        }
    }

    fn text_changed(&mut self, text: String) {
        if self.text.as_deref() == Some(text.as_str()) {
            return;
        }
        if let Some(shown) = &mut self.shown {
            shown.text = text.clone();
        }
        self.text = Some(text);
    }

    /// Widgets were removed.
    pub(crate) fn removed(&mut self, removed: &[WidgetId], now: Instant) {
        if self.owner.is_some_and(|owner| removed.contains(&owner)) {
            self.reset(now);
        }
    }

    /// Shows the pending tooltip when it is due. Returns when it is, if it
    /// is still pending.
    pub(crate) fn poll(&mut self, now: Instant, scale: f32) -> Option<Instant> {
        let due = self.due?;
        if self.suppressed {
            self.due = None;
            return None;
        }
        if now < due {
            return Some(due);
        }
        self.due = None;
        if let Some(text) = &self.text {
            let size = POINTER_SIZE * scale;
            self.shown = Some(Tooltip {
                text: text.clone(),
                anchor: Rect::new(self.pointer.x, self.pointer.y, size, size),
            });
        }
        None
    }

    /// The widget whose tooltip the pointer is over.
    pub(crate) fn owner(&self) -> Option<WidgetId> {
        self.owner
    }

    pub(crate) fn shown(&self) -> Option<&Tooltip> {
        self.shown.as_ref()
    }

    fn hide(&mut self, now: Instant) {
        if self.shown.take().is_some() {
            self.hidden_at = Some(now);
        }
        self.due = None;
    }
}
