// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::{
    Color, FontSpec, Point, Rect, Size,
    button_state::ButtonState,
    painter::Painter,
    text::TextRasterizer,
    theme::{
        BaseTheme, ButtonSpec, FrameKind, Palette, RadioButtonSpec, SliderMetrics, Theme,
        draw_dotted_rect, is_dark,
    },
};

/// Material 3's secondary container and the text on it (light, dark): a
/// selected toggle's colours.
// FIXME: use colors from palette
const SECONDARY_CONTAINER: [(Color, Color); 2] = [
    (Color::hex(0xE8DEF8), Color::hex(0x1D192B)),
    (Color::hex(0x4A4458), Color::hex(0xE8DEF8)),
];

/// Material 3's state layers: the content colour over the button, 8% while
/// hovered, 10% while focused or pressed.
const HOVER_LAYER: u8 = 20;
const PRESS_LAYER: u8 = 26;

/// Disabled content: 38%.
const DISABLED_CONTENT: u8 = 97;

/// Material light palette.
pub const LIGHT_PALETTE: Palette = Palette {
    background: Color::hex(0xFFFBFE),
    surface: Color::hex(0xFFFFFF),
    surface_hover: Color::hex(0xF3EDF7),
    surface_pressed: Color::hex(0xE8DEF8),
    border: Color::hex(0xE7E0EC),
    frame: Color::hex(0xE7E0EC),
    frame_highlight: Color::hex(0xFFFFFF),
    frame_shadow: Color::hex(0xCAC4D0),
    text: Color::hex(0x1C1B1F),
    text_muted: Color::hex(0x79747E),
    text_pressed: Color::hex(0x1C1B1F),
    accent: Color::hex(0x6750A4),
    accent_hover: Color::hex(0x7A67B0),
    accent_pressed: Color::hex(0x57428F),
    accent_text: Color::hex(0xFFFFFF),
    focus: Color::hex(0x6750A4),
    focused: Color::hex(0xFFFFFF),
    tab_background: Color::hex(0xFFFBFE),
    tab_selected_background: Color::hex(0xFFFFFF),
};

/// Material dark palette.
pub const DARK_PALETTE: Palette = Palette {
    background: Color::hex(0x1C1B1F),
    surface: Color::hex(0x1C1B1F),
    surface_hover: Color::hex(0x4A4256),
    surface_pressed: Color::hex(0x3E3748),
    border: Color::hex(0x49454F),
    frame: Color::hex(0x49454F),
    frame_highlight: Color::hex(0x625B71),
    frame_shadow: Color::hex(0x1C1B1F),
    text: Color::hex(0xE6E1E5),
    text_muted: Color::hex(0x9E9E9E),
    text_pressed: Color::hex(0xE6E1E5),
    accent: Color::hex(0xD0BCFF),
    accent_hover: Color::hex(0xE0D0FF),
    accent_pressed: Color::hex(0xB69DF8),
    accent_text: Color::hex(0x381E72),
    focus: Color::hex(0xD0BCFF),
    focused: Color::hex(0x381E72),
    tab_background: Color::hex(0x1C1B1F),
    tab_selected_background: Color::hex(0x1C1B1F),
};

pub const RADIUS: f32 = 10.0;

/// Material-like theme.
#[derive(Clone, Copy, Debug)]
pub struct MaterialTheme {
    base: BaseTheme,
}

impl MaterialTheme {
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

impl Theme for MaterialTheme {
    // A disabled field takes the background; a read-only one the surface, as
    // an editable one.
    fn input_background(&self, _readonly: bool, enabled: bool) -> Color {
        if enabled {
            self.surface()
        } else {
            self.background()
        }
    }

    fn list_item_height(&self) -> f32 {
        40.0
    }

    fn font_size(&self) -> f32 {
        self.base().font_size
    }

    // Menus as Material 3's: a surface-container list with 8dp above and
    // below, items 48dp tall with 12dp at the sides, hovered by an
    // on-surface state layer at 8% (the text keeps its colour), disabled
    // text at 38%, shortcuts on-surface-variant, outline-variant dividers
    // with 8dp above and below. No mnemonics. The container's 4dp corners
    // and elevation shadow need a transparent window: square here, and no
    // outline (Material has none).
    fn menu_background(&self) -> Color {
        if crate::theme::is_dark(self.background()) {
            Color::hex(0x211f26)
        } else {
            Color::hex(0xf3edf7)
        }
    }

    /// On-surface.
    fn menu_text(&self) -> Color {
        if crate::theme::is_dark(self.background()) {
            Color::hex(0xe6e0e9)
        } else {
            Color::hex(0x1d1b20)
        }
    }

    fn menu_border(&self) -> Color {
        self.menu_background()
    }

    fn menu_disabled_text(&self) -> Color {
        // FIXME: use colors from palette
        // FIXME: on lerp in color drawing
        self.menu_background().lerp(self.menu_text(), 0.38)
    }

    fn menu_highlight(&self) -> Color {
        // FIXME: use colors from palette
        // FIXME: on lerp in color drawing
        self.menu_background().lerp(self.menu_text(), 0.08)
    }

