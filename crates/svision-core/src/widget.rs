// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use std::any::Any;
use std::rc::Rc;

use crate::{
    CursorShape, FontSpec, Insets, Point, Rect, Size,
    action::Action,
    button_state::ButtonState,
    event::Event,
    json::JsonObject,
    text::TextRasterizer,
    theme::Theme,
    ui::{Ui, WidgetHandle, WidgetId},
};

/// Qt-inspired size policy for one dimension.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SizePolicy {
    Fixed,
    Minimum,
    Maximum,
    #[default]
    Preferred,
    Expanding,
    MinimumExpanding,
    Ignored,
}

/// Size policy for both axes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SizePolicy2D {
    pub horizontal: SizePolicy,
    pub vertical: SizePolicy,
}

impl SizePolicy2D {
    pub const fn new(horizontal: SizePolicy, vertical: SizePolicy) -> Self {
        Self {
            horizontal,
            vertical,
        }
    }
}

/// Per-widget interaction state, supplied by the UI on paint/event.
#[derive(Clone, Copy, Debug)]
pub struct WidgetState {
    pub interaction: ButtonState,
    pub focused: bool,
    pub enabled: bool,
    pub window_active: bool,
    pub checked: bool,
    pub layout_debug: bool,
}

impl Default for WidgetState {
    fn default() -> Self {
        Self {
            interaction: ButtonState::Normal,
            focused: false,
            enabled: true,
            window_active: true,
            checked: false,
            layout_debug: true,
        }
    }
}

impl WidgetState {
    pub fn is_hovered(&self) -> bool {
        matches!(
            self.interaction,
            ButtonState::Hovered | ButtonState::ClickedInside
        )
    }

    pub fn is_pressed(&self) -> bool {
        self.interaction == ButtonState::ClickedInside
    }
}

/// Context passed to [`Widget::measure`].
pub struct MeasureCtx {
    pub(crate) ui: Ui,
    pub(crate) id: WidgetId,
    pub(crate) children: Vec<WidgetId>,
}

impl MeasureCtx {
    pub fn id(&self) -> WidgetId {
        self.id
    }

    pub fn children(&self) -> &[WidgetId] {
        &self.children
    }

    /// Measures a child (and caches nothing; layout is intentionally simple).
    pub fn measure_child(&mut self, child: WidgetId, available: Size) -> Size {
        self.ui.measure_node(child, available)
    }

    pub fn measure_text(&self, text: &str, font: &FontSpec) -> Size {
        self.ui.measure_text(text, font)
    }

    pub fn theme(&self) -> Rc<dyn Theme> {
        self.ui.theme()
    }

    pub fn ui_size(&self) -> Size {
        self.ui.size()
    }

    /// The window's layout direction ([`Ui::layout_direction`]).
    pub fn layout_direction(&self) -> crate::LayoutDirection {
        self.ui.layout_direction()
    }
}

/// Context passed to [`Widget::arrange`].
pub struct ArrangeCtx {
    pub(crate) ui: Ui,
    pub(crate) id: WidgetId,
    pub(crate) children: Vec<WidgetId>,
}

impl ArrangeCtx {
    /// The size `text` takes in `font` (see [`MeasureCtx::measure_text`]).
    pub fn measure_text(&self, text: &str, font: &FontSpec) -> Size {
        self.ui.measure_text(text, font)
    }

    /// The icon `name` at `size` logical pixels (see [`Ui::icon`]).
    pub fn icon(&self, name: &str, size: u16) -> Option<crate::Image> {
        self.ui.icon(name, size)
    }

    pub fn id(&self) -> WidgetId {
        self.id
    }

    pub fn children(&self) -> &[WidgetId] {
        &self.children
    }

    pub fn measure_child(&mut self, child: WidgetId, available: Size) -> Size {
        self.ui.measure_node(child, available)
    }

    pub fn arrange_child(&mut self, child: WidgetId, bounds: Rect) {
        self.ui.arrange_node(child, bounds);
    }

    pub fn theme(&self) -> Rc<dyn Theme> {
        self.ui.theme()
    }

    pub fn ui_size(&self) -> Size {
        self.ui.size()
    }

