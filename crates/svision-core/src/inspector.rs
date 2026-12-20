// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The widget inspector: an overlay for finding layout problems, drawn over
//! the window while it is on ([`Ui::set_inspector`]), as svision3's.
//!
//! - Every widget shown gets size guides: a bracket above it as wide as its
//!   minimum width, and one to its left as tall as its minimum height. Each
//!   is coloured by the room the widget has that way: blue while it has
//!   more than its minimum, orange at it (it is what limits the layout
//!   that way), red below it (a layout bug). The box's minimum is coloured
//!   by the tighter way.
//! - The widget under the pointer gets a dotted outline, its margin
//!   (outside it, orange) and padding (inside it, green) shaded, and a box
//!   listing its type, bounds, minimum size and its properties
//!   ([`WidgetHandle::to_json`]). A type no
//!   [`WidgetLoader`] knows is named in red: it
//!   loads from JSON as a placeholder.
//!
//! Its colours are its own, the same in every theme, so it reads over light
//! and dark ones alike.

use crate::{
    Color, FontSpec, Insets, Point, Rect, Size, TextRasterizer, Ui, WidgetHandle, WidgetId,
    json::{JsonObject, JsonRead, Value, WidgetLoader},
    theme::draw_dotted_rect,
};

const BACKGROUND: Color = Color::rgba(13, 13, 13, 184);
const TEXT: Color = Color::rgb(38, 255, 115);
const WARNING: Color = Color::rgb(255, 38, 38);
const MARGIN: Color = Color::rgba(255, 165, 26, 72);
const PADDING: Color = Color::rgba(38, 255, 115, 64);

/// Guides: below the minimum (a layout bug), at it (within `SLACK`), above.
const BELOW: Color = Color::rgba(255, 38, 38, 230);
const AT: Color = Color::rgba(255, 166, 26, 230);
const ABOVE: Color = Color::rgba(51, 140, 255, 140);
/// How far a guide's bar is from the widget's edge.
const ARM: f32 = 20.0;
/// Half the length of the ticks at a bar's ends.
const TICK: f32 = 6.0;
const BAR_WIDTH: f32 = 1.5;
const ARM_WIDTH: f32 = 0.75;
/// Within this much of its minimum, a widget counts as at it.
const SLACK: f32 = 4.0;

/// The longest a property's value is shown.
const LONGEST: usize = 60;
/// Room inside the box, around its lines.
const BOX_PADDING: f32 = 6.0;

/// A widget shown, where it is and the least it needs there.
struct Shown {
    id: WidgetId,
    rect: Rect,
    min: Size,
}

/// Draws the inspector over what `ui` painted.
pub(crate) fn paint(ui: &Ui, rasterizer: &mut dyn TextRasterizer) {
    let theme = ui.theme();
    let shown: Vec<Shown> = ui
        .shown_nodes()
        .into_iter()
        .map(|(id, rect)| Shown {
            id,
            rect,
            min: ui.min_size_node(id, rect.size()),
        })
        .collect();

    let small = FontSpec::new(theme.font_size() * 0.8);
    for widget in &shown {
        draw_guides(ui, rasterizer, widget, &small);
    }

    // The last painted under the pointer: the deepest, the topmost.
    let Some(pointer) = ui.pointer() else {
        return;
    };
    if let Some(target) = shown.iter().rev().find(|w| w.rect.contains(pointer)) {
        draw_target(ui, rasterizer, target);
    }
}

/// How much room a widget has over its minimum one way: `has` less
/// `min`; plenty when it needs none.
fn room(min: f32, has: f32) -> f32 {
    if min > 0.0 { has - min } else { SLACK + 1.0 }
}

/// A guide's colour for `room`.
fn room_color(room: f32) -> Color {
    if room < 0.0 {
        BELOW
    } else if room <= SLACK {
        AT
    } else {
        ABOVE
    }
}

/// The colour of the tighter way: the widget's overall.
fn guide_color(min: Size, rect: Rect) -> Color {
    room_color(room(min.width, rect.width).min(room(min.height, rect.height)))
}

