// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use std::{cell::RefCell, collections::HashMap, fmt, marker::PhantomData, path::PathBuf, rc::Rc};

use crate::{
    CursorShape, Image, Insets, Key, Modifiers, Point, Rect, Size,
    button_state::ButtonStateHandler,
    clipboard::{Clipboard, MemoryClipboard},
    event::Event,
    image::ImageCodecs,
    stats::{FrameStatistics, StatisticsState},
    text::{ApproxTextEngine, FontSpec, TextEngine, TextRasterizer},
    theme::Theme,
    time::{Clock, Duration, Instant, SystemClock},
    widget::{
        ArrangeCtx, CursorCtx, EventCtx, MeasureCtx, PaintCtx, SizePolicy2D, Widget, WidgetState,
    },
};

/// Stable identifier for a widget inside a [`Ui`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WidgetId(pub(crate) u64);

impl fmt::Display for WidgetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WidgetId({})", self.0)
    }
}

/// Identifies a timer started with [`Ui::start_timer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TimerId(u64);

type TimerCallback = Box<dyn FnMut(&Ui)>;
type DeferredTask = Box<dyn FnOnce(&Ui)>;

struct Timer {
    id: TimerId,
    due: Instant,
    interval: Duration,
    repeats: bool,
    /// Taken out while the callback runs, so it can use the `Ui`.
    callback: Option<TimerCallback>,
}

#[derive(Clone, Debug)]
struct Node {
    parent: Option<WidgetId>,
    children: Vec<WidgetId>,
    rect: Rect,
    visible: bool,
    enabled: bool,
    interaction: ButtonStateHandler,
    /// Set by the program: wins over the widget's own shape.
    cursor: Option<CursorShape>,
    /// The widget's tooltip; `None` shows its nearest parent's.
    tooltip: Option<String>,
    /// Actions the program added to the widget
    /// ([`WidgetHandle::add_action`]).
    actions: Vec<crate::Action>,
    /// The menu a right click opens, as the program gave it
    /// ([`WidgetHandle::set_context_menu`]).
    context_menu: Option<crate::PopupMenu>,
}

/// Finds the file of an icon: given its name and size in pixels, the path
/// of the file, if the icon theme has it (`svision-desktop` finds them with
/// XDG icon themes).
pub type IconFinder = Rc<dyn Fn(&str, u16) -> Option<PathBuf>>;

pub(crate) struct UiInner {
    widgets: HashMap<WidgetId, Box<dyn Widget>>,
    nodes: HashMap<WidgetId, Node>,
    root: Option<WidgetId>,
    next_id: u64,
    size: Size,
    /// Physical pixels per logical pixel; 1 on ordinary screens.
    scale_factor: f32,
    /// Told the new scale when it changes ([`Ui::on_scale_change`]).
    scale_handler: Option<Rc<dyn Fn(f32)>>,
    theme: Rc<dyn Theme>,
    text_engine: Rc<dyn TextEngine>,
    dirty: bool,
    needs_layout: bool,
    hovered: Option<WidgetId>,
    capture: Option<WidgetId>,
    /// Where the pointer was last seen; `None` outside the window.
    pointer: Option<Point>,
    focus: Option<WidgetId>,
    window_active: bool,
    layout_debug: bool,
    /// The widget inspector shows ([`Ui::set_inspector`]).
    inspector: bool,
    /// Work queued with [`Ui::defer`], run when the current event is done.
    deferred: Vec<DeferredTask>,
    timers: Vec<Timer>,
    next_timer_id: u64,
    caps_lock: bool,
    platform_name: String,
    painter_name: String,
    /// Collected while statistics are enabled, logged by the timer.
    statistics: Option<(StatisticsState, TimerId)>,
    modifiers: Modifiers,
    clipboard: Rc<dyn Clipboard>,
    clock: Rc<dyn Clock>,
    image_codecs: Rc<ImageCodecs>,
    /// Finds an icon's file by name and size; set by the host.
    icon_finder: Option<IconFinder>,
    /// The icons loaded so far, by name and size (`None`: not found).
    icons: HashMap<(String, u16), Option<Image>>,
    tooltip: crate::tooltip::TooltipState,
    /// The program's actions ([`Ui::add_action`]).
    actions: Vec<crate::Action>,
    /// The menus showing, the menu first and each submenu after the menu
    /// that opened it ([`Ui::open_menu`]).
    menus: Vec<crate::menu::MenuState>,
    /// The timer that opens or closes a submenu after the pointer rests.
    menu_timer: Option<TimerId>,
    /// Alt is held, and no key was pressed since it went down; and then
    /// alone, when it goes up ([`Widget::activate_menu_keys`]).
    alt_down: bool,
    alt_alone: bool,
    /// The layout direction of the window ([`Ui::set_layout_direction`]).
    layout_direction: crate::LayoutDirection,
    /// The last menu's serial ([`crate::Popup::serial`]).
    menu_serial: u64,
    /// The menu changed (highlight, opened, closed): its window needs a
    /// repaint ([`Ui::take_menu_dirty`]).
    menu_dirty: bool,
    /// The program asked to close the window ([`Ui::request_close`]).
    close_requested: bool,
    /// Windows the program asked to open, for the host to make.
    dialog_requests: Vec<DialogRequest>,
    /// What the title bar's close button does, if not closing at once.
    close_handler: Option<Rc<dyn Fn(&Ui)>>,
}

/// How long the pointer rests on a menu's row before its submenu opens or
/// closes. // FIXME: timeouts should derive from platform
const SUBMENU_DELAY: Duration = Duration::from_millis(250);

/// Drops menus, the deepest first: each one's `on_close` runs then, with
/// the Ui free.
fn drop_menus(menus: Vec<crate::menu::MenuState>) {
    for menu in menus.into_iter().rev() {
        drop(menu);
    }
}

/// The sizes of `menu`, as its kind is drawn.
fn menu_metrics(theme: &dyn Theme, menu: &crate::PopupMenu) -> crate::MenuMetrics {
    match menu.menu_kind() {
        crate::MenuKind::Menu => theme.menu_metrics(),
        crate::MenuKind::List => theme.list_metrics(),
    }
}

/// Where a menu's items are, in its window.
struct MenuLayout {
    size: Size,
    /// One per item, separators too.
    rows: Vec<Rect>,
    line_height: f32,
    shortcut_line_height: f32,
    /// The widest shortcut.
    shortcut_column: f32,
    /// The check column
    /// ([`MenuMetrics::check_width`](crate::MenuMetrics::check_width)), if
    /// an item is checkable.
    check_width: f32,
    /// The icon column, left of the labels: the widest icon and its gap,
    /// or 0 where no item has an icon ([`Theme::icon_size`]).
    icon_column: f32,
}

/// A window the program asked the host to open ([`Ui::open_window`]).
pub struct DialogRequest {
    pub title: String,
    /// The logical size; empty: the widgets' fitted size.
    pub size: Size,
    /// Builds the window's widgets into its own [`Ui`].
    pub build: Box<dyn FnOnce(&Ui)>,
}

/// The retained widget tree.
///
/// `Ui` is a cloneable handle to shared state. All mutation is single-threaded
/// and coordinated by the host (normally on the winit event loop thread).
#[derive(Clone)]
pub struct Ui {
    pub(crate) inner: Rc<RefCell<UiInner>>,
}

impl fmt::Debug for Ui {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ui")
            .field("size", &self.size())
            .field("dirty", &self.inner.borrow().dirty)
            .finish()
    }
}

impl Default for Ui {
    fn default() -> Self {
        Self::new()
    }
}

impl Ui {
    /// An empty tree, with the actions every window has: Focus Next (Tab)
    /// and Focus Previous (Shift+Tab).
    pub fn new() -> Self {
        let ui = Self {
            inner: Rc::new(RefCell::new(UiInner {
                widgets: HashMap::new(),
                nodes: HashMap::new(),
                root: None,
                next_id: 1,
                size: Size::ZERO,
                scale_factor: 1.0,
                scale_handler: None,
                theme: crate::themes::default_theme(),
                text_engine: Rc::new(ApproxTextEngine),
                dirty: true,
                needs_layout: true,
                hovered: None,
                capture: None,
                pointer: None,
                focus: None,
                window_active: true,
                layout_debug: false,
                inspector: false,
                deferred: Vec::new(),
                timers: Vec::new(),
                next_timer_id: 1,
                caps_lock: false,
                platform_name: "none".into(),
                painter_name: "none".into(),
                statistics: None,
                modifiers: Modifiers::NONE,
                clipboard: Rc::new(MemoryClipboard::default()),
                clock: Rc::new(SystemClock),
                image_codecs: Rc::new(ImageCodecs::new()),
                icon_finder: None,
                icons: HashMap::new(),
                tooltip: Default::default(),
                actions: Vec::new(),
                menus: Vec::new(),
                menu_timer: None,
                alt_down: false,
                alt_alone: false,
                layout_direction: crate::LayoutDirection::default(),
                menu_serial: 0,
                menu_dirty: false,
                close_requested: false,
                dialog_requests: Vec::new(),
                close_handler: None,
            })),
        };
        let platform = crate::KeyPlatform::native();
        let next = crate::StandardAction::FocusNext.action(platform);
        ui.add_action(next.on_trigger(|ctx| {
            let next = ctx.ui.focus_next();
            ctx.ui.set_focus(next.map(|handle| handle.id()));
        }));
        let previous = crate::StandardAction::FocusPrevious.action(platform);
        ui.add_action(previous.on_trigger(|ctx| {
            let previous = ctx.ui.focus_previous();
            ctx.ui.set_focus(previous.map(|handle| handle.id()));
        }));
        ui
    }

    /// Replaces the whole tree with a single root widget.
    pub fn set_root<W: Widget>(&self, widget: W) -> WidgetHandle {
        self.set_root_boxed(Box::new(widget))
    }

    pub(crate) fn set_root_boxed(&self, widget: Box<dyn Widget>) -> WidgetHandle {
        let id = {
            let mut inner = self.inner.borrow_mut();
            inner.widgets.clear();
            inner.nodes.clear();
            inner.root = None;
            inner.hovered = None;
            inner.capture = None;
            inner.focus = None;
            let id = alloc_node(&mut inner, widget, None);
            inner.root = Some(id);
            inner.needs_layout = true;
            inner.dirty = true;
            id
        };
        WidgetHandle::new(self.clone(), id)
    }

    /// Adds `child` to `parent` and returns a reference to the new widget.
    pub fn add_child<W: Widget>(&self, parent: &WidgetHandle, child: W) -> WidgetHandle {
        self.add_child_boxed(parent, Box::new(child))
    }

    pub(crate) fn add_child_boxed(
        &self,
        parent: &WidgetHandle,
        child: Box<dyn Widget>,
    ) -> WidgetHandle {
        let id = {
            let mut inner = self.inner.borrow_mut();
            let parent_id = parent.id;
            assert!(
                inner.nodes.contains_key(&parent_id),
                "cannot add a child to a widget that is no longer in the tree"
            );
            let id = alloc_node(&mut inner, child, Some(parent_id));
            if let Some(node) = inner.nodes.get_mut(&parent_id) {
                node.children.push(id);
            }
            inner.needs_layout = true;
            inner.dirty = true;
            id
        };
        WidgetHandle::new(self.clone(), id)
    }

    /// Moves the child at index `from` of `parent` to index `to`, shifting
    /// the children in between. Returns `false` if either index is out of
    /// range.
    pub fn move_child(&self, parent: &WidgetHandle, from: usize, to: usize) -> bool {
        self.move_child_id(parent.id, from, to)
    }

    pub(crate) fn move_child_id(&self, parent: WidgetId, from: usize, to: usize) -> bool {
        let mut inner = self.inner.borrow_mut();
        let Some(node) = inner.nodes.get_mut(&parent) else {
            return false;
        };
        let len = node.children.len();
        if from >= len || to >= len {
            return false;
        }
        if from != to {
            let child = node.children.remove(from);
            node.children.insert(to, child);
            inner.needs_layout = true;
            inner.dirty = true;
        }
        true
    }

    pub fn root(&self) -> Option<WidgetHandle> {
        self.inner
            .borrow()
            .root
            .map(|id| WidgetHandle::new(self.clone(), id))
    }

    pub fn handle(&self, id: WidgetId) -> Option<WidgetHandle> {
        if self.inner.borrow().nodes.contains_key(&id) {
            Some(WidgetHandle::new(self.clone(), id))
        } else {
            None
        }
    }

    pub fn is_valid(&self, id: WidgetId) -> bool {
        self.inner.borrow().nodes.contains_key(&id)
    }

    pub fn remove(&self, handle: &WidgetHandle) {
        self.remove_id(handle.id);
    }

    fn remove_id(&self, id: WidgetId) {
        let mut inner = self.inner.borrow_mut();
        let Some(node) = inner.nodes.get(&id) else {
            return;
        };
        let parent = node.parent;
        if let Some(parent) = parent {
            if let Some(parent_node) = inner.nodes.get_mut(&parent) {
                parent_node.children.retain(|child| *child != id);
            }
        }

        let mut stack = vec![id];
        let mut removed = Vec::new();
        while let Some(current) = stack.pop() {
            if let Some(node) = inner.nodes.remove(&current) {
                stack.extend(node.children.iter().copied());
                removed.push(current);
            }
        }
        for removed_id in &removed {
            inner.widgets.remove(removed_id);
        }
        if inner.root == Some(id) {
            inner.root = None;
        }
        clear_if_removed(&mut inner.hovered, &removed);
        clear_if_removed(&mut inner.capture, &removed);
        clear_if_removed(&mut inner.focus, &removed);
        let now = inner.clock.now();
        inner.tooltip.removed(&removed, now);
        inner.needs_layout = true;
        inner.dirty = true;
    }

    pub fn size(&self) -> Size {
        self.inner.borrow().size
    }

    pub fn min_size(&self) -> Size {
        let root = self.inner.borrow().root;
        root.map(|root| self.min_size_node(root, Size::ZERO))
            .unwrap_or(Size::ZERO)
    }

    pub fn process_auto_repeat(&self, now: Instant) -> Option<Instant> {
        let mut next = None;
        let root = self.inner.borrow().root;
        if let Some(root) = root {
            process_auto_repeat_node(self, root, now, &mut next);
        }
        next
    }

    pub fn set_size(&self, size: Size) {
        let size = Size::new(size.width.max(0.0), size.height.max(0.0));
        let mut inner = self.inner.borrow_mut();
        if inner.size != size {
            inner.size = size;
            inner.needs_layout = true;
            inner.dirty = true;
        }
    }

    /// The screen's scale: device pixels per logical pixel, 1.5 on a screen
    /// set to 150%. Themes use it for details that would vanish on a dense
    /// screen, such as dither dots.
    pub fn scale_factor(&self) -> f32 {
        self.inner.borrow().scale_factor
    }

