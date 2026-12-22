// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::json::{
    JsonObject, JsonRead, WidgetLoader, action_to_json, f32_to_json, insets_to_json, menu_to_json,
};
use std::{borrow::Cow, cell::Cell, rc::Rc};

use crate::time::{Duration, Instant};
use crate::{
    ButtonState, Event, FontSpec, Insets, Key, MouseButton, Point, Size, SizePolicy, SizePolicy2D,
    action::{Action, parse_mnemonic},
    impl_widget_any,
    menu::PopupMenu,
    theme::ButtonSpec,
    ui::WidgetHandle,
    widget::{EventCtx, MeasureCtx, PaintCtx, Widget},
};

type ClickHandler = Box<dyn FnMut(&mut EventCtx)>;

/// A click shown without the pointer: the button looks pressed until
/// `until`.
#[derive(Clone, Copy, Debug)]
struct ClickAnimation {
    until: Instant,
    /// Whether the button clicks then (Alt and its mnemonic), or only shows
    /// a click that happened (its action triggered from elsewhere).
    clicks: bool,
}

/// A push button with a stored click callback, or bound to an [`Action`]
/// ([`action`](Self::action)).
///
/// `&` in the text marks its mnemonic (`"&Save"`: Alt+S), which clicks it
/// from anywhere in the window; `&&` is a plain `&`. Such a click, and the
/// bound action triggered from elsewhere (a shortcut, a menu), show the
/// button pressed for a moment.
///
/// With a [`menu`](Self::menu) attached, the button opens it instead of
/// clicking: on a press, Enter, Space or its mnemonic, as Qt's and
/// svision3's do. It shows an arrow at its end, and stays pressed while
/// the menu shows.
///
/// ```
/// use svision_core::prelude::*;
///
/// let menu = PopupMenu::new()
///     .action(Action::new("&Save", "file.save"))
///     .action(Action::new("&Export", "file.export"));
/// let button = Button::new("&File").menu(menu);
/// assert!(button.attached_menu().is_some());
/// ```
pub struct Button {
    /// As given: with the mnemonic marker.
    text: String,
    font_size: Option<f32>,
    bold: bool,
    min_width: f32,
    min_height: f32,
    /// Whether its icon is a toolbar's, the bigger size.
    toolbar_icon: bool,
    /// Whether its icon is a message box's, the largest size.
    message_icon: bool,
    /// The icon's name, when it is not the action's ([`Button::icon`]).
    icon: Option<String>,
    /// The padding the program gave; `None` for the theme's
    /// ([`Theme::button_padding`](crate::Theme::button_padding)).
    padding: Option<Insets>,
    primary: bool,
    flat: bool,
    toggle: bool,
    checked: bool,
    auto_repeat: bool,
    auto_repeat_delay: f32,
    auto_repeat_interval: f32,
    auto_repeat_pressed_at: Option<Instant>,
    auto_repeat_last_fired: Option<Instant>,
    auto_repeat_paused: bool,
    on_click: Option<ClickHandler>,
    /// Triggered by a click; its state shows: disabled, checked.
    action: Option<Action>,
    /// Whether a click gives it the focus, and Tab stops at it.
    takes_focus: bool,
    measured_text: Size,
    /// A click being shown ([`CLICK_ANIMATION`](Self::CLICK_ANIMATION)).
    animation: Option<ClickAnimation>,
    /// The bound action's [`trigger_count`](Action::trigger_count) last
    /// seen: when it moves on, the action ran from elsewhere.
    seen_triggers: u64,
    /// Opened instead of a click ([`menu`](Self::menu)).
    menu: Option<PopupMenu>,
    /// Whether the menu shows: cleared when it closes, however it does.
    menu_open: Rc<Cell<bool>>,
}

