// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::{
    Color, FontSpec, Insets, Point, Rect, Size,
    painter::Painter,
    text::TextRasterizer,
    theme::{
        BaseTheme, ButtonSpec, FrameKind, MenuBarMetrics, MenuMetrics, Orientation, Palette,
        RadioButtonSpec, ScrollBarSpec, SliderMetrics, Theme, ToolBarMetrics, draw_dotted_rect,
    },
};

/// KDE Plasma 6 light palette.
pub const LIGHT_PALETTE: Palette = Palette {
    background: Color::hex(0xDEE0E2),
    surface: Color::hex(0xFCFCFC),
    surface_hover: Color::hex(0xEFF0F1),
    surface_pressed: Color::hex(0xE0E0E0),
    border: Color::hex(0xC7C8C9),
    frame: Color::hex(0xC7C8C9),
    frame_highlight: Color::hex(0xFFFFFF),
    frame_shadow: Color::hex(0xA0A4A8),
    text: Color::hex(0x232629),
    text_muted: Color::hex(0x7F8C8D),
    text_pressed: Color::hex(0x232629),
    accent: Color::hex(0x3DAEE9),
    accent_hover: Color::hex(0x5BBEF0),
    accent_pressed: Color::hex(0x2A93C9),
    accent_text: Color::hex(0xFFFFFF),
    focus: Color::hex(0x3DAEE9),
    focused: Color::hex(0xFFFFFF),
    tab_background: Color::hex(0xC7C8C9),
    tab_selected_background: Color::hex(0xDEE0E2),
};

/// KDE Plasma 6 dark palette.
pub const DARK_PALETTE: Palette = Palette {
    background: Color::hex(0x202326),
    surface: Color::hex(0x1B1E20),
    surface_hover: Color::hex(0x3B4045),
    surface_pressed: Color::hex(0x2C3034),
    border: Color::hex(0x3B4045),
    frame: Color::hex(0x3B4045),
    frame_highlight: Color::hex(0x5A5F65),
    frame_shadow: Color::hex(0x141618),
    text: Color::hex(0xEFF0F1),
    text_muted: Color::hex(0x7F8C8D),
    text_pressed: Color::hex(0xFFFFFF),
    accent: Color::hex(0x3DAEE9),
    accent_hover: Color::hex(0x5BBEF0),
    accent_pressed: Color::hex(0x2A93C9),
    accent_text: Color::hex(0xFFFFFF),
    focus: Color::hex(0x3DAEE9),
    focused: Color::hex(0xFFFFFF),
    tab_background: Color::hex(0x202326),
    tab_selected_background: Color::hex(0x202326),
};

pub const RADIUS: f32 = 6.0;

/// The corner radius of Breeze's push buttons, combo boxes and their frames:
/// one value for all of them.
/// A push button's padding left and right, in pixels; tool buttons use it too.
const BUTTON_SIDE_PADDING: f32 = 26.0;

const CONTROL_RADIUS: f32 = 7.0;

/// The corner radius of Breeze's checkboxes.
const CHECKBOX_RADIUS: f32 = 4.0;

/// KDE Plasma 6-like theme.
#[derive(Clone, Copy, Debug)]
pub struct PlasmaTheme {
    base: BaseTheme,
}

impl PlasmaTheme {
    pub fn light() -> Self {
        Self {
            base: BaseTheme::new(LIGHT_PALETTE, RADIUS),
        }
    }
    pub fn dark() -> Self {
        Self {
            base: BaseTheme::new(DARK_PALETTE, RADIUS),
        }
    }
    pub fn with_palette(palette: Palette) -> Self {
        Self {
            base: BaseTheme::new(palette, RADIUS),
        }
    }
    /// The same theme with its text at `size` pixels.
    pub const fn with_font_size(self, size: f32) -> Self {
        Self {
            base: self.base.with_font_size(size),
        }
    }
    pub const fn base(&self) -> &BaseTheme {
        &self.base
    }
}

/// Breeze's menus (`breezemetrics.h`, `Menu_FrameRadius`): the highlight
/// of an item is a rounded box inset from the frame.
const MENU_ITEM_RADIUS: f32 = 2.0;
/// The space between the frame and the highlight, across and down.
const MENU_ITEM_MARGIN: Size = Size::new(1.5, 1.0);
/// The radius of a menu's frame corners.
const MENU_RADIUS: f32 = 3.0;

impl Theme for PlasmaTheme {
    // A read-only field stays white like an editable one; a disabled one is grey.
    fn input_background(&self, _readonly: bool, enabled: bool) -> Color {
        if enabled {
            self.surface()
        } else {
            self.background()
        }
    }