    /// The window's layout direction ([`Ui::layout_direction`]).
    pub fn layout_direction(&self) -> crate::LayoutDirection {
        self.ui.layout_direction()
    }
}

/// Context passed to [`Widget::cursor_shape`].
pub struct CursorCtx<'a> {
    pub ui: &'a Ui,
    pub theme: Rc<dyn Theme>,
    /// Where the pointer is; outside `bounds` while the widget holds a
    /// press (a drag).
    pub position: Point,
    pub bounds: Rect,
    pub state: WidgetState,
}

/// Context passed to [`Widget::paint`].
pub struct PaintCtx<'a> {
    pub rasterizer: &'a mut dyn TextRasterizer,
    pub ui: &'a Ui,
    pub theme: Rc<dyn Theme>,
    pub bounds: Rect,
    pub state: WidgetState,
}

impl PaintCtx<'_> {
    /// Where under `text` (as shown) the line under its mnemonic goes, from
    /// its left and how wide, if the theme shows mnemonics now
    /// ([`MnemonicDisplay`](crate::MnemonicDisplay)): `mnemonic` is where
    /// it is in `text` and the letter, as
    /// [`parse_mnemonic`](crate::action::parse_mnemonic) gives them.
    pub fn mnemonic_underline(
        &self,
        text: &str,
        mnemonic: Option<(usize, char)>,
        font: &FontSpec,
    ) -> Option<(f32, f32)> {
        let shown = match self.theme.menu_metrics().mnemonics {
            crate::MnemonicDisplay::Always => true,
            crate::MnemonicDisplay::WithAlt => self.ui.modifiers().alt,
            crate::MnemonicDisplay::Never => false,
        };
        let (at, _) = mnemonic.filter(|_| shown)?;
        let before = self.ui.measure_text(&text[..at], font).width;
        let letter = text[at..].chars().next()?.to_string();
        Some((before, self.ui.measure_text(&letter, font).width))
    }
}

/// Context passed to [`Widget::event`].
pub struct EventCtx {
    pub(crate) ui: Ui,
    pub(crate) id: WidgetId,
    pub bounds: Rect,
    pub state: WidgetState,
}

impl EventCtx {
    /// The widget tree the event is being delivered in.
    pub fn ui(&self) -> &Ui {
        &self.ui
    }

    /// The active theme.
    pub fn theme(&self) -> Rc<dyn Theme> {
        self.ui.theme()
    }

    /// The modifier keys held now, for mouse events (Shift+click, ...).
    pub fn modifiers(&self) -> crate::Modifiers {
        self.ui.modifiers()
    }

    /// The current time, from the [`Ui`]'s clock ([`Ui::now`]).
    pub fn now(&self) -> crate::Instant {
        self.ui.now()
    }

    pub fn id(&self) -> WidgetId {
        self.id
    }

    pub fn handle(&self) -> WidgetHandle {
        WidgetHandle::new(self.ui.clone(), self.id)
    }

    pub fn invalidate(&self) {
        self.ui.invalidate();
    }

    pub fn request_focus(&self) {
        self.ui.set_focus(Some(self.id));
    }

    pub fn is_hovered(&self) -> bool {
        self.state.is_hovered()
    }

    pub fn is_pressed(&self) -> bool {
        self.state.is_pressed()
    }

    pub fn is_focused(&self) -> bool {
        self.state.focused
    }

    pub fn is_enabled(&self) -> bool {
        self.state.enabled
    }
}

/// A retained UI object.
///
/// Widgets are owned by the [`Ui`] tree, not by their parents or the caller.
/// Callers interact with them through cloneable [`WidgetHandle`]s, which keeps
/// the ownership graph acyclic (apart from callbacks that capture handles).
pub trait Widget: Any {
    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size;

    fn arrange(&mut self, _ctx: &mut ArrangeCtx, _bounds: Rect) {}

    fn paint(&self, _ctx: &mut PaintCtx) {}

    fn min_size(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        self.measure(ctx, Size::ZERO)
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::default()
    }

    fn margin(&self, _theme: &dyn Theme) -> Insets {
        Insets::ZERO
    }

