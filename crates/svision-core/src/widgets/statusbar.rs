// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::json::{JsonObject, JsonRead, Value, WidgetLoader};
use crate::time::{Duration, Instant};

use crate::{
    impl_widget_any,
    theme::{StatusBarSpec, StatusSectionSpec},
    widget::{EventCtx, MeasureCtx, PaintCtx, Widget},
    Rect, Size, SizePolicy, SizePolicy2D,
};

/// Effects can not run faster than this (about 60 frames a second).
const MIN_INTERVAL: Duration = Duration::from_millis(16);

/// An animation of a status bar section's text: what to show `elapsed`
/// after the text (or the effect) was set.
pub trait TextEffect {
    /// The text as shown at `elapsed`.
    fn apply(&self, text: &str, elapsed: Duration) -> String;

    /// How often the shown text changes.
    fn interval(&self) -> Duration;

    /// Whether the effect is over at `elapsed`; the plain text shows then.
    fn is_done(&self, text: &str, elapsed: Duration) -> bool;
}

/// How many `interval`s fit in `elapsed`.
fn steps(elapsed: Duration, interval: Duration) -> usize {
    (elapsed.as_nanos() / interval.as_nanos().max(1)) as usize
}

/// The first `count` characters of `text`.
fn first_chars(text: &str, count: usize) -> &str {
    text.char_indices()
        .nth(count)
        .map_or(text, |(index, _)| &text[..index])
}

/// Types the text in, one character per interval.
#[derive(Clone, Copy, Debug)]
pub struct AppearEffect {
    interval: Duration,
}

impl AppearEffect {
    pub fn new(char_interval: Duration) -> Self {
        Self {
            interval: char_interval.max(MIN_INTERVAL),
        }
    }
}

impl TextEffect for AppearEffect {
    fn apply(&self, text: &str, elapsed: Duration) -> String {
        first_chars(text, steps(elapsed, self.interval)).to_string()
    }

    fn interval(&self) -> Duration {
        self.interval
    }

    fn is_done(&self, text: &str, elapsed: Duration) -> bool {
        steps(elapsed, self.interval) >= text.chars().count()
    }
}

/// Types the text in (a character every 250 ms) with a spinning `/|\-`
/// after it, until the whole text is shown.
#[derive(Clone, Copy, Debug)]
pub struct SpinnerEffect {
    frame_interval: Duration,
}

impl SpinnerEffect {
    const FRAMES: [char; 4] = ['/', '|', '\\', '-'];
    const CHAR_INTERVAL: Duration = Duration::from_millis(250);

    pub fn new(frame_interval: Duration) -> Self {
        Self {
            frame_interval: frame_interval.max(MIN_INTERVAL),
        }
    }
}

impl TextEffect for SpinnerEffect {
    fn apply(&self, text: &str, elapsed: Duration) -> String {
        let frame = Self::FRAMES[steps(elapsed, self.frame_interval) % Self::FRAMES.len()];
        let shown = first_chars(text, steps(elapsed, Self::CHAR_INTERVAL));
        format!("{shown} {frame}")
    }

    fn interval(&self) -> Duration {
        self.frame_interval.min(Self::CHAR_INTERVAL)
    }

    fn is_done(&self, text: &str, elapsed: Duration) -> bool {
        steps(elapsed, Self::CHAR_INTERVAL) >= text.chars().count()
    }
}

/// Fills the text's length with `*`, one per interval, then turns them
/// back into the text, one character per interval.
#[derive(Clone, Copy, Debug)]
pub struct PulseEffect {
    interval: Duration,
}

impl PulseEffect {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval: interval.max(MIN_INTERVAL),
        }
    }
}

impl TextEffect for PulseEffect {
    fn apply(&self, text: &str, elapsed: Duration) -> String {
        let total = text.chars().count();
        if total == 0 {
            return String::new();
        }
        let step = steps(elapsed, self.interval).min(2 * total - 1);
        if step < total {
            return "*".repeat(step + 1);
        }
        let revealed = step - total + 1;
        format!(
            "{}{}",
            first_chars(text, revealed),
            "*".repeat(total - revealed)
        )
    }

    fn interval(&self) -> Duration {
        self.interval
    }

    fn is_done(&self, text: &str, elapsed: Duration) -> bool {
        steps(elapsed, self.interval) >= 2 * text.chars().count()
    }
}

/// A part of a [`StatusBar`]: a piece of text, maybe animated.
pub struct StatusSection {
    id: String,
    text: String,
    visible: bool,
    /// When the effect started: the first animation tick after the text or
    /// effect was set (`None` until then).
    started: Option<Instant>,
    effect: Option<Box<dyn TextEffect>>,
}