    fn list_item_height(&self) -> f32 {
        28.0
    }

    /// Breeze's bars are thin, with a rounded handle and no arrow buttons.
    fn scrollbar_thickness(&self) -> f32 {
        12.0
    }

    fn scrollbar_buttons(&self) -> bool {
        false
    }

    fn font_size(&self) -> f32 {
        self.base().font_size
    }

    /// Breeze: the highlighted item's text is the pressed text colour, dark
    /// on the light palette, rather than the accent's white.
    fn menu_highlight_text(&self) -> Color {
        self.palette().text_pressed
    }

    /// Breeze: a menu's items are highlighted in rounded boxes.
    fn menu_metrics(&self) -> MenuMetrics {
        MenuMetrics {
            item_radius: MENU_ITEM_RADIUS,
            item_margin: MENU_ITEM_MARGIN,
            ..MenuMetrics::default()
        }
    }

    /// Breeze: a menu has rounded corners. The window behind them is
    /// opaque, so the corners are filled with the window's background, the
    /// colour a menu sits on.
    fn draw_menu_frame(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        // The outline is centred on the edge of its inside, so it stays within
        // the rectangle; the fill stops at the outline's middle, so none of it
        // shows outside the outline.
        let width = self.frame_width();
        let outline = rect.inset_all(width / 2.0);
        rasterizer.fill_rect(rect, self.background());
        rasterizer.fill_round_rect(outline, MENU_RADIUS, self.menu_background());
        rasterizer.stroke_round_rect(outline, MENU_RADIUS, self.menu_border(), width);
    }

    /// Breeze: a combo box's list has its items at its edge: no gap between
    /// the frame and the highlights, and the text close to the highlight's
    /// start.
    fn list_metrics(&self) -> MenuMetrics {
        let width = self.frame_width();
        MenuMetrics {
            padding: Size::new(width, width),
            item_margin: Size::ZERO,
            item_padding: Size::new(4.0, 2.5),
            ..self.menu_metrics()
        }
    }

    /// Breeze: a title's highlight is rounded like a menu item's, with more
    /// room around its text: 12 px across and 12 down, where the default has
    /// 8 and 3. The bar is taller by the extra height of its titles.
    fn menubar_metrics(&self) -> MenuBarMetrics {
        let base = MenuBarMetrics::default();
        MenuBarMetrics {
            padding: base.padding,
            item_padding: Size::new(6.0, 5.5),
            item_radius: MENU_ITEM_RADIUS,
            ..base
        }
    }

    /// Breeze: a check box, empty when unchecked.
    fn draw_menu_check(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        checked: bool,
        color: Color,
    ) {
        let side = rect.height.min(rect.width).min(16.0);
        let frame = Rect::new(
            rect.x + ((rect.width - side) * 0.5).round() + 0.5,
            rect.y + ((rect.height - side) * 0.5).round() + 0.5,
            side - 1.0,
            side - 1.0,
        );
        let outline = color.lerp(self.menu_background(), 0.35);
        rasterizer.stroke_round_rect(frame, 2.5, outline, 1.0);
        if checked {
            let inset = (side * 0.2).round();
            let mark = Rect::new(
                frame.x + inset - 0.5,
                frame.y + inset - 0.5,
                side - 2.0 * inset,
                side - 2.0 * inset,
            );
            crate::theme::draw_check_mark(rasterizer, mark, color);
        }
    }

    fn slider_metrics(&self) -> SliderMetrics {
        SliderMetrics::square(20.0, 6.0)
    }

    fn palette(&self) -> Palette {
        self.base.palette()
    }
    fn radius(&self) -> f32 {
        self.base.radius()
    }

    /// Breeze's (`breezemetrics.h`): tool buttons 6 px around their text
    /// (`ToolButton_MarginWidth`) and the space Qt adds on either side, as
    /// tall as push buttons; the bar 6 px around its items
    /// (`ToolBar_ItemMargin`), and 2 px between them as svision3's toolbar
    /// has (Breeze has none: `ToolBar_ItemSpacing`); separators 8 px wide
    /// (`ToolBar_SeparatorWidth`).
    fn toolbar_metrics(&self) -> ToolBarMetrics {
        ToolBarMetrics {
            padding: Size::new(3.0, 0.0),
            // svision3's toolbar: 2 px between items.
            spacing: 2.0,
            // Breeze's 6 px across; as tall as push buttons.
            // The same sides as a push button's, so the two line up.
            button_padding: Size::new(
                BUTTON_SIDE_PADDING,
                crate::Button::DEFAULT_PADDING.top + 1.0,
            ),
            button_text_spaces: true,
            button_min_height: crate::Button::DEFAULT_MIN_HEIGHT,
            separator_width: 8.0,
        }
    }

