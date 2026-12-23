// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use super::button::Button;
use crate::json::{JsonName, JsonObject, JsonRead, WidgetLoader, f32_to_json};
use std::{borrow::Cow, ops::Range, time::Duration};

/// How long the caret stays on, and then off, while the field has focus:
/// Qt's blink.
const CARET_BLINK: Duration = Duration::from_millis(500);

use crate::{
    CursorShape, Event, FontSpec, Key, MouseButton, Point, Rect, Size, SizePolicy, SizePolicy2D,
    TextDirection, Theme, TimerId,
    action::{Action, StandardAction},
    impl_widget_any,
    keybindings::{EditAction, TextKeyBindings, WordStop, next_word_boundary, prev_word_start},
    menu::PopupMenu,
    theme::{InputButton, InputButtonKind, InputSpec},
    undo::{UndoCommand, UndoStack},
    widget::{CursorCtx, EventCtx, MeasureCtx, PaintCtx, Widget},
};

/// An input callback: gets the input (its text, [`Input::is_valid`], ...).
type InputHandler = Box<dyn FnMut(&Input, &mut EventCtx)>;
type Validator = Box<dyn Fn(&str) -> bool>;
type MenuHook = Box<dyn Fn(&Input, PopupMenu) -> PopupMenu>;

/// What an [`Input`] does with its [validator](Input::validator).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ValidationMode {
    /// The validator is not used for editing (default); it still answers
    /// [`Input::is_valid`].
    #[default]
    None,
    /// Edits that would make the text invalid are refused.
    Block,
    /// Any edit goes through; while the text is invalid the theme marks the
    /// field ([`Theme::draw_input`]).
    Notify,
}

// FIXME: should be part of the theme
/// Space between the rightmost side button and the frame.
const BUTTON_MARGIN: f32 = 2.0;
// FIXME: should be part of the theme
/// Space between side buttons.
const BUTTON_GAP: f32 = 2.0;

// FIXME: this should be defined by the platform
/// Two presses this close in time and place make a double click.
const DOUBLE_CLICK_MS: u128 = 400;

// FIXME: unsure... should the platform do this? how do we handle fat fingers on touch interfaces?
const DOUBLE_CLICK_SLOP: f32 = 4.0;

// FIXME: add menu

/// What kind of edit a [`LineEdit`] is; runs of one kind undo together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditKind {
    /// Typed text: a run of it undoes as one step.
    Typing,
    /// Backspace or Delete, one character at a time: merges likewise.
    Deleting,
    /// Anything else (paste, cut, clear, word deletes): its own step.
    Other,
}

/// One change to an input's text: at byte `at`, `removed` was replaced by
/// `inserted`. Keeps the selection (anchor, cursor) from before and after,
/// so undo and redo put it back.
#[derive(Clone, Debug)]
struct LineEdit {
    at: usize,
    removed: String,
    inserted: String,
    before: (usize, usize),
    after: (usize, usize),
    kind: EditKind,
}

impl UndoCommand<Input> for LineEdit {
    fn undo(&self, input: &mut Input) {
        let end = self.at + self.inserted.len();
        input.text.replace_range(self.at..end, &self.removed);
        (input.anchor, input.cursor) = self.before;
        input.revalidate();
    }

    fn redo(&self, input: &mut Input) {
        let end = self.at + self.removed.len();
        input.text.replace_range(self.at..end, &self.inserted);
        (input.anchor, input.cursor) = self.after;
        input.revalidate();
    }

    fn merge(&mut self, next: &Self) -> bool {
        if self.kind != next.kind || !next.removed.is_empty() && !next.inserted.is_empty() {
            return false;
        }
        let merged = match self.kind {
            // More typed right after the last: one longer insert.
            EditKind::Typing => {
                let follows = next.removed.is_empty() && next.at == self.at + self.inserted.len();
                if follows {
                    self.inserted.push_str(&next.inserted);
                }
                follows
            }
            EditKind::Deleting if self.inserted.is_empty() && next.inserted.is_empty() => {
                if next.at + next.removed.len() == self.at {
                    // Backspace: the deleted text grows to the left.
                    self.removed.insert_str(0, &next.removed);
                    self.at = next.at;
                    true
                } else if next.at == self.at {
                    // Delete: it grows to the right.
                    self.removed.push_str(&next.removed);
                    true
                } else {
                    false
                }
            }
            _ => false,
        };
        if merged {
            self.after = next.after;
        }
        merged
    }

    fn text(&self) -> String {
        match self.kind {
            EditKind::Typing => "Typing",
            EditKind::Deleting => "Deletion",
            EditKind::Other => "Editing",
        }
        .to_string()
    }
}

/// A single-line text input field.
///
/// The input accepts text input, moves the cursor with the arrow keys, and
/// supports backspace/delete. It requests focus on click and draws a caret
/// when focused. While the field is empty it shows a muted placeholder, and
/// [`on_change`](Self::on_change) reports every edit.
///
/// Two buttons can sit on its right side, drawn by the theme
/// ([`Theme::draw_input_button`]):
/// - **reveal** shows a password. Shown on password fields
///   ([`password`](Self::password)); on by default,
///   [`reveal_button`](Self::reveal_button) turns it off. The password shows
///   while the button is held down, or, made
///   [`sticky`](Self::reveal_sticky), each click shows or hides it. The
///   Show Password action, in the field's menu, does the same: sticky, it
///   is a toggle; else it shows the password for a moment
///   ([`reveal_peek`](Self::reveal_peek), 1.3 seconds).
/// - **clear** empties the field. Always the last (rightmost) button.
///   Shown while there is text and the field is not read-only; on by
///   default, [`clear_button`](Self::clear_button) turns it off.
///
/// Before them, nearest the text, a **caps lock** indicator (not a button)
/// shows while the field has focus, is editable and caps lock is on
/// ([`Ui::caps_lock`](crate::Ui::caps_lock)); on by default,
/// [`caps_lock_icon`](Self::caps_lock_icon) turns it off.
///
/// ```
/// use svision_core::prelude::*;
///
/// let ui = Ui::new();
/// let root = ui.set_root(Column::new());
/// ui.add_child(&root, Input::new().password(true).placeholder("Password"));
/// ui.add_child(&root, Input::new().clear_button(false));
/// ```
pub struct Input {
    text: String,
    cursor: usize,
    /// Where the selection started; it runs from here to the cursor. Equal
    /// to the cursor when nothing is selected. A byte index on a character
    /// boundary, like the cursor.
    anchor: usize,
    /// A left press in the text is selecting by dragging.
    selecting: bool,
    /// The last left press in the text, to tell a double click.
    last_press: Option<(crate::Instant, Point)>,
    placeholder: Option<String>,
    font_size: Option<f32>,
    /// The paragraph direction, as set or as Ctrl+Shift chose it.
    direction: crate::TextDirection,
    /// Whether Ctrl and Shift were both held, so a new press of both switches
    /// the direction once.
    ctrl_shift: bool,
    readonly: bool,
    /// Whether the field is enabled when it is added: see [`Input::enabled`].
    starts_enabled: bool,
    on_change: Option<InputHandler>,
    on_submit: Option<InputHandler>,
    password: bool,
    /// The password shows for three reasons, each kept on its own so none
    /// ends another's: shown by the sticky reveal (button or action),
    /// while the reveal button is held, and while a peek lasts (the Show
    /// Password action, not sticky).
    revealed: bool,
    reveal_held: bool,
    peek: Option<TimerId>,
    /// The caret's blink timer, while focused, and whether the caret is in
    /// its on phase.
    blink: Option<TimerId>,
    caret_on: bool,
    /// Counts peeks: a peek's timer ends only its own.
    peek_serial: u64,
    peek_duration: Duration,
    reveal_sticky: bool,
    clear_button: bool,
    reveal_button: bool,
    caps_lock_icon: bool,
    validator: Option<Validator>,
    validation_mode: ValidationMode,
    /// What the validator said about the current text; kept up to date
    /// whenever the text or the validator changes.
    valid: bool,
    key_bindings: TextKeyBindings,
    /// Edits made by the user, for undo and redo.
    history: UndoStack<LineEdit>,
    /// How far the text is scrolled left, in pixels, to keep the cursor in
    /// view when the text is wider than the field.
    scroll: f32,
    /// The side button a left press started on.
    pressed_button: Option<InputButtonKind>,
    /// Last pointer position seen over the field, for hovering the buttons.
    pointer: Option<Point>,
    /// The field's actions ([`Input::action`]), kept for the field's life
    /// so callbacks the program connects to them stay.
    actions: Vec<Action>,
    /// Changes the right click's menu ([`Input::on_context_menu`]).
    context_menu_hook: Option<MenuHook>,
}