/// `|--min--|` above the widget and to its left.
fn draw_guides(ui: &Ui, rasterizer: &mut dyn TextRasterizer, widget: &Shown, font: &FontSpec) {
    let Shown { rect, min, .. } = *widget;
    if min.width > 0.0 {
        let color = room_color(room(min.width, rect.width));
        let (x1, x2, y) = (rect.x, rect.x + min.width, rect.y - ARM);
        rasterizer.draw_line(Point::new(x1, rect.y), Point::new(x1, y), color, ARM_WIDTH);
        rasterizer.draw_line(Point::new(x2, rect.y), Point::new(x2, y), color, ARM_WIDTH);
        rasterizer.draw_line(Point::new(x1, y), Point::new(x2, y), color, BAR_WIDTH);
        for x in [x1, x2] {
            let (top, bottom) = (Point::new(x, y - TICK), Point::new(x, y + TICK));
            rasterizer.draw_line(top, bottom, color, BAR_WIDTH);
        }
        let label = format!("{:.0}", min.width);
        let size = ui.measure_text(&label, font);
        let at = Point::new((x1 + x2 - size.width) / 2.0, y - TICK - size.height);
        rasterizer.draw_text(&label, at, font, color);
    }
    if min.height > 0.0 {
        let color = room_color(room(min.height, rect.height));
        let (y1, y2, x) = (rect.y, rect.y + min.height, rect.x - ARM);
        rasterizer.draw_line(Point::new(rect.x, y1), Point::new(x, y1), color, ARM_WIDTH);
        rasterizer.draw_line(Point::new(rect.x, y2), Point::new(x, y2), color, ARM_WIDTH);
        rasterizer.draw_line(Point::new(x, y1), Point::new(x, y2), color, BAR_WIDTH);
        for y in [y1, y2] {
            let (left, right) = (Point::new(x - TICK, y), Point::new(x + TICK, y));
            rasterizer.draw_line(left, right, color, BAR_WIDTH);
        }
        let label = format!("{:.0}", min.height);
        let size = ui.measure_text(&label, font);
        rasterizer.draw_text(&label, Point::new(x - TICK - size.width, y1), font, color);
    }
}

/// The widget under the pointer: its margin and padding, its outline, and
/// the box about it.
fn draw_target(ui: &Ui, rasterizer: &mut dyn TextRasterizer, target: &Shown) {
    let theme = ui.theme();
    let Shown { id, rect, min } = *target;
    let margin = ui.margin_node(id, theme.as_ref());
    let padding = ui.padding_node(id, theme.as_ref());
    let outside = Rect::new(
        rect.x - margin.left,
        rect.y - margin.top,
        rect.width + margin.horizontal(),
        rect.height + margin.vertical(),
    );
    fill_band(rasterizer, outside, rect, MARGIN);
    fill_band(rasterizer, rect, rect.inset(padding), PADDING);
    draw_dotted_rect(&mut *rasterizer, rect, TEXT, 2.0);

    let json = WidgetHandle::new(ui.clone(), id).to_json();
    let object = json.as_object().cloned().unwrap_or_default();
    // The tooltip the pointer would show: the widget's, or a parent's.
    let tooltip = ui
        .effective_tooltip(id)
        .map(|(owner, text)| (owner != id, text));
    let lines = describe(&object, rect, min, margin, padding, tooltip);

    let font = FontSpec::new(theme.font_size());
    let line_height = ui.measure_text("Ag", &font).height + 2.0;
    let widest = lines
        .iter()
        .map(|(text, _)| ui.measure_text(text, &font).width)
        .fold(0.0, f32::max);
    let size = Size::new(
        widest + BOX_PADDING * 2.0,
        lines.len() as f32 * line_height + BOX_PADDING * 2.0,
    );
    // Above the widget, else below it; inside the window.
    let window = ui.size();
    let mut y = rect.y - size.height - 4.0;
    if y < 0.0 {
        y = rect.bottom() + 4.0;
    }
    let x = rect.x.clamp(0.0, (window.width - size.width).max(0.0));
    let y = y.clamp(0.0, (window.height - size.height).max(0.0));
    let frame = Rect::new(x, y, size.width, size.height);
    rasterizer.fill_round_rect(frame, theme.radius(), BACKGROUND);
    rasterizer.stroke_round_rect(frame, theme.radius(), TEXT, 1.0);
    for (index, (text, color)) in lines.iter().enumerate() {
        let at = Point::new(
            x + BOX_PADDING,
            y + BOX_PADDING + index as f32 * line_height,
        );
        rasterizer.draw_text(text, at, &font, *color);
    }
}