    /// Flat buttons show only their text at rest; hovered, pressed,
    /// checked or focused, they are drawn as push buttons in that state:
    /// filled and framed.
    fn draw_button(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect, spec: &ButtonSpec<'_>) {
        let shown = spec.hovered || spec.pressed || spec.checked || spec.focused;
        if spec.flat && !(spec.enabled && shown) {
            let p = self.palette();
            let color = if spec.enabled { p.text } else { p.text_muted };
            let label = crate::theme::button_label_rect(self, rect, spec);
            let x = label.x + (label.width - spec.text_size.width) * 0.5;
            let y = rect.y + (rect.height - spec.text_size.height) * 0.5;
            crate::theme::draw_text_with_mnemonic(
                rasterizer,
                spec.text,
                Point::new(x, y),
                spec.text_size.height,
                &spec.font,
                color,
                spec.mnemonic,
            );
            crate::theme::draw_button_icon(self, rasterizer, rect, spec);
            if spec.menu {
                self.draw_menu_indicator(rasterizer, rect, color);
            }
            return;
        }
        let push = ButtonSpec {
            flat: false,
            ..spec.clone()
        };
        crate::theme::draw_button(self, rasterizer, rect, &push);
    }

    // Breeze draws the menu bar and the toolbar without lines: no edge line
    // under them, and no separator lines between toolbar items.
    fn draw_menubar(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        rasterizer.fill_rect(rect, self.background());
    }

    fn draw_toolbar(&self, _rasterizer: &mut dyn TextRasterizer, _rect: Rect) {}

    /// Breeze's checkboxes have the frame's corners, not the square ones of
    /// the default.
    fn checkbox_radius(&self) -> f32 {
        CHECKBOX_RADIUS
    }

    /// A checked box is filled with the accent colour.
    fn checkbox_checked_fill(&self) -> Option<Color> {
        Some(self.accent())
    }

    /// Breeze's frames and outlines are two pixels wide.
    fn frame_width(&self) -> f32 {
        1.0
    }

    /// Breeze's push buttons are rounder than its frames.
    fn button_radius(&self) -> f32 {
        CONTROL_RADIUS
    }

    /// Breeze's push buttons are wider at the sides than the default.
    fn button_padding(&self) -> Insets {
        Insets::symmetric(BUTTON_SIDE_PADDING, 7.0)
    }

    fn draw_toolbar_separator(&self, _rasterizer: &mut dyn TextRasterizer, _rect: Rect) {}

    fn draw_frame(&self, painter: &mut dyn Painter, rect: Rect, kind: FrameKind, focused: bool) {
        let color = if focused {
            self.focus()
        } else {
            self.palette().frame
        };
        let radius = match kind {
            FrameKind::Default => CONTROL_RADIUS,
            FrameKind::Normal => self.radius(),
        };
        // A focused frame is drawn thinner: its colour already marks it.
        let width = if focused { 1.0 } else { self.frame_width() };
        painter.stroke_round_rect(rect, radius, color, width);
    }

    fn tab_indicator_weight(&self) -> Option<f32> {
        Some(-2.0)
    }

    fn draw_panel(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        rasterizer.fill_round_rect(rect, self.radius(), self.surface());
    }

    fn draw_radio_button(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &RadioButtonSpec<'_>,
    ) {
        let RadioButtonSpec {
            label,
            mnemonic,
            label_size,
            checked,
            enabled,
            focused,
            ..
        } = *spec;
        let gap = 8.0;
        let side = rect.height.min(rect.width).min(24.0);
        let outer = Rect::new(rect.x, rect.y + (rect.height - side) / 2.0, side, side);

        // A silver ring like a button's border, a white centre, and a black dot
        // in the centre when selected.
        rasterizer.fill_ellipse(outer, self.border());
        let width = self.frame_width();
        let centre = outer.inset_all(width);
        // A selected radio's centre is the blue of a checked checkbox.
        let centre_color = if checked && enabled {
            self.accent()
        } else if enabled {
            Color::rgb(255, 255, 255)
        } else {
            self.surface()
        };
        rasterizer.fill_ellipse(centre, centre_color);
        if checked {
            let dot = side * 0.40;
            let dot_rect = Rect::new(
                outer.x + (side - dot) / 2.0,
                outer.y + (side - dot) / 2.0,
                dot,
                dot,
            );
            rasterizer.fill_ellipse(dot_rect, Color::rgb(0, 0, 0));
        }

        if !label.is_empty() {
            let font = FontSpec::new(self.font_size());
            let text_x = rect.x + side + gap;
            let text_y =
                crate::theme::cap_centred_top(rasterizer, rect.y + rect.height / 2.0, &font);
            let color = if enabled {
                self.text()
            } else {
                self.text_muted()
            };
            crate::theme::draw_text_with_mnemonic(
                rasterizer,
                label,
                Point::new(text_x, text_y),
                label_size.height,
                &font,
                color,
                mnemonic,
            );
        }
        if enabled && focused {
            draw_dotted_rect(rasterizer, rect, self.focus(), 1.0);
        }
    }