impl Input {
    /// Made from Export to JSON ([`crate::json`]): without a validator,
    /// which is code.
    pub fn from_json(json: &JsonObject, loader: &WidgetLoader) -> Self {
        let mut input = Self::new();
        if let Some(seconds) = json.get_f32("reveal_peek") {
            input.peek_duration = Duration::from_secs_f32(seconds);
        }
        if let Some(items) = json.get_array("key_bindings") {
            // The saved list is every binding: it replaces the defaults.
            let mut bindings = TextKeyBindings::empty();
            for item in items {
                let shortcut = item
                    .get("shortcut")
                    .and_then(|value| value.as_str())
                    .and_then(crate::Shortcut::parse);
                let action = item
                    .get("action")
                    .and_then(|value| value.as_str())
                    .and_then(EditAction::from_json_name);
                match (shortcut, action) {
                    (Some(shortcut), Some(action)) => {
                        bindings = bindings.bind(shortcut.key, shortcut.modifiers, action);
                    }
                    _ => loader.warn(format!("key binding {item}: cannot read it")),
                }
            }
            input.key_bindings = bindings;
        }
        input.placeholder = json.get_str("placeholder").map(str::to_string);
        input.font_size = json.get_f32("font_size");
        if let Some(readonly) = json.get_bool("readonly") {
            input.readonly = readonly;
        }
        if let Some(password) = json.get_bool("password") {
            input.set_password(password);
        }
        if let Some(sticky) = json.get_bool("reveal_sticky") {
            input.reveal_sticky = sticky;
        }
        if let Some(enabled) = json.get_bool("clear_button") {
            input.clear_button = enabled;
        }
        if let Some(enabled) = json.get_bool("reveal_button") {
            input.reveal_button = enabled;
        }
        if let Some(enabled) = json.get_bool("caps_lock_icon") {
            input.caps_lock_icon = enabled;
        }
        if let Some(mode) = json.get_name("validation_mode") {
            input.validation_mode = mode;
        }
        if let Some(text) = json.get_str("text") {
            input.set_text(text);
        }
        input
    }

    /// Creates an empty input.
    pub fn new() -> Self {
        Self {
            text: String::new(),
            valid: true,
            cursor: 0,
            anchor: 0,
            selecting: false,
            last_press: None,
            placeholder: None,
            font_size: None,
            direction: crate::TextDirection::Auto,
            ctrl_shift: false,
            readonly: false,
            starts_enabled: true,
            on_change: None,
            on_submit: None,
            password: false,
            revealed: false,
            reveal_held: false,
            peek: None,
            blink: None,
            caret_on: true,
            peek_serial: 0,
            peek_duration: Duration::from_millis(1300),
            reveal_sticky: false,
            clear_button: true,
            reveal_button: true,
            caps_lock_icon: true,
            validator: None,
            validation_mode: ValidationMode::None,
            key_bindings: TextKeyBindings::native(),
            history: UndoStack::default(),
            scroll: 0.0,
            pressed_button: None,
            pointer: None,
            actions: Self::new_actions(&TextKeyBindings::native()),
            context_menu_hook: None,
        }
    }

    /// The field's actions, in menu order, each with the callback doing
    /// its edit; the shortcuts are set from the key bindings
    /// ([`Input::set_key_bindings`]).
    fn new_actions(bindings: &TextKeyBindings) -> Vec<Action> {
        let platform = bindings.platform();
        let action = |standard: StandardAction, edit: Edit| {
            standard.action(platform).on_trigger(move |ctx| {
                ctx.with_widget(|input: &mut Input, ctx| input.run_edit(ctx, edit));
            })
        };
        // A move, as its key does without Shift.
        let move_by = |standard: StandardAction| {
            let edit = standard.edit_action().expect("a move");
            standard.action(platform).on_trigger(move |ctx| {
                ctx.with_widget(|input: &mut Input, ctx| {
                    input.perform(ctx.ui(), edit, false);
                    input.scroll_to_cursor(ctx);
                    ctx.invalidate();
                });
            })
        };
        vec![
            action(StandardAction::Undo, |input, _| input.undo()),
            action(StandardAction::Redo, |input, _| input.redo()),
            action(StandardAction::Cut, |input, ui| input.cut(ui)),
            action(StandardAction::Copy, |input, ui| {
                input.copy(ui);
                false
            }),
            action(StandardAction::Paste, |input, ui| input.paste(ui)),
            action(StandardAction::Delete, |input, _| input.delete_selection()),
            action(StandardAction::SelectAll, |input, _| {
                input.select_all();
                false
            }),
            // Sticky, the trigger toggled it already; else a peek.
            StandardAction::ShowPassword
                .action(platform)
                .on_trigger(|action| {
                    let checked = action.checked;
                    action.with_widget(|input: &mut Input, ctx| match checked {
                        Some(shown) => {
                            input.revealed = shown;
                            ctx.invalidate();
                        }
                        None => input.start_peek(ctx),
                    });
                }),
            move_by(StandardAction::MovePreviousWord),
            move_by(StandardAction::MoveNextWord),
            move_by(StandardAction::MoveLineStart),
            move_by(StandardAction::MoveLineEnd),
        ]
    }

    /// The field's action `standard` (Undo, Redo, Cut, Copy, Paste, Delete,
    /// Select All, or a move: previous or next word, start or end of
    /// line), shared:
    /// connect callbacks to it, change its title, or show it in a menu.
    /// `None` for an action the field has not. Its shortcuts are the key
    /// bindings' keys, set again when they change.
    ///
    /// ```
    /// use svision_core::prelude::*;
    ///
    /// let input = Input::new();
    /// input
    ///     .action(StandardAction::Copy)
    ///     .unwrap()
    ///     .connect(|_| println!("copied"));
    /// ```
    pub fn action(&self, standard: StandardAction) -> Option<Action> {
        self.actions
            .iter()
            .find(|action| action.id() == standard.id())
            .cloned()
    }

    /// Sets the actions' enabled state from the field's: what is selected,
    /// read only, masked.
    fn update_actions(&self) {
        let selected = self.selection().is_some();
        let editable = !self.readonly;
        let visible = !self.is_masked();
        for action in &self.actions {
            let enabled = match action.id() {
                StandardAction::SELECT_ALL => !self.text.is_empty(),
                StandardAction::CUT => editable && visible && selected,
                StandardAction::COPY => visible && selected,
                StandardAction::PASTE => editable,
                StandardAction::DELETE => editable && selected,
                StandardAction::UNDO => editable && self.can_undo(),
                StandardAction::REDO => editable && self.can_redo(),
                StandardAction::MOVE_PREVIOUS_WORD
                | StandardAction::MOVE_NEXT_WORD
                | StandardAction::MOVE_LINE_START
                | StandardAction::MOVE_LINE_END => !self.text.is_empty(),
                StandardAction::SHOW_PASSWORD => {
                    // Shown on password fields that may show it; a toggle
                    // when sticky, showing whether it is shown.
                    action.set_visible(self.password && self.reveal_button);
                    action.set_checkable(self.reveal_sticky);
                    if self.reveal_sticky {
                        action.set_checked(self.revealed);
                    }
                    action.is_enabled()
                }
                _ => action.is_enabled(),
            };
            action.set_enabled(enabled);
        }
    }

    /// Shows the password for [`reveal_peek`](Self::reveal_peek), from
    /// now: a peek already on starts over.
    fn start_peek(&mut self, ctx: &mut EventCtx) {
        let ui = ctx.ui().clone();
        if let Some(timer) = self.peek.take() {
            ui.stop_timer(timer);
        }
        let id = ctx.id();
        self.peek_serial += 1;
        let serial = self.peek_serial;
        let timer = ui.start_timer(self.peek_duration, false, move |ui| {
            ui.with_widget(id, |widget, ctx| {
                if let Some(input) = widget.find_mut::<Input>()
                    && input.peek_serial == serial
                {
                    input.peek = None;
                    ctx.invalidate();
                }
            });
        });
        self.peek = Some(timer);
        ctx.invalidate();
    }

