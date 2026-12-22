// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Export to JSON: a window's widgets written as a JSON document
//! ([`Ui::to_json`]), and read back into a window ([`Ui::load_json`]).
//!
//! The document:
//!
//! ```json
//! {
//!     "format": "svision4-ui",
//!     "version": 1,
//!     "size": { "width": 1000.0, "height": 700.0 },
//!     "root": {
//!         "type": "Column",
//!         "rect": [0.0, 0.0, 1000.0, 700.0],
//!         "visible": true,
//!         "enabled": true,
//!         "spacing": 0.0,
//!         "children": [
//!             { "type": "Button", "rect": [8.0, 8.0, 80.0, 32.0], "visible": true,
//!               "enabled": true, "text": "&Open" }
//!         ]
//!     }
//! }
//! ```
//!
//! Each widget is an object:
//! - `type`: what [`Widget::json_type`] says, its type's name;
//! - what the window keeps for it: `rect` (its bounds, `[x, y, width,
//!   height]`, for reading only: a loaded window lays itself out),
//!   `visible`, `enabled`, `focused` (only when it has the focus) and
//!   `tooltip` (only when it has one);
//! - its own properties, given by [`Widget::to_json`]: a button's text,
//!   a slider's range and value;
//! - `children`: the widgets in it, in order; a tab widget's are its pages.
//!
//! Code is not saved: callbacks, validators, a list's custom drawing. An
//! action keeps its id, title, tooltip, shortcuts and state; loaded, it
//! calls what [`WidgetLoader::on_trigger`] gave, if anything. Images are
//! not saved either.
//!
//! A program can save more (a `"title"` for the window, say): the reader
//! skips what it does not know.
//!
//! [`WidgetLoader`] makes the widgets: it knows the built-in ones, and a
//! program adds its own ([`WidgetLoader::register`]). A type it does not
//! know is shown as a placeholder holding the widget's children, with a
//! warning ([`WidgetLoader::warnings`]).

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    fmt,
    rc::Rc,
};

pub use serde_json::{self, Map, Value};

use crate::{
    Action, ActionCtx, Align, CheckState, Color, Column, CursorShape, ImageCodecs, ImageFilter,
    Insets, Label, MenuItem, MenuKind, Orientation, PopupMenu, Rect, Shortcut, Size, SizePolicy,
    SizePolicy2D, TabOrientation, TextAlign, Ui, ValidationMode, WidgetHandle, WidgetId,
    keybindings::EditAction, keybindings::KeyPlatform, widget::Widget,
};

/// A JSON object: a widget, as [`Widget::to_json`] gives it and a
/// [`WidgetLoader`] factory reads it.
pub type JsonObject = Map<String, Value>;

/// The document's `"format"`.
pub const FORMAT: &str = "svision4-ui";

/// The document's `"version"`: a reader takes this one and older.
pub const VERSION: u64 = 1;

/// Why a document could not be loaded at all. Smaller problems (a widget
/// of a type no one registered, a value of the wrong kind) are
/// [`WidgetLoader::warnings`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// The document is not a JSON object.
    NotAnObject,
    /// Its `"format"` is not [`FORMAT`].
    WrongFormat(String),
    /// Its `"version"` is newer than [`VERSION`].
    NewerVersion(u64),
    /// It has no `"root"` widget.
    NoRoot,
    /// The root is not a widget: not an object, or without a `"type"`.
    BadRoot,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnObject => f.write_str("the document is not a JSON object"),
            Self::WrongFormat(format) => {
                write!(f, "the document's format is {format:?}, not {FORMAT:?}")
            }
            Self::NewerVersion(version) => {
                write!(
                    f,
                    "the document is version {version}; this reads {VERSION} and older"
                )
            }
            Self::NoRoot => f.write_str("the document has no \"root\" widget"),
            Self::BadRoot => f.write_str("the document's \"root\" is not a widget"),
        }
    }
}

impl std::error::Error for LoadError {}

