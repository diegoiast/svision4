// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Scrolling for widgets whose content is larger than they are (svision3's
//! `ScrollableWidget`).
//!
//! Rust has no base classes: a widget holds a [`Scroller`] and calls it from
//! its own methods.
//!
//! - `arrange`: [`Scroller::set_content_size`] and [`Scroller::arrange`];
//!   then draw the content in [`Scroller::viewport`], moved by
//!   [`Scroller::offset`];
//! - `event`: [`Scroller::event`] first (the scroll bars and the wheel),
//!   then the widget's own handling;
//! - `paint`: the content, clipped to the viewport, then
//!   [`Scroller::paint`] for the bars;
//! - auto-repeat (held arrow buttons): [`Scroller::auto_repeat_tick`].

use crate::{
    Event, Instant, MouseButton, Orientation, Point, Rect, ScrollBar, Size,
    widget::{EventCtx, PaintCtx, Widget},
};

/// How far one notch of the wheel scrolls, by default.
const LINE_STEP: f32 = 40.0;
/// The thickness before the theme's is set, in `arrange`.
const INITIAL_THICKNESS: f32 = 16.0;

/// The scroll position and scroll bars of a widget's content.
pub struct Scroller {
    content: Size,
    offset: Point,
    bounds: Rect,
    viewport: Rect,
    vertical: ScrollBar,
    horizontal: ScrollBar,
    show_vertical: bool,
    show_horizontal: bool,
    /// The bar that took a press, until it is released.
    held: Option<Orientation>,
    /// The bar under the pointer.
    hovered: Option<Orientation>,
    line_step: f32,
    /// The theme's [`scrollbar_thickness`](crate::Theme::scrollbar_thickness):
    /// [`set_scrollbar_thickness`](Self::set_scrollbar_thickness).
    thickness: f32,
}

impl Default for Scroller {
    fn default() -> Self {
        Self::new()
    }
}

impl Scroller {
    pub fn new() -> Self {
        Self {
            content: Size::ZERO,
            offset: Point::ZERO,
            bounds: Rect::ZERO,
            viewport: Rect::ZERO,
            vertical: ScrollBar::vertical(),
            horizontal: ScrollBar::horizontal(),
            show_vertical: false,
            show_horizontal: false,
            held: None,
            hovered: None,
            line_step: LINE_STEP,
            thickness: INITIAL_THICKNESS,
        }
    }

    /// How far one notch of the wheel, or a scroll bar arrow, scrolls.
    pub fn line_step(mut self, step: f32) -> Self {
        self.line_step = step;
        self
    }

    /// Sets [`line_step`](Self::line_step) on a scroller already in use.
    pub fn set_line_step(&mut self, step: f32) {
        self.line_step = step;
    }

    /// How thick the bars are: the theme's
    /// [`scrollbar_thickness`](crate::Theme::scrollbar_thickness), which
    /// the widget passes on before it [`arrange`](Self::arrange)s.
    pub fn set_scrollbar_thickness(&mut self, thickness: f32) {
        self.thickness = thickness;
    }

    pub fn content_size(&self) -> Size {
        self.content
    }

    /// Sets how large the content is; the bars and the offset follow.
    pub fn set_content_size(&mut self, size: Size) {
        self.content = size;
        self.arrange(self.bounds);
    }