impl Button {
    /// Made from Export to JSON ([`crate::json`]): its action and menu
    /// call what the loader gives them, if anything.
    pub fn from_json(json: &JsonObject, loader: &WidgetLoader) -> Self {
        let mut button = Self::new(json.get_str("text").unwrap_or_default());
        button.font_size = json.get_f32("font_size");
        if let Some(bold) = json.get_bool("bold") {
            button.bold = bold;
        }
        if let Some(width) = json.get_f32("min_width") {
            button.min_width = width;
        }
        if let Some(height) = json.get_f32("min_height") {
            button.min_height = height;
        }
        if let Some(padding) = json.get_insets("padding") {
            button.padding = Some(padding);
        }
        if let Some(primary) = json.get_bool("primary") {
            button.primary = primary;
        }
        if let Some(flat) = json.get_bool("flat") {
            button.flat = flat;
        }
        if let Some(toggle) = json.get_bool("toggle") {
            button.toggle = toggle;
        }
        if let Some(checked) = json.get_bool("checked") {
            button.checked = checked;
        }
        if let Some(enabled) = json.get_bool("auto_repeat") {
            button.auto_repeat = enabled;
        }
        if let Some(delay) = json.get_f32("auto_repeat_delay") {
            button.auto_repeat_delay = delay;
        }
        if let Some(interval) = json.get_f32("auto_repeat_interval") {
            button.auto_repeat_interval = interval;
        }
        if let Some(takes_focus) = json.get_bool("takes_focus") {
            button.takes_focus = takes_focus;
        }
        button.set_action(json.get("action").and_then(|action| loader.action(action)));
        button.set_menu(json.get("menu").map(|menu| loader.menu(menu)));
        if let Some(icon) = json.get_str("icon") {
            button.icon = Some(icon.to_string());
        }
        button
    }

    // FIXME: timeouts should derive from platform
    /// How long a click made without the pointer shows the button pressed
    /// ([`animate_click`](Self::animate_click)); Qt's.
    pub const CLICK_ANIMATION: Duration = Duration::from_millis(100);

    /// A push button's least height, unless [`min_height`](Self::min_height)
    /// says otherwise.
    pub const DEFAULT_MIN_HEIGHT: f32 = 17.0;

    /// The height of a control in a row with push buttons, for text of
    /// `text_height`: a button's height, so the controls match. Combo boxes
    /// and line inputs use it too.
    pub(crate) fn standard_height(text_height: f32, padding: Insets) -> f32 {
        (text_height + padding.vertical()).max(Self::DEFAULT_MIN_HEIGHT)
    }