    /// The room inside the widget, between its edges and what it holds:
    /// for the widget inspector ([`crate::inspector`]) to show. None by
    /// default.
    fn padding(&self, _theme: &dyn Theme) -> Insets {
        Insets::ZERO
    }

    /// Whether this widget can receive focus via Tab navigation.
    fn focusable(&self) -> bool {
        false
    }

    /// Whether the widget is enabled when it is added to the tree (a
    /// builder's `enabled(false)` says otherwise).
    fn starts_enabled(&self) -> bool {
        true
    }

    /// The cursor shape at `ctx.position`, which may depend on the part
    /// under the pointer (a text field's side buttons). `None`: no opinion,
    /// the parent decides. A shape the program set on the widget
    /// ([`WidgetHandle::set_cursor_shape`]) wins over this; see
    /// [`crate::cursor`].
    fn cursor_shape(&self, _ctx: &CursorCtx) -> Option<CursorShape> {
        None
    }

    /// The widget's actions, such as a text field's Cut, Copy, Paste and
    /// Delete, enabled as they can run now, with callbacks (which get the
    /// widget in their [`ActionCtx`](crate::ActionCtx)); see
    /// [`crate::action`]. Asked on each key press while it or a widget
    /// inside it has the focus, and by menus.
    fn actions(&self) -> Vec<Action> {
        Vec::new()
    }

    /// The widget's own tooltip, such as its value; `None`: its parent's.
    /// Asked again while the tooltip shows, so it follows changes. A
    /// tooltip the program set ([`WidgetHandle::set_tooltip`]) wins over
    /// this; see [`crate::tooltip`].
    fn tooltip(&self) -> Option<String> {
        None
    }

    fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool {
        false
    }

    /// The letter that, with Alt, activates the widget from anywhere in
    /// the window ([`activate_mnemonic`](Self::activate_mnemonic)): a
    /// label's `&Username`, U. Asked after the program's actions, of shown
    /// and enabled widgets, in tree order; the first whose activation does
    /// something takes the key.
    fn mnemonic(&self) -> Option<char> {
        None
    }

    /// Alt and the widget's [`mnemonic`](Self::mnemonic) was pressed: does
    /// what it is for (a label focuses its buddy). Returns whether it did.
    fn activate_mnemonic(&mut self, _ctx: &mut EventCtx) -> bool {
        false
    }

    /// The letters that, with Alt, activate the widget: its
    /// [`mnemonic`](Self::mnemonic) by default. A menu bar has one per
    /// title.
    fn mnemonics(&self) -> Vec<char> {
        self.mnemonic().into_iter().collect()
    }

    /// Alt and `letter`, one of [`mnemonics`](Self::mnemonics), was pressed:
    /// as [`activate_mnemonic`](Self::activate_mnemonic) by default.
    fn activate_mnemonic_letter(&mut self, ctx: &mut EventCtx, _letter: char) -> bool {
        self.activate_mnemonic(ctx)
    }

    /// Actions the whole window offers: their shortcuts work wherever the
    /// focus is, while the widget is shown and enabled (a menu bar's
    /// actions).
    fn window_actions(&self) -> Vec<Action> {
        Vec::new()
    }

    /// The menu a right click on the widget opens, when the program gave it
    /// none ([`WidgetHandle::set_context_menu`]): a text field's own. Its
    /// parents' are used when it has none either.
    fn context_menu(&self) -> Option<crate::PopupMenu> {
        None
    }

    /// F10, or Alt pressed and released alone, in the window: what the
    /// widget does for the menu keys (a menu bar enters its keyboard
    /// navigation). Asked of the shown and enabled widgets, in tree order;
    /// the first that does something takes the key.
    fn activate_menu_keys(&mut self, _ctx: &mut EventCtx) -> bool {
        false
    }