impl StatusSection {
    fn new(id: String, text: String) -> Self {
        Self {
            id,
            text,
            visible: true,
            started: None,
            effect: None,
        }
    }

    fn restart(&mut self) -> &mut Self {
        self.started = None;
        self
    }

    /// Shows the section, restarting its effect.
    pub fn show(&mut self) -> &mut Self {
        self.visible = true;
        self.restart()
    }

    pub fn hide(&mut self) -> &mut Self {
        self.visible = false;
        self
    }

    /// Replaces the text, restarting the effect.
    pub fn set_text(&mut self, text: impl Into<String>) -> &mut Self {
        self.text = text.into();
        self.restart()
    }

    /// Types the text in, a character every `char_interval`.
    pub fn appear(&mut self, char_interval: Duration) -> &mut Self {
        self.set_effect(AppearEffect::new(char_interval))
    }

    /// Types the text in with a spinner after it, turning every
    /// `frame_interval`.
    pub fn spinner(&mut self, frame_interval: Duration) -> &mut Self {
        self.set_effect(SpinnerEffect::new(frame_interval))
    }

    /// Fills with `*`, then reveals the text, a step every `interval`.
    pub fn pulse(&mut self, interval: Duration) -> &mut Self {
        self.set_effect(PulseEffect::new(interval))
    }

    pub fn set_effect(&mut self, effect: impl TextEffect + 'static) -> &mut Self {
        self.effect = Some(Box::new(effect));
        self.restart()
    }

    pub fn clear_effect(&mut self) -> &mut Self {
        self.effect = None;
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// How long the effect has run at `now`: nothing before it started.
    fn elapsed(&self, now: Option<Instant>) -> Duration {
        match (now, self.started) {
            (Some(now), Some(started)) => now.saturating_duration_since(started),
            _ => Duration::ZERO,
        }
    }

    /// Whether an effect is still running at `now`.
    fn is_animating(&self, now: Option<Instant>) -> bool {
        self.visible
            && self
                .effect
                .as_ref()
                .is_some_and(|effect| !effect.is_done(&self.text, self.elapsed(now)))
    }

    /// The text as shown at `now`.
    pub fn display_text(&self, now: Instant) -> String {
        self.text_at(Some(now))
    }

    fn text_at(&self, now: Option<Instant>) -> String {
        match &self.effect {
            Some(effect) if self.is_animating(now) => effect.apply(&self.text, self.elapsed(now)),
            _ => self.text.clone(),
        }
    }
}

impl std::fmt::Debug for StatusSection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StatusSection")
            .field("id", &self.id)
            .field("text", &self.text)
            .field("visible", &self.visible)
            .field("effect", &self.effect.is_some())
            .finish()
    }
}

/// A bar of text sections, usually at the bottom of a window.
///
/// Sections are found by id. Each shows a piece of text, left to right,
/// and can animate it ([`StatusSection::appear`], [`spinner`] and
/// [`pulse`], or any [`TextEffect`]). The theme lays the sections out and
/// draws them ([`Theme::draw_status_bar`](crate::Theme::draw_status_bar)).
///
/// ```
/// use std::time::Duration;
/// use svision_core::prelude::*;
///
/// let mut bar = StatusBar::new();
/// bar.add_section("status", "Ready");
/// bar.add_section("work", "Processing")
///     .spinner(Duration::from_millis(100));
/// assert_eq!(bar.section("status").map(|s| s.text()), Some("Ready"));
/// ```
///
/// [`spinner`]: StatusSection::spinner
/// [`pulse`]: StatusSection::pulse
pub struct StatusBar {
    sections: Vec<StatusSection>,
    /// The time effects are drawn at; moved on by
    /// [`animation_tick`](Self::animation_tick) (`None` before the first).
    now: Option<Instant>,
    /// When the next frame of the running effects is due.
    due: Option<Instant>,
}

