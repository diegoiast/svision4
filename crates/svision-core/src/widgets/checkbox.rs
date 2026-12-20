// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::json::{JsonName, JsonObject, JsonRead, WidgetLoader};
use std::borrow::Cow;

use crate::{
    CheckState, CheckboxSpec, Event, FontSpec, Key, MouseButton,
    action::parse_mnemonic,
    geometry::Size,
    widget::{EventCtx, MeasureCtx, PaintCtx, SizePolicy, SizePolicy2D, Widget},
};

type ChangeHandler = Box<dyn FnMut(CheckState, &mut EventCtx)>;
type ClickHandler = Box<dyn FnMut(&mut EventCtx)>;

/// A checkbox widget that can be toggled on/off (or tri-state).
/// It displays a square box that is filled/marked when checked,
/// and optional label text to the right of the box.
///
/// `&` in the label marks its mnemonic (`"&Bold"`: Alt+B), which focuses
/// and toggles it from anywhere in the window; `&&` is a plain `&`.
pub struct Checkbox {
    /// As given: with the mnemonic marker.
    label: String,
    state: CheckState,
    tri_state: bool,
    measured: Size,
    on_change: Option<ChangeHandler>,
    on_click: Option<ClickHandler>,
}

impl Checkbox {
    /// Made from Export to JSON ([`crate::json`]).
    pub fn from_json(json: &JsonObject, _loader: &WidgetLoader) -> Self {
        let mut checkbox = Self::new(json.get_str("text").unwrap_or_default());
        if let Some(tri_state) = json.get_bool("tri_state") {
            checkbox.tri_state = tri_state;
        }
        if let Some(state) = json.get_name("state") {
            checkbox.state = state;
        }
        checkbox
    }

    /// Create a new checkbox with the given label.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            state: CheckState::Unchecked,
            tri_state: false,
            measured: Size::ZERO,
            on_change: None,
            on_click: None,
        }
    }

    /// Set the initial checked state.
    pub fn selected(mut self, selected: bool) -> Self {
        self.state = if selected {
            CheckState::Checked
        } else {
            CheckState::Unchecked
        };
        self
    }

    /// Enable tri-state mode.
    pub fn tri_state(mut self, tri_state: bool) -> Self {
        self.tri_state = tri_state;
        self
    }

    /// Set an explicit check state.
    pub fn check_state(mut self, state: CheckState) -> Self {
        self.state = state;
        self
    }

    pub fn is_checked(&self) -> bool {
        matches!(self.state, CheckState::Checked)
    }

    pub fn state(&self) -> CheckState {
        self.state
    }

    pub fn set_state(&mut self, state: CheckState) {
        self.state = state;
    }

    pub fn set_tri_state(&mut self, tri_state: bool) {
        self.tri_state = tri_state;
    }

    /// Set a callback that is called when the checkbox is clicked.
    pub fn on_click<F>(mut self, f: F) -> Self
    where
        F: FnMut(&mut EventCtx) + 'static,
    {
        self.on_click = Some(Box::new(f));
        self
    }

    /// Set a callback called when the state changes, receiving the new state.
    pub fn on_change<F>(mut self, f: F) -> Self
    where
        F: FnMut(CheckState, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn set_on_change<F>(&mut self, f: F)
    where
        F: FnMut(CheckState, &mut EventCtx) + 'static,
    {
        self.on_change = Some(Box::new(f));
    }

    /// The label as shown, and its mnemonic: where it is (in bytes), and
    /// the letter.
    fn shown_label(&self) -> (Cow<'_, str>, Option<(usize, char)>) {
        if !self.label.contains('&') {
            return (Cow::Borrowed(&self.label), None);
        }
        let (label, mnemonic) = parse_mnemonic(&self.label);
        (Cow::Owned(label), mnemonic)
    }

    /// Toggles, then tells the callbacks: a click, Space or Enter, or the
    /// mnemonic.
    fn click(&mut self, ctx: &mut EventCtx) {
        self.toggle();
        ctx.invalidate();
        if let Some(ref mut f) = self.on_change {
            f(self.state, ctx);
        }
        if let Some(ref mut f) = self.on_click {
            f(ctx);
        }
    }

    fn toggle(&mut self) {
        self.state = if self.tri_state {
            match self.state {
                CheckState::Unchecked => CheckState::PartiallyChecked,
                CheckState::PartiallyChecked => CheckState::Checked,
                CheckState::Checked => CheckState::Unchecked,
            }
        } else {
            match self.state {
                CheckState::Checked => CheckState::Unchecked,
                CheckState::Unchecked | CheckState::PartiallyChecked => CheckState::Checked,
            }
        };
    }
}

impl Widget for Checkbox {
    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        json.insert("text".into(), self.label.clone().into());
        json.insert("state".into(), self.state.json_name().into());
        json.insert("tri_state".into(), self.tri_state.into());
        json
    }

    fn size_policy(&self) -> SizePolicy2D {
        // Fixed size: a 16×16 square plus label space.
        SizePolicy2D::new(SizePolicy::Fixed, SizePolicy::Fixed)
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        // The box and the gap the theme draws them with: the label never
        // starts past the room reserved for the box.
        let theme = ctx.theme();
        let font = FontSpec::new(theme.font_size());
        let text_size = if self.label.is_empty() {
            Size::ZERO
        } else {
            ctx.measure_text(&self.shown_label().0, &font)
        };
        self.measured = text_size;
        let side = theme.checkbox_side();
        let gap = if self.label.is_empty() {
            0.0
        } else {
            theme.checkbox_gap()
        };
        Size::new(side + gap + text_size.width, side.max(text_size.height))
    }

    fn min_size(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        self.measure(ctx, Size::new(0.0, 0.0))
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        let (label, mnemonic) = self.shown_label();
        let font = FontSpec::new(theme.font_size());
        let mnemonic = ctx.mnemonic_underline(&label, mnemonic, &font);
        let spec = CheckboxSpec {
            label: &label,
            mnemonic,
            label_size: self.measured,
            state: self.state,
            enabled: ctx.state.enabled,
            interaction: ctx.state.interaction,
            focused: ctx.state.focused && ctx.state.window_active,
        };
        theme.draw_checkbox(ctx.rasterizer, ctx.bounds, &spec);
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled {
            return false;
        }

        match event {
            Event::KeyDown {
                key: Key::Space | Key::Enter,
                ..
            } => {
                self.click(ctx);
                true
            }
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if ctx.bounds.contains(*position) => {
                ctx.invalidate();
                true
            }
            Event::MouseUp {
                position,
                button: MouseButton::Left,
            } if ctx.bounds.contains(*position) => {
                self.click(ctx);
                true
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn mnemonic(&self) -> Option<char> {
        self.shown_label().1.map(|(_, letter)| letter)
    }

    /// Focuses the box and toggles it, as a click does.
    fn activate_mnemonic(&mut self, ctx: &mut EventCtx) -> bool {
        ctx.request_focus();
        self.click(ctx);
        true
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