    /// Places the bars in `bounds`, the widget's: a bar shows only when the
    /// content does not fit, and one bar can make the other needed.
    pub fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let fits = |content: f32, room: f32| content <= room + 0.5;
        let mut vertical = !fits(self.content.height, bounds.height);
        let horizontal = !fits(
            self.content.width,
            bounds.width - if vertical { self.thickness } else { 0.0 },
        );
        if horizontal && !vertical {
            vertical = !fits(self.content.height, bounds.height - self.thickness);
        }
        self.show_vertical = vertical;
        self.show_horizontal = horizontal;
        self.viewport = Rect::new(
            bounds.x,
            bounds.y,
            (bounds.width - if vertical { self.thickness } else { 0.0 }).max(0.0),
            (bounds.height - if horizontal { self.thickness } else { 0.0 }).max(0.0),
        );
        self.clamp();
    }

    /// Where the content shows: the widget's bounds less the bars.
    pub fn viewport(&self) -> Rect {
        self.viewport
    }

    /// How far the content is scrolled: the content point shown at the
    /// viewport's top left.
    pub fn offset(&self) -> Point {
        self.offset
    }

    /// The largest offset: the content's end at the viewport's end.
    pub fn max_offset(&self) -> Point {
        Point::new(
            (self.content.width - self.viewport.width).max(0.0),
            (self.content.height - self.viewport.height).max(0.0),
        )
    }

    /// Scrolls to `offset`, kept within the content. Returns whether it
    /// moved.
    pub fn scroll_to(&mut self, offset: Point) -> bool {
        let before = self.offset;
        self.offset = offset;
        self.clamp();
        self.offset != before
    }

    pub fn scroll_by(&mut self, dx: f32, dy: f32) -> bool {
        self.scroll_to(Point::new(self.offset.x + dx, self.offset.y + dy))
    }

    /// Scrolls as little as needed to show `rect`, in content coordinates.
    pub fn scroll_into_view(&mut self, rect: Rect) -> bool {
        let axis = |offset: f32, start: f32, length: f32, room: f32| {
            if start + length > offset + room {
                start + length - room
            } else if start < offset {
                start
            } else {
                offset
            }
        };
        self.scroll_to(Point::new(
            axis(self.offset.x, rect.x, rect.width, self.viewport.width),
            axis(self.offset.y, rect.y, rect.height, self.viewport.height),
        ))
    }

    /// The visible bars' rectangles.
    pub fn scrollbar_rects(&self) -> (Option<Rect>, Option<Rect>) {
        let (b, thickness) = (self.bounds, self.thickness);
        let vertical = self
            .show_vertical
            .then(|| Rect::new(b.right() - thickness, b.y, thickness, self.viewport.height));
        let horizontal = self
            .show_horizontal
            .then(|| Rect::new(b.x, b.bottom() - thickness, self.viewport.width, thickness));
        (vertical, horizontal)
    }

    /// Whether `point` is on a scroll bar (or the corner between two).
    pub fn is_over_scrollbar(&self, point: Point) -> bool {
        self.bounds.contains(point) && !self.viewport.contains(point)
    }

    /// Whether a scroll bar holds a press (its thumb is being dragged, or an
    /// arrow is held).
    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    fn bar_rect(&self, orientation: Orientation) -> Option<Rect> {
        let (vertical, horizontal) = self.scrollbar_rects();
        match orientation {
            Orientation::Vertical => vertical,
            Orientation::Horizontal => horizontal,
        }
    }

    fn bar_at(&self, point: Point) -> Option<Orientation> {
        [Orientation::Vertical, Orientation::Horizontal]
            .into_iter()
            .find(|&o| self.bar_rect(o).is_some_and(|rect| rect.contains(point)))
    }

    /// Hands `event` to a bar, as if it were the widget at `rect`.
    fn deliver(&mut self, orientation: Orientation, ctx: &mut EventCtx, event: &Event) -> bool {
        let Some(rect) = self.bar_rect(orientation) else {
            return false;
        };
        let bounds = ctx.bounds;
        ctx.bounds = rect;
        let handled = match orientation {
            Orientation::Vertical => self.vertical.event(ctx, event),
            Orientation::Horizontal => self.horizontal.event(ctx, event),
        };
        ctx.bounds = bounds;
        self.offset = Point::new(self.horizontal.value_ref(), self.vertical.value_ref());
        handled
    }

    /// The scroll bars and the wheel. Returns whether `event` was used: the
    /// widget handles it otherwise. The wheel scrolls (with Shift, sideways)
    /// and is not used when there is nowhere to scroll, so an outer widget
    /// can.
    pub fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        match event {
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } => {
                let Some(bar) = self.bar_at(*position) else {
                    return false;
                };
                self.held = Some(bar);
                self.deliver(bar, ctx, event);
                ctx.invalidate();
                true
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } if self.held.is_some() => {
                if let Some(bar) = self.held.take() {
                    self.deliver(bar, ctx, event);
                }
                ctx.invalidate();
                true
            }
            Event::CursorMoved { position } => {
                if let Some(bar) = self.held {
                    self.deliver(bar, ctx, event);
                    ctx.invalidate();
                    return true;
                }
                // Both bars see the move: the one left behind drops its
                // highlight.
                for bar in [Orientation::Vertical, Orientation::Horizontal] {
                    self.deliver(bar, ctx, event);
                }
                let hovered = self.bar_at(*position);
                if hovered != self.hovered {
                    self.hovered = hovered;
                    ctx.invalidate();
                }
                hovered.is_some()
            }
            Event::MouseWheel {
                position,
                delta_x,
                delta_y,
            } if self.bounds.contains(*position) => {
                let (mut dx, mut dy) = (*delta_x, *delta_y);
                if ctx.modifiers().shift && dx == 0.0 {
                    (dx, dy) = (dy, 0.0);
                }
                let moved = self.scroll_by(-dx * self.line_step, -dy * self.line_step);
                if moved {
                    ctx.invalidate();
                }
                moved
            }
            _ => false,
        }
    }

    /// Repeats a held arrow button. Returns when to call again.
    pub fn auto_repeat_tick(&mut self, ctx: &mut EventCtx, now: Instant) -> Option<Instant> {
        let bar = self.held?;
        let rect = self.bar_rect(bar)?;
        let bounds = ctx.bounds;
        ctx.bounds = rect;
        let next = match bar {
            Orientation::Vertical => self.vertical.auto_repeat_tick(ctx, now),
            Orientation::Horizontal => self.horizontal.auto_repeat_tick(ctx, now),
        };
        ctx.bounds = bounds;
        self.offset = Point::new(self.horizontal.value_ref(), self.vertical.value_ref());
        next
    }

    /// Draws the visible bars.
    pub fn paint(&self, ctx: &mut PaintCtx) {
        let (vertical, horizontal) = self.scrollbar_rects();
        for (bar, rect) in [(&self.vertical, vertical), (&self.horizontal, horizontal)] {
            let Some(rect) = rect else {
                continue;
            };
            let mut bar_ctx = PaintCtx {
                rasterizer: &mut *ctx.rasterizer,
                ui: ctx.ui,
                theme: ctx.theme.clone(),
                bounds: rect,
                state: ctx.state,
            };
            bar.paint(&mut bar_ctx);
        }
    }

    /// Keeps the offset within the content, and the bars in step.
    fn clamp(&mut self) {
        let max = self.max_offset();
        self.offset = Point::new(
            self.offset.x.clamp(0.0, max.x),
            self.offset.y.clamp(0.0, max.y),
        );
        for (bar, value, max, page) in [
            (
                &mut self.vertical,
                self.offset.y,
                max.y,
                self.viewport.height,
            ),
            (
                &mut self.horizontal,
                self.offset.x,
                max.x,
                self.viewport.width,
            ),
        ] {
            bar.set_range(0.0, max);
            bar.set_value(value);
            bar.set_step_small(self.line_step);
            bar.set_step_page(page.max(self.line_step));
        }
    }
}