/// The box's lines: the type and bounds, the minimum, the margin and
/// padding as the layout uses them, then the widget's properties.
fn describe(
    object: &JsonObject,
    rect: Rect,
    min: Size,
    margin: Insets,
    padding: Insets,
    tooltip: Option<(bool, String)>,
) -> Vec<(String, Color)> {
    let name = object.get_str("type").unwrap_or("Widget");
    let known = WidgetLoader::new().knows(name);
    let mut lines = vec![(
        format!(
            "{name}  {:.0}x{:.0} @ {:.0},{:.0}",
            rect.width, rect.height, rect.x, rect.y
        ),
        if known { TEXT } else { WARNING },
    )];
    if !known {
        lines.push(("no factory: loads as a placeholder".into(), WARNING));
    }
    lines.push((
        format!("min: {:.0}x{:.0}", min.width, min.height),
        guide_color(min, rect),
    ));
    for (label, insets) in [("margin", margin), ("padding", padding)] {
        if insets != Insets::ZERO {
            lines.push((format!("{label}: {}", insets_text(insets)), TEXT));
        }
    }
    if let Some((inherited, text)) = tooltip {
        let from = if inherited { " (from parent)" } else { "" };
        lines.push((
            format!("tooltip: {}{from}", text.replace('\n', " / ")),
            TEXT,
        ));
    }
    for (key, value) in object {
        // Shown above, or not a property of its own.
        if matches!(
            key.as_str(),
            "type" | "rect" | "children" | "margin" | "padding" | "tooltip"
        ) {
            continue;
        }
        lines.push((format!("{key}: {}", value_text(value)), TEXT));
    }
    lines
}

/// `left top right bottom`.
fn insets_text(insets: Insets) -> String {
    format!(
        "{:.0} {:.0} {:.0} {:.0}",
        insets.left, insets.top, insets.right, insets.bottom
    )
}

/// A value on one line: a string as it is, insets as theirs, anything else
/// as JSON; cut at [`LONGEST`] characters.
fn value_text(value: &Value) -> String {
    let text = match value {
        Value::String(text) => text.clone(),
        Value::Object(object) if object.contains_key("left") => {
            let mut wrapper = JsonObject::new();
            wrapper.insert("insets".into(), value.clone());
            wrapper
                .get_insets("insets")
                .map(insets_text)
                .unwrap_or_else(|| value.to_string())
        }
        value => value.to_string(),
    };
    if text.chars().count() > LONGEST {
        let cut: String = text.chars().take(LONGEST - 3).collect();
        format!("{cut}...")
    } else {
        text
    }
}

/// Fills `outer` less `inner`: four strips around it.
fn fill_band(rasterizer: &mut dyn TextRasterizer, outer: Rect, inner: Rect, color: Color) {
    let strips = [
        Rect::new(outer.x, outer.y, outer.width, inner.y - outer.y),
        Rect::new(
            outer.x,
            inner.bottom(),
            outer.width,
            outer.bottom() - inner.bottom(),
        ),
        Rect::new(outer.x, inner.y, inner.x - outer.x, inner.height),
        Rect::new(
            inner.right(),
            inner.y,
            outer.right() - inner.right(),
            inner.height,
        ),
    ];
    for strip in strips {
        if strip.width > 0.0 && strip.height > 0.0 {
            rasterizer.fill_rect(strip, color);
        }
    }
}