    /// The widget's type, without its module path (`Checkbox`): for
    /// messages about it, such as a key two widgets want.
    fn type_name(&self) -> &'static str {
        let name = std::any::type_name::<Self>();
        // Before any generic arguments, the last segment.
        let base = name.split('<').next().unwrap_or(name);
        base.rsplit("::").next().unwrap_or(base)
    }

    /// The widget's `"type"` in Export to JSON ([`crate::json`]): the name
    /// a [`WidgetLoader`](crate::json::WidgetLoader) makes it by. Its type's
    /// name; a [`WidgetWrapper`] gives its inner widget's, unless it says
    /// otherwise.
    fn json_type(&self) -> &'static str {
        self.type_name()
    }

    /// The widget's own properties as JSON ([`crate::json`]): its text,
    /// its value, its settings; what its type's factory reads back. Not its
    /// children, nor what the window keeps for it (bounds, visible,
    /// enabled, tooltip: [`WidgetHandle::to_json`] has those), nor code.
    /// Empty by default.
    fn to_json(&self) -> JsonObject {
        JsonObject::new()
    }

    /// The widget this one wraps ([`WidgetWrapper`]), if any: found by
    /// [`find`](trait.Widget.html#method.find), so code looking for an
    /// [`Input`](crate::Input) finds it inside a wrapper too.
    fn inner(&self) -> Option<&dyn Widget> {
        None
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Widget> {
        None
    }

    fn as_any(&self) -> &dyn Any;

    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl dyn Widget {
    /// This widget as a `W`, or the one it wraps, and so on
    /// ([`Widget::inner`]).
    pub fn find<W: Widget>(&self) -> Option<&W> {
        match self.as_any().downcast_ref::<W>() {
            Some(widget) => Some(widget),
            None => self.inner()?.find::<W>(),
        }
    }

    /// Like [`find`](Self::find), to change it.
    pub fn find_mut<W: Widget>(&mut self) -> Option<&mut W> {
        if self.as_any().is::<W>() {
            return self.as_any_mut().downcast_mut::<W>();
        }
        self.inner_mut()?.find_mut::<W>()
    }
}

/// A widget made from another, changing some of what it does: a text field
/// with an action of its own, say. Rust has no inheritance; a wrapper holds
/// the widget it wraps, gives it in [`inner`](Self::inner) and
/// [`inner_mut`](Self::inner_mut), and implements only what it changes:
/// everything else goes to the inner widget. Every `WidgetWrapper` is a
/// [`Widget`]; implement one or the other, not both.
///
/// The wrapped widget is found through the wrapper
/// ([`find`](trait.Widget.html#method.find)), so its own actions keep
/// working, and a handle to the wrapper can be cast to it
/// ([`WidgetHandle::cast`]) as well as to the wrapper.
///
/// ```
/// use svision_core::prelude::*;
///
/// /// A text field with an action of its own.
/// struct UrlField {
///     input: Input,
///     open: Action,
/// }
///
/// impl WidgetWrapper for UrlField {
///     fn inner(&self) -> &dyn Widget {
///         &self.input
///     }
///
///     fn inner_mut(&mut self) -> &mut dyn Widget {
///         &mut self.input
///     }
///
///     fn actions(&self) -> Vec<Action> {
///         let mut actions = self.input.actions();
///         actions.push(self.open.clone());
///         actions
///     }
/// }
/// ```
pub trait WidgetWrapper: Any {
    fn inner(&self) -> &dyn Widget;

    fn inner_mut(&mut self) -> &mut dyn Widget;

    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        self.inner_mut().measure(ctx, available)
    }

    fn arrange(&mut self, ctx: &mut ArrangeCtx, bounds: Rect) {
        self.inner_mut().arrange(ctx, bounds)
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        self.inner().paint(ctx)
    }

    fn min_size(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        self.inner_mut().min_size(ctx, available)
    }

    fn size_policy(&self) -> SizePolicy2D {
        self.inner().size_policy()
    }

    fn margin(&self, theme: &dyn Theme) -> Insets {
        self.inner().margin(theme)
    }

    fn padding(&self, theme: &dyn Theme) -> Insets {
        self.inner().padding(theme)
    }

    fn focusable(&self) -> bool {
        self.inner().focusable()
    }

    fn starts_enabled(&self) -> bool {
        self.inner().starts_enabled()
    }

    fn cursor_shape(&self, ctx: &CursorCtx) -> Option<CursorShape> {
        self.inner().cursor_shape(ctx)
    }

    fn actions(&self) -> Vec<Action> {
        self.inner().actions()
    }

    fn tooltip(&self) -> Option<String> {
        self.inner().tooltip()
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        self.inner_mut().event(ctx, event)
    }

    fn mnemonic(&self) -> Option<char> {
        self.inner().mnemonic()
    }

    fn activate_mnemonic(&mut self, ctx: &mut EventCtx) -> bool {
        self.inner_mut().activate_mnemonic(ctx)
    }

    fn mnemonics(&self) -> Vec<char> {
        self.inner().mnemonics()
    }

    fn activate_mnemonic_letter(&mut self, ctx: &mut EventCtx, letter: char) -> bool {
        self.inner_mut().activate_mnemonic_letter(ctx, letter)
    }

    fn window_actions(&self) -> Vec<Action> {
        self.inner().window_actions()
    }

    fn activate_menu_keys(&mut self, ctx: &mut EventCtx) -> bool {
        self.inner_mut().activate_menu_keys(ctx)
    }

    fn context_menu(&self) -> Option<crate::PopupMenu> {
        self.inner().context_menu()
    }

    /// The inner widget's: a wrapper that only adds behaviour is saved,
    /// and loaded, as what it wraps. One saved as itself says its own name
    /// and registers a factory for it.
    fn json_type(&self) -> &'static str {
        self.inner().json_type()
    }

    fn to_json(&self) -> JsonObject {
        self.inner().to_json()
    }
}