    /// Breeze's scroll bar: arrow buttons on the window background, a
    /// narrow rounded handle in the tab strip's gray, chevron arrows.
    fn draw_scrollbar(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &ScrollBarSpec,
    ) {
        let background = self.background();
        rasterizer.fill_rect(rect, background);

        let gray = self.palette().tab_background;
        let handle = if spec.dragging_thumb {
            gray.lerp(self.text(), 0.4)
        } else if spec.hovered_thumb {
            gray.lerp(self.text(), 0.2)
        } else {
            gray
        };
        // Ten pixels wide, but never wider than the bar less a pixel a side.
        const HANDLE: f32 = 10.0;
        const ENDS: f32 = 2.0;
        let across = match spec.orientation {
            Orientation::Vertical => rect.width,
            Orientation::Horizontal => rect.height,
        };
        let handle_width = HANDLE.min(across - 2.0).max(2.0);
        let thumb = match spec.orientation {
            Orientation::Vertical => Rect::new(
                spec.thumb.center().x - handle_width / 2.0,
                spec.thumb.y + ENDS,
                handle_width,
                spec.thumb.height - 2.0 * ENDS,
            ),
            Orientation::Horizontal => Rect::new(
                spec.thumb.x + ENDS,
                spec.thumb.center().y - handle_width / 2.0,
                spec.thumb.width - 2.0 * ENDS,
                handle_width,
            ),
        };
        rasterizer.fill_round_rect(thumb, handle_width / 2.0, handle);

        let buttons = [
            (
                spec.start_button,
                spec.pressed_start,
                spec.hovered_start,
                true,
            ),
            (spec.end_button, spec.pressed_end, spec.hovered_end, false),
        ];
        for (button, pressed, hovered, start) in buttons {
            // Plasma's bars have no buttons: their rects are empty.
            if button.width <= 0.0 || button.height <= 0.0 {
                continue;
            }
            if pressed {
                rasterizer.fill_round_rect(button, self.radius(), self.surface_pressed());
            } else if hovered {
                rasterizer.fill_round_rect(button, self.radius(), self.surface_hover());
            }
            draw_chevron(rasterizer, button, spec.orientation, start, self.text());
        }

        if spec.focused {
            rasterizer.stroke_round_rect(rect, self.radius(), self.focus(), 1.0);
        }
    }

    fn draw_grid_item_background(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        state: crate::theme::GridItemState,
    ) {
        let rect = rect.inset_all(1.0);
        let radius = self.radius();
        if state.selected {
            rasterizer.fill_round_rect(rect, radius, self.accent());
        } else if state.hovered {
            rasterizer.fill_round_rect(rect, radius, self.surface_hover());
        }
        if state.cursor && state.focused {
            rasterizer.stroke_round_rect(rect, radius, self.focus(), 1.0);
        }
    }

    /// A translucent accent fill with an accent outline.
    fn draw_rubber_band(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        rasterizer.fill_rect(rect, self.accent().with_alpha(48));
        rasterizer.stroke_rect(rect, self.accent(), 1.0);
    }
}

/// A scroll bar arrow: a chevron pointing up or left (`start`), or down
/// or right.
fn draw_chevron(
    painter: &mut dyn TextRasterizer,
    button: Rect,
    orientation: Orientation,
    start: bool,
    color: Color,
) {
    // Sized to the button: a third of its width each way, so the chevron
    // stays inside a thin bar's button.
    let center = button.center();
    let half = (button.width.min(button.height) * 0.3).max(1.5);
    let depth = half * 0.5;
    let tip = if start { -depth } else { depth };
    let (left, apex, right) = match orientation {
        Orientation::Vertical => (
            Point::new(center.x - half, center.y - tip),
            Point::new(center.x, center.y + tip),
            Point::new(center.x + half, center.y - tip),
        ),
        Orientation::Horizontal => (
            Point::new(center.x - tip, center.y - half),
            Point::new(center.x + tip, center.y),
            Point::new(center.x - tip, center.y + half),
        ),
    };
    painter.draw_line(left, apex, color, 1.4);
    painter.draw_line(apex, right, color, 1.4);
}