/// Reading a widget's properties, for [`WidgetLoader`] factories: each
/// gives `None` when the key is missing or its value is of another kind.
pub trait JsonRead {
    fn get_str(&self, key: &str) -> Option<&str>;
    fn get_bool(&self, key: &str) -> Option<bool>;
    fn get_f32(&self, key: &str) -> Option<f32>;
    fn get_i64(&self, key: &str) -> Option<i64>;
    fn get_usize(&self, key: &str) -> Option<usize>;
    /// An array of strings; other values in it are skipped.
    fn get_strings(&self, key: &str) -> Option<Vec<String>>;
    fn get_object(&self, key: &str) -> Option<&JsonObject>;
    fn get_array(&self, key: &str) -> Option<&Vec<Value>>;
    /// A color, as [`color_to_json`] writes it.
    fn get_color(&self, key: &str) -> Option<Color>;
    /// Insets, as [`insets_to_json`] writes them.
    fn get_insets(&self, key: &str) -> Option<Insets>;
    /// An enum, by the name [`JsonName`] gives it.
    fn get_name<T: JsonName>(&self, key: &str) -> Option<T>;
}

impl JsonRead for JsonObject {
    fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key)?.as_str()
    }

    fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key)?.as_bool()
    }

    fn get_f32(&self, key: &str) -> Option<f32> {
        self.get(key)?.as_f64().map(|value| value as f32)
    }

    fn get_i64(&self, key: &str) -> Option<i64> {
        self.get(key)?.as_i64()
    }

    fn get_usize(&self, key: &str) -> Option<usize> {
        self.get(key)?
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
    }

    fn get_strings(&self, key: &str) -> Option<Vec<String>> {
        let items = self.get_array(key)?;
        Some(
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect(),
        )
    }

    fn get_object(&self, key: &str) -> Option<&JsonObject> {
        self.get(key)?.as_object()
    }

    fn get_array(&self, key: &str) -> Option<&Vec<Value>> {
        self.get(key)?.as_array()
    }

    fn get_color(&self, key: &str) -> Option<Color> {
        parse_color(self.get_str(key)?)
    }

    fn get_insets(&self, key: &str) -> Option<Insets> {
        let insets = self.get_object(key)?;
        let side = |name: &str| insets.get_f32(name).unwrap_or(0.0);
        Some(Insets {
            left: side("left"),
            top: side("top"),
            right: side("right"),
            bottom: side("bottom"),
        })
    }

    fn get_name<T: JsonName>(&self, key: &str) -> Option<T> {
        T::from_json_name(self.get_str(key)?)
    }
}

/// A number as written in the program: `0.2`, not the `0.20000000298`
/// that widening it to a double gives.
pub fn f32_to_json(value: f32) -> Value {
    let shortest: f64 = value.to_string().parse().unwrap_or(f64::from(value));
    Value::from(shortest)
}

/// A color as `"#rrggbb"`, or `"#rrggbbaa"` when it is not opaque.
pub fn color_to_json(color: Color) -> Value {
    let Color { r, g, b, a } = color;
    if a == 255 {
        Value::from(format!("#{r:02x}{g:02x}{b:02x}"))
    } else {
        Value::from(format!("#{r:02x}{g:02x}{b:02x}{a:02x}"))
    }
}

/// Reads `"#rrggbb"` or `"#rrggbbaa"`.
pub fn parse_color(text: &str) -> Option<Color> {
    let hex = text.strip_prefix('#')?;
    if !matches!(hex.len(), 6 | 8) || !hex.is_ascii() {
        return None;
    }
    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    let alpha = if hex.len() == 8 { byte(6)? } else { 255 };
    Some(Color::rgba(byte(0)?, byte(2)?, byte(4)?, alpha))
}