    /// Starts the caret's blink from its on phase, while the field has
    /// focus; without focus, there is none.
    fn restart_blink(&mut self, ctx: &mut EventCtx) {
        self.stop_blink(ctx.ui());
        self.caret_on = true;
        if ctx.state.focused {
            let id = ctx.id();
            let timer = ctx.ui().start_timer(CARET_BLINK, true, move |ui| {
                ui.with_widget(id, |widget, ctx| {
                    if let Some(input) = widget.find_mut::<Input>() {
                        input.caret_on = !input.caret_on;
                        ctx.invalidate();
                    }
                });
            });
            self.blink = Some(timer);
        }
        ctx.invalidate();
    }

    /// Stops the caret's blink, when the field loses focus.
    fn stop_blink(&mut self, ui: &crate::Ui) {
        if let Some(timer) = self.blink.take() {
            ui.stop_timer(timer);
        }
    }

    /// Masks a password shown by a peek or a held button: the focus or
    /// the window went elsewhere. A sticky reveal stays.
    fn end_peek(&mut self, ctx: &mut EventCtx) {
        if let Some(timer) = self.peek.take() {
            ctx.ui().stop_timer(timer);
        }
        self.reveal_held = false;
    }

    /// Gives the actions the shortcuts `bindings` give them.
    fn update_shortcuts(&self, bindings: &TextKeyBindings) {
        for action in &self.actions {
            if let Some(standard) = StandardAction::from_id(action.id()) {
                action.set_shortcuts(standard.shortcuts(bindings));
            }
        }
    }

    /// Creates an input pre-filled with `text`.
    pub fn with_text(text: impl Into<String>) -> Self {
        let mut input = Self::new();
        input.set_text(text);
        input
    }

    /// Makes this a password field: the text is drawn masked (the theme
    /// picks the character, [`Theme::password_mask`]) and the reveal button
    /// is offered.
    pub fn password(mut self, password: bool) -> Self {
        self.set_password(password);
        self
    }

    /// Turns password mode on or off; either way the text starts hidden.
    pub fn set_password(&mut self, password: bool) {
        self.password = password;
        self.revealed = false;
        self.reveal_held = false;
        // Its timer, when it comes, finds another serial.
        self.peek = None;
        self.peek_serial += 1;
    }

    pub fn is_password(&self) -> bool {
        self.password
    }

    /// Shows (`true`) or masks a password field's text, as the sticky
    /// reveal does (and checks or unchecks the Show Password action, without
    /// its callbacks). No effect on the display of a normal field.
    pub fn set_revealed(&mut self, revealed: bool) {
        self.revealed = revealed;
    }

    /// Whether a password field currently shows its text: revealed, its
    /// reveal button held, or a peek on.
    pub fn is_revealed(&self) -> bool {
        self.revealed || self.reveal_held || self.peek.is_some()
    }

    /// How long the Show Password action shows the password when the reveal
    /// is not sticky; 1.3 seconds by default.
    pub fn reveal_peek(mut self, duration: Duration) -> Self {
        self.peek_duration = duration;
        self
    }

    pub fn set_reveal_peek(&mut self, duration: Duration) {
        self.peek_duration = duration;
    }

    /// Makes the reveal button sticky: each click shows or hides the
    /// password. By default (`false`) the password shows only while the
    /// button is held down.
    pub fn reveal_sticky(mut self, sticky: bool) -> Self {
        self.set_reveal_sticky(sticky);
        self
    }

    /// Sets whether the reveal button is sticky. Turning it off hides a
    /// shown password.
    pub fn set_reveal_sticky(&mut self, sticky: bool) {
        self.reveal_sticky = sticky;
        if !sticky {
            self.revealed = false;
        }
    }

    pub fn is_reveal_sticky(&self) -> bool {
        self.reveal_sticky
    }

    /// Whether the text is drawn masked right now.
    pub fn is_masked(&self) -> bool {
        self.password && !self.is_revealed()
    }

    /// Enables (default) or disables the clear button.
    pub fn clear_button(mut self, enabled: bool) -> Self {
        self.clear_button = enabled;
        self
    }

    pub fn set_clear_button(&mut self, enabled: bool) {
        self.clear_button = enabled;
    }

    pub fn has_clear_button(&self) -> bool {
        self.clear_button
    }

    /// Enables (default) or disables the reveal button of password fields.
    pub fn reveal_button(mut self, enabled: bool) -> Self {
        self.reveal_button = enabled;
        self
    }

    pub fn set_reveal_button(&mut self, enabled: bool) {
        self.reveal_button = enabled;
    }

    pub fn has_reveal_button(&self) -> bool {
        self.reveal_button
    }

    /// Sets the validator: given the whole text, says whether it is valid.
    /// What happens with invalid text depends on the
    /// [validation mode](Self::validation_mode).
    ///
    /// ```
    /// use svision_core::prelude::*;
    ///
    /// let numbers = Input::new()
    ///     .validator(|text| text.chars().all(|c| c.is_ascii_digit()))
    ///     .validation_mode(ValidationMode::Block);
    /// assert!(numbers.is_valid());
    /// ```
    pub fn validator(mut self, validator: impl Fn(&str) -> bool + 'static) -> Self {
        self.set_validator(validator);
        self
    }

    pub fn set_validator(&mut self, validator: impl Fn(&str) -> bool + 'static) {
        self.validator = Some(Box::new(validator));
        self.revalidate();
    }

    /// Removes the validator; any text is valid again.
    pub fn clear_validator(&mut self) {
        self.validator = None;
        self.valid = true;
    }

    /// Runs the validator on the current text and keeps the result.
    fn revalidate(&mut self) {
        self.valid = self
            .validator
            .as_ref()
            .is_none_or(|validator| validator(&self.text));
    }

    pub fn validation_mode(mut self, mode: ValidationMode) -> Self {
        self.validation_mode = mode;
        self
    }

    pub fn set_validation_mode(&mut self, mode: ValidationMode) {
        self.validation_mode = mode;
    }

    pub fn current_validation_mode(&self) -> ValidationMode {
        self.validation_mode
    }

    /// Whether the text passes the validator (always, without one). Text set
    /// with [`set_text`](Self::set_text) is not checked when set, so it can
    /// be invalid even in [`ValidationMode::Block`].
    pub fn is_valid(&self) -> bool {
        self.valid
    }

    /// Replaces `range` of the text with `with` and puts the cursor after
    /// it, unless blocking validation refuses the result. Returns whether
    /// the text changed.
    fn replace(&mut self, range: std::ops::Range<usize>, with: &str, kind: EditKind) -> bool {
        if range.is_empty() && with.is_empty() {
            return false;
        }
        let before = (self.anchor, self.cursor);
        let removed = self.text[range.clone()].to_string();
        let mut next = self.text.clone();
        next.replace_range(range.clone(), with);
        let valid = self
            .validator
            .as_ref()
            .is_none_or(|validator| validator(&next));
        if !valid && self.validation_mode == ValidationMode::Block {
            return false;
        }
        self.text = next;
        self.valid = valid;
        self.cursor = range.start + with.len();
        self.anchor = self.cursor;
        self.history.push(LineEdit {
            at: range.start,
            removed,
            inserted: with.to_string(),
            before,
            after: (self.anchor, self.cursor),
            kind,
        });
        true
    }

    /// Enables (default) or disables the caps lock indicator.
    pub fn caps_lock_icon(mut self, enabled: bool) -> Self {
        self.caps_lock_icon = enabled;
        self
    }

    pub fn set_caps_lock_icon(&mut self, enabled: bool) {
        self.caps_lock_icon = enabled;
    }

    pub fn has_caps_lock_icon(&self) -> bool {
        self.caps_lock_icon
    }

    /// Whether a side button or the caps lock indicator is shown right now.
    /// `caps_lock` is whether the field has focus while caps lock is on.
    pub fn is_button_visible(&self, kind: InputButtonKind, caps_lock: bool) -> bool {
        match kind {
            InputButtonKind::Clear => self.clear_button && !self.readonly && !self.text.is_empty(),
            InputButtonKind::Reveal => self.password && self.reveal_button,
            InputButtonKind::CapsLock => self.caps_lock_icon && !self.readonly && caps_lock,
        }
    }

    /// The side buttons the field is set up with, each in a fixed slot in
    /// `bounds`, rightmost first: clear is always last in the field, then
    /// reveal, then the caps lock indicator nearest the text. A slot is
    /// reserved whether its button shows or not, so the text never moves when
    /// a button comes or goes.
    fn button_slots(&self, bounds: Rect, theme: &dyn Theme) -> Vec<(InputButtonKind, Rect)> {
        let size = theme.input_button_size();
        let inner = bounds.inset_all(1.0);
        let mut right = inner.right() - BUTTON_MARGIN;
        let mut slots = Vec::new();
        for kind in [
            InputButtonKind::Clear,
            InputButtonKind::Reveal,
            InputButtonKind::CapsLock,
        ] {
            if self.is_button_configured(kind) {
                let rect = Rect::new(
                    right - size,
                    inner.y + (inner.height - size) / 2.0,
                    size,
                    size,
                );
                slots.push((kind, rect));
                right = rect.x - BUTTON_GAP;
            }
        }
        slots
    }