impl StatusBar {
    /// Made from Export to JSON ([`crate::json`]): its sections, without
    /// their effects.
    pub fn from_json(json: &JsonObject, _loader: &WidgetLoader) -> Self {
        let mut bar = Self::new();
        for section in json
            .get_array("sections")
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            let Some(section) = section.as_object() else {
                continue;
            };
            let id = section.get_str("id").unwrap_or_default();
            let text = section.get_str("text").unwrap_or_default();
            let added = bar.add_section(id, text);
            if section.get_bool("visible") == Some(false) {
                added.visible = false;
            }
        }
        bar
    }

    pub fn new() -> Self {
        Self {
            sections: Vec::new(),
            now: None,
            due: None,
        }
    }

    /// Adds a section at the end, or, if one has this id, replaces its
    /// text. Returns it, to set an effect on.
    pub fn add_section(
        &mut self,
        id: impl Into<String>,
        text: impl Into<String>,
    ) -> &mut StatusSection {
        let id = id.into();
        let text = text.into();
        match self.sections.iter().position(|s| s.id == id) {
            Some(index) => self.sections[index].set_text(text),
            None => {
                self.sections.push(StatusSection::new(id, text));
                self.sections.last_mut().expect("just pushed")
            }
        }
    }

    pub fn section(&self, id: &str) -> Option<&StatusSection> {
        self.sections.iter().find(|s| s.id == id)
    }

    pub fn section_mut(&mut self, id: &str) -> Option<&mut StatusSection> {
        self.sections.iter_mut().find(|s| s.id == id)
    }

    pub fn sections(&self) -> &[StatusSection] {
        &self.sections
    }

    pub fn remove_section(&mut self, id: &str) {
        self.sections.retain(|s| s.id != id);
    }

    pub fn clear(&mut self) {
        self.sections.clear();
    }

    /// Moves the effects on to `now`, asking for a repaint while any
    /// runs. Effects set since the last tick start at `now`. Returns when the
    /// next frame is due.
    pub fn animation_tick(&mut self, ctx: &mut EventCtx, now: Instant) -> Option<Instant> {
        let was_animating = self.sections.iter().any(|s| s.is_animating(self.now));
        // A section that changed starts its effect now.
        let restarted = self.sections.iter().any(|s| s.started.is_none());
        for section in &mut self.sections {
            section.started.get_or_insert(now);
        }
        // Called on every redraw, whatever caused it: repaint only when the
        // next frame is due, or the effects would run as fast as frames
        // can be drawn, each redraw asking for the next.
        if !restarted
            && let Some(due) = self.due
            && now < due
        {
            return Some(due);
        }
        self.now = Some(now);
        let next = self
            .sections
            .iter()
            .filter(|s| s.is_animating(Some(now)))
            .filter_map(|s| s.effect.as_ref().map(|effect| now + effect.interval()))
            .min();
        if was_animating || next.is_some() {
            ctx.invalidate();
        }
        self.due = next;
        next
    }

    fn font(&self, ctx_theme: &dyn crate::Theme) -> crate::FontSpec {
        crate::FontSpec::new(ctx_theme.font_size())
    }
}

impl Default for StatusBar {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for StatusBar {
    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        let sections: Vec<Value> = self
            .sections
            .iter()
            .map(|section| {
                let mut json = JsonObject::new();
                json.insert("id".into(), section.id.clone().into());
                json.insert("text".into(), section.text.clone().into());
                json.insert("visible".into(), section.visible.into());
                Value::Object(json)
            })
            .collect();
        json.insert("sections".into(), sections.into());
        json
    }

    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Fixed)
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, _available: Size) -> Size {
        let theme = ctx.theme();
        let line = ctx.measure_text("Ag", &self.font(theme.as_ref())).height;
        Size::new(
            0.0,
            line + 2.0 * theme.status_bar_metrics().vertical_padding,
        )
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        let metrics = theme.status_bar_metrics();
        let font = self.font(theme.as_ref());
        let bounds = ctx.bounds;
        let shown: Vec<(String, Size, f32)> = self
            .sections
            .iter()
            .filter(|s| s.visible)
            .map(|s| {
                let text = s.text_at(self.now);
                let size = ctx.ui.measure_text(&text, &font);
                // Sized for the whole text, so it does not jump about
                // while an effect runs.
                let full = ctx.ui.measure_text(&s.text, &font).width;
                (text, size, full.max(size.width))
            })
            .collect();
        let mut x = bounds.x + metrics.margin;
        let sections: Vec<StatusSectionSpec> = shown
            .iter()
            .map(|(text, size, width)| {
                let rect = Rect::new(
                    x,
                    bounds.y + metrics.section_inset,
                    width + 2.0 * metrics.section_padding,
                    (bounds.height - 2.0 * metrics.section_inset).max(0.0),
                );
                x = rect.right() + metrics.gap;
                StatusSectionSpec {
                    text,
                    text_size: *size,
                    rect,
                }
            })
            .collect();
        let spec = StatusBarSpec {
            sections: &sections,
            font,
            enabled: ctx.state.enabled,
            window_active: ctx.state.window_active,
        };
        theme.draw_status_bar(&mut *ctx.rasterizer, bounds, &spec);
    }

    impl_widget_any!();
}

impl std::fmt::Debug for StatusBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StatusBar")
            .field("sections", &self.sections)
            .finish()
    }
}