/// Insets as `{"left", "top", "right", "bottom"}`.
pub fn insets_to_json(insets: Insets) -> Value {
    let mut json = JsonObject::new();
    json.insert("left".into(), f32_to_json(insets.left));
    json.insert("top".into(), f32_to_json(insets.top));
    json.insert("right".into(), f32_to_json(insets.right));
    json.insert("bottom".into(), f32_to_json(insets.bottom));
    Value::Object(json)
}

/// A rect as `[x, y, width, height]`.
pub fn rect_to_json(rect: Rect) -> Value {
    Value::from(
        [rect.x, rect.y, rect.width, rect.height]
            .map(f32_to_json)
            .to_vec(),
    )
}

/// A size policy as `{"horizontal", "vertical"}`, by [`JsonName`].
pub fn size_policy_to_json(policy: SizePolicy2D) -> Value {
    let mut json = JsonObject::new();
    json.insert("horizontal".into(), policy.horizontal.json_name().into());
    json.insert("vertical".into(), policy.vertical.json_name().into());
    Value::Object(json)
}

/// The `"size_policy"` of a widget, as [`size_policy_to_json`] writes it;
/// a side it does not name is [`SizePolicy::Preferred`].
pub fn size_policy_from_json(json: &JsonObject) -> Option<SizePolicy2D> {
    let policy = json.get_object("size_policy")?;
    let side = |name: &str| policy.get_name(name).unwrap_or_default();
    Some(SizePolicy2D::new(side("horizontal"), side("vertical")))
}

/// A tab's title: the tab is `{"title", ...}`, or its title alone.
pub(crate) fn tab_title_from_json(tab: &Value) -> String {
    let title = match tab {
        Value::String(title) => Some(title.as_str()),
        tab => tab.get("title").and_then(Value::as_str),
    };
    title.unwrap_or_default().to_string()
}

/// An enum written by name: `"center"`, `"west-vertical"`.
pub trait JsonName: Sized {
    fn json_name(self) -> &'static str;
    fn from_json_name(name: &str) -> Option<Self>;
}