    /// Whether the field can ever show the button (whatever the text, focus
    /// or caps lock state).
    fn is_button_configured(&self, kind: InputButtonKind) -> bool {
        match kind {
            InputButtonKind::Clear => self.clear_button && !self.readonly,
            InputButtonKind::Reveal => self.password && self.reveal_button,
            InputButtonKind::CapsLock => self.caps_lock_icon && !self.readonly,
        }
    }

    /// The visible side buttons and where they sit in `bounds`, rightmost
    /// first. `caps_lock` is whether the field has focus while caps lock is
    /// on.
    pub fn button_rects(
        &self,
        bounds: Rect,
        theme: &dyn Theme,
        caps_lock: bool,
    ) -> Vec<(InputButtonKind, Rect)> {
        self.button_slots(bounds, theme)
            .into_iter()
            .filter(|(kind, _)| self.is_button_visible(*kind, caps_lock))
            .collect()
    }

    /// The clickable side button under `point`, if any (the caps lock
    /// indicator is not one).
    pub fn button_at(
        &self,
        point: Point,
        bounds: Rect,
        theme: &dyn Theme,
    ) -> Option<InputButtonKind> {
        // The indicator sits left of the buttons, so it never shifts them.
        self.button_rects(bounds, theme, false)
            .into_iter()
            .find(|(_, rect)| rect.contains(point))
            .map(|(kind, _)| kind)
    }

    /// Whether the caps lock indicator applies: focused while caps lock is on.
    fn caps_lock_shown(focused: bool, ui: &crate::Ui) -> bool {
        focused && ui.caps_lock()
    }

    /// Room the side buttons could take, so the field does not change its
    /// size as they come and go.
    fn buttons_reserve(&self, theme: &dyn Theme) -> f32 {
        let count = [
            self.password && self.reveal_button,
            self.clear_button && !self.readonly,
            self.caps_lock_icon && !self.readonly,
        ]
        .into_iter()
        .filter(|shown| *shown)
        .count();
        if count == 0 {
            0.0
        } else {
            count as f32 * (theme.input_button_size() + BUTTON_GAP) + BUTTON_MARGIN
        }
    }

