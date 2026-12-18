// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The mouse cursor's shape.
//!
//! The [`Ui`](crate::Ui) works out the shape for the widget under the
//! pointer ([`Ui::cursor_shape`](crate::Ui::cursor_shape)) and the host shows
//! it:
//!
//! 1. a shape the program set on the widget
//!    ([`WidgetHandle::set_cursor_shape`](crate::WidgetHandle::set_cursor_shape));
//! 2. else the widget's own
//!    ([`Widget::cursor_shape`](crate::Widget::cursor_shape)): an
//!    I-beam over a text field's text, for instance;
//! 3. else the same for its parent, and so on up: a shape set on a
//!    container applies to everything in it that has none of its own;
//! 4. else [`CursorShape::Default`].
//!
//! While a button is held, the widget that took the press decides, even
//! with the pointer outside it: selecting text keeps the I-beam.

/// A cursor shape, named as in CSS (and as winit and most platforms have
/// them).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorShape {
    /// The platform's arrow.
    #[default]
    Default,
    /// A pointing hand: a link.
    Pointer,
    /// An I-beam: text that can be selected or edited.
    Text,
    Crosshair,
    /// Something to be moved.
    Move,
    /// Something that can be grabbed and dragged (an open hand).
    Grab,
    /// Something being dragged (a closed hand).
    Grabbing,
    /// The action is not allowed here.
    NotAllowed,
    /// Busy: the program cannot be used.
    Wait,
    /// Busy in the background: the program can still be used.
    Progress,
    Help,
    /// Resizing left and right.
    EwResize,
    /// Resizing up and down.
    NsResize,
    /// Resizing diagonally, top left to bottom right.
    NwseResize,
    /// Resizing diagonally, top right to bottom left.
    NeswResize,
    /// Resizing a column.
    ColResize,
    /// Resizing a row.
    RowResize,
    ZoomIn,
    ZoomOut,
}
