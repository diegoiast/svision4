// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com
// SPDX-License-Identifier: MIT

//! `svision-core` is a retained-mode GUI framework.
//!
//! The crate is deliberately platform and rasterizer agnostic:
//!
//! * [`Widget`] is the retained object model. Widgets live in a tree owned by [`Ui`].
//! * [`WidgetHandle`] is a cheap, cloneable reference to a widget (the Qt-style part).
//! * [`Painter`] is the pluggable drawing interface for primitives.
//! * [`TextRasterizer`] rasterizes text on top of a [`Painter`].
//! * [`GraphicsBackend`] is the pluggable presentation interface (softbuffer, GDI+, OpenGL, ...).
//!
//! A host crate (`svision-winit`) drives the event loop and feeds events into [`Ui`].
//!
//! ```no_run
//! use svision_core::prelude::*;
//!
//! let ui = Ui::new();
//! let root = ui.set_root(Column::new().padding(24.0).spacing(12.0));
//! let label = ui.add_child(&root, Label::new("0"));
//! let button = ui.add_child(
//!     &root,
//!     Button::new("Increment").on_click(move |_ctx| {
//!         label.edit(|label: &mut Label| label.set_text("1"));
//!     }),
//! );
//! ```

pub mod action;
mod backend;
mod button_state;
mod clipboard;
mod color;
pub mod cursor;
mod event;
mod geometry;
pub mod image;
pub mod inspector;
pub mod json;
pub mod menu;
mod keybindings;
mod painter;
mod scroller;
mod stats;
mod text;
mod theme;
pub mod themes;
pub mod time;
pub mod tooltip;
mod ui;
mod undo;
mod widget;
mod widgets;

pub use backend::GraphicsBackend;
pub use button_state::{ButtonState, ButtonStateHandler};
pub use color::Color;
pub use action::{Action, ActionCtx, ActionOwner, CallbackId, Shortcut, StandardAction};
pub use event::{Event, Key, Modifiers, MouseButton, DRAG_THRESHOLD};
pub use geometry::{Insets, Point, Rect, Size};
pub use image::{Image, ImageCodec, ImageCodecs, ImageError, ImageFilter};
pub use painter::Painter;
pub use scroller::Scroller;
pub use stats::FrameStatistics;
pub use text::{ApproxTextEngine, FontSpec, TextEngine, TextOrientation, TextRasterizer};
pub use clipboard::{Clipboard, MemoryClipboard};
pub use cursor::CursorShape;
pub use time::{Clock, Duration, Instant, ManualClock, SystemClock};
pub use tooltip::Tooltip;
pub use menu::{PopupMenu, MenuItem, MenuKind, Popup};
pub use undo::{UndoCommand, UndoStack};
pub use keybindings::{
    next_word_boundary, prev_word_start, EditAction, KeyPlatform, TextKeyBindings, WordStop,
};
pub use theme::{
    draw_status_texts, slider_groove_rect, slider_handle_rect, BaseTheme, ButtonSpec, CheckState, CheckboxSpec, FrameKind,
    ImageViewSpec, InputButton, InputButtonKind, Palette, ProgressBarSpec, RadioButtonSpec, SliderMetrics,
    SliderSpec, SpinButtonSpec, StatusBarMetrics, StatusBarSpec, StatusSectionSpec, TabClose, TabOrientation, TabSpec, Theme, TooltipSpec, MenuItemSpec,
    MnemonicDisplay, MenuMetrics, ToolBarMetrics, draw_button, draw_check_mark, draw_menu_item_text,
    draw_text_with_mnemonic, button_label_rect,
};
pub use themes::gnome::GnomeTheme;
pub use themes::macos::MacOSTheme;
pub use themes::material::MaterialTheme;
pub use themes::plasma::PlasmaTheme;
pub use themes::windows11::Windows11Theme;
pub use themes::windows95::Windows95Theme;
pub use themes::Style;
pub use ui::{TimerId, TypedWidgetHandle, Ui, WidgetHandle, WidgetId};
pub use widget::{
    ArrangeCtx, CursorCtx, EventCtx, MeasureCtx, PaintCtx, SizePolicy, SizePolicy2D, Widget,
    WidgetState, WidgetWrapper,
};
pub use widgets::{
    checkbox, radiobutton, Align, AppearEffect, Button, Checkbox, Column, ComboBox, CrossAlign, HBoxLayout,
    ImageView, Input, Label, ListView, Orientation, ProgressBar, RadioButton, RadioButtonGroup, Row,
    PulseEffect, ScrollBar, Slider, Spacer, SpinBox, SpinnerEffect, StatusBar, StatusSection,
    Stack, TabBar, TabWidget, TextAlign, TextEffect, ToolBar, ToolButton, ToolSeparator,
    ValidationMode, VBoxLayout, Zoom, TAB_HEIGHT,
};

/// Implements the `Any` escape hatches required by [`Widget`].
///
/// Every widget implementation needs these two methods; this macro keeps that
/// boilerplate out of user code.
#[macro_export]
macro_rules! impl_widget_any {
    () => {
        fn as_any(&self) -> &dyn::std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn::std::any::Any {
            self
        }
    };
}

/// Common imports.
pub mod prelude {
    pub use crate::{
        checkbox, impl_widget_any, radiobutton, themes, Align, ArrangeCtx, BaseTheme, Button,
        ButtonState, ButtonStateHandler, CheckState, Checkbox, Color, Column, ComboBox, CrossAlign,
        Event, EventCtx, FontSpec, FrameKind, GnomeTheme, GraphicsBackend, Clipboard, HBoxLayout, Input, InputButtonKind, ValidationMode, EditAction,
        KeyPlatform, TextKeyBindings, UndoCommand, UndoStack, WordStop,
        Insets, Key, Label, ListView, MacOSTheme, MaterialTheme, MeasureCtx, Modifiers,
        MouseButton, Orientation, PaintCtx, Painter, Palette, PlasmaTheme, Point, ProgressBar, RadioButton,
        RadioButtonGroup, Rect, Row, ScrollBar, Size, Slider, SizePolicy, SizePolicy2D, Spacer, SpinBox, Stack, StatusBar, StatusSection, TextEffect, AppearEffect, SpinnerEffect, PulseEffect,
        Style, TabBar, TabOrientation, TabWidget, TextAlign, TextEngine, TextOrientation,
        TextRasterizer, Theme, TimerId, Clock, Duration, Instant, ManualClock, Image, ImageCodecs, ImageFilter, CursorShape, Scroller, ImageView, Zoom, CursorCtx, TypedWidgetHandle, Ui, VBoxLayout, Widget, WidgetHandle,
        WidgetId,
        WidgetState, WidgetWrapper, Windows11Theme, Windows95Theme, DRAG_THRESHOLD, TAB_HEIGHT,
        Action, ActionCtx, ActionOwner, CallbackId, Shortcut, StandardAction, PopupMenu, MenuItem, MenuKind,
        ToolBar, ToolButton, ToolSeparator,
    };
}
