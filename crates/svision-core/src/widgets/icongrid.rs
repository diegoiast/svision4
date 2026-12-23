// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! An icon grid: the items of a model in columns, each an icon with its text
//! under it, scrolled as a whole. It selects the way svision3's does: a click
//! selects one item, Ctrl adds or removes one, Shift takes the range from the
//! anchor, and a drag on empty space is a rubber band. The keyboard moves the
//! cursor; Enter, or a double click, activates an item.

use std::{
    collections::BTreeSet,
    rc::Rc,
    time::{Duration, Instant},
};

use crate::{
    Event, FontSpec, Image, ImageFilter, ItemModel, Key, Modifiers, MouseButton, Point, Rect,
    Scroller, Selection, Size, SizePolicy, SizePolicy2D, Theme, impl_widget_any,
    theme::{FrameKind, GridItemState},
    widget::{ArrangeCtx, EventCtx, MeasureCtx, PaintCtx, Widget},
};

/// The icon sizes a theme's icons come in: an icon not scaled is drawn at
/// the nearest of them (svision3's).
const STANDARD_SIZES: [u16; 8] = [16, 22, 24, 32, 48, 64, 128, 256];

/// The icon size a new grid starts at.
const DEFAULT_ICON_SIZE: u16 = 48;

/// Two clicks on one item this close together activate it.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

type SelectionCallback = Box<dyn FnMut(&BTreeSet<usize>)>;
type ActivationCallback = Box<dyn FnMut(usize)>;

