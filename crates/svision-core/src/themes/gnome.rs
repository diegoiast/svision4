// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::{
    Color, FontSpec, Point, Rect, Size, TAB_HEIGHT,
    button_state::ButtonState,
    painter::Painter,
    text::TextRasterizer,
    theme::{
        BaseTheme, CheckboxSpec, FrameKind, Orientation, Palette, RadioButtonSpec, ScrollBarSpec,
        SliderMetrics, TabOrientation, TabSpec, Theme, draw_dotted_rect, draw_filled_expander,
    },
};

/// GNOME/Adwaita light palette.
pub const LIGHT_PALETTE: Palette = Palette {
    background: Color::hex(0xFFFFFF),
    surface: Color::hex(0xEBEBED),
    surface_hover: Color::hex(0xDEDEE0),
    surface_pressed: Color::hex(0xD8D8DB),
    border: Color::hex(0xCBCBCB),
    frame: Color::hex(0xCBCBCB),
    frame_highlight: Color::hex(0xFFFFFF),
    frame_shadow: Color::hex(0xB0B0B0),
    text: Color::hex(0x2E3436),
    text_muted: Color::hex(0x888A85),
    text_pressed: Color::hex(0x2E3436),
    accent: Color::hex(0x3584E4),
    accent_hover: Color::hex(0x4A90EA),
    accent_pressed: Color::hex(0x2A6FC2),
    accent_text: Color::hex(0xFFFFFF),
    focus: Color::hex(0x3584E4),
    focused: Color::hex(0xFFFFFF),
    tab_background: Color::hex(0xEBEBED),
    tab_selected_background: Color::hex(0xD8D8DB),
};

/// GNOME/Adwaita dark palette.
pub const DARK_PALETTE: Palette = Palette {
    background: Color::hex(0x2E3436),
    surface: Color::hex(0x3B3B3B),
    surface_hover: Color::hex(0x565656),
    surface_pressed: Color::hex(0x4A4A4A),
    border: Color::hex(0x555555),
    frame: Color::hex(0x555555),
    frame_highlight: Color::hex_alpha(0x66000000),
    frame_shadow: Color::hex_alpha(0x66000000),
    text: Color::hex(0xECECEC),
    text_muted: Color::hex(0x888A85),
    text_pressed: Color::hex(0xFFFFFF),
    accent: Color::hex(0x3465A4),
    accent_hover: Color::hex(0x4A90EA),
    accent_pressed: Color::hex(0x2A6FC2),
    accent_text: Color::hex(0xFFFFFF),
    focus: Color::hex(0x3465A4),
    focused: Color::hex(0xFFFFFF),
    tab_background: Color::hex(0x2E3436),
    tab_selected_background: Color::hex(0x3B3B3B),
};

pub const RADIUS: f32 = 10.0;

/// GNOME/Adwaita-like theme.
#[derive(Clone, Copy, Debug)]
pub struct GnomeTheme {
    base: BaseTheme,
}

impl GnomeTheme {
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

impl Theme for GnomeTheme {
    // A read-only field has the same background as an editable one.
    fn input_background(&self, _readonly: bool, _enabled: bool) -> Color {
        self.surface()
    }

    fn draw_tree_expander(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        centre: Point,
        expanded: bool,
        color: Color,
    ) {
        draw_filled_expander(
            rasterizer,
            centre,
            self.tree_metrics().expander_size,
            expanded,
            color,
        );
    }

    fn tree_expander_reach(&self) -> f32 {
        self.tree_metrics().expander_size * 0.25
    }

    fn list_item_height(&self) -> f32 {
        36.0
    }

    fn font_size(&self) -> f32 {
        self.base().font_size
    }

    // Menus as libadwaita's `popover.menu` (1.9): items 32px tall with
    // 12px at the sides and 9px corners, hovered by the text colour at 10%
    // (the text keeps its colour), shortcuts at 55%, disabled items at 50%,
    // separators at 15% with 6px above and below, inside 6px of padding.
    // Mnemonics show while Alt is held. The popover's 15px corners and
    // shadow need a transparent window: here the corners are square.
    fn menu_background(&self) -> Color {
        if crate::theme::is_dark(self.background()) {
            Color::hex(0x36363a)
        } else {
            Color::hex(0xffffff)
        }
    }

    /// White in the dark style; `RGB(0 0 6 / 80%)` over white in the light.
    fn menu_text(&self) -> Color {
        if crate::theme::is_dark(self.background()) {
            Color::hex(0xffffff)
        } else {
            self.menu_background().lerp(Color::rgb(0, 0, 6), 0.8)
        }
    }

    /// `RGB(0 0 0 / 14%)`.
    fn menu_border(&self) -> Color {
        self.menu_background().lerp(Color::BLACK, 0.14)
    }

    fn menu_disabled_text(&self) -> Color {
        self.menu_background().lerp(self.menu_text(), 0.5)
    }

    fn menu_highlight(&self) -> Color {
        self.menu_background().lerp(self.menu_text(), 0.1)
    }