    /// The text as drawn: masked in password mode.
    fn display_text(&self, theme: &dyn Theme) -> Cow<'_, str> {
        if self.is_masked() {
            let mask = theme.password_mask();
            Cow::Owned(self.text.chars().map(|_| mask).collect())
        } else {
            Cow::Borrowed(&self.text)
        }
    }

    /// Byte index in the displayed text of byte `index` of the real text.
    fn display_index(&self, display: &str, index: usize) -> usize {
        if !self.is_masked() {
            return index;
        }
        let chars = self.text[..index].chars().count();
        display
            .char_indices()
            .nth(chars)
            .map(|(byte, _)| byte)
            .unwrap_or(display.len())
    }

    /// Byte index in the real text of byte `index` of the displayed text.
    fn text_index(&self, display: &str, index: usize) -> usize {
        if !self.is_masked() {
            return index;
        }
        let chars = display[..index].chars().count();
        self.text
            .char_indices()
            .nth(chars)
            .map(|(byte, _)| byte)
            .unwrap_or(self.text.len())
    }

    /// Runs a side button.
    fn activate(&mut self, kind: InputButtonKind, ctx: &mut EventCtx) {
        match kind {
            InputButtonKind::Clear => {
                if self.replace(0..self.text.len(), "", EditKind::Other) {
                    self.notify_change(ctx);
                }
            }
            // Through the action, so its callbacks hear of it; once the
            // event is done, the field back in the tree.
            InputButtonKind::Reveal if self.reveal_sticky => {
                self.update_actions();
                if let Some(action) = self.action(StandardAction::ShowPassword) {
                    let handle = ctx.handle();
                    ctx.ui().defer(move |ui| {
                        action.trigger(ui, Some(handle));
                    });
                }
            }
            // Holding shows it until the release, handled there.
            InputButtonKind::Reveal | InputButtonKind::CapsLock => {}
        }
        ctx.invalidate();
    }

    /// Returns the current text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the current text and moves the cursor to the end.
    /// Replaces the text and moves the cursor to the end. This is not an
    /// edit the user can undo: it starts a new history.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.cursor = self.text.len();
        self.anchor = self.cursor;
        self.history.clear();
        self.revalidate();
    }

    /// Takes back the last edit (a run of typing or deleting counts as
    /// one), restoring the selection it had. Returns whether there was one.
    /// Not fired through [`on_change`](Self::on_change) when called from
    /// code; Ctrl+Z (Command+Z on macOS) does fire it.
    pub fn undo(&mut self) -> bool {
        if self.readonly {
            return false;
        }
        let mut history = std::mem::take(&mut self.history);
        let undone = history.undo(self);
        self.history = history;
        undone
    }

    /// Applies the last undone edit again. Returns whether there was one.
    pub fn redo(&mut self) -> bool {
        if self.readonly {
            return false;
        }
        let mut history = std::mem::take(&mut self.history);
        let redone = history.redo(self);
        self.history = history;
        redone
    }

    pub fn can_undo(&self) -> bool {
        !self.readonly && self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        !self.readonly && self.history.can_redo()
    }

    /// Forgets the undo history.
    pub fn clear_undo_history(&mut self) {
        self.history.clear();
    }

    /// Sets how many edits can be undone (0: no limit); 100 by default.
    pub fn set_undo_limit(&mut self, limit: usize) {
        self.history.set_limit(limit);
    }

    pub fn undo_limit(&self) -> usize {
        self.history.limit()
    }

    /// The selected byte range of [`text`](Self::text), if any. Both ends
    /// are on character boundaries.
    pub fn selection(&self) -> Option<Range<usize>> {
        let range = self.anchor.min(self.cursor)..self.anchor.max(self.cursor);
        (!range.is_empty()).then_some(range)
    }

    pub fn has_selection(&self) -> bool {
        self.selection().is_some()
    }

    /// The selected text, if any.
    pub fn selected_text(&self) -> Option<&str> {
        self.selection().map(|range| &self.text[range])
    }

    /// Selects `range` (byte indices; each end is moved back to a character
    /// boundary and kept within the text). The cursor goes to its end.
    pub fn set_selection(&mut self, range: Range<usize>) {
        self.history.seal();
        self.anchor = self.floor_boundary(range.start);
        self.cursor = self.floor_boundary(range.end);
    }

    /// Selects the whole text, the cursor at its end.
    pub fn select_all(&mut self) {
        self.history.seal();
        self.anchor = 0;
        self.cursor = self.text.len();
    }

    /// Drops the selection, keeping the cursor where it is.
    pub fn clear_selection(&mut self) {
        self.anchor = self.cursor;
    }

    /// `index`, kept within the text and moved back to a character boundary.
    fn floor_boundary(&self, index: usize) -> usize {
        let mut index = index.min(self.text.len());
        while !self.text.is_char_boundary(index) {
            index -= 1;
        }
        index
    }

    /// Moves the cursor to `index`; `extend` keeps the anchor, selecting
    /// what is between, else the selection is dropped.
    fn move_cursor(&mut self, index: usize, extend: bool) {
        // Typing somewhere else starts a new undo step.
        self.history.seal();
        self.cursor = index;
        if !extend {
            self.anchor = index;
        }
    }

    /// The word around byte `index` (a masked password is one word).
    fn word_at(&self, index: usize) -> Range<usize> {
        if self.is_masked() {
            return 0..self.text.len();
        }
        let end = next_word_boundary(&self.text, index, WordStop::End);
        let start = prev_word_start(&self.text, end).min(index);
        start..end
    }

    /// Shows `text` in a muted colour while the field is empty.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /// The placeholder shown while the field is empty.
    pub fn placeholder_text(&self) -> Option<&str> {
        self.placeholder.as_deref()
    }

    /// Sets the placeholder shown while the field is empty.
    pub fn set_placeholder(&mut self, text: impl Into<String>) {
        self.placeholder = Some(text.into());
    }

    /// Callback fired whenever the user changes the text. It gets the
    /// input, for its [`text`](Self::text), [`is_valid`](Self::is_valid)
    /// and so on.
    pub fn on_change<F>(mut self, callback: F) -> Self
    where
        F: FnMut(&Input, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(callback));
        self
    }

    /// Replaces the change callback.
    pub fn set_on_change<F>(&mut self, callback: F)
    where
        F: FnMut(&Input, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(callback));
    }

    /// Callback fired when the user presses Enter, with the input. Fired
    /// whatever the validation says; check [`is_valid`](Self::is_valid) in
    /// it if that matters. Without one, Enter goes on to the parent.
    /// Changes the menu a right click opens: `hook` gets the field and its
    /// menu ([`context_menu`](Self::context_menu)), and returns the menu to
    /// show, with items added, say.
    ///
    /// ```
    /// use svision_core::prelude::*;
    ///
    /// let search = Action::new("&Search the Web", "text.search");
    /// let input = Input::new().on_context_menu(move |_, menu| {
    ///     menu.separator().action(search.clone())
    /// });
    /// ```
    pub fn on_context_menu(
        mut self,
        hook: impl Fn(&Input, PopupMenu) -> PopupMenu + 'static,
    ) -> Self {
        self.context_menu_hook = Some(Box::new(hook));
        self
    }

    pub fn on_submit<F>(mut self, callback: F) -> Self
    where
        F: FnMut(&Input, &mut EventCtx) + 'static,
    {
        self.on_submit = Some(Box::new(callback));
        self
    }

    /// Replaces the submit callback.
    pub fn set_on_submit<F>(&mut self, callback: F)
    where
        F: FnMut(&Input, &mut EventCtx) + 'static,
    {
        self.on_submit = Some(Box::new(callback));
    }

    /// Returns the cursor position (byte index into `text`).
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Makes the input read-only: the text cannot be edited (typing,
    /// Backspace/Delete and the clear button are off), but the field still
    /// takes focus and the cursor still moves, by mouse and keys. The theme
    /// draws it differently ([`Theme::draw_input`]).
    /// [`set_text`](Self::set_text) still works.
    /// Whether the field starts enabled (`false` greys it out and it takes
    /// no input). Once in the tree, [`WidgetHandle::set_enabled`] changes it.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.starts_enabled = enabled;
        self
    }

    pub fn readonly(mut self, readonly: bool) -> Self {
        self.set_readonly(readonly);
        self
    }

    /// Sets whether the input is read-only.
    pub fn set_readonly(&mut self, readonly: bool) {
        self.readonly = readonly;
        if readonly && self.pressed_button == Some(InputButtonKind::Clear) {
            self.pressed_button = None;
        }
    }

    /// Returns whether the input is read-only.
    pub fn is_readonly(&self) -> bool {
        self.readonly
    }

    /// The paragraph direction: `Auto` (the text's first strong character
    /// decides, the default), or a forced left-to-right or right-to-left.
    /// Ctrl+Shift changes it while the field has focus, as Windows does.
    pub fn direction(mut self, direction: crate::TextDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Sets the paragraph direction; see [`Input::direction`].
    pub fn set_direction(&mut self, direction: crate::TextDirection) {
        self.direction = direction;
    }

    /// The paragraph direction, as set or as Ctrl+Shift chose it.
    pub fn text_direction(&self) -> crate::TextDirection {
        self.direction
    }

    /// Whether the text runs right to left in the field's direction.
    pub fn is_right_to_left(&self) -> bool {
        self.direction.is_rtl(&self.text)
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    fn font(&self, default_size: f32) -> FontSpec {
        FontSpec::new(self.font_size.unwrap_or(default_size))
    }

    /// Byte index of the grapheme cluster boundary before the cursor: what
    /// Backspace removes, so a letter with accents goes in one step.
    fn prev_grapheme_boundary(&self) -> usize {
        GraphemeCursor::new(self.cursor, self.text.len(), true)
            .prev_boundary(&self.text, 0)
            .ok()
            .flatten()
            .unwrap_or(0)
    }

    /// Byte index of the grapheme cluster boundary after the cursor.
    fn next_grapheme_boundary(&self) -> usize {
        GraphemeCursor::new(self.cursor, self.text.len(), true)
            .next_boundary(&self.text, 0)
            .ok()
            .flatten()
            .unwrap_or(self.text.len())
    }

    /// Sets the keys used for editing; [`TextKeyBindings::native`] by default.
    /// Sets the key bindings; the actions' shortcuts follow their platform.
    pub fn key_bindings(mut self, bindings: TextKeyBindings) -> Self {
        self.set_key_bindings(bindings);
        self
    }

    pub fn set_key_bindings(&mut self, bindings: TextKeyBindings) {
        self.update_shortcuts(&bindings);
        self.key_bindings = bindings;
    }

    pub fn current_key_bindings(&self) -> &TextKeyBindings {
        &self.key_bindings
    }

    /// How far the text is scrolled left, in pixels: non-zero when the text
    /// is wider than the field and the cursor is past its right edge.
    pub fn scroll_offset(&self) -> f32 {
        self.scroll
    }

    /// Where the word before the cursor starts. A masked password is one
    /// word, so its parts cannot be told apart.
    fn word_left(&self) -> usize {
        if self.is_masked() {
            0
        } else {
            prev_word_start(&self.text, self.cursor)
        }
    }

    /// Where the next word boundary after the cursor is.
    fn word_right(&self) -> usize {
        if self.is_masked() {
            self.text.len()
        } else {
            next_word_boundary(
                &self.text,
                self.cursor,
                self.key_bindings.word_forward_stop(),
            )
        }
    }

    /// Copies the selected text to the clipboard. Nothing without a
    /// selection, and never from a masked password.
    pub fn copy(&self, ui: &crate::Ui) -> bool {
        if self.is_masked() {
            return false;
        }
        let Some(selected) = self.selected_text() else {
            return false;
        };
        ui.clipboard().set_text(selected);
        true
    }

    /// Moves the selected text to the clipboard. Returns whether the text
    /// changed; refused when read-only, from a masked password, or when
    /// blocking validation rejects the result.
    pub fn cut(&mut self, ui: &crate::Ui) -> bool {
        if self.readonly || self.is_masked() {
            return false;
        }
        let Some(range) = self.selection() else {
            return false;
        };
        let selected = self.text[range.clone()].to_string();
        if !self.replace(range, "", EditKind::Other) {
            return false;
        }
        ui.clipboard().set_text(&selected);
        true
    }

    /// Inserts the clipboard's text at the cursor, replacing the selection,
    /// line breaks turned into spaces (the field has one line). Refused when read-only or when
    /// blocking validation rejects the result. Returns whether the text
    /// changed; [`on_change`](Self::on_change) is only fired for pastes made
    /// with the keyboard.
    pub fn paste(&mut self, ui: &crate::Ui) -> bool {
        if self.readonly {
            return false;
        }
        let Some(pasted) = ui.clipboard().text() else {
            return false;
        };
        let line: String = pasted
            .replace("\r\n", " ")
            .chars()
            .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
            .collect();
        self.replace(self.edit_range(), &line, EditKind::Other)
    }

    /// What typing replaces: the selection, else nothing at the cursor.
    fn edit_range(&self) -> Range<usize> {
        self.selection().unwrap_or(self.cursor..self.cursor)
    }

    /// Scrolls the text so the cursor shows.
    fn scroll_to_cursor(&mut self, ctx: &EventCtx) {
        let theme = ctx.theme();
        let font = self.font(theme.font_size());
        let focused = ctx.state.focused && ctx.state.window_active;
        let caps_lock = Self::caps_lock_shown(focused, ctx.ui());
        let text_area = self.text_rect(ctx.bounds, theme.as_ref(), caps_lock);
        self.scroll = self.visible_scroll(ctx.ui(), &font, text_area);
    }

    /// The menu a right click opens: Undo and Redo; Cut, Copy, Paste and
    /// Delete; Select All; enabled as they can run now. Then as
    /// [`on_context_menu`](Self::on_context_menu) changes it.
    pub fn context_menu(&self) -> PopupMenu {
        let menu = self.standard_context_menu();
        match &self.context_menu_hook {
            Some(hook) => hook(self, menu),
            None => menu,
        }
    }

    fn standard_context_menu(&self) -> PopupMenu {
        self.update_actions();
        let action = |standard: StandardAction| self.action(standard).expect("the field's");
        let menu = PopupMenu::new()
            .action(action(StandardAction::Undo))
            .action(action(StandardAction::Redo))
            .separator()
            .action(action(StandardAction::Cut))
            .action(action(StandardAction::Copy))
            .action(action(StandardAction::Paste))
            .action(action(StandardAction::Delete))
            .separator()
            .action(action(StandardAction::SelectAll))
            .separator()
            .action(action(StandardAction::ShowPassword))
            .separator()
            .submenu("Text direction", self.direction_menu());
        if self.readonly || self.is_masked() {
            menu
        } else {
            menu.submenu("Insert Unicode control", Self::unicode_menu())
        }
    }

    /// The paragraph direction's items: Auto, left to right, right to left;
    /// the one in effect is checked.
    fn direction_menu(&self) -> PopupMenu {
        let item = |title: &str, id: &str, direction: TextDirection| {
            Action::new(title, id)
                .checkable()
                .checked(self.direction == direction)
                .on_trigger(move |ctx| {
                    ctx.with_widget(|input: &mut Input, ctx| {
                        input.set_direction(direction);
                        ctx.invalidate();
                    });
                })
        };
        PopupMenu::new()
            .action(item(
                "Auto detect",
                "input.direction.auto",
                TextDirection::Auto,
            ))
            .action(item(
                "Left to right",
                "input.direction.ltr",
                TextDirection::LeftToRight,
            ))
            .action(item(
                "Right to left",
                "input.direction.rtl",
                TextDirection::RightToLeft,
            ))
    }

    /// The Unicode control characters that set or mark the text's direction
    /// (and a few other formatting ones), as Qt and Windows offer them.
    fn unicode_menu() -> PopupMenu {
        const CONTROLS: [(&str, &str, char); 15] = [
            ("LRM: Left-to-right mark", "input.unicode.lrm", '\u{200E}'),
            ("RLM: Right-to-left mark", "input.unicode.rlm", '\u{200F}'),
            ("ALM: Arabic letter mark", "input.unicode.alm", '\u{061C}'),
            ("ZWJ: Zero-width joiner", "input.unicode.zwj", '\u{200D}'),
            (
                "ZWNJ: Zero-width non-joiner",
                "input.unicode.zwnj",
                '\u{200C}',
            ),
            ("ZWSP: Zero-width space", "input.unicode.zwsp", '\u{200B}'),
            (
                "LRE: Start left-to-right embedding",
                "input.unicode.lre",
                '\u{202A}',
            ),
            (
                "RLE: Start right-to-left embedding",
                "input.unicode.rle",
                '\u{202B}',
            ),
            (
                "PDF: Pop directional formatting",
                "input.unicode.pdf",
                '\u{202C}',
            ),
            (
                "LRO: Start left-to-right override",
                "input.unicode.lro",
                '\u{202D}',
            ),
            (
                "RLO: Start right-to-left override",
                "input.unicode.rlo",
                '\u{202E}',
            ),
            (
                "LRI: Left-to-right isolate",
                "input.unicode.lri",
                '\u{2066}',
            ),
            (
                "RLI: Right-to-left isolate",
                "input.unicode.rli",
                '\u{2067}',
            ),
            ("FSI: First strong isolate", "input.unicode.fsi", '\u{2068}'),
            (
                "PDI: Pop directional isolate",
                "input.unicode.pdi",
                '\u{2069}',
            ),
        ];
        CONTROLS
            .iter()
            .fold(PopupMenu::new(), |menu, &(title, id, control)| {
                menu.action(Action::new(title, id).on_trigger(move |ctx| {
                    ctx.with_widget(|input: &mut Input, ctx| input.insert_control(ctx, control));
                }))
            })
    }

    /// Inserts a Unicode control character at the cursor, replacing the
    /// selection.
    fn insert_control(&mut self, ctx: &mut EventCtx, control: char) {
        if self.readonly {
            return;
        }
        if self.replace(self.edit_range(), &control.to_string(), EditKind::Other) {
            self.notify_change(ctx);
        }
        self.scroll_to_cursor(ctx);
        ctx.invalidate();
    }

    /// The cursor position nearest `position`, a point of the window.
    fn index_at(&self, ctx: &EventCtx, position: Point) -> usize {
        let theme = ctx.theme();
        let font = self.font(theme.font_size());
        let focused = ctx.state.focused && ctx.state.window_active;
        let caps_lock = Self::caps_lock_shown(focused, ctx.ui());
        let text_area = self.text_rect(ctx.bounds, theme.as_ref(), caps_lock);
        let scroll = self.visible_scroll(ctx.ui(), &font, text_area);
        let display = self.display_text(theme.as_ref());
        let offset = self.align_offset(ctx.ui(), &display, &font, text_area.width);
        self.cursor_at_position(&font, &ctx.ui, position.x - text_area.x + scroll - offset)
    }

    /// Runs `edit` for one of the field's actions, then tells of the change
    /// and redraws.
    fn run_edit(&mut self, ctx: &mut EventCtx, edit: Edit) {
        if edit(self, ctx.ui()) {
            self.notify_change(ctx);
        }
        self.scroll_to_cursor(ctx);
        ctx.invalidate();
    }

    /// Deletes the selected text. Returns whether the text changed;
    /// refused when read-only, or when blocking validation rejects the
    /// result.
    pub fn delete_selection(&mut self) -> bool {
        if self.readonly {
            return false;
        }
        let Some(range) = self.selection() else {
            return false;
        };
        self.replace(range, "", EditKind::Other)
    }

    /// Runs an editing action; `extend` (Shift) makes moves extend the
    /// selection. Returns whether the text changed.
    fn perform(&mut self, ui: &crate::Ui, action: EditAction, extend: bool) -> bool {
        if action.edits() && self.readonly {
            return false;
        }
        let cursor = self.cursor;
        let selection = self.selection();
        let font = self.font(ui.theme().font_size());
        // Deleting with a selection deletes just the selection.
        if action.deletes()
            && let Some(range) = selection.clone()
        {
            return self.replace(range, "", EditKind::Other);
        }
        let target = match action {
            // Without Shift, arrows first collapse a selection to its side.
            EditAction::MoveLeft => match selection {
                Some(range) if !extend => range.start,
                _ => self.visual_move(ui, &font, crate::Direction::Left),
            },
            EditAction::MoveRight => match selection {
                Some(range) if !extend => range.end,
                _ => self.visual_move(ui, &font, crate::Direction::Right),
            },
            EditAction::MoveWordLeft => self.word_left(),
            EditAction::MoveWordRight => self.word_right(),
            EditAction::MoveLineStart => 0,
            EditAction::MoveLineEnd => self.text.len(),
            EditAction::SelectAll => {
                self.select_all();
                return false;
            }
            EditAction::Undo => return self.undo(),
            EditAction::Redo => return self.redo(),
            EditAction::DeleteBackward => {
                return self.replace(
                    self.prev_grapheme_boundary()..cursor,
                    "",
                    EditKind::Deleting,
                );
            }
            EditAction::DeleteForward => {
                return self.replace(
                    cursor..self.next_grapheme_boundary(),
                    "",
                    EditKind::Deleting,
                );
            }
            EditAction::DeleteWordBackward => {
                return self.replace(self.word_left()..cursor, "", EditKind::Other);
            }
            EditAction::DeleteWordForward => {
                return self.replace(cursor..self.word_right(), "", EditKind::Other);
            }
            EditAction::DeleteToLineStart => {
                return self.replace(0..cursor, "", EditKind::Other);
            }
            EditAction::DeleteToLineEnd => {
                return self.replace(cursor..self.text.len(), "", EditKind::Other);
            }
        };
        self.move_cursor(target, extend);
        false
    }

    /// The area the text is drawn in, from the theme, left of the side
    /// buttons.
    fn text_rect(&self, bounds: Rect, theme: &dyn Theme, _caps_lock: bool) -> Rect {
        // Every configured slot, shown or not: the text does not move.
        let buttons: Vec<Rect> = self
            .button_slots(bounds, theme)
            .into_iter()
            .map(|(_, rect)| rect)
            .collect();
        theme.input_text_rect(bounds, &buttons)
    }

    /// How far the text is moved right so that right-to-left text sits at the
    /// field's right edge; zero for left-to-right text, and for text as wide
    /// as the field.
    fn align_offset(&self, ui: &crate::Ui, display: &str, font: &FontSpec, width: f32) -> f32 {
        if !self.direction.is_rtl(display) {
            return 0.0;
        }
        let total = ui.measure_text(display, font).width;
        (width - total).max(0.0)
    }

    /// The scroll that keeps the cursor in the text area, starting from the
    /// current one: it only moves as far as needed, and never leaves empty
    /// space after the end of the text.
    fn visible_scroll(&self, ui: &crate::Ui, font: &FontSpec, text_area: Rect) -> f32 {
        if self.text.is_empty() {
            return 0.0;
        }
        let theme = ui.theme();
        let display = self.display_text(theme.as_ref());
        let cursor = self.display_index(&display, self.cursor.min(self.text.len()));
        let clusters = ui.text_clusters_in(&display, font, self.direction);
        let cursor_x = crate::caret_x(&clusters, cursor);
        let total = ui.measure_text(&display, font).width;
        let width = text_area.width;
        let mut scroll = self.scroll;
        if cursor_x - scroll > width {
            scroll = cursor_x - width;
        }
        if cursor_x < scroll {
            scroll = cursor_x;
        }
        scroll.min((total - width).max(0.0)).max(0.0)
    }

    /// Byte index of the character closest to `x` (relative to the text start).
    fn cursor_at_position(&self, font: &FontSpec, ui: &crate::Ui, x: f32) -> usize {
        let theme = ui.theme();
        let display = self.display_text(theme.as_ref());
        let clusters = ui.text_clusters_in(&display, font, self.direction);
        let best = crate::index_at(&clusters, x);
        self.text_index(&display, best)
    }

    /// The caret one visual step left or right of the cursor, in the text's
    /// display order: in right-to-left text, Right moves toward the screen's
    /// right edge.
    fn visual_move(&self, ui: &crate::Ui, font: &FontSpec, direction: crate::Direction) -> usize {
        let theme = ui.theme();
        let display = self.display_text(theme.as_ref());
        let cursor = self.display_index(&display, self.cursor.min(self.text.len()));
        let clusters = ui.text_clusters_in(&display, font, self.direction);
        let moved = crate::move_visual(&clusters, cursor, display.len(), direction);
        self.grapheme_stop(self.text_index(&display, moved), direction)
    }

    /// `index`, moved to the grapheme cluster edge in `direction` when it is
    /// inside a cluster: the caret never stops between a letter and its
    /// accent.
    fn grapheme_stop(&self, index: usize, direction: crate::Direction) -> usize {
        let len = self.text.len();
        let index = index.min(len);
        let is_boundary = GraphemeCursor::new(index, len, true)
            .is_boundary(&self.text, 0)
            .unwrap_or(true);
        if is_boundary {
            return index;
        }
        let mut cursor = GraphemeCursor::new(index, len, true);
        let stop = match direction {
            crate::Direction::Left => cursor.prev_boundary(&self.text, 0),
            crate::Direction::Right => cursor.next_boundary(&self.text, 0),
        };
        stop.ok().flatten().unwrap_or(index)
    }

    /// Reports the current text to the change callback.
    fn notify_change(&mut self, ctx: &mut EventCtx) {
        // Taken out while it runs, so it can borrow the input.
        if let Some(mut callback) = self.on_change.take() {
            callback(self, ctx);
            self.on_change = Some(callback);
        }
    }
}

use unicode_segmentation::GraphemeCursor;

/// What one of the field's actions does; returns whether the text changed.
type Edit = fn(&mut Input, &crate::Ui) -> bool;

impl Widget for Input {
    fn starts_enabled(&self) -> bool {
        self.starts_enabled
    }

    fn context_menu(&self) -> Option<PopupMenu> {
        Some(Input::context_menu(self))
    }

    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        json.insert("text".into(), self.text.clone().into());
        if let Some(placeholder) = &self.placeholder {
            json.insert("placeholder".into(), placeholder.clone().into());
        }
        if let Some(size) = self.font_size {
            json.insert("font_size".into(), f32_to_json(size));
        }
        json.insert("readonly".into(), self.readonly.into());
        json.insert("password".into(), self.password.into());
        json.insert("reveal_sticky".into(), self.reveal_sticky.into());
        json.insert("clear_button".into(), self.clear_button.into());
        json.insert("reveal_button".into(), self.reveal_button.into());
        json.insert("caps_lock_icon".into(), self.caps_lock_icon.into());
        if self.peek_duration != Duration::from_millis(1300) {
            json.insert(
                "reveal_peek".into(),
                self.peek_duration.as_secs_f32().into(),
            );
        }
        // Saved when they differ from the native ones, as every binding.
        if self.key_bindings != TextKeyBindings::native() {
            let bindings: Vec<crate::json::Value> = self
                .key_bindings
                .bindings()
                .iter()
                .map(|(key, modifiers, action)| {
                    let shortcut = crate::Shortcut {
                        modifiers: *modifiers,
                        key: *key,
                    };
                    let mut binding = JsonObject::new();
                    binding.insert(
                        "shortcut".into(),
                        shortcut.text(crate::keybindings::KeyPlatform::Linux).into(),
                    );
                    binding.insert("action".into(), action.json_name().into());
                    crate::json::Value::Object(binding)
                })
                .collect();
            json.insert("key_bindings".into(), bindings.into());
        }
        json.insert(
            "validation_mode".into(),
            self.validation_mode.json_name().into(),
        );
        json
    }

    /// Undo, Redo, Cut, Copy, Paste, Delete, Select All, and the moves:
    /// previous and
    /// next word, start and end of line ([`Input::action`]), in that
    /// order, for a menu. A masked password can be neither cut nor copied.
    fn actions(&self) -> Vec<Action> {
        self.update_actions();
        self.actions.clone()
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Fixed)
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let theme = ctx.theme();
        let font = self.font(theme.font_size());
        let size = ctx.measure_text(&self.display_text(theme.as_ref()), &font);
        let reserve = self.buttons_reserve(theme.as_ref());
        let padding = theme.button_padding();
        let height =
            Button::standard_height(size.height, padding).max(theme.input_button_size() + 8.0);
        // The field's natural width is its minimum: a long text scrolls in it,
        // and an expanding field takes the room it is given, not the text's.
        Size::new(120.0 + reserve, height)
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        let is_focused = ctx.state.focused && ctx.state.window_active;
        let font = self.font(theme.font_size());

        let display = self.display_text(theme.as_ref());
        let shown = if self.text.is_empty() {
            self.placeholder.as_deref().unwrap_or("")
        } else {
            &display
        };
        let text_size = ctx.ui.measure_text(shown, &font);
        let caps_lock = Self::caps_lock_shown(is_focused, ctx.ui);
        let text_area = self.text_rect(ctx.bounds, theme.as_ref(), caps_lock);
        let scroll = self.visible_scroll(ctx.ui, &font, text_area);
        // Positions come from the text's clusters, so they follow its
        // direction (see `crate::caret_x`).
        let clusters = ctx.ui.text_clusters_in(&display, &font, self.direction);
        let display_at = |index: usize| self.display_index(&display, index.min(self.text.len()));
        let cursor_x = crate::caret_x(&clusters, display_at(self.cursor));
        let selection = self
            .selection()
            .map(|range| {
                crate::selection_spans(&clusters, display_at(range.start), display_at(range.end))
            })
            .unwrap_or_default();
        let align_offset = self.align_offset(ctx.ui, &display, &font, text_area.width);
        // The mark that sets the direction goes in front of the drawn text, so
        // the engine lays it out as the positions above assume.
        let drawn = format!("{}{}", self.direction.mark(), display);

        let hovered = ctx.state.is_hovered();
        let buttons: Vec<InputButton> = self
            .button_rects(ctx.bounds, theme.as_ref(), caps_lock)
            .into_iter()
            .map(|(kind, rect)| {
                let over = kind != InputButtonKind::CapsLock
                    && hovered
                    && self.pointer.is_some_and(|p| rect.contains(p));
                InputButton {
                    kind,
                    rect,
                    hovered: over,
                    pressed: over && self.pressed_button == Some(kind),
                    enabled: ctx.state.enabled,
                    revealed: self.is_revealed(),
                    readonly: self.readonly,
                }
            })
            .collect();

        let spec = InputSpec {
            text: &drawn,
            align_offset,
            placeholder: self.placeholder.as_deref(),
            font,
            text_size,
            cursor_x,
            scroll,
            selection,
            enabled: ctx.state.enabled,
            focused: is_focused,
            caret_visible: self.caret_on,
            readonly: self.readonly,
            invalid: self.validation_mode == ValidationMode::Notify && !self.is_valid(),
            buttons: &buttons,
        };
        theme.draw_input(&mut *ctx.rasterizer, ctx.bounds, &spec);
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled {
            return false;
        }
        let handled = self.handle_event(ctx, event);
        if handled {
            // Keep the cursor in view after edits, moves, clicks and drags.
            self.scroll_to_cursor(ctx);
            // Typing and clicking show the caret at once, and start its blink
            // over.
            if matches!(
                event,
                Event::KeyDown { .. } | Event::TextInput(_) | Event::MouseDown { .. }
            ) {
                self.restart_blink(ctx);
            }
        }
        handled
    }

    fn focusable(&self) -> bool {
        true
    }

    /// An I-beam over the text (even read-only text can be selected), the
    /// arrow over the side buttons and while disabled.
    fn cursor_shape(&self, ctx: &CursorCtx) -> Option<CursorShape> {
        if !ctx.state.enabled {
            return Some(CursorShape::Default);
        }
        let caps_lock = Self::caps_lock_shown(ctx.state.focused, ctx.ui);
        let over_button = self
            .button_rects(ctx.bounds, ctx.theme.as_ref(), caps_lock)
            .iter()
            .any(|(_, rect)| rect.contains(ctx.position));
        Some(if over_button {
            CursorShape::Default
        } else {
            CursorShape::Text
        })
    }

    impl_widget_any!();
}