/// The longest prefix of `text` that fits `max_width` once an ellipsis follows
/// it, with that width. A binary search: the width grows with the prefix.
fn elide(text: &str, max_width: f32, width: &dyn Fn(&str) -> f32) -> (String, f32) {
    let chars: Vec<char> = text.chars().collect();
    let with_ellipsis = |keep: usize| -> String {
        let mut cut: String = chars[..keep].iter().collect();
        cut.push('\u{2026}');
        cut
    };
    // The largest `keep` whose text fits; `low` always fits.
    let (mut low, mut high) = (0, chars.len());
    while low < high {
        let middle = (low + high).div_ceil(2);
        if width(&with_ellipsis(middle)) <= max_width {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    let cut = with_ellipsis(low);
    let cut_width = width(&cut);
    (cut, cut_width)
}

/// The item sizes and icons, measured for the model's revision: an icon is
/// loaded here, not while painting (the Ui is busy then).
struct Measured {
    revision: u64,
    font_size: f32,
    icon_size: u16,
    /// Each item's text as drawn: cut short with an ellipsis if it is too wide.
    texts: Vec<String>,
    /// Each item's text width as drawn.
    widths: Vec<f32>,
    /// Each item's whole text's width, for the selected item.
    full_widths: Vec<f32>,
    widest: f32,
    line_height: f32,
    /// Each item's icon at the display size, `None` without one.
    images: Vec<Option<Image>>,
}

/// The columns, and the size of each cell (the icon, its text, and the
/// padding around them).
#[derive(Clone, Copy, Debug, Default)]
struct Layout {
    columns: usize,
    cell: Size,
}

/// A rubber band in progress, in the content's coordinates.
struct Rubber {
    start: Point,
    end: Point,
    /// Ctrl: the band adds to the selection it started from.
    add: bool,
    base: BTreeSet<usize>,
}

pub struct IconGrid {
    model: Rc<dyn ItemModel>,
    icon_size: u16,
    scale_icons: bool,
    scroller: Scroller,
    measured: Option<Measured>,
    layout: Layout,
    selection: Selection,
    hovered: Option<usize>,
    rubber: Option<Rubber>,
    last_click: Option<(usize, Instant)>,
    on_selection_changed: Option<SelectionCallback>,
    on_item_activated: Option<ActivationCallback>,
}

impl IconGrid {
    /// A grid of the model's items, at the default icon size, nothing selected.
    pub fn new(model: Rc<dyn ItemModel>) -> Self {
        Self {
            model,
            icon_size: DEFAULT_ICON_SIZE,
            scale_icons: false,
            scroller: Scroller::new(),
            measured: None,
            layout: Layout::default(),
            selection: Selection::new(),
            hovered: None,
            rubber: None,
            last_click: None,
            on_selection_changed: None,
            on_item_activated: None,
        }
    }

    /// Runs with the selected items whenever they change by the user (or
    /// by [`set_selection`](Self::set_selection)). The callback must not
    /// touch the grid itself.
    pub fn on_selection_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(&BTreeSet<usize>) + 'static,
    {
        self.on_selection_changed = Some(Box::new(callback));
        self
    }

    /// Runs with an item's index when it is activated: by a double click, or
    /// by Enter on the cursor. The callback must not touch the grid itself.
    pub fn on_item_activated<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize) + 'static,
    {
        self.on_item_activated = Some(Box::new(callback));
        self
    }

    /// The model the grid shows.
    pub fn model(&self) -> Rc<dyn ItemModel> {
        self.model.clone()
    }

    /// Shows another model. The selection is kept, as far as the new model
    /// has its items.
    pub fn set_model(&mut self, model: Rc<dyn ItemModel>) {
        self.model = model;
        self.measured = None;
    }

    /// The selection: the items selected, and the cursor.
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// Replaces the selection, and runs the selection-changed callback if
    /// the selected items changed.
    pub fn set_selection(&mut self, selection: Selection) {
        let before = self.selection.indices().clone();
        self.selection = selection;
        self.notify(&before);
    }

    /// The icon size asked for, in logical pixels.
    pub fn icon_size(&self) -> u16 {
        self.icon_size
    }

    /// Asks for an icon size, in logical pixels.
    pub fn set_icon_size(&mut self, size: u16) {
        self.icon_size = size;
    }

    /// Whether icons are drawn at exactly the size asked for, rather than at
    /// the nearest standard size.
    pub fn scale_icons(&self) -> bool {
        self.scale_icons
    }

    /// Sets whether icons are drawn at exactly the size asked for.
    pub fn set_scale_icons(&mut self, scale: bool) {
        self.scale_icons = scale;
    }

    /// The size icons are drawn at: the one asked for when they are scaled,
    /// else the nearest standard size. The ties go to the smaller size.
    pub fn display_icon_size(&self) -> u16 {
        if self.scale_icons {
            return self.icon_size;
        }
        let mut best = STANDARD_SIZES[0];
        for size in STANDARD_SIZES {
            if self.icon_size.abs_diff(size) < self.icon_size.abs_diff(best) {
                best = size;
            }
        }
        best
    }

    /// How many columns the last layout made.
    pub fn columns(&self) -> usize {
        self.layout.columns
    }

    /// The size of one cell, from the last layout.
    pub fn cell_size(&self) -> Size {
        self.layout.cell
    }

    /// Where item `index` is, in the content's coordinates (before the
    /// scroll), from the last layout. `None` past the end.
    pub fn cell_rect(&self, index: usize) -> Option<Rect> {
        if index >= self.model.len() || self.layout.columns == 0 {
            return None;
        }
        let column = index % self.layout.columns;
        let row = index / self.layout.columns;
        let cell = self.layout.cell;
        Some(Rect::new(
            column as f32 * cell.width,
            row as f32 * cell.height,
            cell.width,
            cell.height,
        ))
    }

    /// Runs the selection-changed callback when the selected items differ
    /// from `before`.
    fn notify(&mut self, before: &BTreeSet<usize>) {
        if before != self.selection.indices()
            && let Some(callback) = self.on_selection_changed.as_mut()
        {
            callback(self.selection.indices());
        }
    }

    fn activate(&mut self, index: usize) {
        if let Some(callback) = self.on_item_activated.as_mut() {
            callback(index);
        }
    }

    /// Measures the labels and loads the icons, again only when the model,
    /// the font or the icon size changed. `measure` and `icon` are the
    /// context's: a measure pass or an arrange pass.
    fn measure_labels(
        &mut self,
        theme: &dyn Theme,
        measure: impl Fn(&str, &FontSpec) -> Size,
        icon: impl Fn(&str, u16) -> Option<Image>,
    ) {
        let font_size = theme.font_size();
        let revision = self.model.revision();
        let icon_size = self.display_icon_size();
        if let Some(measured) = &self.measured
            && measured.revision == revision
            && measured.font_size == font_size
            && measured.icon_size == icon_size
        {
            return;
        }
        let font = FontSpec::new(font_size);
        let max_width = theme.icon_grid_metrics().max_label_width;
        let mut texts = Vec::new();
        let mut widths = Vec::new();
        let mut full_widths = Vec::new();
        let mut images = Vec::new();
        for index in 0..self.model.len() {
            let item = self.model.item(index).unwrap_or_default();
            let full = measure(&item.text, &font).width;
            let (text, width) = if full <= max_width {
                (item.text.clone(), full)
            } else {
                elide(&item.text, max_width, &|text| measure(text, &font).width)
            };
            texts.push(text);
            widths.push(width);
            full_widths.push(full);
            images.push(item.icon.and_then(|name| icon(&name, icon_size)));
        }
        let widest = widths.iter().copied().fold(0.0, f32::max);
        let line_height = measure("Ag", &font).height;
        self.measured = Some(Measured {
            revision,
            font_size,
            icon_size,
            texts,
            widths,
            full_widths,
            widest,
            line_height,
            images,
        });
    }

    /// One cell's size: the wider of the icon and the widest label, plus the
    /// padding, with the icon, a gap and the line of text stacked.
    fn cell_for(&self, theme: &dyn Theme) -> Size {
        let (widest, line) = self
            .measured
            .as_ref()
            .map_or((0.0, 0.0), |m| (m.widest, m.line_height));
        let icon = f32::from(self.display_icon_size());
        let padding = theme.padding();
        let gap = theme.spacing();
        // Neighbouring labels keep a gap between them: each side gets the
        // padding and the gap.
        let side = padding + gap;
        Size::new(
            icon.max(widest) + 2.0 * side,
            padding + icon + gap + line + padding,
        )
    }

    /// A point of the window, in the content's coordinates.
    fn content_point(&self, position: Point) -> Point {
        let viewport = self.scroller.viewport();
        let offset = self.scroller.offset();
        Point::new(
            position.x - viewport.x + offset.x,
            position.y - viewport.y + offset.y,
        )
    }

    /// The item under a point of the content, if any.
    fn item_at_content(&self, point: Point) -> Option<usize> {
        let cell = self.layout.cell;
        if self.layout.columns == 0 || cell.width <= 0.0 || cell.height <= 0.0 {
            return None;
        }
        if point.x < 0.0 || point.y < 0.0 {
            return None;
        }
        let column = (point.x / cell.width).floor() as usize;
        let row = (point.y / cell.height).floor() as usize;
        if column >= self.layout.columns {
            return None;
        }
        let index = row * self.layout.columns + column;
        (index < self.model.len()).then_some(index)
    }

    /// The items a band of the content touches.
    fn items_in(&self, band: Rect) -> BTreeSet<usize> {
        let cell = self.layout.cell;
        let count = self.model.len();
        let mut items = BTreeSet::new();
        if self.layout.columns == 0 || cell.width <= 0.0 || cell.height <= 0.0 {
            return items;
        }
        let first_column = (band.x.max(0.0) / cell.width).floor() as usize;
        let last_column = (band.right().max(0.0) / cell.width).floor() as usize;
        let first_row = (band.y.max(0.0) / cell.height).floor() as usize;
        let last_row = (band.bottom().max(0.0) / cell.height).floor() as usize;
        for row in first_row..=last_row {
            for column in first_column..=last_column.min(self.layout.columns - 1) {
                let index = row * self.layout.columns + column;
                if index < count {
                    items.insert(index);
                }
            }
        }
        items
    }

    /// A click on item `index`: selects it as the modifiers say, and
    /// activates it on a double click.
    fn click(&mut self, index: usize, ctx: &mut EventCtx) {
        let before = self.selection.indices().clone();
        let modifiers = ctx.modifiers();
        if modifiers.ctrl {
            self.selection.toggle(index);
        } else if modifiers.shift {
            self.selection.extend_to(index);
        } else {
            self.selection.select_only(index);
        }
        let now = ctx.now();
        let double = matches!(
            self.last_click,
            Some((last, when)) if last == index && now.duration_since(when) <= DOUBLE_CLICK
        );
        self.last_click = if double { None } else { Some((index, now)) };
        self.notify(&before);
        ctx.invalidate();
        if double {
            self.activate(index);
        }
    }

    /// A press on empty space starts a rubber band: without Ctrl, it first
    /// clears the selection.
    fn start_rubber(&mut self, point: Point, ctx: &mut EventCtx) {
        let before = self.selection.indices().clone();
        let add = ctx.modifiers().ctrl;
        if !add {
            self.selection.clear();
        }
        self.rubber = Some(Rubber {
            start: point,
            end: point,
            add,
            base: self.selection.indices().clone(),
        });
        self.last_click = None;
        self.notify(&before);
        ctx.invalidate();
    }

    /// A drag moves the rubber band's corner, and selects what it touches.
    fn drag_rubber(&mut self, ctx: &mut EventCtx, position: Point) {
        let end = self.content_point(position);
        let Some(rubber) = self.rubber.as_mut() else {
            return;
        };
        rubber.end = end;
        let band = band_rect(rubber.start, rubber.end);
        let mut items = if rubber.add {
            rubber.base.clone()
        } else {
            BTreeSet::new()
        };
        items.extend(self.items_in(band));
        let before = self.selection.indices().clone();
        self.selection.replace_selected(items);
        self.notify(&before);
        ctx.invalidate();
    }

    /// Keys: the arrows move the cursor, Shift extends the selection to it;
    /// Home, End and the page keys move farther; Ctrl+A selects all; Enter
    /// activates the cursor's item.
    fn key(&mut self, ctx: &mut EventCtx, key: Key, modifiers: Modifiers) -> bool {
        let count = self.model.len();
        if count == 0 {
            return false;
        }
        let last = count - 1;
        if let Key::Character(c) = key
            && modifiers.ctrl
            && c.eq_ignore_ascii_case(&'a')
        {
            let before = self.selection.indices().clone();
            self.selection.select_all(count);
            self.notify(&before);
            ctx.invalidate();
            return true;
        }
        if key == Key::Enter {
            if let Some(index) = self.selection.cursor() {
                self.activate(index);
            }
            return true;
        }

        let columns = self.layout.columns.max(1);
        let cell = self.layout.cell;
        let rows_shown = if cell.height > 0.0 {
            (self.scroller.viewport().height / cell.height)
                .floor()
                .max(1.0) as usize
        } else {
            1
        };
        let page = rows_shown * columns;
        let cursor = self.selection.cursor().map(|index| index.min(last));
        let target = match (key, cursor) {
            (Key::Home, _) => 0,
            (Key::End, _) => last,
            // Nothing under the cursor yet: an arrow starts at the first item.
            (Key::Left | Key::Right | Key::Up | Key::Down | Key::PageUp | Key::PageDown, None) => 0,
            (Key::Left, Some(current)) => current.saturating_sub(1),
            (Key::Right, Some(current)) => (current + 1).min(last),
            (Key::Up, Some(current)) => current.saturating_sub(columns),
            (Key::Down, Some(current)) => (current + columns).min(last),
            (Key::PageUp, Some(current)) => current.saturating_sub(page),
            (Key::PageDown, Some(current)) => (current + page).min(last),
            _ => return false,
        };

        let before = self.selection.indices().clone();
        self.selection.move_cursor(target, modifiers.shift);
        self.notify(&before);
        if let Some(cell) = self.cell_rect(target) {
            self.scroller.scroll_into_view(cell);
        }
        ctx.invalidate();
        true
    }
}

/// The rectangle between two corners, whichever way round they are.
fn band_rect(a: Point, b: Point) -> Rect {
    Rect::new(
        a.x.min(b.x),
        a.y.min(b.y),
        (a.x - b.x).abs(),
        (a.y - b.y).abs(),
    )
}

impl Widget for IconGrid {
    fn size_policy(&self) -> SizePolicy2D {
        SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Expanding)
    }

    fn focusable(&self) -> bool {
        true
    }

    /// The item's own tooltip; without one, the whole name of an item whose
    /// label is cut short.
    fn tooltip(&self) -> Option<String> {
        let index = self.hovered?;
        let item = self.model.item(index)?;
        if item.tooltip.is_some() {
            return item.tooltip;
        }
        let drawn = self.measured.as_ref()?.texts.get(index)?;
        (drawn != &item.text).then_some(item.text)
    }

    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        let theme = ctx.theme();
        self.measure_labels(
            theme.as_ref(),
            |text, font| ctx.measure_text(text, font),
            |name, size| ctx.ui.icon(name, size),
        );
        let cell = self.cell_for(ctx.theme().as_ref());
        let width = if available.width.is_finite() {
            available.width
        } else {
            cell.width * 3.0
        };
        let height = if available.height.is_finite() {
            available.height
        } else {
            cell.height * 3.0
        };
        Size::new(width, height)
    }

    fn arrange(&mut self, ctx: &mut ArrangeCtx, bounds: Rect) {
        let theme = ctx.theme();
        let thickness = theme.scrollbar_thickness();
        self.scroller.set_scrollbar_thickness(thickness);
        // The root is not measured by a parent: the labels are loaded here
        // too (once, while they are current).
        self.measure_labels(
            theme.as_ref(),
            |text, font| ctx.measure_text(text, font),
            |name, size| ctx.icon(name, size),
        );
        let cell = self.cell_for(theme.as_ref());
        let count = self.model.len();

        // The model may have shrunk since the selection was made.
        let before = self.selection.indices().clone();
        self.selection.clamp(count);
        self.notify(&before);
        if self.hovered.is_some_and(|index| index >= count) {
            self.hovered = None;
        }

        let fit = |width: f32| ((width / cell.width).floor() as usize).max(1);
        let rows = |columns: usize| count.div_ceil(columns);

        let mut columns = fit(bounds.width);
        if rows(columns) as f32 * cell.height > bounds.height {
            columns = fit(bounds.width - thickness);
        }
        self.layout = Layout { columns, cell };
        self.scroller.set_content_size(Size::new(
            columns as f32 * cell.width,
            rows(columns) as f32 * cell.height,
        ));
        self.scroller.arrange(bounds);
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        let theme = ctx.theme.clone();
        let bounds = ctx.bounds;
        let focused = ctx.state.focused && ctx.state.window_active;
        theme.draw_list_background(&mut *ctx.rasterizer, bounds, focused);

        let viewport = self.scroller.viewport();
        let offset = self.scroller.offset();
        let cell = self.layout.cell;
        let columns = self.layout.columns.max(1);
        let count = self.model.len();
        let icon_size = self.display_icon_size();
        let icon_side = f32::from(icon_size);
        let padding = theme.padding();
        let gap = theme.spacing();
        let font = FontSpec::new(theme.font_size());

        let to_window = |point: Point| {
            Point::new(
                viewport.x + point.x - offset.x,
                viewport.y + point.y - offset.y,
            )
        };

        let (inside, _) = theme.frame_inside(bounds, FrameKind::Normal);
        ctx.rasterizer
            .push_clip(viewport.intersect(inside).unwrap_or(viewport));
        let first_row = (offset.y / cell.height).floor().max(0.0) as usize;
        let last_row = ((offset.y + viewport.height) / cell.height).ceil().max(0.0) as usize;
        for row in first_row..last_row {
            for column in 0..columns {
                let index = row * columns + column;
                if index >= count {
                    break;
                }
                let origin = to_window(Point::new(
                    column as f32 * cell.width,
                    row as f32 * cell.height,
                ));
                let state = GridItemState {
                    selected: self.selection.contains(index),
                    hovered: self.hovered == Some(index),
                    cursor: self.selection.cursor() == Some(index),
                    focused,
                };
                theme.draw_grid_item_background(
                    &mut *ctx.rasterizer,
                    Rect::new(origin.x, origin.y, cell.width, cell.height),
                    state,
                );

                let item = self.model.item(index).unwrap_or_default();
                let measured = self.measured.as_ref();
                // The selected item shows its whole name; the others as drawn.
                let (label, width) = match measured {
                    Some(m) if state.selected => (
                        item.text.as_str(),
                        m.full_widths.get(index).copied().unwrap_or(0.0),
                    ),
                    Some(m) => (
                        m.texts
                            .get(index)
                            .map_or(item.text.as_str(), String::as_str),
                        m.widths.get(index).copied().unwrap_or(0.0),
                    ),
                    None => (item.text.as_str(), 0.0),
                };
                if let Some(image) = measured.and_then(|m| m.images.get(index)?.as_ref()) {
                    let x = origin.x + (cell.width - icon_side) * 0.5;
                    let y = origin.y + padding;
                    ctx.rasterizer.draw_image(
                        image,
                        Rect::new(x, y, icon_side, icon_side),
                        ImageFilter::Pixelated,
                    );
                }
                let text_origin = Point::new(
                    origin.x + (cell.width - width) * 0.5,
                    origin.y + padding + icon_side + gap,
                );
                ctx.rasterizer
                    .draw_text(label, text_origin, &font, theme.grid_item_text(state));
            }
        }
        if let Some(rubber) = &self.rubber {
            let band = band_rect(rubber.start, rubber.end);
            let corner = to_window(Point::new(band.x, band.y));
            theme.draw_rubber_band(
                &mut *ctx.rasterizer,
                Rect::new(corner.x, corner.y, band.width, band.height),
            );
        }
        ctx.rasterizer.pop_clip();
        self.scroller.paint(ctx);
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if !ctx.state.enabled {
            return false;
        }
        if let Event::CursorMoved { position } = event
            && self.scroller.is_over_scrollbar(*position)
            && self.hovered.take().is_some()
        {
            ctx.invalidate();
        }
        if self.scroller.event(ctx, event) {
            return true;
        }

        let bounds = ctx.bounds;
        match event {
            Event::CursorMoved { position } => {
                if self.rubber.is_some() {
                    self.drag_rubber(ctx, *position);
                    return true;
                }
                let hovered = if bounds.contains(*position) {
                    self.item_at_content(self.content_point(*position))
                } else {
                    None
                };
                if hovered != self.hovered {
                    self.hovered = hovered;
                    ctx.invalidate();
                }
                bounds.contains(*position)
            }
            Event::CursorLeft => {
                if self.hovered.take().is_some() {
                    ctx.invalidate();
                }
                false
            }
            // The press took the rubber band: the release ends it, wherever
            // it comes up.
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } if self.rubber.is_some() => {
                self.rubber = None;
                ctx.invalidate();
                true
            }
            Event::MouseDown {
                position,
                button: MouseButton::Left,
            } if bounds.contains(*position) => {
                ctx.request_focus();
                let point = self.content_point(*position);
                match self.item_at_content(point) {
                    Some(index) => self.click(index, ctx),
                    None => self.start_rubber(point, ctx),
                }
                true
            }
            Event::MouseWheel { position, .. } if bounds.contains(*position) => true,
            Event::KeyDown { key, modifiers } if ctx.state.focused => {
                self.key(ctx, *key, *modifiers)
            }
            _ => false,
        }
    }

    impl_widget_any!();
}