    fn menu_highlight_text(&self) -> Color {
        self.menu_text()
    }

    fn menu_shortcut_text(&self) -> Color {
        self.menu_background().lerp(self.menu_text(), 0.55)
    }

    // GNOME draws no rule under the menu bar or the toolbar: the menu bar
    // keeps the window's colour, and the toolbar is drawn over the window.
    fn draw_menubar(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        rasterizer.fill_rect(rect, self.background());
    }

    fn draw_toolbar(&self, _rasterizer: &mut dyn TextRasterizer, _rect: Rect) {}

    // GNOME draws no separator lines in menus or toolbars: the space each one
    // takes stays, the line does not.
    fn draw_menu_separator(&self, _rasterizer: &mut dyn TextRasterizer, _rect: Rect) {}

    fn draw_toolbar_separator(&self, _rasterizer: &mut dyn TextRasterizer, _rect: Rect) {}

    fn menu_separator(&self) -> Color {
        self.menu_background().lerp(self.menu_text(), 0.15)
    }

    fn menu_metrics(&self) -> crate::theme::MenuMetrics {
        crate::theme::MenuMetrics {
            padding: Size::new(6.0, 6.0),
            item_padding: Size::new(12.0, 0.0),
            item_min_height: 32.0,
            item_radius: 9.0,
            // libadwaita: a 16 px check, then 8 before the label.
            check_width: 24.0,
            shortcut_gap: 12.0,
            separator_height: 13.0,
            separator_inset: 0.0,
            mnemonics: crate::theme::MnemonicDisplay::WithAlt,
            ..Default::default()
        }
    }

    fn slider_metrics(&self) -> SliderMetrics {
        SliderMetrics::square(22.0, 6.0)
    }

    /// libadwaita's tooltip: near-black at 80% over what is below it
    /// (`RGB(0 0 6 / 80%)`), here over the window's background, since the
    /// tooltip's window is opaque. Nearly black in the dark style.
    fn tooltip_background(&self) -> Color {
        // svision3's dark tooltip is the surface colour.
        if crate::theme::is_dark(self.background()) {
            return self.surface();
        }
        self.background().lerp(Color::rgb(0, 0, 6), 0.8)
    }

    fn tooltip_text(&self) -> Color {
        Color::hex(0xffffff)
    }

    /// A faint light edge, white at 10%, so the tooltip does not melt into
    /// dark backgrounds.
    fn tooltip_border(&self) -> Color {
        self.tooltip_background().lerp(Color::hex(0xffffff), 0.1)
    }

    fn tooltip_padding(&self) -> Size {
        Size::new(5.0, 3.0)
    }

    /// Adwaita's scroll bars have no arrow buttons.
    fn scrollbar_buttons(&self) -> bool {
        false
    }

    /// Adwaita's thin strip, as in svision3.
    fn scrollbar_thickness(&self) -> f32 {
        3.0
    }

    /// Adwaita's scroll bar: a thin rounded strip down the middle of the
    /// bar, the handle in translucent text colour (the accent when the
    /// pointer is over it).
    fn draw_scrollbar(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &ScrollBarSpec,
    ) {
        const STRIP: f32 = 6.0;
        rasterizer.fill_rect(rect, self.background());
        let across = |r: Rect| match spec.orientation {
            Orientation::Vertical => Rect::new(rect.center().x - STRIP / 2.0, r.y, STRIP, r.height),
            Orientation::Horizontal => {
                Rect::new(r.x, rect.center().y - STRIP / 2.0, r.width, STRIP)
            }
        };
        let track = self.background().lerp(self.surface(), 0.5);
        rasterizer.fill_round_rect(across(spec.track), STRIP / 2.0, track);
        let handle = if spec.hovered_thumb || spec.dragging_thumb {
            self.accent().with_alpha(204)
        } else {
            self.text().with_alpha(128)
        };
        rasterizer.fill_round_rect(across(spec.thumb), STRIP / 2.0, handle);
    }

    fn palette(&self) -> Palette {
        self.base.palette()
    }
    fn radius(&self) -> f32 {
        self.base.radius()
    }

    fn tab_padding_v(&self) -> f32 {
        12.0
    }

    // GNOME tabs are inset, fully rounded pills with no selection bar.
    fn draw_tab_item(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        tab: &TabSpec<'_>,
        is_selected: bool,
        is_hovered: bool,
        font: &FontSpec,
        bold: &FontSpec,
        orientation: TabOrientation,
    ) {
        let rect = if orientation.is_vertical() {
            Rect::new(rect.x, rect.y, rect.width.max(TAB_HEIGHT), rect.height)
        } else {
            rect
        };

        let padding = 4.0;
        let rect = Rect::new(
            rect.x + padding,
            rect.y + padding,
            (rect.width - padding * 2.0).max(0.0),
            (rect.height - padding * 2.0).max(0.0),
        );

        let bg = self.tab_item_background(tab, is_selected, is_hovered);

        // Fully rounded: the active or hovered tab becomes a pill.
        if is_selected || is_hovered {
            rasterizer.fill_round_rect(rect, self.radius(), bg);
        } else {
            rasterizer.fill_rect(rect, bg);
        }

        self.draw_tab_label(
            rasterizer,
            rect,
            tab,
            is_selected,
            is_hovered,
            font,
            bold,
            orientation,
        );
        if let Some(close) = &tab.close {
            self.draw_tab_close(rasterizer, close);
        }
        // GNOME draws no selection indicator bar.
    }