    /// The space around a push button's text, unless
    /// [`padding`](Self::padding) says otherwise.
    pub const DEFAULT_PADDING: Insets = Insets::symmetric(18.0, 7.0);

    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            font_size: None,
            bold: false,
            min_width: 0.0,
            min_height: Self::DEFAULT_MIN_HEIGHT,
            toolbar_icon: false,
            message_icon: false,
            icon: None,
            padding: None,
            primary: false,
            flat: false,
            toggle: false,
            checked: false,
            auto_repeat: false,
            auto_repeat_delay: 0.5,
            auto_repeat_interval: 0.4,
            auto_repeat_pressed_at: None,
            auto_repeat_last_fired: None,
            auto_repeat_paused: false,
            on_click: None,
            action: None,
            takes_focus: true,
            measured_text: Size::ZERO,
            animation: None,
            seen_triggers: 0,
            menu: None,
            menu_open: Rc::new(Cell::new(false)),
        }
    }

    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    /// A flat button has no background or frame until it is hovered,
    /// pressed or (as a toggle) checked. Suits toolbars and tab strips.
    pub fn flat(mut self, flat: bool) -> Self {
        self.flat = flat;
        self
    }

    pub fn set_flat(&mut self, flat: bool) {
        self.flat = flat;
    }

    pub fn is_flat(&self) -> bool {
        self.flat
    }

    pub fn toggle(mut self, toggle: bool) -> Self {
        self.toggle = toggle;
        self
    }

    pub fn auto_repeat(mut self, enabled: bool) -> Self {
        self.auto_repeat = enabled;
        self
    }

    pub fn auto_repeat_delay(mut self, delay: f32) -> Self {
        self.auto_repeat_delay = delay;
        self
    }

    pub fn auto_repeat_interval(mut self, interval: f32) -> Self {
        self.auto_repeat_interval = interval;
        self
    }

    /// Whether it repeats its click while held ([`auto_repeat`](Self::auto_repeat)).
    pub fn is_auto_repeat(&self) -> bool {
        self.auto_repeat
    }

    pub fn set_auto_repeat(&mut self, enabled: bool) {
        self.auto_repeat = enabled;
    }

    pub fn set_auto_repeat_delay(&mut self, delay: f32) {
        self.auto_repeat_delay = delay;
    }

    pub fn set_auto_repeat_interval(&mut self, interval: f32) {
        self.auto_repeat_interval = interval;
    }

    pub fn set_auto_repeat_config(&mut self, enabled: bool, delay: f32, interval: f32) {
        self.auto_repeat = enabled;
        self.auto_repeat_delay = delay;
        self.auto_repeat_interval = interval;
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(Insets::all(padding));
        self
    }

    /// The space around the text, on each side.
    pub fn set_padding(&mut self, padding: Insets) {
        self.padding = Some(padding);
    }

    /// Makes the icon a toolbar's, at the theme's toolbar icon size.
    pub(crate) fn toolbar_icon(mut self, enabled: bool) -> Self {
        self.toolbar_icon = enabled;
        self
    }

    /// Makes the icon a message box's, at the theme's message icon size.
    pub(crate) fn message_icon(mut self, enabled: bool) -> Self {
        self.message_icon = enabled;
        self
    }

    /// The icon's size in logical pixels: the message box's, the toolbar's,
    /// or the theme's for other buttons.
    fn icon_px(&self, theme: &dyn crate::Theme) -> u16 {
        if self.message_icon {
            theme.message_icon_size()
        } else if self.toolbar_icon {
            theme.toolbar_icon_size()
        } else {
            theme.icon_size()
        }
    }

    /// The logical size of the button's icon.
    fn icon_size(&self, theme: &dyn crate::Theme) -> f32 {
        f32::from(self.icon_px(theme))
    }

    /// The icon of the button's action (or the button's own), from the icon
    /// finder of the [`Ui`], at the screen's resolution.
    fn icon_image(&self, ui: &crate::Ui, theme: &dyn crate::Theme) -> Option<crate::Image> {
        let name = self
            .icon
            .clone()
            .or_else(|| self.action.as_ref()?.icon_name())?;
        ui.icon(&name, self.icon_px(theme))
    }

    /// The least height; [`DEFAULT_MIN_HEIGHT`](Self::DEFAULT_MIN_HEIGHT)
    /// by default.
    pub fn min_height(mut self, height: f32) -> Self {
        self.min_height = height;
        self
    }

    /// Changes the least height.
    pub fn set_min_height(&mut self, height: f32) {
        self.min_height = height;
    }

    /// Stores a callback. The callback may capture widget handles and mutate
    /// other widgets; it must not construct a new event dispatch.
    pub fn on_click<F>(mut self, callback: F) -> Self
    where
        F: FnMut(&mut EventCtx) + 'static,
    {
        self.on_click = Some(Box::new(callback));
        self
    }

    pub fn set_on_click<F>(&mut self, callback: F)
    where
        F: FnMut(&mut EventCtx) + 'static,
    {
        self.on_click = Some(Box::new(callback));
    }

    /// Binds the button to `action`, shared: a click triggers it (after
    /// the click callback, if any), and the button shows its state: greyed
    /// while it is disabled, pressed while checked when checkable. Its
    /// tooltip is the action's, with the shortcut. The text stays the
    /// button's own.
    pub fn action(mut self, action: Action) -> Self {
        self.set_action(Some(action));
        self
    }

    pub fn set_action(&mut self, action: Option<Action>) {
        self.seen_triggers = action.as_ref().map_or(0, Action::trigger_count);
        self.action = action;
    }

    pub fn bound_action(&self) -> Option<&Action> {
        self.action.as_ref()
    }

    /// Names the button's icon, in the icon theme. It is shown instead of
    /// the action's icon, if the action has one.
    pub fn icon(mut self, name: impl Into<String>) -> Self {
        self.icon = Some(name.into());
        self
    }

    /// Attaches `menu`: the button opens it, below itself, instead of
    /// clicking (its click callback and action do not run).
    pub fn menu(mut self, menu: PopupMenu) -> Self {
        self.menu = Some(menu);
        self
    }

    /// Attaches a menu, or takes it away (`None`).
    pub fn set_menu(&mut self, menu: Option<PopupMenu>) {
        self.menu = menu;
    }

    pub fn attached_menu(&self) -> Option<&PopupMenu> {
        self.menu.as_ref()
    }

    /// Whether the attached menu shows.
    pub fn is_menu_open(&self) -> bool {
        self.menu_open.get()
    }

    /// Opens the attached menu below the button, if it has one and it is
    /// not showing. Returns whether the button has a menu.
    fn open_menu(&mut self, ctx: &mut EventCtx) -> bool {
        let Some(menu) = &self.menu else {
            return false;
        };
        if self.menu_open.get() {
            return true;
        }
        let open = self.menu_open.clone();
        let theirs = menu.close_callback();
        let menu = menu.clone().on_close(move || {
            open.set(false);
            if let Some(callback) = &theirs {
                callback();
            }
        });
        self.menu_open.set(true);
        let at = Point::new(ctx.bounds.x, ctx.bounds.bottom());
        let widget = WidgetHandle::new(ctx.ui.clone(), ctx.id);
        ctx.ui.popup_menu(menu, at, Some(widget));
        // An empty menu does not open.
        if ctx.ui.popup().is_none() {
            self.menu_open.set(false);
        }
        ctx.invalidate();
        true
    }

    /// Whether a click gives the button the focus, and Tab stops at it;
    /// yes by default. A toolbar button does not: the focus stays in the
    /// field it acts on.
    pub fn takes_focus(mut self, takes_focus: bool) -> Self {
        self.takes_focus = takes_focus;
        self
    }

    /// Enabled, as far as the button knows: its action, if any, is.
    fn action_enabled(&self) -> bool {
        self.action.as_ref().is_none_or(Action::is_enabled)
    }

    /// The text as given, with its mnemonic marker.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text as shown, and its mnemonic: where it is (in bytes), and
    /// the letter.
    fn shown_text(&self) -> (Cow<'_, str>, Option<(usize, char)>) {
        if !self.text.contains('&') {
            return (Cow::Borrowed(&self.text), None);
        }
        let (text, mnemonic) = parse_mnemonic(&self.text);
        (Cow::Owned(text), mnemonic)
    }

    /// Clicks the button as a key would: it shows pressed for
    /// [`CLICK_ANIMATION`](Self::CLICK_ANIMATION), then clicks. Again while that runs, it still
    /// clicks once.
    pub fn animate_click(&mut self, ctx: &mut EventCtx) {
        self.animation = Some(ClickAnimation {
            until: ctx.now() + Self::CLICK_ANIMATION,
            clicks: true,
        });
        ctx.invalidate();
    }

    /// Whether a click is being shown ([`animate_click`](Self::animate_click),
    /// or the bound action triggered from elsewhere).
    pub fn is_animating_click(&self) -> bool {
        self.animation.is_some()
    }

    /// Moves the click being shown on to `now`: once over, the button looks
    /// as before, and clicks if it was [`animate_click`](Self::animate_click).
    /// A bound action triggered from elsewhere since the last call starts
    /// one. Returns when it is next due.
    pub fn click_animation_tick(&mut self, ctx: &mut EventCtx, now: Instant) -> Option<Instant> {
        if let Some(action) = &self.action {
            let triggers = action.trigger_count();
            if triggers != self.seen_triggers {
                self.seen_triggers = triggers;
                if self.animation.is_none() {
                    self.animation = Some(ClickAnimation {
                        until: now + Self::CLICK_ANIMATION,
                        clicks: false,
                    });
                    ctx.invalidate();
                }
            }
        }
        let animation = self.animation?;
        if now < animation.until {
            return Some(animation.until);
        }
        self.animation = None;
        ctx.invalidate();
        if animation.clicks && ctx.state.enabled && self.action_enabled() {
            self.fire(ctx);
        }
        None
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn set_toggle(&mut self, toggle: bool) {
        self.toggle = toggle;
    }

    pub fn is_toggle(&self) -> bool {
        self.toggle
    }

    pub fn set_checked(&mut self, checked: bool) -> &mut Self {
        self.checked = checked;
        self
    }

    pub fn is_checked(&self) -> bool {
        self.checked
    }

    fn font(&self, default_size: f32) -> FontSpec {
        FontSpec::new(self.font_size.unwrap_or(default_size)).bold(self.bold)
    }

    fn fire(&mut self, ctx: &mut EventCtx) {
        if self.toggle {
            self.checked = !self.checked;
        }
        if let Some(callback) = self.on_click.as_mut() {
            callback(ctx);
        }
        if let Some(action) = &self.action {
            action.trigger(ctx.ui(), None);
            // Clicked here: nothing more to show.
            self.seen_triggers = action.trigger_count();
        }
    }

    pub fn auto_repeat_tick(&mut self, ctx: &mut EventCtx, now: Instant) -> Option<Instant> {
        if !self.auto_repeat {
            return None;
        }
        let pressed_at = self.auto_repeat_pressed_at?;
        let interval = Duration::from_secs_f32(self.auto_repeat_interval.max(0.001));

        match ctx.state.interaction {
            // Still held and the pointer is back inside: resume repeating.
            ButtonState::ClickedInside => {
                if self.auto_repeat_paused {
                    // The pointer came back: restart the cadence from now.
                    self.auto_repeat_paused = false;
                    self.auto_repeat_last_fired = Some(now);
                }
            }
            // Still held but the pointer left the button: pause, but keep the
            // press alive so that coming back resumes the repeat.
            ButtonState::ClickedOutside => {
                self.auto_repeat_paused = true;
                return None;
            }
            // The button is not pressed anymore.
            ButtonState::Normal | ButtonState::Hovered => {
                self.stop_auto_repeat();
                return None;
            }
        }

        let delay = Duration::from_secs_f32(self.auto_repeat_delay.max(0.0));
        let first_due = pressed_at + delay;
        if now < first_due {
            return Some(first_due);
        }

        let last_fired = self.auto_repeat_last_fired.unwrap_or(pressed_at);
        let next_due = last_fired + interval;
        if now >= next_due {
            self.fire(ctx);
            ctx.invalidate();
            self.auto_repeat_last_fired = Some(now);
            Some(now + interval)
        } else {
            Some(next_due)
        }
    }

    pub fn stop_auto_repeat(&mut self) {
        self.auto_repeat_pressed_at = None;
        self.auto_repeat_last_fired = None;
        self.auto_repeat_paused = false;
    }
}