    /// Sets the screen's scale; the host calls this when the window opens
    /// and when it moves to a screen with another scale.
    pub fn set_scale_factor(&self, scale: f32) {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        let handler = {
            let mut inner = self.inner.borrow_mut();
            if inner.scale_factor == scale {
                return;
            }
            inner.scale_factor = scale;
            // Text measures differently at another scale.
            inner.needs_layout = true;
            inner.dirty = true;
            inner.scale_handler.clone()
        };
        if let Some(handler) = handler {
            handler(scale);
        }
    }

    /// Calls `handler` with the new scale whenever the screen's scale
    /// changes (the window moved to a screen with another one). One handler
    /// at a time: a new one replaces the last.
    pub fn on_scale_change(&self, handler: impl Fn(f32) + 'static) {
        self.inner.borrow_mut().scale_handler = Some(Rc::new(handler));
    }

    pub fn theme(&self) -> Rc<dyn Theme> {
        self.inner.borrow().theme.clone()
    }

    pub fn layout_debug(&self) -> bool {
        self.inner.borrow().layout_debug
    }

    pub fn set_layout_debug(&self, debug: bool) {
        let mut inner = self.inner.borrow_mut();
        if inner.layout_debug != debug {
            inner.layout_debug = debug;
            inner.dirty = true;
        }
    }

    /// Whether the widget inspector shows; see [`crate::inspector`].
    pub fn inspector(&self) -> bool {
        self.inner.borrow().inspector
    }

    /// Shows the widget inspector over the window, or hides it: size guides
    /// for every widget, and the one under the pointer described. See
    /// [`crate::inspector`].
    pub fn set_inspector(&self, on: bool) {
        let mut inner = self.inner.borrow_mut();
        if inner.inspector != on {
            inner.inspector = on;
            inner.dirty = true;
        }
    }

    /// Where the pointer was last seen; `None` outside the window.
    pub(crate) fn pointer(&self) -> Option<Point> {
        self.inner.borrow().pointer
    }

    pub fn set_theme(&self, theme: Rc<dyn Theme>) {
        let mut inner = self.inner.borrow_mut();
        inner.theme = theme;
        inner.needs_layout = true;
        inner.dirty = true;
    }

    pub fn set_text_engine(&self, engine: Rc<dyn TextEngine>) {
        let mut inner = self.inner.borrow_mut();
        inner.text_engine = engine;
        inner.needs_layout = true;
        inner.dirty = true;
    }

    pub fn invalidate(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.dirty = true;
        inner.needs_layout = true;
    }

    pub fn mark_dirty(&self) {
        self.inner.borrow_mut().dirty = true;
    }

    pub fn is_dirty(&self) -> bool {
        self.inner.borrow().dirty
    }

    /// Returns and clears the dirty flag.
    pub fn take_dirty(&self) -> bool {
        let mut inner = self.inner.borrow_mut();
        std::mem::replace(&mut inner.dirty, false)
    }

    /// Measures `text` with the current text engine.
    /// The clusters of one line of `text` at `font`, in logical pixels (see
    /// [`TextCluster`](crate::TextCluster)).
    pub fn text_clusters(&self, text: &str, font: &FontSpec) -> Vec<crate::TextCluster> {
        let (engine, scale) = {
            let inner = self.inner.borrow();
            (inner.text_engine.clone(), inner.scale_factor)
        };
        let mut clusters = engine.clusters(text, &font.scaled(scale));
        for cluster in &mut clusters {
            cluster.left /= scale;
            cluster.right /= scale;
        }
        clusters
    }

    /// The clusters of one line of `text` laid out in `direction`, in logical
    /// pixels, with positions and byte indices of `text` itself (the
    /// direction's mark is not counted). See [`TextDirection`].
    pub fn text_clusters_in(
        &self,
        text: &str,
        font: &FontSpec,
        direction: crate::TextDirection,
    ) -> Vec<crate::TextCluster> {
        let mark = direction.mark();
        if mark.is_empty() || text.is_empty() {
            return self.text_clusters(text, font);
        }
        let marked = format!("{mark}{text}");
        let clusters = self.text_clusters(&marked, font);
        // The mark's own clusters come first; they have no width of their own,
        // but count it anyway so the text starts where the mark ends.
        // The mark has no width, but in right-to-left text it sits at the
        // right edge, so the text is moved to start at zero instead.
        let mark_end = mark.len();
        let text_clusters: Vec<crate::TextCluster> =
            clusters.into_iter().filter(|c| c.end > mark_end).collect();
        let offset = text_clusters
            .iter()
            .map(|c| c.left.min(c.right))
            .fold(f32::MAX, f32::min);
        if text_clusters.is_empty() {
            return text_clusters;
        }
        text_clusters
            .into_iter()
            .map(|c| crate::TextCluster {
                start: c.start - mark_end,
                end: c.end - mark_end,
                left: c.left - offset,
                right: c.right - offset,
                rtl: c.rtl,
            })
            .collect()
    }

    pub fn measure_text(&self, text: &str, font: &FontSpec) -> Size {
        let (engine, scale) = {
            let inner = self.inner.borrow();
            (inner.text_engine.clone(), inner.scale_factor)
        };
        // Measured as it is drawn on this screen, then back in logical pixels.
        let size = engine.measure(text, &font.scaled(scale));
        Size::new(size.width / scale, size.height / scale)
    }

    /// Moves the keyboard focus. The widget that had it gets
    /// [`Event::FocusOut`].
    pub fn set_focus(&self, focus: Option<WidgetId>) {
        let previous = {
            let mut inner = self.inner.borrow_mut();
            if inner.focus == focus {
                return;
            }
            inner.dirty = true;
            std::mem::replace(&mut inner.focus, focus)
        };
        if let Some(previous) = previous {
            let busy = {
                let inner = self.inner.borrow();
                inner.nodes.contains_key(&previous) && !inner.widgets.contains_key(&previous)
            };
            if busy {
                // It is handling an event right now (and gave the focus away
                // from there): tell it once that is over.
                self.defer(move |ui| {
                    ui.deliver(previous, &Event::FocusOut);
                });
            } else {
                self.deliver(previous, &Event::FocusOut);
            }
        }
        if let Some(next) = focus {
            // The widget may be handling an event right now (a click gave it
            // the focus): tell it once that is over.
            let busy = {
                let inner = self.inner.borrow();
                inner.nodes.contains_key(&next) && !inner.widgets.contains_key(&next)
            };
            if busy {
                self.defer(move |ui| {
                    ui.deliver(next, &Event::FocusIn);
                });
            } else {
                self.deliver(next, &Event::FocusIn);
            }
        }
    }

    pub fn focus(&self) -> Option<WidgetHandle> {
        self.inner
            .borrow()
            .focus
            .map(|id| WidgetHandle::new(self.clone(), id))
    }

    pub fn focused(&self) -> Option<WidgetId> {
        self.inner.borrow().focus
    }

    /// The modifier keys held now, as last reported with
    /// [`Event::ModifiersChanged`]. Key events also carry their own.
    pub fn modifiers(&self) -> Modifiers {
        self.inner.borrow().modifiers
    }

    /// The cursor shape to show now, for the widget under the pointer (or
    /// the one holding a press); see [`crate::cursor`]. The host asks after
    /// handling events and shows it.
    pub fn cursor_shape(&self) -> CursorShape {
        let Some(position) = self.inner.borrow().pointer else {
            return CursorShape::Default;
        };
        let target = self.capture().or_else(|| self.hit_test(position));
        let theme = self.theme();
        let inner = self.inner.borrow();
        let mut current = target;
        while let Some(id) = current {
            let Some(node) = inner.nodes.get(&id) else {
                break;
            };
            if let Some(shape) = node.cursor {
                return shape;
            }
            // Missing while the widget handles an event.
            if let Some(widget) = inner.widgets.get(&id) {
                let ctx = CursorCtx {
                    ui: self,
                    theme: theme.clone(),
                    position,
                    bounds: node.rect,
                    state: WidgetState {
                        interaction: node.interaction.state,
                        focused: inner.focus == Some(id),
                        enabled: node.enabled,
                        window_active: inner.window_active,
                        checked: false,
                        layout_debug: inner.layout_debug,
                    },
                };
                if let Some(shape) = widget.cursor_shape(&ctx) {
                    return shape;
                }
            }
            current = node.parent;
        }
        CursorShape::Default
    }

    /// The current time, from the [clock](Self::set_clock). Toolkit code
    /// asks this, never the system, so the host decides what time it is.
    pub fn now(&self) -> Instant {
        let clock = self.inner.borrow().clock.clone();
        clock.now()
    }

    /// Sets where the time comes from: the host's clock, or a
    /// [`ManualClock`](crate::ManualClock) in tests. Starts as the system's
    /// clock.
    pub fn set_clock(&self, clock: Rc<dyn Clock>) {
        self.inner.borrow_mut().clock = clock;
    }

    /// The clipboard widgets copy to and paste from.
    pub fn clipboard(&self) -> Rc<dyn Clipboard> {
        self.inner.borrow().clipboard.clone()
    }

    /// Installs the clipboard; the host calls this with the system's (the
    /// winit host does). Starts as a [`MemoryClipboard`].
    pub fn set_clipboard(&self, clipboard: Rc<dyn Clipboard>) {
        self.inner.borrow_mut().clipboard = clipboard;
    }

    /// The image codecs: what reads and writes image formats (files, pasted
    /// images). Empty until the program adds some, usually at startup.
    pub fn image_codecs(&self) -> Rc<ImageCodecs> {
        self.inner.borrow().image_codecs.clone()
    }

    /// Sets how icons are found by name: the host's icon theme (see
    /// [`IconFinder`]). `None` finds no icons.
    pub fn set_icon_finder(&self, finder: Option<IconFinder>) {
        let mut inner = self.inner.borrow_mut();
        inner.icon_finder = finder;
        inner.icons.clear();
        inner.needs_layout = true;
    }

    /// The icon called `name` (`icons::actions::DOCUMENT_OPEN`) at `size`
    /// pixels: found by the icon finder, loaded by the image codecs, and
    /// kept. `None` when there is no finder, or the icon is not found or
    /// cannot be read.
    pub fn icon(&self, name: &str, size: u16) -> Option<Image> {
        // The icon is drawn `size` logical pixels square, so its file is
        // read at this screen's size in pixels.
        let device = (f32::from(size) * self.scale_factor())
            .round()
            .clamp(1.0, f32::from(u16::MAX)) as u16;
        let key = (name.to_string(), device);
        let (finder, codecs) = {
            let inner = self.inner.borrow();
            if let Some(found) = inner.icons.get(&key) {
                return found.clone();
            }
            (inner.icon_finder.clone()?, inner.image_codecs.clone())
        };
        let image = finder(name, device)
            .and_then(|path| codecs.load_at(path, Some(u32::from(device))).ok());
        self.inner.borrow_mut().icons.insert(key, image.clone());
        image
    }

    /// Replaces the image codecs, for instance to share one set between
    /// several `Ui`s.
    pub fn set_image_codecs(&self, codecs: Rc<ImageCodecs>) {
        self.inner.borrow_mut().image_codecs = codecs;
    }

    /// The windowing system the host runs on ("Wayland", "X11", "Win32",
    /// "macOS"), as the host reported it; "none" without one.
    pub fn platform_name(&self) -> String {
        self.inner.borrow().platform_name.clone()
    }

    /// Called by the host.
    pub fn set_platform_name(&self, name: &str) {
        self.inner.borrow_mut().platform_name = name.to_string();
    }

    /// What draws the frames ("softbuffer", "GDI+"), as the host reported
    /// it; "none" without one.
    pub fn painter_name(&self) -> String {
        self.inner.borrow().painter_name.clone()
    }

    /// Called by the host.
    pub fn set_painter_name(&self, name: &str) {
        self.inner.borrow_mut().painter_name = name.to_string();
    }

    /// Turns frame statistics on or off. While on, the time each redraw
    /// took to paint and to blit (put on screen), and the time between
    /// redraws, are averaged and logged once a second, for instance:
    ///
    /// ```text
    /// svision: statistics: 12 redraws in 1.0 s, 83.4 ms apart; blit 0.41 ms, paint 2.31 ms (averages; 40 in all)
    /// svision: statistics: no redraws in 1.0 s (40 in all)
    /// ```
    ///
    /// The second line is what an idle window should log: nothing redraws
    /// unless something changed. Logging does not cause redraws.
    pub fn set_statistics_enabled(&self, enabled: bool) {
        if enabled == self.statistics_enabled() {
            return;
        }
        if enabled {
            let now = self.now();
            let timer = self.start_timer(Duration::from_secs(1), true, |ui| ui.log_statistics());
            self.inner.borrow_mut().statistics = Some((StatisticsState::new(now), timer));
        } else {
            let taken = self.inner.borrow_mut().statistics.take();
            if let Some((_, timer)) = taken {
                self.stop_timer(timer);
            }
        }
    }

    pub fn statistics_enabled(&self) -> bool {
        self.inner.borrow().statistics.is_some()
    }

    /// The statistics of the current period so far, while enabled.
    pub fn frame_statistics(&self) -> Option<FrameStatistics> {
        let now = self.now();
        let inner = self.inner.borrow();
        inner
            .statistics
            .as_ref()
            .map(|(state, _)| state.snapshot(now))
    }

    /// Called by the host after each redraw: how long painting the widgets
    /// and blitting the frame to the window took. Does nothing while
    /// statistics are off.
    pub fn record_frame(&self, paint: Duration, blit: Duration) {
        let now = self.now();
        if let Some((state, _)) = &mut self.inner.borrow_mut().statistics {
            state.record(now, paint, blit);
        }
    }

    /// Logs the period's statistics and starts the next one.
    fn log_statistics(&self) {
        let now = self.now();
        let mut inner = self.inner.borrow_mut();
        if let Some((state, _)) = &mut inner.statistics {
            eprintln!("svision: statistics: {}", state.snapshot(now));
            state.restart(now);
        }
    }

    /// Whether caps lock is on, as last reported by the host with
    /// [`Ui::set_caps_lock`].
    pub fn caps_lock(&self) -> bool {
        self.inner.borrow().caps_lock
    }

    /// Reports the caps lock state; called by the host (the winit host does
    /// it on its own). Repaints when it changes, so inputs can show it.
    pub fn set_caps_lock(&self, on: bool) {
        let mut inner = self.inner.borrow_mut();
        if inner.caps_lock != on {
            inner.caps_lock = on;
            inner.dirty = true;
        }
    }

    pub fn focus_next(&self) -> Option<WidgetHandle> {
        self.focus_in_direction(true)
            .map(|id| WidgetHandle::new(self.clone(), id))
    }