    fn draw_frame(&self, painter: &mut dyn Painter, rect: Rect, _kind: FrameKind, focused: bool) {
        let color = if focused {
            self.focus()
        } else {
            self.palette().frame
        };
        painter.stroke_round_rect(rect, self.radius(), color, 1.0);
    }

    fn draw_panel(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        rasterizer.fill_round_rect(rect, self.radius(), self.surface());
    }

    fn checkbox_side(&self) -> f32 {
        18.0
    }

    fn checkbox_gap(&self) -> f32 {
        4.0
    }

    fn draw_checkbox(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &CheckboxSpec<'_>,
    ) {
        let CheckboxSpec {
            label,
            mnemonic,
            label_size,
            state,
            enabled,
            interaction,
            focused,
        } = *spec;
        let checked = state.is_checked();
        let partial = matches!(state, crate::CheckState::PartiallyChecked);
        // The sizes the checkbox measures itself with, so its label fits.
        let gap = self.checkbox_gap();
        let side = self.checkbox_side();
        let box_rect = Rect::new(rect.x, rect.y + (rect.height - side) / 2.0, side, side);
        let radius = 5.0;

        let bg = if !enabled {
            if checked {
                self.surface_pressed()
            } else {
                self.surface()
            }
        } else if checked {
            match interaction {
                ButtonState::ClickedInside => self.accent_pressed(),
                ButtonState::Hovered => self.accent_hover(),
                _ => self.accent(),
            }
        } else {
            match interaction {
                ButtonState::ClickedInside => self.surface_pressed(),
                ButtonState::Hovered => self.surface_hover(),
                _ => self.surface(),
            }
        };
        rasterizer.fill_round_rect(box_rect, radius, bg);

        let border_color = if !enabled {
            self.border()
        } else if checked
            || matches!(
                interaction,
                ButtonState::Hovered | ButtonState::ClickedInside
            )
        {
            self.accent()
        } else {
            self.border()
        };
        rasterizer.stroke_round_rect(box_rect, radius, border_color, 1.0);

        let mark_color = if enabled {
            self.accent_text()
        } else {
            self.text_muted()
        };
        if partial {
            let cy = box_rect.y + side / 2.0;
            rasterizer.draw_line(
                Point::new(box_rect.x + side * 0.24, cy),
                Point::new(box_rect.x + side * 0.76, cy),
                mark_color,
                2.0,
            );
        } else if checked {
            let cx = box_rect.x + side / 2.0;
            let cy = box_rect.y + side / 2.0;
            rasterizer.draw_line(
                Point::new(cx - side * 0.26, cy - side * 0.02),
                Point::new(cx - side * 0.06, cy + side * 0.22),
                mark_color,
                2.0,
            );
            rasterizer.draw_line(
                Point::new(cx - side * 0.06, cy + side * 0.22),
                Point::new(cx + side * 0.30, cy - side * 0.26),
                mark_color,
                2.0,
            );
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
            let ring = Rect::new(
                box_rect.x - 2.0,
                box_rect.y - 2.0,
                box_rect.width + 4.0,
                box_rect.height + 4.0,
            );
            rasterizer.stroke_round_rect(ring, radius + 2.0, self.focus(), 2.0);
        }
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
            interaction,
            focused,
        } = *spec;
        let gap = 8.0;
        let side = rect.height.min(rect.width).min(24.0);
        let outer = Rect::new(rect.x, rect.y + (rect.height - side) / 2.0, side, side);
        let pad = side * 0.30;
        let inner = Rect::new(
            rect.x + pad,
            rect.y + (rect.height - side) / 2.0 + pad,
            side - pad * 2.0,
            side - pad * 2.0,
        );
        let outer_color = if !enabled {
            self.border()
        } else if checked
            || matches!(
                interaction,
                ButtonState::Hovered | ButtonState::ClickedInside
            )
        {
            self.accent()
        } else {
            self.border()
        };
        rasterizer.fill_ellipse(outer, outer_color);
        let inner_bg = if !enabled {
            self.surface()
        } else if checked {
            match interaction {
                ButtonState::ClickedInside => self.accent_pressed(),
                ButtonState::Hovered => self.accent_hover(),
                _ => self.accent(),
            }
        } else {
            match interaction {
                ButtonState::ClickedInside => self.surface_pressed(),
                ButtonState::Hovered => self.surface_hover(),
                _ => self.surface(),
            }
        };
        rasterizer.fill_ellipse(inner, inner_bg);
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
}
