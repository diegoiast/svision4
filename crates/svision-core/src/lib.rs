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
mod caret;
mod clipboard;
mod color;
pub mod cursor;
mod default_font;
mod event;
pub mod file_browser;
pub mod file_dialog;
mod geometry;
pub mod icons;
pub mod image;
pub mod inspector;
pub mod item_model;
pub mod json;
mod keybindings;
pub mod menu;
mod message_box;
mod painter;
mod scroller;
mod stats;
pub mod table_model;
mod text;
mod theme;
pub mod themes;
pub mod time;
pub mod tooltip;
pub mod tree_model;
mod ui;
mod undo;
mod widget;
mod widgets;

pub use action::{Action, ActionCtx, ActionOwner, CallbackId, Shortcut, StandardAction};
pub use backend::GraphicsBackend;
pub use button_state::{ButtonState, ButtonStateHandler};
pub use caret::{Direction, caret_x, index_at, move_visual, selection_spans};
pub use clipboard::{Clipboard, MemoryClipboard};
pub use color::Color;
pub use cursor::CursorShape;
pub use default_font::{DefaultFace, default_face, set_default_face};
pub use event::{DRAG_THRESHOLD, Event, Key, Modifiers, MouseButton, ShiftSide};
pub use file_browser::{
    DirectoryModel, Entry, FileBrowser, FileBrowserHandle, ViewMode, home_dir, read_directory,
};
pub use file_dialog::FileDialog;
pub use geometry::{Insets, LayoutDirection, Point, Rect, Size};
pub use image::{Image, ImageCodec, ImageCodecs, ImageError, ImageFilter};
pub use item_model::{Item, ItemModel, Selection, StandardItemModel};
pub use keybindings::{
    EditAction, KeyPlatform, TextKeyBindings, WordStop, next_word_boundary, prev_word_start,
};
pub use menu::{MenuItem, MenuKind, Placement, Popup, PopupMenu, PopupSide, Step, Submenu};
pub use message_box::{MessageBox, MessageButtons, MessageIcon, MessageResult};
pub use painter::Painter;
pub use scroller::Scroller;
pub use stats::FrameStatistics;
pub use table_model::{SortOrder, StandardTableModel, TableModel};
pub use text::{
    ApproxTextEngine, FontSpec, TextCluster, TextDirection, TextEngine, TextOrientation,
    TextRasterizer, first_strong_is_rtl,
};
pub use theme::{
    BaseTheme, ButtonSpec, CheckState, CheckboxSpec, ComboArrowMetrics, FrameKind, GridItemState,
    Icon, IconGridMetrics, ImageViewSpec, InputButton, InputButtonKind, MenuBarItemSpec,
    MenuBarMetrics, MenuItemSpec, MenuMetrics, MnemonicDisplay, Palette, ProgressBarSpec,
    RadioButtonSpec, SliderMetrics, SliderSpec, SpinButtonSpec, StatusBarMetrics, StatusBarSpec,
    StatusSectionSpec, TabClose, TabOrientation, TabSpec, TableCellSpec, TableHeaderSpec,
    TableRowSpec, Theme, ToolBarMetrics, TooltipSpec, TreeMetrics, TreeRowSpec, button_label_rect,
    draw_button, draw_check_mark, draw_menu_item_text, draw_status_texts, draw_text_with_mnemonic,
    slider_groove_rect, slider_handle_rect,
};
pub use themes::gnome::GnomeTheme;
pub use themes::macos::MacOSTheme;
pub use themes::material::MaterialTheme;
pub use themes::plasma::PlasmaTheme;
pub use themes::windows11::Windows11Theme;
pub use themes::windows95::Windows95Theme;
pub use themes::{DEFAULT_FONT_SIZE, Style};
pub use time::{Clock, Duration, Instant, ManualClock, SystemClock};
pub use tooltip::Tooltip;
pub use tree_model::{NodeId, StandardTreeModel, TreeModel};
pub use ui::{DialogRequest, IconFinder, TimerId, TypedWidgetHandle, Ui, WidgetHandle, WidgetId};
pub use undo::{UndoCommand, UndoStack};
pub use widget::{
    ArrangeCtx, CursorCtx, EventCtx, MeasureCtx, PaintCtx, SizePolicy, SizePolicy2D, Widget,
    WidgetState, WidgetWrapper,
};
pub use widgets::SortMode;
pub use widgets::{
    Align, AppearEffect, Button, Checkbox, Column, ComboBox, CrossAlign, HBoxLayout, IconGrid,
    ImageView, Input, Label, ListView, MenuBar, Orientation, ProgressBar, PulseEffect, RadioButton,
    RadioButtonGroup, Row, ScrollBar, Slider, Spacer, SpinBox, SpinnerEffect, Stack, StatusBar,
    StatusSection, TAB_HEIGHT, TabBar, TabWidget, TableView, TextAlign, TextEffect, ToolBar,
    ToolButton, ToolSeparator, TreeView, VBoxLayout, ValidationMode, Zoom, checkbox, radiobutton,
};

/// Implements the `Any` escape hatches required by [`Widget`].
///
/// Every widget implementation needs these two methods; this macro keeps that
/// boilerplate out of user code.
#[macro_export]
macro_rules! impl_widget_any {
    () => {
        fn as_any(&self) -> &dyn ::std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn ::std::any::Any {
            self
        }
    };
}

/// Common imports.
pub mod prelude {
    pub use crate::{
        Action, ActionCtx, ActionOwner, Align, AppearEffect, ArrangeCtx, BaseTheme, Button,
        ButtonState, ButtonStateHandler, CallbackId, CheckState, Checkbox, Clipboard, Clock, Color,
        Column, ComboBox, CrossAlign, CursorCtx, CursorShape, DRAG_THRESHOLD, Duration, EditAction,
        Event, EventCtx, FontSpec, FrameKind, GnomeTheme, GraphicsBackend, HBoxLayout, Image,
        ImageCodecs, ImageFilter, ImageView, Input, InputButtonKind, Insets, Instant, Key,
        KeyPlatform, Label, LayoutDirection, ListView, MacOSTheme, ManualClock, MaterialTheme,
        MeasureCtx, MenuBar, MenuItem, MenuKind, Modifiers, MouseButton, Orientation, PaintCtx,
        Painter, Palette, Placement, PlasmaTheme, Point, PopupMenu, PopupSide, ProgressBar,
        PulseEffect, RadioButton, RadioButtonGroup, Rect, Row, ScrollBar, Scroller, Shortcut, Size,
        SizePolicy, SizePolicy2D, Slider, SortOrder, Spacer, SpinBox, SpinnerEffect, Stack,
        StandardAction, StandardTableModel, StatusBar, StatusSection, Step, Style, Submenu,
        TAB_HEIGHT, TabBar, TabOrientation, TabWidget, TableModel, TableView, TextAlign,
        TextEffect, TextEngine, TextKeyBindings, TextOrientation, TextRasterizer, Theme, TimerId,
        ToolBar, ToolButton, ToolSeparator, TreeModel, TreeView, TypedWidgetHandle, Ui,
        UndoCommand, UndoStack, VBoxLayout, ValidationMode, Widget, WidgetHandle, WidgetId,
        WidgetState, WidgetWrapper, Windows11Theme, Windows95Theme, WordStop, Zoom, checkbox,
        impl_widget_any, radiobutton, themes,
    };
}