impl<T: WidgetWrapper> Widget for T {
    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        WidgetWrapper::measure(self, ctx, available)
    }

    fn arrange(&mut self, ctx: &mut ArrangeCtx, bounds: Rect) {
        WidgetWrapper::arrange(self, ctx, bounds)
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        WidgetWrapper::paint(self, ctx)
    }

    fn min_size(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        WidgetWrapper::min_size(self, ctx, available)
    }

    fn size_policy(&self) -> SizePolicy2D {
        WidgetWrapper::size_policy(self)
    }

    fn margin(&self, theme: &dyn Theme) -> Insets {
        WidgetWrapper::margin(self, theme)
    }

    fn padding(&self, theme: &dyn Theme) -> Insets {
        WidgetWrapper::padding(self, theme)
    }

    fn focusable(&self) -> bool {
        WidgetWrapper::focusable(self)
    }

    fn starts_enabled(&self) -> bool {
        WidgetWrapper::starts_enabled(self)
    }

    fn cursor_shape(&self, ctx: &CursorCtx) -> Option<CursorShape> {
        WidgetWrapper::cursor_shape(self, ctx)
    }

    fn actions(&self) -> Vec<Action> {
        WidgetWrapper::actions(self)
    }

    fn tooltip(&self) -> Option<String> {
        WidgetWrapper::tooltip(self)
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        WidgetWrapper::event(self, ctx, event)
    }

    fn mnemonic(&self) -> Option<char> {
        WidgetWrapper::mnemonic(self)
    }

    fn activate_mnemonic(&mut self, ctx: &mut EventCtx) -> bool {
        WidgetWrapper::activate_mnemonic(self, ctx)
    }

    fn mnemonics(&self) -> Vec<char> {
        WidgetWrapper::mnemonics(self)
    }

    fn activate_mnemonic_letter(&mut self, ctx: &mut EventCtx, letter: char) -> bool {
        WidgetWrapper::activate_mnemonic_letter(self, ctx, letter)
    }

    fn window_actions(&self) -> Vec<Action> {
        WidgetWrapper::window_actions(self)
    }

    fn activate_menu_keys(&mut self, ctx: &mut EventCtx) -> bool {
        WidgetWrapper::activate_menu_keys(self, ctx)
    }

    fn context_menu(&self) -> Option<crate::PopupMenu> {
        WidgetWrapper::context_menu(self)
    }

    fn json_type(&self) -> &'static str {
        WidgetWrapper::json_type(self)
    }

    fn to_json(&self) -> JsonObject {
        WidgetWrapper::to_json(self)
    }

    fn inner(&self) -> Option<&dyn Widget> {
        Some(WidgetWrapper::inner(self))
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Widget> {
        Some(WidgetWrapper::inner_mut(self))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