    pub fn focus_previous(&self) -> Option<WidgetHandle> {
        self.focus_in_direction(false)
            .map(|id| WidgetHandle::new(self.clone(), id))
    }

    fn focus_in_direction(&self, forward: bool) -> Option<WidgetId> {
        let focusable = self.focusable_widget_ids();
        if focusable.is_empty() {
            return None;
        }

        let next_index = if let Some(current) = self.focused() {
            let index = focusable
                .iter()
                .position(|id| *id == current)
                .unwrap_or(if forward { 0 } else { focusable.len() - 1 });
            if forward {
                (index + 1) % focusable.len()
            } else {
                (index + focusable.len() - 1) % focusable.len()
            }
        } else if forward {
            0
        } else {
            focusable.len() - 1
        };
        Some(focusable[next_index])
    }

    /// Whether a press on `id` gives it the focus: it is focusable.
    fn takes_focus(&self, id: WidgetId) -> bool {
        let inner = self.inner.borrow();
        let widget = inner.widgets.get(&id);
        widget.is_some_and(|widget| widget.focusable())
    }

    fn focusable_widget_ids(&self) -> Vec<WidgetId> {
        let inner = self.inner.borrow();
        let mut result = Vec::new();
        fn visit(inner: &UiInner, id: WidgetId, result: &mut Vec<WidgetId>) {
            let Some(node) = inner.nodes.get(&id) else {
                return;
            };
            if let Some(widget) = inner.widgets.get(&id) {
                if widget.focusable() && node.enabled && node.visible {
                    result.push(id);
                }
            }
            for child in node.children.clone() {
                visit(inner, child, result);
            }
        }
        if let Some(root) = inner.root {
            visit(&inner, root, &mut result);
        }
        result
    }

    fn set_window_active(&self, active: bool) {
        let mut inner = self.inner.borrow_mut();
        if inner.window_active != active {
            inner.window_active = active;
            inner.dirty = true;
        }
    }

    fn capture(&self) -> Option<WidgetId> {
        self.inner.borrow().capture
    }

    fn set_capture(&self, capture: Option<WidgetId>) {
        self.inner.borrow_mut().capture = capture;
    }

    fn hovered(&self) -> Option<WidgetId> {
        self.inner.borrow().hovered
    }

    fn change_hover(&self, hovered: Option<WidgetId>) {
        let previous = self.hovered();
        if previous == hovered {
            return;
        }

        if let Some(previous) = previous {
            self.update_interaction(previous, |handler| handler.on_mouse_leave());
        }
        if let Some(next) = hovered {
            self.update_interaction(next, |handler| handler.on_mouse_enter());
        }

        {
            let mut inner = self.inner.borrow_mut();
            inner.hovered = hovered;
            inner.dirty = true;
        }
        // The widgets the pointer has left hear of it, as a pointer that left
        // the window would tell them: a widget with hover state of its own
        // (a tab bar's tab) clears it, even when the pointer went into a
        // sibling and never moved over the widget again.
        if let Some(previous) = previous {
            self.pointer_left(previous, hovered);
        }
    }

    /// Sends `CursorLeft` to `previous` and to its ancestors up to the first
    /// one that also holds the pointer now, `hovered` and its ancestors.
    fn pointer_left(&self, previous: WidgetId, hovered: Option<WidgetId>) {
        let mut holds = Vec::new();
        let mut current = hovered;
        while let Some(id) = current {
            holds.push(id);
            current = self.parent_of(id);
        }
        let mut current = Some(previous);
        while let Some(id) = current {
            if holds.contains(&id) {
                break;
            }
            self.deliver(id, &Event::CursorLeft);
            current = self.parent_of(id);
        }
    }

    fn update_interaction(
        &self,
        id: WidgetId,
        change: impl FnOnce(&mut ButtonStateHandler) -> bool,
    ) {
        let mut inner = self.inner.borrow_mut();
        let Some(node) = inner.nodes.get_mut(&id) else {
            return;
        };
        if change(&mut node.interaction) {
            inner.dirty = true;
        }
    }

    fn press_interaction(&self, id: WidgetId) {
        self.update_interaction(id, |handler| {
            handler.on_mouse_click(true);
            true
        });
    }

    fn release_interaction(&self, id: WidgetId) {
        self.update_interaction(id, |handler| {
            handler.on_mouse_click(false);
            true
        });
    }

    fn parent_of(&self, id: WidgetId) -> Option<WidgetId> {
        self.inner
            .borrow()
            .nodes
            .get(&id)
            .and_then(|node| node.parent)
    }

    fn hit_test(&self, point: Point) -> Option<WidgetId> {
        let inner = self.inner.borrow();
        let root = inner.root?;
        Self::hit_test_node(&inner, root, point)
    }

    fn hit_test_node(inner: &UiInner, id: WidgetId, point: Point) -> Option<WidgetId> {
        let node = inner.nodes.get(&id)?;
        if !node.visible || !node.rect.contains(point) {
            return None;
        }
        for child in node.children.iter().rev() {
            if let Some(hit) = Self::hit_test_node(inner, *child, point) {
                return Some(hit);
            }
        }
        Some(id)
    }

    pub(crate) fn min_size_node(&self, id: WidgetId, available: Size) -> Size {
        let (mut widget, children) = {
            let mut inner = self.inner.borrow_mut();
            let Some(widget) = inner.widgets.remove(&id) else {
                return Size::ZERO;
            };
            let children = inner
                .nodes
                .get(&id)
                .map(|node| node.children.clone())
                .unwrap_or_default();
            (widget, children)
        };

        let mut ctx = MeasureCtx {
            ui: self.clone(),
            id,
            children,
        };
        let size = widget.min_size(&mut ctx, available);

        let mut inner = self.inner.borrow_mut();
        if inner.nodes.contains_key(&id) {
            inner.widgets.insert(id, widget);
        }
        size
    }

    pub(crate) fn size_policy_node(&self, id: WidgetId) -> SizePolicy2D {
        let (mut policy, children, is_row) = {
            let inner = self.inner.borrow();
            let Some(widget) = inner.widgets.get(&id) else {
                return SizePolicy2D::default();
            };
            let is_row = widget.find::<crate::Row>().is_some();
            let children = if is_row {
                inner
                    .nodes
                    .get(&id)
                    .map(|node| node.children.clone())
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            (widget.size_policy(), children, is_row)
        };
        if is_row {
            let child_expands_v = children.into_iter().any(|child| {
                matches!(
                    self.size_policy_node(child).vertical,
                    crate::SizePolicy::Expanding | crate::SizePolicy::MinimumExpanding
                )
            });
            if child_expands_v {
                policy.vertical = crate::SizePolicy::Expanding;
            }
        }
        policy
    }

    pub(crate) fn margin_node(&self, id: WidgetId, theme: &dyn Theme) -> Insets {
        let inner = self.inner.borrow();
        inner
            .widgets
            .get(&id)
            .map(|widget| widget.margin(theme))
            .unwrap_or_default()
    }

    pub(crate) fn padding_node(&self, id: WidgetId, theme: &dyn Theme) -> Insets {
        let inner = self.inner.borrow();
        inner
            .widgets
            .get(&id)
            .map(|widget| widget.padding(theme))
            .unwrap_or_default()
    }

    /// The widgets shown (they and all above them visible), with their
    /// bounds, in the order they are painted.
    pub(crate) fn shown_nodes(&self) -> Vec<(WidgetId, Rect)> {
        let inner = self.inner.borrow();
        let mut shown = Vec::new();
        let mut stack: Vec<WidgetId> = inner.root.into_iter().collect();
        while let Some(id) = stack.pop() {
            let Some(node) = inner.nodes.get(&id) else {
                continue;
            };
            if !node.visible {
                continue;
            }
            shown.push((id, node.rect));
            stack.extend(node.children.iter().rev());
        }
        shown
    }

    pub(crate) fn measure_node(&self, id: WidgetId, available: Size) -> Size {
        let (mut widget, children) = {
            let mut inner = self.inner.borrow_mut();
            let Some(widget) = inner.widgets.remove(&id) else {
                return Size::ZERO;
            };
            let children = inner
                .nodes
                .get(&id)
                .map(|node| node.children.clone())
                .unwrap_or_default();
            (widget, children)
        };

        let mut ctx = MeasureCtx {
            ui: self.clone(),
            id,
            children,
        };
        let size = widget.measure(&mut ctx, available);

        let mut inner = self.inner.borrow_mut();
        if inner.nodes.contains_key(&id) {
            inner.widgets.insert(id, widget);
        }
        size
    }

    pub(crate) fn arrange_node(&self, id: WidgetId, bounds: Rect) {
        let (mut widget, children) = {
            let mut inner = self.inner.borrow_mut();
            let Some(widget) = inner.widgets.remove(&id) else {
                return;
            };
            if let Some(node) = inner.nodes.get_mut(&id) {
                node.rect = bounds;
            }
            let children = inner
                .nodes
                .get(&id)
                .map(|node| node.children.clone())
                .unwrap_or_default();
            (widget, children)
        };

        let mut ctx = ArrangeCtx {
            ui: self.clone(),
            id,
            children,
        };
        widget.arrange(&mut ctx, bounds);

        let mut inner = self.inner.borrow_mut();
        if inner.nodes.contains_key(&id) {
            inner.widgets.insert(id, widget);
        }
    }

    /// Runs layout if the tree is marked as needing it.
    pub fn layout(&self) {
        let (needs_layout, root) = {
            let inner = self.inner.borrow();
            (inner.needs_layout, inner.root)
        };
        if !needs_layout {
            return;
        }

        if let Some(root) = root {
            let bounds = Rect::from_size(self.size());
            self.arrange_node(root, bounds);
        }
        self.inner.borrow_mut().needs_layout = false;
    }

    /// Paints the whole tree into `rasterizer` (clearing it first), and the
    /// widget inspector over it while it shows ([`Ui::set_inspector`]).
    pub fn paint(&self, rasterizer: &mut dyn TextRasterizer) {
        self.layout();
        self.paint_tree(rasterizer);
        if self.inspector() {
            crate::inspector::paint(self, rasterizer);
        }
    }

    fn paint_tree(&self, rasterizer: &mut dyn TextRasterizer) {
        let inner = self.inner.borrow();
        rasterizer.begin_frame(inner.size);
        rasterizer.clear(self.theme().background());

        let Some(root) = inner.root else {
            return;
        };

        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let Some(node) = inner.nodes.get(&id) else {
                continue;
            };
            if !node.visible {
                continue;
            }
            if let Some(widget) = inner.widgets.get(&id) {
                let mut ctx = PaintCtx {
                    rasterizer: &mut *rasterizer,
                    ui: self,
                    theme: inner.theme.clone(),
                    bounds: node.rect,
                    state: WidgetState {
                        interaction: node.interaction.state,
                        focused: inner.focus == Some(id),
                        enabled: node.enabled,
                        window_active: inner.window_active,
                        checked: false,
                        layout_debug: inner.layout_debug,
                    },
                };
                widget.paint(&mut ctx);
            }
            for child in node.children.iter().rev() {
                stack.push(*child);
            }
        }
        if inner.layout_debug {
            paint_debug_outlines(&inner, rasterizer);
        }
    }

    /// Calls `callback` after `interval`, then every `interval` if `repeats`.
    ///
    /// Timers run on the UI thread, from [`Ui::process_timers`], which the
    /// host calls (the winit host does so on its own). A repeating timer
    /// that falls behind skips the missed ticks instead of firing them in a
    /// burst. The callback may start and stop timers, its own included.
    pub fn start_timer(
        &self,
        interval: Duration,
        repeats: bool,
        callback: impl FnMut(&Ui) + 'static,
    ) -> TimerId {
        self.start_timer_at(self.now(), interval, repeats, callback)
    }

    /// Like [`Ui::start_timer`], counting from `now` instead of the clock.
    pub fn start_timer_at(
        &self,
        now: Instant,
        interval: Duration,
        repeats: bool,
        callback: impl FnMut(&Ui) + 'static,
    ) -> TimerId {
        let interval = interval.max(Duration::from_millis(1));
        let mut inner = self.inner.borrow_mut();
        let id = TimerId(inner.next_timer_id);
        inner.next_timer_id += 1;
        inner.timers.push(Timer {
            id,
            due: now + interval,
            interval,
            repeats,
            callback: Some(Box::new(callback)),
        });
        id
    }

    /// Stops a timer. Returns `false` if it already finished or was stopped.
    pub fn stop_timer(&self, id: TimerId) -> bool {
        let mut inner = self.inner.borrow_mut();
        let before = inner.timers.len();
        inner.timers.retain(|timer| timer.id != id);
        inner.timers.len() != before
    }

    /// Whether a timer is still scheduled.
    pub fn is_timer_active(&self, id: TimerId) -> bool {
        self.inner
            .borrow()
            .timers
            .iter()
            .any(|timer| timer.id == id)
    }

    /// Runs the timers due at `now` and returns when the next one is due.
    /// Called by the host; each timer fires at most once per call.
    pub fn process_timers(&self, now: Instant) -> Option<Instant> {
        let due: Vec<TimerId> = self
            .inner
            .borrow()
            .timers
            .iter()
            .filter(|timer| timer.due <= now)
            .map(|timer| timer.id)
            .collect();
        for id in due {
            let callback = {
                let mut inner = self.inner.borrow_mut();
                inner
                    .timers
                    .iter_mut()
                    .find(|timer| timer.id == id)
                    .and_then(|timer| timer.callback.take())
            };
            // Stopped by an earlier callback in this round.
            let Some(mut callback) = callback else {
                continue;
            };
            callback(self);
            let mut inner = self.inner.borrow_mut();
            let Some(index) = inner.timers.iter().position(|timer| timer.id == id) else {
                // The callback stopped its own timer.
                continue;
            };
            let timer = &mut inner.timers[index];
            if timer.repeats {
                timer.callback = Some(callback);
                timer.due += timer.interval;
                if timer.due <= now {
                    timer.due = now + timer.interval;
                }
            } else {
                inner.timers.remove(index);
            }
        }
        self.run_deferred();
        self.next_timer_due()
    }

    /// When the next timer is due, if any.
    pub fn next_timer_due(&self) -> Option<Instant> {
        self.inner
            .borrow()
            .timers
            .iter()
            .map(|timer| timer.due)
            .min()
    }

    /// Runs `f` once the event being dispatched has been fully delivered.
    ///
    /// While a widget handles an event it is taken out of the tree, so a
    /// callback cannot edit that widget (or its parents) through a handle.
    /// Deferring the change runs it right after, with the tree whole again.
    /// Outside event dispatch, `f` runs at the end of the next one.
    pub fn defer(&self, f: impl FnOnce(&Ui) + 'static) {
        self.inner.borrow_mut().deferred.push(Box::new(f));
    }