    fn menu_highlight_text(&self) -> Color {
        self.menu_text()
    }

    /// On-surface-variant.
    fn menu_shortcut_text(&self) -> Color {
        // FIXME: use colors from palette
        if crate::theme::is_dark(self.background()) {
            Color::hex(0xcac4d0)
        } else {
            Color::hex(0x49454f)
        }
    }

    /// Outline-variant.
    fn menu_separator(&self) -> Color {
        // FIXME: use colors from palette
        if crate::theme::is_dark(self.background()) {
            Color::hex(0x49454f)
        } else {
            Color::hex(0xcac4d0)
        }
    }

    fn menu_metrics(&self) -> crate::theme::MenuMetrics {
        crate::theme::MenuMetrics {
            padding: Size::new(0.0, 7.0),
            item_padding: Size::new(12.0, 0.0),
            item_min_height: 48.0,
            // A leading icon: 24 px, then the 12 px gap.
            check_width: 36.0,
            shortcut_gap: 12.0,
            separator_height: 17.0,
            separator_inset: 0.0,
            mnemonics: crate::theme::MnemonicDisplay::Never,
            ..Default::default()
        }
    }

    /// Material's plain tooltip: the inverse surface.
    fn tooltip_background(&self) -> Color {
        // FIXME: use colors from palette
        Color::hex(0x313033)
    }

    fn tooltip_text(&self) -> Color {
        // FIXME: use colors from palette
        Color::hex(0xf4eff4)
    }

    fn tooltip_border(&self) -> Color {
        // FIXME: use colors from palette
        Color::hex(0x313033)
    }

    fn tooltip_padding(&self) -> Size {
        Size::new(4.0, 2.0)
    }

    fn slider_metrics(&self) -> SliderMetrics {
        SliderMetrics::square(18.0, 4.0)
    }

    fn palette(&self) -> Palette {
        self.base.palette()
    }
    fn radius(&self) -> f32 {
        self.base.radius()
    }

    /// Flat buttons as Material 3's text buttons: a pill, only the text
    /// (in primary) at rest; a state layer of it while hovered (8%),
    /// focused or pressed (10%); a selected toggle on the secondary
    /// container. Disabled, the text at 38%. Push buttons keep the default.
    fn draw_button(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect, spec: &ButtonSpec<'_>) {
        if !spec.flat {
            crate::theme::draw_button(self, rasterizer, rect, spec);
            return;
        }
        let p = self.palette();
        let radius = rect.height.min(rect.width) * 0.5;
        let content = if !spec.enabled {
            p.text.with_alpha(DISABLED_CONTENT)
        } else if spec.checked {
            let (container, on_container) = SECONDARY_CONTAINER[is_dark(p.background) as usize];
            rasterizer.fill_round_rect(rect, radius, container);
            on_container
        } else {
            p.accent
        };
        if spec.enabled {
            let layer = if spec.pressed || spec.focused {
                Some(PRESS_LAYER)
            } else if spec.hovered {
                Some(HOVER_LAYER)
            } else {
                None
            };
            if let Some(alpha) = layer {
                rasterizer.fill_round_rect(rect, radius, content.with_alpha(alpha));
            }
            if spec.focused {
                let ring = rect.inset_all(1.0);
                rasterizer.stroke_round_rect(ring, (radius - 1.0).max(0.0), p.focus, 2.0);
            }
        }
        let label = crate::theme::button_label_rect(self, rect, spec);
        let x = label.x + (label.width - spec.text_size.width) * 0.5;
        let y = rect.y + (rect.height - spec.text_size.height) * 0.5;
        crate::theme::draw_text_with_mnemonic(
            rasterizer,
            spec.text,
            Point::new(x, y),
            spec.text_size.height,
            &spec.font,
            content,
            spec.mnemonic,
        );
        crate::theme::draw_button_icon(self, rasterizer, rect, spec);
        if spec.menu {
            self.draw_menu_indicator(rasterizer, rect, content);
        }
    }

    fn draw_frame(&self, painter: &mut dyn Painter, rect: Rect, _kind: FrameKind, focused: bool) {
        let color = if focused {
            self.focus()
        } else {
            self.palette().frame
        };
        painter.stroke_round_rect(rect, self.radius(), color, 1.0);
    }

    fn tab_indicator_weight(&self) -> Option<f32> {
        Some(2.0)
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
    /// Tonal: the selection is a tint of the accent over the surface, with the
    /// text colour on it; the cursor is a focus outline.
    fn draw_grid_item_background(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        state: crate::theme::GridItemState,
    ) {
        let rect = rect.inset_all(1.0);
        let radius = self.radius();
        if state.selected {
            let tint = self.accent().lerp(self.surface(), 0.82);
            rasterizer.fill_round_rect(rect, radius, tint);
        } else if state.hovered {
            rasterizer.fill_round_rect(rect, radius, self.surface_hover());
        }
        if state.cursor && state.focused {
            rasterizer.stroke_round_rect(rect, radius, self.focus(), 1.0);
        }
    }

    fn grid_item_text(&self, _state: crate::theme::GridItemState) -> Color {
        self.text()
    }
}