impl Widget for Button {
    fn padding(&self, theme: &dyn crate::Theme) -> Insets {
        self.padding.unwrap_or_else(|| theme.button_padding())
    }

    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        json.insert("text".into(), self.text.clone().into());
        if let Some(size) = self.font_size {
            json.insert("font_size".into(), f32_to_json(size));
        }
        json.insert("bold".into(), self.bold.into());
        json.insert("min_width".into(), f32_to_json(self.min_width));
        json.insert("min_height".into(), f32_to_json(self.min_height));
        if let Some(padding) = self.padding {
            json.insert("padding".into(), insets_to_json(padding));
        }
        json.insert("primary".into(), self.primary.into());
        json.insert("flat".into(), self.flat.into());
        json.insert("toggle".into(), self.toggle.into());
        json.insert("checked".into(), self.checked.into());
        json.insert("auto_repeat".into(), self.auto_repeat.into());
        json.insert(
            "auto_repeat_delay".into(),
            f32_to_json(self.auto_repeat_delay),
        );
        json.insert(
            "auto_repeat_interval".into(),
            f32_to_json(self.auto_repeat_interval),
        );
        json.insert("takes_focus".into(), self.takes_focus.into());
        if let Some(action) = &self.action {
            json.insert("action".into(), action_to_json(action));
        }
        if let Some(menu) = &self.menu {
            json.insert("menu".into(), menu_to_json(menu));
        }
        if let Some(icon) = &self.icon {
            json.insert("icon".into(), icon.as_str().into());
        }
        json
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Fixed, SizePolicy::Fixed)
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let theme = ctx.theme();
        let font = self.font(theme.font_size());
        let text = ctx.measure_text(&self.shown_text().0, &font);
        self.measured_text = text;
        // Room for the menu's arrow, beside the text.
        let indicator = if self.menu.is_some() {
            theme.menu_indicator_width()
        } else {
            0.0
        };
        // Room for the icon, beside the text.
        let icon = match self.icon_image(&ctx.ui, theme.as_ref()) {
            Some(_) => self.icon_size(theme.as_ref()) + theme.icon_gap(),
            None => 0.0,
        };
        let padding = self.padding.unwrap_or_else(|| theme.button_padding());
        Size::new(
            (text.width + padding.horizontal() + indicator + icon).max(self.min_width),
            (text.height + padding.vertical()).max(self.min_height),
        )
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        let font = self.font(theme.font_size());
        let (text, mnemonic) = self.shown_text();
        let mnemonic = ctx.mnemonic_underline(&text, mnemonic, &font);
        let icon_image = self.icon_image(ctx.ui, theme.as_ref());
        let icon = icon_image.as_ref().map(|image| crate::theme::Icon {
            image,
            size: self.icon_size(theme.as_ref()),
        });
        let spec = ButtonSpec {
            text: &text,
            mnemonic,
            text_size: self.measured_text,
            font,
            enabled: ctx.state.enabled && self.action_enabled(),
            focused: ctx.state.focused && ctx.state.window_active,
            hovered: ctx.state.is_hovered(),
            pressed: ctx.state.is_pressed() || self.animation.is_some() || self.menu_open.get(),
            checked: match &self.action {
                Some(action) if action.is_checkable() => action.is_checked(),
                _ => self.toggle && self.checked,
            },
            primary: self.primary,
            flat: self.flat,
            menu: self.menu.is_some(),
            icon,
        };
        theme.draw_button(&mut *ctx.rasterizer, ctx.bounds, &spec);
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled || !self.action_enabled() {
            if self.auto_repeat {
                self.stop_auto_repeat();
            }
            return false;
        }

        match event {
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if ctx.bounds.contains(*position) => {
                if self.takes_focus {
                    ctx.request_focus();
                }
                // On the press, as Qt's: a drag to an item and a release
                // there chooses it.
                if self.open_menu(ctx) {
                    return true;
                }
                if self.auto_repeat {
                    self.auto_repeat_paused = false;
                    let now = ctx.now();
                    self.auto_repeat_pressed_at = Some(now);
                    self.auto_repeat_last_fired = Some(now);
                    self.fire(ctx);
                    ctx.invalidate();
                }
                true
            }
            Event::MouseUp {
                position,
                button: MouseButton::Left,
            } if ctx.state.interaction == ButtonState::ClickedInside => {
                if self.menu.is_some() {
                    // The press opened the menu: no click.
                    ctx.invalidate();
                } else if self.auto_repeat {
                    self.stop_auto_repeat();
                } else {
                    self.fire(ctx);
                    ctx.invalidate();
                }
                true
            }
            // Released while the pointer was outside the button: the press is
            // over, so the repeat must not resume when the pointer comes back.
            Event::MouseUp {
                position,
                button: MouseButton::Left,
            } if self.auto_repeat && ctx.state.interaction == ButtonState::ClickedOutside => {
                self.stop_auto_repeat();
                true
            }
            Event::KeyDown {
                key: Key::Enter | Key::Space,
                ..
            } if ctx.state.focused => {
                if !self.open_menu(ctx) {
                    self.fire(ctx);
                    ctx.invalidate();
                }
                true
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        self.takes_focus
    }

    fn mnemonic(&self) -> Option<char> {
        self.shown_text().1.map(|(_, letter)| letter)
    }

    /// Focuses the button (if it takes the focus) and clicks it, shown;
    /// or opens its menu.
    fn activate_mnemonic(&mut self, ctx: &mut EventCtx) -> bool {
        if !self.action_enabled() {
            return false;
        }
        if self.takes_focus {
            ctx.request_focus();
        }
        if !self.open_menu(ctx) {
            self.animate_click(ctx);
        }
        true
    }

    fn tooltip(&self) -> Option<String> {
        let action = self.action.as_ref()?;
        let text = action.display_tooltip(crate::KeyPlatform::native());
        (!text.is_empty()).then_some(text)
    }

    impl_widget_any!();
}

impl std::fmt::Debug for Button {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Button")
            .field("text", &self.text)
            .field("primary", &self.primary)
            .field("has_click_handler", &self.on_click.is_some())
            .finish()
    }
}