    fn run_deferred(&self) {
        loop {
            let queued = std::mem::take(&mut self.inner.borrow_mut().deferred);
            if queued.is_empty() {
                return;
            }
            for f in queued {
                f(self);
            }
        }
    }

    /// Routes a platform-independent event through the retained tree.
    pub fn dispatch(&self, event: Event) {
        if !self.inner.borrow().menus.is_empty() {
            // A menu shows: it takes the keys, and a press elsewhere closes
            // it (and does nothing more).
            match &event {
                Event::KeyDown { key, modifiers } => {
                    self.menu_key(*key, *modifiers);
                    return;
                }
                Event::KeyUp { .. } | Event::TextInput(_) => return,
                // A press on the menus' own widget (a menu bar's titles)
                // reaches it: the widget opens, switches or closes them.
                Event::MouseDown { position, .. } => {
                    if !self.press_passes_menus(*position) {
                        self.close_menu();
                        return;
                    }
                }
                // Alt may show the mnemonics (MnemonicDisplay::WithAlt).
                Event::ModifiersChanged(_) => self.inner.borrow_mut().menu_dirty = true,
                _ => {}
            }
        }
        // Shift+F10: the context menu of the focused widget.
        if let Event::KeyDown {
            key: Key::F10,
            modifiers,
        } = event
            && modifiers.shift
        {
            if let Some(focus) = self.focused() {
                let bounds = self.inner.borrow().nodes.get(&focus).map(|node| node.rect);
                if let Some(bounds) = bounds {
                    self.open_context_menu(focus, Point::new(bounds.x, bounds.bottom()));
                }
            }
            self.run_deferred();
            return;
        }
        // The menu keys are the widgets' only once the event is delivered.
        let menu_key = self.is_menu_key(&event);
        self.dispatch_event(&event);
        if menu_key && self.run_menu_keys() {
            self.run_deferred();
            return;
        }
        self.run_deferred();
        self.update_tooltip(&event);
    }

    /// The menu a right click on `hit` opens: the widget's own, or its
    /// nearest ancestor's, as [`WidgetHandle::set_context_menu`] or
    /// [`Widget::context_menu`] give it. Opened at `at`, for the widget that
    /// has it.
    fn open_context_menu(&self, hit: WidgetId, at: Point) {
        let found = {
            let inner = self.inner.borrow();
            let mut current = Some(hit);
            let mut found = None;
            while let Some(id) = current {
                let Some(node) = inner.nodes.get(&id) else {
                    break;
                };
                let menu = node.context_menu.clone().or_else(|| {
                    inner
                        .widgets
                        .get(&id)
                        .and_then(|widget| widget.context_menu())
                });
                if let Some(menu) = menu {
                    found = Some((id, menu));
                    break;
                }
                current = node.parent;
            }
            found
        };
        if let Some((owner, menu)) = found {
            self.popup_menu(menu, at, Some(WidgetHandle::new(self.clone(), owner)));
        }
    }

    /// Whether `event` is F10, or Alt pressed and released with no other key
    /// between: the menu keys ([`Widget::activate_menu_keys`]). Tracks Alt
    /// and the keys pressed while it is held.
    fn is_menu_key(&self, event: &Event) -> bool {
        let mut inner = self.inner.borrow_mut();
        match event {
            Event::ModifiersChanged(modifiers) if modifiers.alt && !inner.alt_down => {
                inner.alt_down = true;
                inner.alt_alone = true;
                false
            }
            Event::ModifiersChanged(modifiers) if !modifiers.alt && inner.alt_down => {
                inner.alt_down = false;
                std::mem::take(&mut inner.alt_alone)
            }
            Event::KeyDown { key, modifiers } => {
                // Any key while Alt is held makes it a chord, not alone.
                inner.alt_alone = false;
                *key == Key::F10 && !modifiers.shift
            }
            _ => false,
        }
    }

    /// Whether a press at `position` passes through the menus showing
    /// ([`PopupMenu::press_through`](crate::PopupMenu::press_through)).
    fn press_passes_menus(&self, position: Point) -> bool {
        self.inner
            .borrow()
            .menus
            .first()
            .and_then(|state| state.menu.press_through_rect())
            .is_some_and(|rect| rect.contains(position))
    }

    /// Shows, hides or moves on the tooltip after `event`; see
    /// [`crate::tooltip`].
    fn update_tooltip(&self, event: &Event) {
        let now = self.now();
        match event {
            Event::CursorMoved { position } => {
                if self.capture().is_some() {
                    // Dragging.
                    self.inner.borrow_mut().tooltip.dismiss(now);
                    return;
                }
                let owner = self.tooltip_owner(self.hit_test(*position));
                self.inner
                    .borrow_mut()
                    .tooltip
                    .pointer_over(owner, *position, now);
            }
            Event::MouseDown { .. }
            | Event::MouseUp { .. }
            | Event::MouseWheel { .. }
            | Event::KeyDown { .. }
            | Event::TextInput(_) => self.inner.borrow_mut().tooltip.dismiss(now),
            Event::CursorLeft | Event::FocusLost => self.inner.borrow_mut().tooltip.reset(now),
            _ => {}
        }
    }

    /// The widget whose tooltip shows over `widget` (it, or its nearest
    /// parent with one), and the text.
    fn tooltip_owner(&self, widget: Option<WidgetId>) -> Option<(WidgetId, String)> {
        let mut current = widget;
        while let Some(id) = current {
            if let Some(text) = self.tooltip_text(id) {
                return Some((id, text));
            }
            current = self.inner.borrow().nodes.get(&id)?.parent;
        }
        None
    }

    /// The tooltip `id` shows: its own, or its nearest parent's, with the
    /// widget that has it. What the pointer over `id` shows.
    pub(crate) fn effective_tooltip(&self, id: WidgetId) -> Option<(WidgetId, String)> {
        self.tooltip_owner(Some(id))
    }

    /// `id`'s tooltip: the one the program set, or the widget's own.
    fn tooltip_text(&self, id: WidgetId) -> Option<String> {
        let inner = self.inner.borrow();
        let node = inner.nodes.get(&id)?;
        node.tooltip
            .clone()
            .or_else(|| inner.widgets.get(&id).and_then(|widget| widget.tooltip()))
    }

    /// The tooltip to show now, if any. The host asks after handling events
    /// and after [`process_tooltip`](Self::process_tooltip), and shows it in
    /// a window of its own, sized by [`tooltip_size`](Self::tooltip_size)
    /// and painted by [`paint_tooltip`](Self::paint_tooltip).
    pub fn tooltip(&self) -> Option<crate::Tooltip> {
        self.inner.borrow().tooltip.shown().cloned()
    }

    /// Shows the pending tooltip once the pointer has rested long enough.
    /// Returns when to call again, while one is pending.
    pub fn process_tooltip(&self, now: Instant) -> Option<Instant> {
        // The text may have changed (a widget's value).
        let owner = self.inner.borrow().tooltip.owner();
        if let Some(owner) = owner {
            let text = self.tooltip_text(owner).unwrap_or_default();
            self.inner.borrow_mut().tooltip.set_text(owner, &text);
        }
        self.inner.borrow_mut().tooltip.poll(now)
    }

    /// Hides the tooltip (the host does, when the window moves).
    pub fn hide_tooltip(&self) {
        let now = self.now();
        self.inner.borrow_mut().tooltip.dismiss(now);
    }

    /// The size of `tooltip`'s window.
    pub fn tooltip_size(&self, tooltip: &crate::Tooltip) -> Size {
        let theme = self.theme();
        let font = theme.tooltip_font();
        let padding = theme.tooltip_padding();
        let line_height = self.measure_text("Ag", &font).height;
        let mut width: f32 = 0.0;
        let mut lines = 0;
        for line in tooltip.text.split('\n') {
            width = width.max(self.measure_text(line, &font).width);
            lines += 1;
        }
        Size::new(
            (width + 2.0 * (padding.width + 1.0)).ceil(),
            (line_height * lines as f32 + 2.0 * (padding.height + 1.0)).ceil(),
        )
    }

    /// Paints `tooltip` into `rasterizer`, as a whole frame of
    /// [`tooltip_size`](Self::tooltip_size).
    pub fn paint_tooltip(&self, tooltip: &crate::Tooltip, rasterizer: &mut dyn TextRasterizer) {
        let theme = self.theme();
        let size = self.tooltip_size(tooltip);
        let font = theme.tooltip_font();
        let line_height = self.measure_text("Ag", &font).height;
        rasterizer.begin_frame(size);
        rasterizer.clear(theme.tooltip_background());
        let spec = crate::theme::TooltipSpec {
            text: &tooltip.text,
            font,
            line_height,
        };
        let rect = Rect::new(0.0, 0.0, size.width, size.height);
        theme.draw_tooltip(rasterizer, rect, &spec);
    }

    /// Opens `menu` at `at`, a point of the window (its top left goes
    /// there), for `widget` (given to the actions' callbacks); see
    /// [`crate::menu`]. Replaces the menus showing. Hidden actions are left
    /// out ([`PopupMenu::shown`](crate::PopupMenu::shown)); a menu with
    /// nothing to show does not open.
    pub fn popup_menu(&self, menu: crate::PopupMenu, at: Point, widget: Option<WidgetHandle>) {
        self.open_menu(menu, crate::menu::Placement::at(at), widget);
    }

    /// Opens `menu` beside `placement`'s anchor, a rect of the window; see
    /// [`crate::menu`]. Replaces the menus showing.
    pub fn open_menu(
        &self,
        menu: crate::PopupMenu,
        placement: crate::menu::Placement,
        widget: Option<WidgetHandle>,
    ) {
        // As it is now: hidden actions left out.
        let menu = menu.shown();
        if menu.is_empty() {
            return;
        }
        self.hide_tooltip();
        let (old, timer) = {
            let mut inner = self.inner.borrow_mut();
            inner.menu_serial += 1;
            let popup = crate::Popup {
                at: placement.anchor.origin(),
                serial: inner.menu_serial,
                anchor: placement.anchor,
                side: placement.side,
                direction: inner.layout_direction,
                level: 0,
            };
            let highlighted = menu.first_highlighted();
            let old = std::mem::take(&mut inner.menus);
            inner.menus.push(crate::menu::MenuState {
                menu,
                widget,
                popup,
                highlighted,
                opened_from: None,
            });
            inner.menu_dirty = true;
            (old, inner.menu_timer.take())
        };
        if let Some(timer) = timer {
            self.stop_timer(timer);
        }
        // Tells the menus it replaces, with the Ui free.
        drop_menus(old);
    }

    /// Closes the menus showing, all of them, with the submenus.
    pub fn close_menu(&self) {
        let (closed, timer) = {
            let mut inner = self.inner.borrow_mut();
            let closed = std::mem::take(&mut inner.menus);
            if !closed.is_empty() {
                inner.menu_dirty = true;
                // What opened it may show that it is open.
                inner.dirty = true;
            }
            (closed, inner.menu_timer.take())
        };
        if let Some(timer) = timer {
            self.stop_timer(timer);
        }
        self.finish_menus(closed);
    }

    /// Drops the menus closed, then tells the root's `on_leave`, with the
    /// Ui free.
    fn finish_menus(&self, closed: Vec<crate::menu::MenuState>) {
        let leave = closed.first().and_then(|state| state.menu.leave_callback());
        drop_menus(closed);
        if let Some(leave) = leave {
            leave(self);
        }
    }

    /// Closes the menus above `level`: its submenu and the submenus that
    /// opened.
    fn close_menus_above(&self, level: usize) {
        let closed = {
            let mut inner = self.inner.borrow_mut();
            if inner.menus.len() <= level + 1 {
                return;
            }
            inner.menu_dirty = true;
            inner.menus.split_off(level + 1)
        };
        drop_menus(closed);
    }

    /// The menus to show now, root first: empty when none is. The host asks
    /// after handling events, and shows each in a window of its own, sized
    /// by [`menu_size_at`](Self::menu_size_at), painted by
    /// [`paint_menu_at`](Self::paint_menu_at), its pointer events given to
    /// [`menu_event_at`](Self::menu_event_at).
    pub fn popups(&self) -> Vec<crate::Popup> {
        self.inner
            .borrow()
            .menus
            .iter()
            .map(|state| state.popup)
            .collect()
    }

    /// The menu to show now, if any: the root menu of [`popups`](Self::popups).
    pub fn popup(&self) -> Option<crate::Popup> {
        self.inner.borrow().menus.first().map(|state| state.popup)
    }

    /// The menu at `level` ([`popups`](Self::popups)).
    pub fn menu_at_level(&self, level: usize) -> Option<crate::PopupMenu> {
        let inner = self.inner.borrow();
        inner.menus.get(level).map(|state| state.menu.clone())
    }

    /// The root menu showing.
    pub fn menu(&self) -> Option<crate::PopupMenu> {
        self.menu_at_level(0)
    }

    /// The highlighted item of the menu at `level`.
    pub fn menu_highlighted_at(&self, level: usize) -> Option<usize> {
        let inner = self.inner.borrow();
        inner.menus.get(level).and_then(|state| state.highlighted)
    }

    /// The highlighted item of the root menu.
    pub fn menu_highlighted(&self) -> Option<usize> {
        self.menu_highlighted_at(0)
    }

    /// Asks the host to close the window, as its close button does: the
    /// program quits when it is its only window. Takes effect once the
    /// event being handled is over.
    pub fn request_close(&self) {
        self.inner.borrow_mut().close_requested = true;
    }

    /// Whether the program asked to close the window since the last call
    /// ([`request_close`](Self::request_close)): the host closes it.
    pub fn take_close_request(&self) -> bool {
        std::mem::take(&mut self.inner.borrow_mut().close_requested)
    }

    /// Asks the host to open a window of its own: `build` builds its widgets
    /// into the new [`Ui`], and `size` is its size in logical pixels (empty:
    /// the widgets' fitted size). The window is a separate program surface:
    /// its events go to its own Ui, and the window that opened it takes no
    /// input until it closes ([`request_close`](Self::request_close) closes
    /// it).
    pub fn open_window<F>(&self, title: impl Into<String>, size: Size, build: F)
    where
        F: FnOnce(&Ui) + 'static,
    {
        self.inner.borrow_mut().dialog_requests.push(DialogRequest {
            title: title.into(),
            size,
            build: Box::new(build),
        });
    }

    /// Sets what the window's close button (or Alt+F4) does: the handler
    /// answers the window, and closes it itself. Default: close at once.
    pub fn set_close_handler(&self, handler: Option<Rc<dyn Fn(&Ui)>>) {
        self.inner.borrow_mut().close_handler = handler;
    }