macro_rules! json_names {
    ($type:ty { $($variant:ident => $name:literal),* $(,)? }) => {
        impl JsonName for $type {
            fn json_name(self) -> &'static str {
                match self {
                    $(<$type>::$variant => $name,)*
                }
            }

            fn from_json_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(<$type>::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

json_names!(CursorShape {
    Default => "default",
    Pointer => "pointer",
    Text => "text",
    Crosshair => "crosshair",
    Move => "move",
    Grab => "grab",
    Grabbing => "grabbing",
    NotAllowed => "not-allowed",
    Wait => "wait",
    Progress => "progress",
    Help => "help",
    EwResize => "ew-resize",
    NsResize => "ns-resize",
    NwseResize => "nwse-resize",
    NeswResize => "nesw-resize",
    ColResize => "col-resize",
    RowResize => "row-resize",
    ZoomIn => "zoom-in",
    ZoomOut => "zoom-out",
});

json_names!(EditAction {
    MoveLeft => "move-left",
    MoveRight => "move-right",
    MoveWordLeft => "move-word-left",
    MoveWordRight => "move-word-right",
    MoveLineStart => "move-line-start",
    MoveLineEnd => "move-line-end",
    DeleteBackward => "delete-backward",
    DeleteForward => "delete-forward",
    DeleteWordBackward => "delete-word-backward",
    DeleteWordForward => "delete-word-forward",
    DeleteToLineStart => "delete-to-line-start",
    DeleteToLineEnd => "delete-to-line-end",
    SelectAll => "select-all",
    Undo => "undo",
    Redo => "redo",
});

json_names!(Align {
    Start => "start",
    Center => "center",
    End => "end",
    Stretch => "stretch",
});

json_names!(TextAlign {
    Left => "left",
    Center => "center",
    Right => "right",
    Start => "start",
    End => "end",
});

json_names!(Orientation {
    Horizontal => "horizontal",
    Vertical => "vertical",
});

json_names!(TabOrientation {
    North => "north",
    South => "south",
    West => "west",
    East => "east",
    WestVertical => "west-vertical",
    EastVertical => "east-vertical",
});

json_names!(CheckState {
    Unchecked => "unchecked",
    Checked => "checked",
    PartiallyChecked => "partially-checked",
});

json_names!(ImageFilter {
    Smooth => "smooth",
    Pixelated => "pixelated",
});

json_names!(SizePolicy {
    Fixed => "fixed",
    Minimum => "minimum",
    Maximum => "maximum",
    Preferred => "preferred",
    Expanding => "expanding",
    MinimumExpanding => "minimum-expanding",
    Ignored => "ignored",
});

json_names!(ValidationMode {
    None => "none",
    Block => "block",
    Notify => "notify",
});

/// An action: `{"id", "title"}`, then what differs from a new action's
/// state: `tooltip`, `shortcuts` (as `"Ctrl+S"`, on every platform),
/// `enabled`, `checkable`, `checked`, `visible`.
pub fn action_to_json(action: &Action) -> Value {
    let mut json = JsonObject::new();
    json.insert("id".into(), action.id().into());
    json.insert("title".into(), action.title().into());
    if let Some(tooltip) = action.tooltip_text() {
        json.insert("tooltip".into(), tooltip.into());
    }
    if let Some(icon) = action.icon_name() {
        json.insert("icon".into(), icon.into());
    }
    let shortcuts: Vec<String> = action
        .shortcut_list()
        .iter()
        // Not the Mac's symbols: Shortcut::parse reads these.
        .map(|shortcut| shortcut.text(KeyPlatform::Linux))
        .collect();
    if !shortcuts.is_empty() {
        json.insert("shortcuts".into(), shortcuts.into());
    }
    if !action.is_enabled() {
        json.insert("enabled".into(), false.into());
    }
    if action.is_checkable() {
        json.insert("checkable".into(), true.into());
        json.insert("checked".into(), action.is_checked().into());
    }
    if !action.is_visible() {
        json.insert("visible".into(), false.into());
    }
    Value::Object(json)
}

/// A menu's items: an action each ([`action_to_json`]), `{"separator":
/// true}` for a line between them, and `{"title": …, "menu": [ … ]}` for a
/// submenu.
pub fn menu_to_json(menu: &PopupMenu) -> Value {
    let items = Value::from(menu_items_to_json(menu));
    let list = menu.menu_kind() == MenuKind::List;
    let width = menu.minimum_width();
    if !list && width == 0.0 {
        return items;
    }
    // The menu's own settings need the object form.
    let mut json = JsonObject::new();
    json.insert("items".into(), items);
    if list {
        json.insert("kind".into(), "list".into());
    }
    if width != 0.0 {
        json.insert("min_width".into(), f32_to_json(width));
    }
    Value::Object(json)
}

/// A menu's items, as [`menu_to_json`] writes them in a list.
fn menu_items_to_json(menu: &PopupMenu) -> Vec<Value> {
    menu.items()
        .iter()
        .map(|item| match item {
            MenuItem::Action(action) => action_to_json(action),
            MenuItem::Separator => {
                let mut json = JsonObject::new();
                json.insert("separator".into(), true.into());
                Value::Object(json)
            }
            MenuItem::Submenu(submenu) => {
                let mut json = JsonObject::new();
                json.insert("title".into(), submenu.title().into());
                json.insert("menu".into(), menu_to_json(submenu.menu()));
                Value::Object(json)
            }
        })
        .collect()
}

/// What [`WidgetLoader::on_trigger`] calls: the action's id, its context.
type TriggerCallback = Rc<dyn Fn(&str, &ActionCtx)>;

/// Makes a widget from its JSON object; see [`WidgetLoader::register`].
pub type WidgetFactory = Rc<dyn Fn(&JsonObject, &WidgetLoader) -> Box<dyn Widget>>;

/// Makes widgets from JSON: the built-in ones, and those the program
/// registers. See [the module](self).
///
/// ```
/// use svision_core::{json::WidgetLoader, prelude::*};
///
/// let ui = Ui::new();
/// let column = ui.set_root(Column::new());
/// ui.add_child(&column, Button::new("&Open"));
/// let document = ui.to_json();
///
/// let copy = Ui::new();
/// let loader = WidgetLoader::new();
/// copy.load_json(&document, &loader).unwrap();
/// let root = copy.root().unwrap();
/// assert_eq!(root.children().len(), 1);
/// assert!(loader.warnings().is_empty());
/// ```
pub struct WidgetLoader {
    factories: HashMap<String, WidgetFactory>,
    on_trigger: Option<TriggerCallback>,
    warnings: RefCell<Vec<String>>,
    focus: Cell<Option<WidgetId>>,
    /// The image codecs of the window being loaded, to read its images.
    codecs: RefCell<Option<Rc<ImageCodecs>>>,
}

impl WidgetLoader {
    /// A loader that knows the built-in widgets.
    pub fn new() -> Self {
        let mut loader = Self {
            factories: HashMap::new(),
            on_trigger: None,
            warnings: RefCell::default(),
            focus: Cell::new(None),
            codecs: RefCell::default(),
        };
        crate::widgets::register_json(&mut loader);
        loader
    }

    /// Makes widgets of type `name` (as [`Widget::json_type`] gives it) with
    /// `factory`, in place of the one before, if any. The factory reads the
    /// widget's own properties; the loader adds its children, and sets what
    /// the window keeps (visible, enabled, tooltip, focus).
    pub fn register<W: Widget>(
        &mut self,
        name: &str,
        factory: impl Fn(&JsonObject, &WidgetLoader) -> W + 'static,
    ) {
        let factory: WidgetFactory = Rc::new(move |json, loader| Box::new(factory(json, loader)));
        self.factories.insert(name.to_string(), factory);
    }

    /// Whether it makes widgets of type `name`.
    pub fn knows(&self, name: &str) -> bool {
        self.factories.contains_key(name)
    }

    /// Calls `callback` with the action's id when any action it makes is
    /// triggered: a loaded window has no code of its own. A viewer logs
    /// them, say.
    pub fn on_trigger(mut self, callback: impl Fn(&str, &ActionCtx) + 'static) -> Self {
        self.on_trigger = Some(Rc::new(callback));
        self
    }

    /// Notes a problem in the document, for [`warnings`](Self::warnings).
    pub fn warn(&self, message: impl Into<String>) {
        self.warnings.borrow_mut().push(message.into());
    }

    /// The image codecs of the window being loaded, for a widget that reads
    /// an image file.
    pub(crate) fn image_codecs(&self) -> Option<Rc<ImageCodecs>> {
        self.codecs.borrow().clone()
    }

    /// The problems met so far: widgets of unknown types, values that could
    /// not be read.
    pub fn warnings(&self) -> Vec<String> {
        self.warnings.borrow().clone()
    }

    /// An action, as [`action_to_json`] writes it; `None`, with a warning,
    /// if it has no id.
    pub fn action(&self, json: &Value) -> Option<Action> {
        let Some(object) = json.as_object() else {
            self.warn(format!("an action is not an object: {json}"));
            return None;
        };
        let Some(id) = object.get_str("id") else {
            self.warn(format!("an action has no id: {json}"));
            return None;
        };
        let title = object.get_str("title").unwrap_or(id);
        let mut action = Action::new(title, id);
        if let Some(tooltip) = object.get_str("tooltip") {
            action = action.tooltip(tooltip);
        }
        if let Some(icon) = object.get_str("icon") {
            action = action.icon(icon);
        }
        let mut shortcuts = Vec::new();
        for text in object.get_strings("shortcuts").unwrap_or_default() {
            match Shortcut::parse(&text) {
                Some(shortcut) => shortcuts.push(shortcut),
                None => self.warn(format!("action {id}: cannot read shortcut {text:?}")),
            }
        }
        action = action.shortcuts(shortcuts);
        if let Some(enabled) = object.get_bool("enabled") {
            action = action.enabled(enabled);
        }
        if object.get_bool("checkable") == Some(true) {
            action = action.checkable();
            action = action.checked(object.get_bool("checked").unwrap_or(false));
        }
        if let Some(visible) = object.get_bool("visible") {
            action = action.visible(visible);
        }
        if let Some(callback) = &self.on_trigger {
            let callback = callback.clone();
            let id = id.to_string();
            action = action.on_trigger(move |ctx| callback(&id, ctx));
        }
        Some(action)
    }

    /// A menu, as [`menu_to_json`] writes it.
    pub fn menu(&self, json: &Value) -> PopupMenu {
        // A list of items, or the object form (see menu_to_json).
        let (items, kind, width) = match json.as_object() {
            Some(object) => (
                object.get("items"),
                object.get_str("kind"),
                object.get_f32("min_width"),
            ),
            None => (Some(json), None, None),
        };
        let mut menu = PopupMenu::new();
        for item in items
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            let separator = item.get("separator").and_then(Value::as_bool);
            let title = item.get("title").and_then(Value::as_str);
            if separator == Some(true) {
                menu = menu.separator();
            } else if let (Some(title), Some(sub)) = (title, item.get("menu")) {
                menu = menu.submenu(title, self.menu(sub));
            } else if let Some(action) = self.action(item) {
                menu = menu.action(action);
            }
        }
        if kind == Some("list") {
            menu = menu.kind(MenuKind::List);
        }
        if let Some(width) = width {
            menu = menu.min_width(width);
        }
        menu
    }

    /// Fills `ui` from `document`: its root, and all in it. Returns the
    /// root. What was in `ui` goes.
    pub fn load(&self, ui: &Ui, document: &Value) -> Result<WidgetHandle, LoadError> {
        *self.codecs.borrow_mut() = Some(ui.image_codecs());
        let document = document.as_object().ok_or(LoadError::NotAnObject)?;
        if let Some(format) = document.get("format")
            && format.as_str() != Some(FORMAT)
        {
            return Err(LoadError::WrongFormat(format.to_string()));
        }
        if let Some(version) = document.get("version").and_then(Value::as_u64)
            && version > VERSION
        {
            return Err(LoadError::NewerVersion(version));
        }
        let root = document.get_object("root").ok_or(LoadError::NoRoot)?;
        if root.get_str("type").is_none() {
            return Err(LoadError::BadRoot);
        }
        self.focus.set(None);
        let handle = self.load_widget(ui, None, root);
        if let Some(focus) = self.focus.take() {
            ui.set_focus(Some(focus));
        }
        Ok(handle)
    }

    /// Makes the widget, puts it under `parent` (the root if `None`), sets
    /// what the window keeps for it and loads its children.
    fn load_widget(
        &self,
        ui: &Ui,
        parent: Option<&WidgetHandle>,
        json: &JsonObject,
    ) -> WidgetHandle {
        let name = json.get_str("type").unwrap_or_default();
        let widget = match self.factories.get(name) {
            Some(factory) => factory(json, self),
            None => {
                self.warn(format!(
                    "no widget of type {name:?}: a placeholder shows it"
                ));
                Box::new(Column::new().background(Color::rgb(255, 165, 0)))
            }
        };
        let handle = match parent {
            Some(parent) => ui.add_child_boxed(parent, widget),
            None => ui.set_root_boxed(widget),
        };
        if !self.factories.contains_key(name) {
            ui.add_child(&handle, Label::new(format!("[unknown widget: {name}]")));
        }
        if json.get_bool("visible") == Some(false) {
            handle.set_visible(false);
        }
        if json.get_bool("enabled") == Some(false) {
            handle.set_enabled(false);
        }
        if let Some(tooltip) = json.get_str("tooltip") {
            handle.set_tooltip(tooltip);
        }
        if let Some(items) = json.get_array("actions") {
            for item in items {
                if let Some(action) = self.action(item) {
                    handle.add_action(action);
                }
            }
        }
        if let Some(name) = json.get_str("cursor") {
            match CursorShape::from_json_name(name) {
                Some(shape) => handle.set_cursor_shape(Some(shape)),
                None => self.warn(format!("unknown cursor {name:?}")),
            }
        }
        if let Some(menu) = json.get("context_menu") {
            handle.set_context_menu(self.menu(menu));
        }
        if json.get_bool("focused") == Some(true) {
            self.focus.set(Some(handle.id()));
        }
        for child in json
            .get_array("children")
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            match child.as_object() {
                Some(child) if child.get_str("type").is_some() => {
                    self.load_widget(ui, Some(&handle), child);
                }
                _ => self.warn(format!("a child of a {name} is not a widget: {child}")),
            }
        }
        handle
    }
}

impl Default for WidgetLoader {
    fn default() -> Self {
        Self::new()
    }
}

/// A widget and all in it, as a JSON object; see [the module](self).
fn widget_to_json(handle: &WidgetHandle) -> JsonObject {
    let mut json = JsonObject::new();
    let name = handle.with(|widget| widget.json_type()).unwrap_or("Widget");
    json.insert("type".into(), name.into());
    json.insert("rect".into(), rect_to_json(handle.bounds()));
    json.insert("visible".into(), handle.is_visible().into());
    json.insert("enabled".into(), handle.is_enabled().into());
    if handle.is_focused() {
        json.insert("focused".into(), true.into());
    }
    if let Some(tooltip) = handle.tooltip() {
        json.insert("tooltip".into(), tooltip.into());
    }
    if let Some(own) = handle.with(|widget| widget.to_json()) {
        json.extend(own);
    }
    // What the program added to the widget, not what it has of its own.
    let added = handle.added_actions();
    if !added.is_empty() {
        json.insert(
            "actions".into(),
            Value::from(added.iter().map(action_to_json).collect::<Vec<Value>>()),
        );
    }
    if let Some(shape) = handle.node_cursor() {
        json.insert("cursor".into(), shape.json_name().into());
    }
    if let Some(menu) = handle.context_menu() {
        json.insert("context_menu".into(), menu_to_json(&menu));
    }
    let children: Vec<Value> = handle
        .children()
        .iter()
        .map(|child| Value::Object(widget_to_json(child)))
        .collect();
    if !children.is_empty() {
        json.insert("children".into(), children.into());
    }
    json
}

impl Ui {
    /// The window's widgets as a JSON document, to save and load later
    /// ([`load_json`](Self::load_json)): its size and its root, with all in
    /// it. See [`crate::json`].
    pub fn to_json(&self) -> Value {
        let mut json = JsonObject::new();
        json.insert("format".into(), FORMAT.into());
        json.insert("version".into(), VERSION.into());
        let Size { width, height } = self.size();
        let mut size = JsonObject::new();
        size.insert("width".into(), f32_to_json(width));
        size.insert("height".into(), f32_to_json(height));
        json.insert("size".into(), Value::Object(size));
        if let Some(root) = self.root() {
            json.insert("root".into(), Value::Object(widget_to_json(&root)));
        }
        Value::Object(json)
    }

    /// Fills the window from a document [`to_json`](Self::to_json) wrote,
    /// making the widgets with `loader`; what was in it goes. Does not
    /// resize it: the host does, from the document's `"size"` if it wants.
    pub fn load_json(
        &self,
        document: &Value,
        loader: &WidgetLoader,
    ) -> Result<WidgetHandle, LoadError> {
        loader.load(self, document)
    }
}

impl WidgetHandle {
    /// The widget and all in it as a JSON object, as in
    /// [`Ui::to_json`]'s `"root"`.
    pub fn to_json(&self) -> Value {
        Value::Object(widget_to_json(self))
    }
}