impl Input {
    fn handle_event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        match event {
            Event::MouseDown {
                position,
                button: MouseButton::Right,
            } if ctx.bounds.contains(*position) => {
                ctx.request_focus();
                let theme = ctx.theme();
                if self
                    .button_at(*position, ctx.bounds, theme.as_ref())
                    .is_none()
                {
                    // Outside the selection: the cursor moves there first.
                    let index = self.index_at(ctx, *position);
                    let inside = self
                        .selection()
                        .is_some_and(|range| range.contains(&index) || range.end == index);
                    if !inside {
                        self.move_cursor(index, false);
                    }
                }
                ctx.invalidate();
                // The menu is the Ui's to open: see Widget::context_menu.
                false
            }
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if ctx.bounds.contains(*position) => {
                ctx.request_focus();
                let theme = ctx.theme();
                if let Some(kind) = self.button_at(*position, ctx.bounds, theme.as_ref()) {
                    self.pressed_button = Some(kind);
                    if kind == InputButtonKind::Reveal && !self.reveal_sticky {
                        self.reveal_held = true;
                    }
                    ctx.invalidate();
                    return true;
                }
                let font = self.font(theme.font_size());
                let focused = ctx.state.focused && ctx.state.window_active;
                let caps_lock = Self::caps_lock_shown(focused, ctx.ui());
                let text_area = self.text_rect(ctx.bounds, theme.as_ref(), caps_lock);
                let scroll = self.visible_scroll(ctx.ui(), &font, text_area);
                let rel_x = position.x - text_area.x + scroll;
                let index = self.cursor_at_position(&font, &ctx.ui, rel_x);
                let now = ctx.now();
                let double = self.last_press.is_some_and(|(at, point)| {
                    now.duration_since(at).as_millis() < DOUBLE_CLICK_MS
                        && (point.x - position.x).abs() <= DOUBLE_CLICK_SLOP
                        && (point.y - position.y).abs() <= DOUBLE_CLICK_SLOP
                });
                if double {
                    // Double click: the word under the pointer.
                    let word = self.word_at(index);
                    self.set_selection(word);
                    self.last_press = None;
                    self.selecting = false;
                } else if ctx.modifiers().shift {
                    // Shift+click: from the selection's anchor (or the
                    // cursor) to here, and dragging goes on extending it.
                    self.move_cursor(index, true);
                    self.last_press = None;
                    self.selecting = true;
                } else {
                    self.move_cursor(index, false);
                    self.last_press = Some((now, *position));
                    self.selecting = true;
                }
                ctx.invalidate();
                true
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } if self.selecting => {
                self.selecting = false;
                true
            }
            Event::MouseUp {
                position,
                button: MouseButton::Left,
            } if self.pressed_button.is_some() => {
                let pressed = self.pressed_button.take();
                if pressed == Some(InputButtonKind::Reveal) && !self.reveal_sticky {
                    // Shown only while held, wherever the button comes up.
                    self.reveal_held = false;
                }
                let theme = ctx.theme();
                let released_on = self.button_at(*position, ctx.bounds, theme.as_ref());
                if let Some(kind) = pressed.filter(|kind| released_on == Some(*kind)) {
                    self.activate(kind, ctx);
                } else {
                    ctx.invalidate();
                }
                true
            }
            Event::CursorMoved { position } if self.selecting => {
                // Dragging: the cursor follows the pointer, the anchor stays.
                // Past the ends of the field the text scrolls along.
                self.pointer = Some(*position);
                let theme = ctx.theme();
                let font = self.font(theme.font_size());
                let focused = ctx.state.focused && ctx.state.window_active;
                let caps_lock = Self::caps_lock_shown(focused, ctx.ui());
                let text_area = self.text_rect(ctx.bounds, theme.as_ref(), caps_lock);
                let scroll = self.visible_scroll(ctx.ui(), &font, text_area);
                let rel_x = position.x - text_area.x + scroll;
                let index = self.cursor_at_position(&font, &ctx.ui, rel_x);
                if index != self.cursor {
                    self.move_cursor(index, true);
                    ctx.invalidate();
                }
                true
            }
            Event::CursorMoved { position } => {
                let theme = ctx.theme();
                let before = self
                    .pointer
                    .and_then(|p| self.button_at(p, ctx.bounds, theme.as_ref()));
                let after = self.button_at(*position, ctx.bounds, theme.as_ref());
                self.pointer = Some(*position);
                if before != after {
                    ctx.invalidate();
                }
                false
            }
            Event::TextInput(s) if !self.readonly => {
                if self.replace(self.edit_range(), s, EditKind::Typing) {
                    self.notify_change(ctx);
                }
                ctx.invalidate();
                true
            }
            Event::ModifiersChanged(modifiers) => {
                // Ctrl+Shift switches the direction, once per press of both:
                // left Shift makes it left to right, right Shift right to left
                // (Windows' keyboard shortcut). Without the side, it toggles.
                let both = modifiers.ctrl && modifiers.shift;
                let was_both = std::mem::replace(&mut self.ctrl_shift, both);
                if both && !was_both && ctx.state.focused {
                    self.direction = match modifiers.shift_side {
                        crate::ShiftSide::Left => crate::TextDirection::LeftToRight,
                        crate::ShiftSide::Right => crate::TextDirection::RightToLeft,
                        crate::ShiftSide::Unspecified => {
                            if self.direction.is_rtl(&self.text) {
                                crate::TextDirection::LeftToRight
                            } else {
                                crate::TextDirection::RightToLeft
                            }
                        }
                    };
                    return true;
                }
                false
            }
            Event::KeyDown {
                key: Key::Enter, ..
            } => {
                let Some(mut callback) = self.on_submit.take() else {
                    return false;
                };
                callback(self, ctx);
                self.on_submit = Some(callback);
                true
            }
            Event::KeyDown { key, modifiers } => {
                let changed = if let Some(action) = self.key_bindings.action(*key, *modifiers) {
                    self.perform(ctx.ui(), action, modifiers.shift)
                } else {
                    // Shortcuts (Ctrl+C, Cmd+V, ..) are not text; AltGr
                    // (Ctrl+Alt on Windows) still types.
                    let shortcut = modifiers.meta || (modifiers.ctrl && !modifiers.alt);
                    let typed = match key {
                        Key::Character(c) if !shortcut => Some(*c),
                        Key::Space if !shortcut => Some(' '),
                        _ => None,
                    };
                    let Some(c) = typed else {
                        return false;
                    };
                    // Read-only fields take the key but change nothing.
                    !self.readonly
                        && self.replace(
                            self.edit_range(),
                            c.encode_utf8(&mut [0; 4]),
                            EditKind::Typing,
                        )
                };
                if changed {
                    self.notify_change(ctx);
                }
                ctx.invalidate();
                true
            }
            Event::FocusIn => {
                self.restart_blink(ctx);
                false
            }
            Event::FocusGained => {
                self.restart_blink(ctx);
                true
            }
            Event::FocusLost => {
                self.stop_blink(ctx.ui());
                self.end_peek(ctx);
                ctx.invalidate();
                true
            }
            Event::FocusOut => {
                self.stop_blink(ctx.ui());
                self.end_peek(ctx);
                ctx.invalidate();
                false
            }
            _ => false,
        }
    }
}

impl Default for Input {
    fn default() -> Self {
        Self::new()
    }
}