    /// The close button was pressed: the close handler, or closing at once.
    pub fn user_close(&self) {
        let handler = self.inner.borrow().close_handler.clone();
        match handler {
            Some(handler) => handler(self),
            None => self.request_close(),
        }
    }

    /// The windows asked for with [`open_window`](Self::open_window) since
    /// the last call: the host opens them.
    pub fn take_window_requests(&self) -> Vec<DialogRequest> {
        std::mem::take(&mut self.inner.borrow_mut().dialog_requests)
    }

    /// Whether a menu changed since the last call: the host repaints its
    /// menu windows.
    pub fn take_menu_dirty(&self) -> bool {
        std::mem::take(&mut self.inner.borrow_mut().menu_dirty)
    }

    /// The layout direction of the window: its menus run that way too.
    pub fn layout_direction(&self) -> crate::LayoutDirection {
        self.inner.borrow().layout_direction
    }

    /// Sets the layout direction. Closes the menus showing: they are laid
    /// out in the direction they opened in.
    pub fn set_layout_direction(&self, direction: crate::LayoutDirection) {
        if self.layout_direction() == direction {
            return;
        }
        self.close_menu();
        let mut inner = self.inner.borrow_mut();
        inner.layout_direction = direction;
        inner.dirty = true;
        inner.needs_layout = true;
    }

    /// The size of the window of the menu at `level`.
    pub fn menu_size_at(&self, level: usize) -> Option<Size> {
        let (_, layout) = self.menu_level_layout(level)?;
        Some(layout.size)
    }

    /// The size of the root menu's window.
    pub fn menu_size(&self) -> Option<Size> {
        self.menu_size_at(0)
    }

    /// Where item `index` of the menu at `level` is, in its window.
    pub fn menu_item_rect_at(&self, level: usize, index: usize) -> Option<Rect> {
        let (_, layout) = self.menu_level_layout(level)?;
        layout.rows.get(index).copied()
    }

    /// Where item `index` of the root menu is, in its window.
    pub fn menu_item_rect(&self, index: usize) -> Option<Rect> {
        self.menu_item_rect_at(0, index)
    }

    /// The menu at `level` and where its items are.
    fn menu_level_layout(&self, level: usize) -> Option<(crate::PopupMenu, MenuLayout)> {
        let (menu, direction) = {
            let inner = self.inner.borrow();
            let state = inner.menus.get(level)?;
            (state.menu.clone(), state.popup.direction)
        };
        let layout = self.menu_layout(&menu, direction);
        Some((menu, layout))
    }

    /// The row of the menu at `level` whose submenu is open, if one is.
    fn open_row(&self, level: usize) -> Option<usize> {
        let inner = self.inner.borrow();
        inner.menus.get(level + 1).and_then(|next| next.opened_from)
    }

    fn menu_layout(
        &self,
        menu: &crate::PopupMenu,
        direction: crate::LayoutDirection,
    ) -> MenuLayout {
        let theme = self.theme();
        let font = theme.menu_font();
        let shortcut_font = theme.menu_shortcut_font();
        let line_height = self.measure_text("Ag", &font).height;
        let shortcut_line_height = self.measure_text("Ag", &shortcut_font).height;
        let metrics = menu_metrics(&*theme, menu);
        let frame = metrics.padding;
        let padding = metrics.item_padding;
        let margin = metrics.item_margin;
        let mut label_width: f32 = 0.0;
        let mut shortcut_column: f32 = 0.0;
        let mut check_width: f32 = 0.0;
        let mut icon_column: f32 = 0.0;
        let mut submenus = false;
        for item in menu.items() {
            match item {
                crate::MenuItem::Action(action) => {
                    label_width = label_width.max(self.measure_text(&action.label(), &font).width);
                    if action.is_checkable() {
                        check_width = metrics.check_width;
                    }
                    if action
                        .icon_name()
                        .is_some_and(|name| self.icon(&name, theme.icon_size()).is_some())
                    {
                        icon_column = icon_column.max(theme.icon_size() as f32 + theme.icon_gap());
                    }
                    if let Some(text) = self.menu_shortcut(&*theme, action) {
                        let width = self.measure_text(&text, &shortcut_font).width;
                        shortcut_column = shortcut_column.max(width);
                    }
                }
                crate::MenuItem::Submenu(submenu) => {
                    submenus = true;
                    label_width = label_width.max(self.measure_text(&submenu.label(), &font).width);
                }
                crate::MenuItem::Separator => {}
            }
        }
        let shortcuts = if shortcut_column > 0.0 {
            metrics.shortcut_gap + shortcut_column
        } else {
            0.0
        };
        let arrow = if submenus {
            metrics.submenu_arrow_width
        } else {
            0.0
        };
        let left = frame.width + 1.0;
        let width = (2.0 * (padding.width + margin.width)
            + check_width
            + icon_column
            + label_width
            + shortcuts
            + arrow)
            .ceil();
        let width = width.max(menu.least_width() - 2.0 * left);
        let item_height = (line_height + 2.0 * padding.height)
            .max(metrics.item_min_height)
            .ceil()
            + 2.0 * margin.height;
        let mut y = frame.height + 1.0;
        let mut rows: Vec<Rect> = menu
            .items()
            .iter()
            .map(|item| {
                let height = match item {
                    crate::MenuItem::Action(_) | crate::MenuItem::Submenu(_) => item_height,
                    crate::MenuItem::Separator => metrics.separator_height,
                };
                let row = Rect::new(left, y, width, height);
                y += height;
                row
            })
            .collect();
        let size = Size::new(width + 2.0 * left, (y + frame.height + 1.0).ceil());
        if direction.is_rtl() {
            // Laid out left to right, then mirrored once.
            let within = Rect::new(0.0, 0.0, size.width, size.height);
            for row in &mut rows {
                *row = row.mirrored(within);
            }
        }
        MenuLayout {
            size,
            rows,
            line_height,
            shortcut_line_height,
            shortcut_column,
            check_width,
            icon_column,
        }
    }

    /// The shortcut a menu shows for `action`: its first, unless the theme
    /// shows none.
    fn menu_shortcut(&self, theme: &dyn Theme, action: &crate::Action) -> Option<String> {
        if !theme.menu_metrics().shows_shortcuts {
            return None;
        }
        let shortcuts = action.shortcut_list();
        let platform = crate::KeyPlatform::native();
        shortcuts.first().map(|shortcut| shortcut.text(platform))
    }

    /// Paints the menu at `level` into `rasterizer`, as a whole frame of
    /// [`menu_size_at`](Self::menu_size_at).
    pub fn paint_menu_at(&self, level: usize, rasterizer: &mut dyn TextRasterizer) {
        let Some((menu, layout)) = self.menu_level_layout(level) else {
            return;
        };
        let highlighted = self.menu_highlighted_at(level);
        // A row whose submenu is open is highlighted too.
        let open = self.open_row(level);
        let theme = self.theme();
        let font = theme.menu_font();
        let shortcut_font = theme.menu_shortcut_font();
        let metrics = menu_metrics(&*theme, &menu);
        let list = menu.menu_kind() == crate::MenuKind::List;
        let direction = self
            .inner
            .borrow()
            .menus
            .get(level)
            .map(|state| state.popup.direction)
            .unwrap_or_default();
        let mnemonics = match metrics.mnemonics {
            crate::theme::MnemonicDisplay::Always => true,
            crate::theme::MnemonicDisplay::WithAlt => self.modifiers().alt,
            crate::theme::MnemonicDisplay::Never => false,
        };
        rasterizer.begin_frame(layout.size);
        let size = layout.size;
        let window = Rect::new(0.0, 0.0, size.width, size.height);
        if list {
            rasterizer.clear(theme.list_background());
            theme.draw_list_frame(rasterizer, window);
        } else {
            rasterizer.clear(theme.menu_background());
            theme.draw_menu_frame(rasterizer, window);
        }
        for (index, (item, row)) in menu.items().iter().zip(&layout.rows).enumerate() {
            let (label, mnemonic_index, shortcut, submenu, enabled, checked) = match item {
                crate::MenuItem::Action(action) => (
                    action.label(),
                    action.mnemonic_index(),
                    self.menu_shortcut(&*theme, action),
                    false,
                    action.is_enabled(),
                    action.is_checkable().then(|| action.is_checked()),
                ),
                crate::MenuItem::Submenu(submenu) => (
                    submenu.label(),
                    submenu.mnemonic_index(),
                    None,
                    true,
                    submenu.is_enabled(),
                    None,
                ),
                crate::MenuItem::Separator => {
                    theme.draw_menu_separator(rasterizer, *row);
                    continue;
                }
            };
            let label_width = self.measure_text(&label, &font).width;
            let mnemonic = mnemonic_index.filter(|_| mnemonics).map(|at| {
                let before = self.measure_text(&label[..at], &font).width;
                let letter = label[at..].chars().next().unwrap_or(' ').to_string();
                (before, self.measure_text(&letter, &font).width)
            });
            let shortcut_width = shortcut
                .as_ref()
                .map_or(0.0, |text| self.measure_text(text, &shortcut_font).width);
            let icon_image = match item {
                crate::MenuItem::Action(action) => action
                    .icon_name()
                    .and_then(|name| self.icon(&name, theme.icon_size())),
                _ => None,
            };
            let icon = icon_image.as_ref().map(|image| crate::theme::Icon {
                image,
                size: theme.icon_size() as f32,
            });
            let spec = crate::theme::MenuItemSpec {
                label: &label,
                mnemonic,
                shortcut: shortcut.as_deref(),
                shortcut_width,
                shortcut_column: layout.shortcut_column,
                enabled,
                checked,
                check_width: layout.check_width,
                highlighted: highlighted == Some(index) || open == Some(index),
                font: font.clone(),
                line_height: layout.line_height,
                shortcut_line_height: layout.shortcut_line_height,
                item_padding: metrics.item_padding,
                submenu,
                direction,
                label_width,
                icon,
                icon_column: layout.icon_column,
            };
            theme.draw_menu_item(rasterizer, *row, &spec);
        }
    }

    /// Paints the root menu into `rasterizer`: see
    /// [`paint_menu_at`](Self::paint_menu_at).
    pub fn paint_menu(&self, rasterizer: &mut dyn TextRasterizer) {
        self.paint_menu_at(0, rasterizer);
    }

    /// An event of the root menu's window, in its coordinates: see
    /// [`menu_event_at`](Self::menu_event_at).
    pub fn menu_event(&self, event: Event) {
        self.menu_event_at(0, event);
    }

    /// An event of the window of the menu at `level`, in its coordinates:
    /// the pointer highlights items, releasing a button triggers one or
    /// opens a submenu. Keys go to [`dispatch`](Self::dispatch), as ever.
    pub fn menu_event_at(&self, level: usize, event: Event) {
        match event {
            Event::CursorMoved { position } => {
                let index = self.menu_item_at(level, position);
                self.set_menu_highlight(level, index);
                self.menu_hover(level, index);
            }
            Event::CursorLeft => {
                // A submenu open keeps its row highlighted: the way to it.
                let index = self.open_row(level);
                self.set_menu_highlight(level, index);
                self.menu_hover(level, None);
            }
            Event::MouseUp { position, .. } => {
                if let Some(index) = self.menu_item_at(level, position) {
                    self.activate_or_open(level, index);
                }
            }
            Event::KeyDown { .. } | Event::KeyUp { .. } | Event::TextInput(_) => {
                self.dispatch(event);
            }
            _ => {}
        }
    }

    /// The enabled item of the menu at `level` at `position`, in its window.
    fn menu_item_at(&self, level: usize, position: Point) -> Option<usize> {
        let (menu, layout) = self.menu_level_layout(level)?;
        let index = layout.rows.iter().position(|row| row.contains(position))?;
        menu.is_enabled(index).then_some(index)
    }

    fn set_menu_highlight(&self, level: usize, index: Option<usize>) {
        let mut inner = self.inner.borrow_mut();
        let Some(state) = inner.menus.get_mut(level) else {
            return;
        };
        if state.highlighted != index {
            state.highlighted = index;
            inner.menu_dirty = true;
        }
    }

    /// The pointer is over item `index` of the menu at `level` (or over
    /// nothing): a submenu opens once the pointer has rested on its row, and
    /// one open closes once the pointer rests elsewhere.
    fn menu_hover(&self, level: usize, index: Option<usize>) {
        let open = self.open_row(level);
        let wanted = match open {
            // Over the open submenu's row: it stays as it is.
            Some(row) if index == Some(row) => false,
            // Off it, or to another row: it closes or switches once rested.
            Some(_) => true,
            // Nothing open: a submenu opens once the pointer rests on it.
            None => index.is_some_and(|index| self.is_submenu_row(level, index)),
        };
        let timer = self.inner.borrow_mut().menu_timer.take();
        if let Some(timer) = timer {
            self.stop_timer(timer);
        }
        if wanted {
            let timer = self.start_timer(SUBMENU_DELAY, false, move |ui| {
                ui.menu_hover_fired(level);
            });
            self.inner.borrow_mut().menu_timer = Some(timer);
        }
    }

    /// The hover timer of the menu at `level` fired: opens the submenu of
    /// its highlighted row, or closes the submenu open.
    fn menu_hover_fired(&self, level: usize) {
        self.inner.borrow_mut().menu_timer = None;
        let Some(highlighted) = self.menu_highlighted_at(level) else {
            self.close_menus_above(level);
            return;
        };
        if self.is_submenu_row(level, highlighted) {
            self.open_submenu(level, highlighted);
        } else {
            self.close_menus_above(level);
        }
    }

    /// Whether item `index` of the menu at `level` is an enabled submenu.
    fn is_submenu_row(&self, level: usize, index: usize) -> bool {
        let inner = self.inner.borrow();
        inner
            .menus
            .get(level)
            .and_then(|state| state.menu.submenu_at(index))
            .is_some_and(crate::menu::Submenu::is_enabled)
    }

    /// Opens the submenu of item `row` of the menu at `level`, closing
    /// the submenus of that level first; it opens at once if it is not
    /// open already. Returns whether there is a submenu to show.
    fn open_submenu(&self, level: usize, row: usize) -> bool {
        let (submenu, widget, direction, already) = {
            let inner = self.inner.borrow();
            let Some(state) = inner.menus.get(level) else {
                return false;
            };
            let Some(submenu) = state.menu.submenu_at(row) else {
                return false;
            };
            if !submenu.is_enabled() {
                return false;
            }
            let already = inner
                .menus
                .get(level + 1)
                .is_some_and(|next| next.opened_from == Some(row));
            (
                submenu.menu().clone(),
                state.widget.clone(),
                state.popup.direction,
                already,
            )
        };
        if already {
            return true;
        }
        // Where the submenu's first item lines up with the row.
        let Some(rect) = self.menu_item_rect_at(level, row) else {
            return false;
        };
        let padding = {
            let theme = self.theme();
            menu_metrics(&*theme, &submenu).padding.height + 1.0
        };
        let anchor = Rect::new(rect.x, rect.y - padding, rect.width, rect.height);
        self.close_menus_above(level);
        let first = (0..submenu.items().len()).find(|index| submenu.is_enabled(*index));
        {
            let mut inner = self.inner.borrow_mut();
            inner.menu_serial += 1;
            let popup = crate::Popup {
                at: anchor.origin(),
                serial: inner.menu_serial,
                anchor,
                side: crate::menu::PopupSide::After,
                direction,
                level: level + 1,
            };
            inner.menus.push(crate::menu::MenuState {
                menu: submenu,
                widget,
                popup,
                highlighted: first,
                opened_from: Some(row),
            });
            inner.menu_dirty = true;
        }
        true
    }

    /// Acts on item `index` of the menu at `level`: a submenu opens, an
    /// action triggers.
    fn activate_or_open(&self, level: usize, index: usize) {
        if self.is_submenu_row(level, index) {
            self.open_submenu(level, index);
        } else {
            self.activate_menu_item(level, index);
        }
    }

    /// A key while the menus show: it goes to the deepest one; see
    /// [`crate::menu`].
    fn menu_key(&self, key: Key, modifiers: Modifiers) {
        let Some(level) = self.inner.borrow().menus.len().checked_sub(1) else {
            return;
        };
        let (step, end, highlighted, mnemonic, direction, on_step, on_escape) = {
            let inner = self.inner.borrow();
            let Some(state) = inner.menus.get(level) else {
                return;
            };
            let letter = match key {
                Key::Character(c) if !modifiers.ctrl && !modifiers.meta => state.mnemonic(c),
                _ => None,
            };
            (
                [state.step(false), state.step(true)],
                [state.end(true), state.end(false)],
                state.highlighted,
                letter,
                state.popup.direction,
                state.menu.step_callback(),
                state.menu.escape_callback(),
            )
        };
        let forward = key == direction.forward_key();
        let back = key == direction.back_key();
        let in_submenu = level > 0;
        if back && in_submenu {
            // Closes this submenu; its row stays highlighted.
            self.close_menus_above(level - 1);
            return;
        }
        if back {
            if let Some(step_to) = on_step {
                // With the Ui free: the callback opens the neighbour.
                self.close_menu();
                step_to(self, crate::menu::Step::Previous);
            }
            return;
        }
        if forward {
            let row = highlighted;
            if let Some(row) = row.filter(|row| self.is_submenu_row(level, *row)) {
                self.open_submenu(level, row);
            } else if !in_submenu {
                if let Some(step_to) = on_step {
                    self.close_menu();
                    step_to(self, crate::menu::Step::Next);
                }
            }
            return;
        }
        match key {
            Key::Escape => {
                if in_submenu {
                    self.close_menus_above(level - 1);
                } else {
                    self.close_menu();
                    if let Some(escape) = on_escape {
                        escape(self);
                    }
                }
            }
            Key::Up => self.set_menu_highlight(level, step[0]),
            Key::Down => self.set_menu_highlight(level, step[1]),
            Key::Home | Key::PageUp => self.set_menu_highlight(level, end[0]),
            Key::End | Key::PageDown => self.set_menu_highlight(level, end[1]),
            Key::Enter | Key::Space | Key::Character(' ') => {
                if let Some(index) = highlighted {
                    self.activate_or_open(level, index);
                }
            }
            _ => {
                if let Some(index) = mnemonic {
                    self.activate_or_open(level, index);
                }
            }
        }
    }

    /// Closes the menus, then triggers the action of item `index` of the
    /// menu at `level`, with the widget they were opened for.
    fn activate_menu_item(&self, level: usize, index: usize) {
        let (action, widget, closed, timer) = {
            let mut inner = self.inner.borrow_mut();
            let Some(state) = inner.menus.get(level) else {
                return;
            };
            let Some(action) = state.menu.action_at(index).cloned() else {
                return;
            };
            let widget = state.widget.clone();
            inner.menu_dirty = true;
            inner.dirty = true;
            let closed = std::mem::take(&mut inner.menus);
            (action, widget, closed, inner.menu_timer.take())
        };
        if let Some(timer) = timer {
            self.stop_timer(timer);
        }
        action.trigger(self, widget);
        // Closed after its action, as ever: its menus' callbacks run then.
        self.finish_menus(closed);
        self.run_deferred();
    }

    fn dispatch_event(&self, event: &Event) {
        match event {
            Event::CursorMoved { position }
            | Event::MouseDown { position, .. }
            | Event::MouseUp { position, .. }
            | Event::MouseWheel { position, .. } => {
                self.inner.borrow_mut().pointer = Some(*position);
            }
            Event::CursorLeft => self.inner.borrow_mut().pointer = None,
            _ => {}
        }
        if matches!(event, Event::CursorMoved { .. } | Event::CursorLeft) && self.inspector() {
            // It describes the widget under the pointer.
            self.inner.borrow_mut().dirty = true;
        }
        match event {
            Event::CursorMoved { position } => {
                let hit = self.hit_test(*position);
                self.change_hover(hit);
                // While a button is held, the widget that took the press keeps
                // getting the moves, even outside its bounds (drags).
                if let Some(target) = self.capture().or(hit) {
                    self.deliver_chain(target, event);
                }
            }
            Event::MouseDown { position, .. } => {
                let hit = self.hit_test(*position);
                self.change_hover(hit);
                let target = hit.and_then(|hit| self.deliver_chain(hit, event));
                if let Some(target) = target {
                    self.press_interaction(target);
                    self.set_capture(Some(target));
                    // A widget that takes no focus (a toolbar button) leaves
                    // it where it is: Cut cuts from the field still focused.
                    if self.takes_focus(target) {
                        self.set_focus(Some(target));
                    }
                } else if matches!(
                    event,
                    Event::MouseDown {
                        button: crate::MouseButton::Right,
                        ..
                    }
                ) {
                    // Nobody took it: the context menu of the widget under
                    // it, which keeps the focus where it is.
                    if let Some(hit) = hit {
                        self.open_context_menu(hit, *position);
                    }
                } else {
                    self.set_focus(None);
                }
            }
            Event::MouseUp { position, .. } => {
                let hit = self.hit_test(*position);
                self.change_hover(hit);
                let target = self.capture().or(hit);
                if let Some(target) = target {
                    self.deliver_chain(target, event);
                    self.release_interaction(target);
                }
                self.set_capture(None);
            }
            Event::CursorLeft => {
                self.change_hover(None);
            }
            Event::MouseWheel { position, .. } => {
                if let Some(hit) = self.hit_test(*position) {
                    self.deliver_chain(hit, event);
                }
            }
            Event::KeyDown { key, modifiers } => {
                // Actions first (Tab moves the focus through one).
                if !self.run_shortcut(*key, *modifiers)
                    && let Some(focus) = self.focused()
                {
                    self.deliver_chain(focus, event);
                }
            }
            Event::KeyUp { .. } | Event::TextInput(_) => {
                if let Some(focus) = self.focused() {
                    self.deliver_chain(focus, event);
                }
            }
            Event::ModifiersChanged(modifiers) => {
                {
                    let mut inner = self.inner.borrow_mut();
                    // Mnemonics shown while Alt is held.
                    if inner.modifiers.alt != modifiers.alt {
                        inner.dirty = true;
                    }
                    inner.modifiers = *modifiers;
                }
                // And to the focused widget: an input field switches its
                // direction on Ctrl+Shift.
                if let Some(focus) = self.focused() {
                    self.deliver(focus, event);
                }
            }
            Event::FocusGained | Event::FocusLost => {
                self.set_window_active(matches!(event, Event::FocusGained));
                // And to the focused widget: a password's peek ends.
                if let Some(focus) = self.focused() {
                    self.deliver(focus, event);
                }
            }
            // Only ever sent to a widget, by set_focus.
            Event::FocusOut | Event::FocusIn => {}
        }
    }

    fn deliver_chain(&self, target: WidgetId, event: &Event) -> Option<WidgetId> {
        let mut current = Some(target);
        while let Some(id) = current {
            if self.deliver(id, event) {
                return Some(id);
            }
            current = self.parent_of(id);
        }
        None
    }

    fn deliver(&self, id: WidgetId, event: &Event) -> bool {
        self.with_widget(id, |widget, ctx| widget.event(ctx, event))
            .unwrap_or(false)
    }

    /// Runs `f` with widget `id`, taken out of the tree, and a context for
    /// it. `None` when there is no such widget (or it is already out).
    pub(crate) fn with_widget<R>(
        &self,
        id: WidgetId,
        f: impl FnOnce(&mut Box<dyn Widget>, &mut EventCtx) -> R,
    ) -> Option<R> {
        let (mut widget, bounds, enabled, focused, interaction, window_active) = {
            let mut inner = self.inner.borrow_mut();
            let widget = inner.widgets.remove(&id)?;
            let Some(node) = inner.nodes.get(&id) else {
                inner.widgets.insert(id, widget);
                return None;
            };
            let bounds = node.rect;
            let enabled = node.enabled;
            let focused = inner.focus == Some(id);
            let interaction = node.interaction.state;
            let window_active = inner.window_active;
            (widget, bounds, enabled, focused, interaction, window_active)
        };

        let mut ctx = EventCtx {
            ui: self.clone(),
            id,
            bounds,
            state: WidgetState {
                interaction,
                focused,
                enabled,
                window_active,
                checked: false,
                layout_debug: self.inner.borrow().layout_debug,
            },
        };
        let result = f(&mut widget, &mut ctx);

        let mut inner = self.inner.borrow_mut();
        if inner.nodes.contains_key(&id) {
            inner.widgets.insert(id, widget);
        }
        Some(result)
    }

    /// Adds an action of the program's; its shortcuts work anywhere in the
    /// window, and triggering it calls its callback
    /// ([`Action::on_trigger`](crate::Action::on_trigger)). See
    /// [`crate::action`]. Replaces an action with the same id.
    pub fn add_action(&self, action: crate::Action) {
        let mut inner = self.inner.borrow_mut();
        inner.actions.retain(|own| own.id() != action.id());
        inner.actions.push(action);
    }

    /// Removes the program's action `id`.
    pub fn remove_action(&self, id: &str) {
        let mut inner = self.inner.borrow_mut();
        inner.actions.retain(|own| own.id() != id);
    }

    /// Enables or disables the program's action `id`; a disabled action
    /// takes no keys and cannot be triggered.
    pub fn set_action_enabled(&self, id: &str, enabled: bool) {
        let mut inner = self.inner.borrow_mut();
        for own in inner.actions.iter_mut().filter(|own| own.id() == id) {
            own.set_enabled(enabled);
        }
    }

    /// The program's actions.
    pub fn actions(&self) -> Vec<crate::Action> {
        self.inner.borrow().actions.clone()
    }

    /// Triggers action `id`, as its shortcut would: the focused widget's
    /// (or a parent's) of that id, else the program's. Returns whether an
    /// enabled action's callback was called.
    pub fn trigger_action(&self, id: &str) -> bool {
        self.run_action(|action| action.id() == id)
    }

    /// The widgets whose actions a key press reaches: the focused one and
    /// its parents, enabled.
    fn action_chain(&self) -> Vec<WidgetId> {
        let mut chain = Vec::new();
        let inner = self.inner.borrow();
        let mut current = inner.focus;
        while let Some(id) = current {
            let Some(node) = inner.nodes.get(&id) else {
                break;
            };
            if node.enabled {
                chain.push(id);
            }
            current = node.parent;
        }
        chain
    }

    /// Triggers the first enabled action `wanted` picks; see
    /// [`crate::action`] for the order.
    fn run_action(&self, wanted: impl Fn(&crate::Action) -> bool) -> bool {
        self.run_widget_action(&wanted) || self.run_program_action(&wanted)
    }

    /// Triggers the first enabled action of the focus chain's widgets
    /// `wanted` picks.
    fn run_widget_action(&self, wanted: impl Fn(&crate::Action) -> bool) -> bool {
        for id in self.action_chain() {
            let found = {
                let inner = self.inner.borrow();
                // The program's first: they win a shortcut both have.
                let added = inner.nodes.get(&id).map(|node| node.actions.clone());
                let own = inner.widgets.get(&id).map(|widget| widget.actions());
                added
                    .into_iter()
                    .flatten()
                    .chain(own.into_iter().flatten())
                    .find(|action| action.is_enabled() && action.is_visible() && wanted(action))
            };
            if let Some(action) = found {
                let widget = WidgetHandle::new(self.clone(), id);
                return action.trigger(self, Some(widget));
            }
        }
        false
    }

    /// The shown and enabled widgets, in tree order.
    fn shown_enabled_ids(&self) -> Vec<WidgetId> {
        let inner = self.inner.borrow();
        let mut found = Vec::new();
        let mut stack: Vec<WidgetId> = inner.root.into_iter().collect();
        while let Some(id) = stack.pop() {
            let Some(node) = inner.nodes.get(&id) else {
                continue;
            };
            if node.visible && node.enabled {
                found.push(id);
                stack.extend(node.children.iter().rev());
            }
        }
        found
    }

    /// The actions the shown and enabled widgets offer the whole window
    /// ([`Widget::window_actions`]), in tree order.
    fn window_action_list(&self) -> Vec<(WidgetId, crate::Action)> {
        let ids = self.shown_enabled_ids();
        let inner = self.inner.borrow();
        ids.into_iter()
            .flat_map(|id| {
                inner
                    .widgets
                    .get(&id)
                    .map(|widget| widget.window_actions())
                    .unwrap_or_default()
                    .into_iter()
                    .map(move |action| (id, action))
            })
            .collect()
    }

    /// F10, or Alt pressed and released alone: the first shown and enabled
    /// widget that does something for it ([`Widget::activate_menu_keys`])
    /// takes it.
    fn run_menu_keys(&self) -> bool {
        for id in self.shown_enabled_ids() {
            if self.with_widget(id, |widget, ctx| widget.activate_menu_keys(ctx)) == Some(true) {
                return true;
            }
        }
        false
    }

    /// Triggers the first enabled action of the shown widgets' window
    /// actions `wanted` picks ([`Widget::window_actions`]).
    fn run_window_action(&self, wanted: impl Fn(&crate::Action) -> bool) -> bool {
        let found = self
            .window_action_list()
            .into_iter()
            .find(|(_, action)| action.is_enabled() && action.is_visible() && wanted(action));
        match found {
            Some((id, action)) => {
                let widget = WidgetHandle::new(self.clone(), id);
                action.trigger(self, Some(widget))
            }
            None => false,
        }
    }

    /// Triggers the first enabled action of the program's `wanted` picks.
    fn run_program_action(&self, wanted: impl Fn(&crate::Action) -> bool) -> bool {
        let found = {
            let inner = self.inner.borrow();
            inner
                .actions
                .iter()
                .find(|action| action.is_enabled() && action.is_visible() && wanted(action))
                .cloned()
        };
        found.is_some_and(|action| action.trigger(self, None))
    }

    /// Runs the action a key press is the shortcut of, or the program's
    /// action it is the mnemonic of (a widget's work only in menus).
    fn run_shortcut(&self, key: Key, modifiers: Modifiers) -> bool {
        #[cfg(debug_assertions)]
        self.log_key_collision(key, modifiers);
        self.run_action(|action| action.matches_shortcut(key, modifiers))
            || self.run_window_action(|action| action.matches_shortcut(key, modifiers))
            || self.run_program_action(|action| action.matches_mnemonic(key, modifiers))
            || self.run_widget_mnemonic(key, modifiers)
    }

    /// Activates the first shown and enabled widget, in tree order, whose
    /// mnemonic ([`Widget::mnemonic`]) is Alt and the key pressed.
    // FIXME: "run" is it the best verb?
    fn run_widget_mnemonic(&self, key: Key, modifiers: Modifiers) -> bool {
        let Key::Character(pressed) = key else {
            return false;
        };
        let letter = pressed.to_lowercase().next().unwrap_or(pressed);
        for id in self.mnemonic_widgets(key, modifiers) {
            let done = self.with_widget(id, |widget, ctx| {
                widget.activate_mnemonic_letter(ctx, letter)
            });
            if done == Some(true) {
                return true;
            }
        }
        false
    }

    /// The shown and enabled widgets, in tree order, whose mnemonic
    /// ([`Widget::mnemonic`]) is Alt and the key pressed.
    fn mnemonic_widgets(&self, key: Key, modifiers: Modifiers) -> Vec<WidgetId> {
        let Key::Character(pressed) = key else {
            return Vec::new();
        };
        if modifiers != Modifiers::ALT {
            return Vec::new();
        }
        let candidates = {
            let inner = self.inner.borrow();
            let mut found = Vec::new();
            let mut stack: Vec<WidgetId> = inner.root.into_iter().collect();
            while let Some(id) = stack.pop() {
                let Some(node) = inner.nodes.get(&id) else {
                    continue;
                };
                let matches = inner.widgets.get(&id).is_some_and(|widget| {
                    widget
                        .mnemonics()
                        .into_iter()
                        .any(|own| pressed.to_lowercase().eq(own.to_lowercase()))
                });
                if matches {
                    found.push(id);
                }
                stack.extend(node.children.iter().rev());
            }
            found
        };
        candidates
            .into_iter()
            .filter(|id| {
                let handle = WidgetHandle::new(self.clone(), *id);
                handle.is_shown() && handle.is_enabled()
            })
            .collect()
    }

    /// Everything a key press may go to, in the order it is offered: the
    /// focus chain's actions it is the shortcut of, then the program's, the
    /// program's actions it is the mnemonic of, the widgets it is the
    /// mnemonic of. Only those that can take it now: enabled and shown.
    fn key_claimants(&self, key: Key, modifiers: Modifiers) -> Vec<String> {
        // Its title, id and shortcuts: `"Focus Next" (focus.next, Tab)`.
        let describe = |action: &crate::Action| {
            let mut about = vec![action.id().to_string()];
            about.extend(action.shortcut_list().iter().map(ToString::to_string));
            format!("\"{}\" ({})", action.label(), about.join(", "))
        };
        let widget_name = |id: WidgetId| {
            let inner = self.inner.borrow();
            let name = inner
                .widgets
                .get(&id)
                .map_or("?", |widget| widget.type_name());
            let rect = inner
                .nodes
                .get(&id)
                .map(|node| node.rect)
                .unwrap_or(Rect::ZERO);
            format!(
                "{name} #{} at {},{} {}x{}",
                id.0, rect.x, rect.y, rect.width, rect.height
            )
        };
        let usable = |action: &crate::Action| action.is_enabled() && action.is_visible();
        let mut claimants = Vec::new();

        for id in self.action_chain() {
            let actions = {
                let inner = self.inner.borrow();
                let added = inner.nodes.get(&id).map(|node| node.actions.clone());
                let own = inner.widgets.get(&id).map(|widget| widget.actions());
                added
                    .into_iter()
                    .flatten()
                    .chain(own.into_iter().flatten())
                    .collect::<Vec<_>>()
            };
            for action in actions {
                if usable(&action) && action.matches_shortcut(key, modifiers) {
                    let owner = widget_name(id);
                    claimants.push(format!(
                        "shortcut of {owner}'s action {}",
                        describe(&action)
                    ));
                }
            }
        }
        let program = self.inner.borrow().actions.clone();
        for action in &program {
            if usable(action) && action.matches_shortcut(key, modifiers) {
                claimants.push(format!(
                    "shortcut of the window's action {}",
                    describe(action)
                ));
            }
        }
        // A window action also in the program's is the same action: once.
        for (id, action) in self.window_action_list() {
            let in_program = program.iter().any(|own| own.same(&action));
            if !in_program && usable(&action) && action.matches_shortcut(key, modifiers) {
                let owner = widget_name(id);
                claimants.push(format!(
                    "shortcut of the window, from {owner}: {}",
                    describe(&action)
                ));
            }
        }
        for action in &program {
            if usable(action) && action.matches_mnemonic(key, modifiers) {
                claimants.push(format!(
                    "mnemonic of the window's action {}",
                    describe(action)
                ));
            }
        }
        for id in self.mnemonic_widgets(key, modifiers) {
            claimants.push(format!("mnemonic of {}", widget_name(id)));
        }
        claimants
    }

    /// Debug builds: a key press more than one thing wants is printed, with
    /// all of them, the first being the one that gets it (a widget's
    /// mnemonic that does nothing lets the next have it).
    #[cfg(debug_assertions)]
    fn log_key_collision(&self, key: Key, modifiers: Modifiers) {
        let claimants = self.key_claimants(key, modifiers);
        if claimants.len() < 2 {
            return;
        }
        let pressed = crate::Shortcut::new(modifiers, key);
        eprintln!("svision: {pressed} collides, the first takes it:");
        for (index, claimant) in claimants.iter().enumerate() {
            eprintln!("svision:   {}. {claimant}", index + 1);
        }
    }
}

fn clear_if_removed(slot: &mut Option<WidgetId>, removed: &[WidgetId]) {
    if let Some(value) = *slot {
        if removed.contains(&value) {
            *slot = None;
        }
    }
}

fn alloc_node(inner: &mut UiInner, widget: Box<dyn Widget>, parent: Option<WidgetId>) -> WidgetId {
    let id = WidgetId(inner.next_id);
    inner.next_id += 1;
    let enabled = widget.starts_enabled();
    inner.nodes.insert(
        id,
        Node {
            parent,
            children: Vec::new(),
            rect: Rect::ZERO,
            visible: true,
            enabled,
            interaction: ButtonStateHandler::new(),
            cursor: None,
            tooltip: None,
            context_menu: None,
            actions: Vec::new(),
        },
    );
    inner.widgets.insert(id, widget);
    id
}

/// A cheap, cloneable reference to a widget in a [`Ui`].
#[derive(Clone)]
pub struct WidgetHandle {
    ui: Ui,
    id: WidgetId,
}

/// A widget owns a callback ([`crate::Action::connect_with_owner`]) until
/// it is removed from the tree, or its `Ui` is dropped.
impl crate::action::ActionOwner for WidgetHandle {
    fn alive(&self) -> Rc<dyn Fn() -> bool> {
        let ui = Rc::downgrade(&self.ui.inner);
        let id = self.id;
        Rc::new(move || {
            ui.upgrade()
                .is_some_and(|inner| inner.borrow().nodes.contains_key(&id))
        })
    }
}

impl fmt::Debug for WidgetHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WidgetHandle")
            .field("id", &self.id)
            .field("valid", &self.is_valid())
            .finish()
    }
}

impl WidgetHandle {
    pub(crate) fn new(ui: Ui, id: WidgetId) -> Self {
        Self { ui, id }
    }

    pub fn id(&self) -> WidgetId {
        self.id
    }

    pub fn ui(&self) -> &Ui {
        &self.ui
    }

    pub fn is_valid(&self) -> bool {
        self.ui.is_valid(self.id)
    }

    /// Read-only access to the type-erased widget.
    pub fn with<R>(&self, f: impl FnOnce(&dyn Widget) -> R) -> Option<R> {
        let inner = self.ui.inner.borrow();
        inner.widgets.get(&self.id).map(|widget| f(widget.as_ref()))
    }

    /// Mutable access to the type-erased widget. Does not invalidate; see [`edit`](Self::edit).
    pub fn with_mut<R>(&self, f: impl FnOnce(&mut dyn Widget) -> R) -> Option<R> {
        let mut inner = self.ui.inner.borrow_mut();
        inner
            .widgets
            .get_mut(&self.id)
            .map(|widget| f(widget.as_mut()))
    }

    pub fn with_concrete<T: Widget, R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        self.with(|widget| widget.find::<T>().map(f)).flatten()
    }

    /// Mutates a concrete widget type and schedules a repaint + relayout.
    /// Changes the widget. The window is redrawn only if the widget is
    /// shown (see [`WidgetHandle::is_shown`]): a widget on a hidden tab page
    /// can change without costing a redraw, and is painted as it is when the
    /// page is shown.
    /// Changes the widget. `f` runs while the Ui is borrowed: it must not call
    /// the Ui (anything that reads it panics), so read what it needs first.
    pub fn edit<T: Widget, R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        let result = {
            let mut inner = self.ui.inner.borrow_mut();
            let widget = inner.widgets.get_mut(&self.id)?;
            f(widget.find_mut::<T>()?)
        };
        if self.is_shown() {
            self.ui.invalidate();
        } else {
            // Its size may have changed: lay out on the next redraw.
            self.ui.inner.borrow_mut().needs_layout = true;
        }
        Some(result)
    }

    pub fn cast<T: Widget>(&self) -> Option<TypedWidgetHandle<T>> {
        let inner = self.ui.inner.borrow();
        let widget = inner.widgets.get(&self.id)?;
        if widget.find::<T>().is_some() {
            Some(TypedWidgetHandle {
                handle: self.clone(),
                _marker: PhantomData,
            })
        } else {
            None
        }
    }

    pub fn invalidate(&self) {
        self.ui.invalidate();
    }

    pub fn request_focus(&self) {
        self.ui.set_focus(Some(self.id));
    }

    pub fn is_focused(&self) -> bool {
        self.ui.focused() == Some(self.id)
    }

    pub fn set_visible(&self, visible: bool) {
        let mut inner = self.ui.inner.borrow_mut();
        if let Some(node) = inner.nodes.get_mut(&self.id) {
            if node.visible != visible {
                node.visible = visible;
                inner.dirty = true;
            }
        }
    }

    pub fn is_visible(&self) -> bool {
        self.ui
            .inner
            .borrow()
            .nodes
            .get(&self.id)
            .map(|node| node.visible)
            .unwrap_or(false)
    }

    /// Whether the widget is on screen: it and all its parents are visible.
    /// [`WidgetHandle::is_visible`] looks at the widget's own flag only.
    pub fn is_shown(&self) -> bool {
        let inner = self.ui.inner.borrow();
        let mut id = Some(self.id);
        while let Some(current) = id {
            match inner.nodes.get(&current) {
                Some(node) if node.visible => id = node.parent,
                _ => return false,
            }
        }
        true
    }

    /// Sets the cursor shape over this widget, over the widget's own (an
    /// I-beam over a text field, for instance). On a container it applies
    /// to the widgets inside that have none of their own. `None` goes back
    /// to the widget's own shape.
    pub fn set_cursor_shape(&self, cursor: Option<CursorShape>) {
        if let Some(node) = self.ui.inner.borrow_mut().nodes.get_mut(&self.id) {
            node.cursor = cursor;
        }
    }

    /// The shape set with [`WidgetHandle::set_cursor_shape`].
    pub fn cursor_shape(&self) -> Option<CursorShape> {
        let inner = self.ui.inner.borrow();
        inner.nodes.get(&self.id).and_then(|node| node.cursor)
    }

    /// Sets the tooltip shown when the pointer rests on this widget, or on
    /// a widget inside it without one; see [`crate::tooltip`]. Empty: none.
    /// A tooltip showing changes with it.
    pub fn set_tooltip(&self, text: impl Into<String>) {
        let text = text.into();
        let mut inner = self.ui.inner.borrow_mut();
        let Some(node) = inner.nodes.get_mut(&self.id) else {
            return;
        };
        node.tooltip = (!text.is_empty()).then(|| text.clone());
        inner.tooltip.set_text(self.id, &text);
    }

    /// Sets the menu a right click on the widget opens: it wins over the
    /// widget's own ([`Widget::context_menu`]).
    pub fn set_context_menu(&self, menu: crate::PopupMenu) {
        if let Some(node) = self.ui.inner.borrow_mut().nodes.get_mut(&self.id) {
            node.context_menu = Some(menu);
        }
    }

    /// The actions the program added to the widget itself
    /// ([`add_action`](Self::add_action)), not those it has of its own.
    pub(crate) fn added_actions(&self) -> Vec<crate::Action> {
        self.ui
            .inner
            .borrow()
            .nodes
            .get(&self.id)
            .map(|node| node.actions.clone())
            .unwrap_or_default()
    }

    /// The cursor shape the program set for the widget
    /// ([`set_cursor_shape`](Self::set_cursor_shape)).
    pub(crate) fn node_cursor(&self) -> Option<CursorShape> {
        self.ui
            .inner
            .borrow()
            .nodes
            .get(&self.id)
            .and_then(|node| node.cursor)
    }

    /// The menu the program gave the widget, if any
    /// ([`set_context_menu`](Self::set_context_menu)).
    pub fn context_menu(&self) -> Option<crate::PopupMenu> {
        self.ui
            .inner
            .borrow()
            .nodes
            .get(&self.id)
            .and_then(|node| node.context_menu.clone())
    }

    /// The widget's actions, for a menu: its own ([`Widget::actions`]),
    /// then those the program added ([`add_action`](Self::add_action)).
    pub fn actions(&self) -> Vec<crate::Action> {
        let inner = self.ui.inner.borrow();
        let own = inner.widgets.get(&self.id).map(|widget| widget.actions());
        let added = inner.nodes.get(&self.id).map(|node| node.actions.clone());
        own.into_iter()
            .flatten()
            .chain(added.into_iter().flatten())
            .collect()
    }

    /// Adds `action` to the widget, whatever widget it is: its shortcuts
    /// work while the widget, or one inside it, has the focus, before the
    /// widget's own actions (so one can take a shortcut over from them).
    /// Its callback gets the widget in the [`ActionCtx`](crate::ActionCtx).
    /// Replaces an action of the same id added before; goes when the widget
    /// is removed. See [`crate::action`].
    pub fn add_action(&self, action: crate::Action) {
        let mut inner = self.ui.inner.borrow_mut();
        if let Some(node) = inner.nodes.get_mut(&self.id) {
            node.actions.retain(|own| own.id() != action.id());
            node.actions.push(action);
        }
    }

    /// Removes the action `id` the program added to the widget. Returns
    /// whether it was there; the widget's own actions stay.
    pub fn remove_action(&self, id: &str) -> bool {
        let mut inner = self.ui.inner.borrow_mut();
        let Some(node) = inner.nodes.get_mut(&self.id) else {
            return false;
        };
        let before = node.actions.len();
        node.actions.retain(|own| own.id() != id);
        node.actions.len() != before
    }

    /// The widget's action `id`, shared with the widget: connect callbacks
    /// to it.
    pub fn action(&self, id: &str) -> Option<crate::Action> {
        self.actions().into_iter().find(|action| action.id() == id)
    }

    /// Triggers the widget's action `id`, as a menu does: calls its
    /// callback if it is enabled. Returns whether it was called.
    pub fn trigger_action(&self, id: &str) -> bool {
        let action = self.actions().into_iter().find(|action| action.id() == id);
        action.is_some_and(|action| action.trigger(&self.ui, Some(self.clone())))
    }

    /// The tooltip set with [`WidgetHandle::set_tooltip`].
    pub fn tooltip(&self) -> Option<String> {
        let inner = self.ui.inner.borrow();
        inner
            .nodes
            .get(&self.id)
            .and_then(|node| node.tooltip.clone())
    }

    pub fn set_enabled(&self, enabled: bool) {
        let mut inner = self.ui.inner.borrow_mut();
        if let Some(node) = inner.nodes.get_mut(&self.id) {
            if node.enabled != enabled {
                node.enabled = enabled;
                inner.dirty = true;
            }
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.ui
            .inner
            .borrow()
            .nodes
            .get(&self.id)
            .map(|node| node.enabled)
            .unwrap_or(false)
    }

    pub fn parent(&self) -> Option<WidgetHandle> {
        self.ui
            .inner
            .borrow()
            .nodes
            .get(&self.id)
            .and_then(|node| node.parent)
            .map(|id| WidgetHandle::new(self.ui.clone(), id))
    }

    pub fn children(&self) -> Vec<WidgetHandle> {
        let inner = self.ui.inner.borrow();
        inner
            .nodes
            .get(&self.id)
            .map(|node| {
                node.children
                    .iter()
                    .map(|id| WidgetHandle::new(self.ui.clone(), *id))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn child_count(&self) -> usize {
        self.ui
            .inner
            .borrow()
            .nodes
            .get(&self.id)
            .map(|node| node.children.len())
            .unwrap_or(0)
    }

    pub fn bounds(&self) -> Rect {
        self.ui
            .inner
            .borrow()
            .nodes
            .get(&self.id)
            .map(|node| node.rect)
            .unwrap_or(Rect::ZERO)
    }

    pub fn remove(&self) {
        self.ui.remove(self);
    }
}

/// A [`WidgetHandle`] statically narrowed to a concrete widget type.
pub struct TypedWidgetHandle<T: Widget> {
    handle: WidgetHandle,
    _marker: PhantomData<fn() -> T>,
}

impl<T: Widget> crate::action::ActionOwner for TypedWidgetHandle<T> {
    fn alive(&self) -> Rc<dyn Fn() -> bool> {
        self.handle.alive()
    }
}

impl<T: Widget> Clone for TypedWidgetHandle<T> {
    fn clone(&self) -> Self {
        Self {
            handle: self.handle.clone(),
            _marker: PhantomData,
        }
    }
}

impl<T: Widget> fmt::Debug for TypedWidgetHandle<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TypedWidgetHandle")
            .field("id", &self.handle.id)
            .finish()
    }
}

impl<T: Widget> TypedWidgetHandle<T> {
    pub fn handle(&self) -> WidgetHandle {
        self.handle.clone()
    }

    pub fn id(&self) -> WidgetId {
        self.handle.id
    }

    pub fn is_valid(&self) -> bool {
        self.handle.is_valid()
    }

    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.handle
            .with_concrete(f)
            .expect("typed widget handle points to a removed or retyped widget")
    }

    /// Changes the widget; see [`WidgetHandle::edit`](crate::WidgetHandle::edit)
    /// for what `f` may not do.
    pub fn edit<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        self.handle
            .edit(f)
            .expect("typed widget handle points to a removed or retyped widget")
    }

    pub fn invalidate(&self) {
        self.handle.invalidate();
    }

    pub fn request_focus(&self) {
        self.handle.request_focus();
    }

    pub fn is_focused(&self) -> bool {
        self.handle.is_focused()
    }

    pub fn set_visible(&self, visible: bool) {
        self.handle.set_visible(visible);
    }

    pub fn is_visible(&self) -> bool {
        self.handle.is_visible()
    }

    pub fn is_shown(&self) -> bool {
        self.handle.is_shown()
    }

    pub fn set_cursor_shape(&self, cursor: Option<CursorShape>) {
        self.handle.set_cursor_shape(cursor);
    }

    pub fn cursor_shape(&self) -> Option<CursorShape> {
        self.handle.cursor_shape()
    }

    pub fn set_tooltip(&self, text: impl Into<String>) {
        self.handle.set_tooltip(text);
    }

    pub fn tooltip(&self) -> Option<String> {
        self.handle.tooltip()
    }

    pub fn actions(&self) -> Vec<crate::Action> {
        self.handle.actions()
    }

    pub fn trigger_action(&self, id: &str) -> bool {
        self.handle.trigger_action(id)
    }

    pub fn add_action(&self, action: crate::Action) {
        self.handle.add_action(action)
    }

    pub fn remove_action(&self, id: &str) -> bool {
        self.handle.remove_action(id)
    }

    pub fn action(&self, id: &str) -> Option<crate::Action> {
        self.handle.action(id)
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.handle.set_enabled(enabled);
    }

    pub fn is_enabled(&self) -> bool {
        self.handle.is_enabled()
    }

    pub fn bounds(&self) -> Rect {
        self.handle.bounds()
    }

    pub fn parent(&self) -> Option<WidgetHandle> {
        self.handle.parent()
    }

    pub fn children(&self) -> Vec<WidgetHandle> {
        self.handle.children()
    }

    pub fn remove(&self) {
        self.handle.remove();
    }
}

fn process_auto_repeat_node(ui: &Ui, id: WidgetId, now: Instant, next: &mut Option<Instant>) {
    let (mut widget, node, children, focus, window_active, layout_debug) = {
        let mut inner = ui.inner.borrow_mut();
        let Some(widget) = inner.widgets.remove(&id) else {
            let children = inner
                .nodes
                .get(&id)
                .map(|node| node.children.clone())
                .unwrap_or_default();
            drop(inner);
            process_auto_repeat_children(ui, children, now, next);
            return;
        };
        let node = inner.nodes.get(&id).cloned();
        let children = node
            .as_ref()
            .map(|node| node.children.clone())
            .unwrap_or_default();
        let focus = inner.focus;
        let window_active = inner.window_active;
        let layout_debug = inner.layout_debug;
        (widget, node, children, focus, window_active, layout_debug)
    };

    let interaction = node
        .as_ref()
        .map(|node| node.interaction.state)
        .unwrap_or_default();
    let enabled = node.as_ref().map(|node| node.enabled).unwrap_or(true);
    let focused = focus == Some(id);
    let bounds = node.as_ref().map(|node| node.rect).unwrap_or(Rect::ZERO);
    let mut ctx = EventCtx {
        ui: ui.clone(),
        id,
        bounds,
        state: WidgetState {
            interaction,
            focused,
            enabled,
            window_active,
            checked: false,
            layout_debug,
        },
    };

    let mut handled_deadline = None;
    if let Some(button) = widget.find_mut::<crate::Button>() {
        if let Some(deadline) = button.auto_repeat_tick(&mut ctx, now) {
            handled_deadline = Some(deadline);
        }
        if let Some(deadline) = button.click_animation_tick(&mut ctx, now) {
            handled_deadline = Some(handled_deadline.map_or(deadline, |d| d.min(deadline)));
        }
    }
    if let Some(scrollbar) = widget.find_mut::<crate::ScrollBar>() {
        if let Some(deadline) = scrollbar.auto_repeat_tick(&mut ctx, now) {
            handled_deadline = Some(deadline);
        }
    }
    if let Some(status_bar) = widget.find_mut::<crate::StatusBar>() {
        if let Some(deadline) = status_bar.animation_tick(&mut ctx, now) {
            handled_deadline = Some(deadline);
        }
    }
    if let Some(spin_box) = widget.find_mut::<crate::SpinBox>() {
        if let Some(deadline) = spin_box.auto_repeat_tick(&mut ctx, now) {
            handled_deadline = Some(deadline);
        }
    }
    if let Some(list_view) = widget.find_mut::<crate::ListView>() {
        if let Some(deadline) = list_view.auto_repeat_tick(&mut ctx, now) {
            handled_deadline = Some(deadline);
        }
    }
    if let Some(image_view) = widget.find_mut::<crate::ImageView>() {
        if let Some(deadline) = image_view.auto_repeat_tick(&mut ctx, now) {
            handled_deadline = Some(deadline);
        }
    }

    {
        let mut inner = ui.inner.borrow_mut();
        if inner.nodes.contains_key(&id) {
            inner.widgets.insert(id, widget);
        }
    }

    if let Some(deadline) = handled_deadline {
        *next = Some(match *next {
            Some(existing) => existing.min(deadline),
            None => deadline,
        });
    }

    process_auto_repeat_children(ui, children, now, next);
}

fn process_auto_repeat_children(
    ui: &Ui,
    children: Vec<WidgetId>,
    now: Instant,
    next: &mut Option<Instant>,
) {
    for child in children {
        process_auto_repeat_node(ui, child, now, next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Checkbox, Column, Shortcut};

    /// A window with a check box marked `label`.
    fn window(label: &str) -> (Ui, WidgetHandle) {
        let ui = Ui::new();
        ui.set_size(Size::new(300.0, 200.0));
        let column = ui.set_root(Column::new());
        let check = ui.add_child(&column, Checkbox::new(label));
        ui.layout();
        (ui, check)
    }

    #[test]
    fn a_key_one_thing_wants_has_one_claimant() {
        let (ui, _) = window("&Wrap");
        let claimants = ui.key_claimants(Key::Character('w'), Modifiers::ALT);
        assert_eq!(claimants.len(), 1, "{claimants:?}");
        assert!(
            claimants[0].starts_with("mnemonic of Checkbox #"),
            "{claimants:?}"
        );
    }

    #[test]
    fn the_claimants_come_in_the_order_they_get_the_key() {
        let (ui, check) = window("Enable &notifications");
        ui.add_action(
            Action::new("New", "demo.new")
                .shortcut(Shortcut::new(Modifiers::ALT, Key::Character('n'))),
        );
        ui.add_action(Action::new("&Notes", "demo.notes"));
        check.add_action(
            Action::new("Toggle", "check.toggle")
                .shortcut(Shortcut::new(Modifiers::ALT, Key::Character('n'))),
        );
        ui.set_focus(Some(check.id()));
        let claimants = ui.key_claimants(Key::Character('n'), Modifiers::ALT);
        let starts = [
            "shortcut of Checkbox #",
            "shortcut of the window's action \"New\" (demo.new, Alt+N)",
            "mnemonic of the window's action \"Notes\" (demo.notes)",
            "mnemonic of Checkbox #",
        ];
        assert_eq!(claimants.len(), starts.len(), "{claimants:?}");
        for (claimant, start) in claimants.iter().zip(starts) {
            assert!(claimant.starts_with(start), "{claimant} / {start}");
        }
        assert!(
            claimants[0].ends_with("action \"Toggle\" (check.toggle, Alt+N)"),
            "{claimants:?}"
        );
    }

    #[test]
    fn disabled_and_hidden_ones_are_no_claimants() {
        let (ui, check) = window("Enable &notifications");
        check.set_enabled(false);
        let claimants = ui.key_claimants(Key::Character('n'), Modifiers::ALT);
        assert!(claimants.is_empty(), "{claimants:?}");
        check.set_enabled(true);
        check.set_visible(false);
        let claimants = ui.key_claimants(Key::Character('n'), Modifiers::ALT);
        assert!(claimants.is_empty(), "{claimants:?}");
    }

    #[test]
    fn the_windows_own_actions_take_tab_not_letters() {
        let (ui, _) = window("x");
        for letter in 'a'..='z' {
            let claimants = ui.key_claimants(Key::Character(letter), Modifiers::ALT);
            assert!(claimants.is_empty(), "Alt+{letter}: {claimants:?}");
        }
        let claimants = ui.key_claimants(Key::Tab, Modifiers::NONE);
        assert_eq!(
            claimants,
            ["shortcut of the window's action \"Focus Next\" (focus.next, Tab)"]
        );
        let claimants = ui.key_claimants(Key::Tab, Modifiers::SHIFT);
        assert_eq!(
            claimants,
            ["shortcut of the window's action \"Focus Previous\" (focus.previous, Shift+Tab)"]
        );
    }

    #[test]
    fn the_type_name_has_no_module_path() {
        let (_, check) = window("x");
        assert_eq!(check.with(|widget| widget.type_name()), Some("Checkbox"));
    }
}

/// The layout debug view: an outline around each visible widget, dotted for
/// layouts and tab widgets (a row or column that turned its `debug` off
/// gets none), drawn over the widgets as svision3 draws them.
fn paint_debug_outlines(inner: &UiInner, rasterizer: &mut dyn TextRasterizer) {
    let Some(root) = inner.root else {
        return;
    };
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let Some(node) = inner.nodes.get(&id) else {
            continue;
        };
        if !node.visible {
            continue;
        }
        if let Some(widget) = inner.widgets.get(&id) {
            let row = widget.find::<crate::Row>();
            let column = widget.find::<crate::Column>();
            let tabs = widget.find::<crate::TabWidget>();
            let shown = row.is_none_or(|row| row.debug_enabled())
                && column.is_none_or(|column| column.debug_enabled());
            if shown {
                let dotted = row.is_some() || column.is_some() || tabs.is_some();
                crate::theme::draw_debug_outline(&mut *rasterizer, node.rect, dotted);
            }
        }
        for child in node.children.iter().rev() {
            stack.push(*child);
        }
    }
}
