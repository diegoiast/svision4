// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::{
    Color, FontSpec, Point, Rect,
    button_state::ButtonState,
    painter::Painter,
    text::TextRasterizer,
    theme::{
        BaseTheme, CheckboxSpec, FrameKind, InputButton, Orientation, Palette, RadioButtonSpec,
        ScrollBarSpec, Theme, draw_dotted_rect, draw_filled_expander,
    },
};

/// macOS light palette.
pub const LIGHT_PALETTE: Palette = Palette {
    background: Color::hex(0xF2F2F7),
    surface: Color::hex(0xFFFFFF),
    surface_hover: Color::hex(0xEDEDF0),
    surface_pressed: Color::hex(0xE5E5EA),
    border: Color::hex(0xD1D1D6),
    frame: Color::hex(0xD1D1D6),
    frame_highlight: Color::hex(0xD1D1D6),
    frame_shadow: Color::hex(0xD1D1D6),
    text: Color::hex(0x000000),
    text_muted: Color::hex(0x8E8E93),
    text_pressed: Color::hex(0x000000),
    accent: Color::hex(0x0A84FF),
    accent_hover: Color::hex(0x3395FF),
    accent_pressed: Color::hex(0x006EDB),
    accent_text: Color::hex(0xFFFFFF),
    focus: Color::hex(0x0A84FF),
    focused: Color::hex(0xFFFFFF),
    tab_background: Color::hex(0xF2F2F7),
    tab_selected_background: Color::hex(0xFFFFFF),
};

/// macOS dark palette.
pub const DARK_PALETTE: Palette = Palette {
    background: Color::hex(0x1E1E1E),
    surface: Color::hex(0x2C2C2E),
    surface_hover: Color::hex(0x48484A),
    surface_pressed: Color::hex(0x3A3A3C),
    border: Color::hex(0x3A3A3C),
    frame: Color::hex(0x3A3A3C),
    frame_highlight: Color::hex(0x3A3A3C),
    frame_shadow: Color::hex(0x3A3A3C),
    text: Color::hex(0xFFFFFF),
    text_muted: Color::hex(0x8E8E93),
    text_pressed: Color::hex(0xFFFFFF),
    accent: Color::hex(0x0A84FF),
    accent_hover: Color::hex(0x3395FF),
    accent_pressed: Color::hex(0x006EDB),
    accent_text: Color::hex(0xFFFFFF),
    focus: Color::hex(0x0A84FF),
    focused: Color::hex(0xFFFFFF),
    tab_background: Color::hex(0x1E1E1E),
    tab_selected_background: Color::hex(0x2C2C2E),
};

pub const RADIUS: f32 = 6.0;

/// macOS-like theme.
#[derive(Clone, Copy, Debug)]
pub struct MacOSTheme {
    base: BaseTheme,
}

impl MacOSTheme {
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

impl Theme for MacOSTheme {
    // A disabled field takes the background; a read-only one the surface, as
    // an editable one.
    fn input_background(&self, _readonly: bool, enabled: bool) -> Color {
        if enabled {
            self.surface()
        } else {
            self.background()
        }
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
        24.0
    }

    fn font_size(&self) -> f32 {
        self.base().font_size
    }

    // Menus as macOS's. Apple's guidelines: no mnemonics, and context menus
    // show no shortcuts ("show keyboard shortcuts in your app's main menus,
    // not in context menus"). Apple publishes no metrics; these follow
    // AppKit's look: 22pt items, the highlight in the accent colour with
    // white text, inset 5pt and rounded 4pt, titles after the check mark
    // column. The menu's rounded corners need a transparent window.
    fn menu_highlight_text(&self) -> Color {
        Color::hex(0xffffff)
    }

    fn menu_metrics(&self) -> crate::theme::MenuMetrics {
        crate::theme::MenuMetrics {
            padding: crate::Size::new(0.0, 4.0),
            item_padding: crate::Size::new(16.0, 2.0),
            item_margin: crate::Size::new(5.0, 0.0),
            item_min_height: 22.0,
            item_radius: 4.0,
            // Menus always leave room for the check, in the item padding.
            check_width: 0.0,
            separator_height: 11.0,
            separator_inset: 10.0,
            shows_shortcuts: false,
            mnemonics: crate::theme::MnemonicDisplay::Never,
            ..Default::default()
        }
    }

    /// A small check, ~10 px, 4 px before the label.
    fn draw_menu_check(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: crate::Rect,
        checked: bool,
        color: crate::Color,
    ) {
        if checked {
            let side = 10.0;
            let mark = crate::Rect::new(
                rect.right() - side - 4.0,
                rect.y + ((rect.height - side) * 0.5).round(),
                side,
                side,
            );
            crate::theme::draw_check_mark(rasterizer, mark, color);
        }
    }

    fn palette(&self) -> Palette {
        self.base.palette()
    }

    /// macOS scroll bars have no arrow buttons.
    fn scrollbar_buttons(&self) -> bool {
        false
    }

    /// The macOS scroll bar as shown when scroll bars are always visible: a
    /// pale track with a hairline on the side facing the content, and a
    /// grey pill for a handle that widens while the pointer is over it.
    fn draw_scrollbar(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &ScrollBarSpec,
    ) {
        let track = self.background().lerp(self.surface(), 0.7);
        rasterizer.fill_rect(rect, track);
        let hairline = self.border().with_alpha(110);
        let line = match spec.orientation {
            Orientation::Vertical => Rect::new(rect.x, rect.y, 1.0, rect.height),
            Orientation::Horizontal => Rect::new(rect.x, rect.y, rect.width, 1.0),
        };
        rasterizer.fill_rect(line, hairline);

        let active = spec.hovered_thumb || spec.dragging_thumb;
        let across: f32 = if active { 11.0 } else { 7.0 };
        let thumb = spec.thumb;
        let pill = match spec.orientation {
            Orientation::Vertical => {
                let width = across.min(rect.width - 4.0).max(2.0);
                Rect::new(
                    rect.center().x - width / 2.0 + 0.5,
                    thumb.y + 2.0,
                    width,
                    (thumb.height - 4.0).max(width),
                )
            }
            Orientation::Horizontal => {
                let height = across.min(rect.height - 4.0).max(2.0);
                Rect::new(
                    thumb.x + 2.0,
                    rect.center().y - height / 2.0 + 0.5,
                    (thumb.width - 4.0).max(height),
                    height,
                )
            }
        };
        let radius = pill.width.min(pill.height) / 2.0;
        let alpha = if spec.dragging_thumb {
            160
        } else if active {
            140
        } else {
            110
        };
        rasterizer.fill_round_rect(pill, radius, self.text().with_alpha(alpha));
    }

    /// The macOS caps lock glyph: a grey rounded square holding an outlined
    /// upward arrow over a bar (⇪).
    fn draw_caps_lock_indicator(&self, rasterizer: &mut dyn TextRasterizer, button: &InputButton) {
        let tile = button.rect.inset_all(1.0);
        rasterizer.fill_round_rect(tile, 4.0, self.text_muted());
        let glyph = if button.enabled {
            self.surface()
        } else {
            self.background()
        };

        let c = tile.center();
        let unit = tile.width / 16.0;
        let (wing, shaft) = (5.0 * unit, 2.5 * unit);
        let (tip, shoulder, foot) = (c.y - 5.5 * unit, c.y - 0.5 * unit, c.y + 2.5 * unit);
        let outline = [
            Point::new(c.x, tip),
            Point::new(c.x + wing, shoulder),
            Point::new(c.x + shaft, shoulder),
            Point::new(c.x + shaft, foot),
            Point::new(c.x - shaft, foot),
            Point::new(c.x - shaft, shoulder),
            Point::new(c.x - wing, shoulder),
        ];
        for (i, from) in outline.iter().enumerate() {
            let to = outline[(i + 1) % outline.len()];
            rasterizer.draw_line(*from, to, glyph, 1.2);
        }
        let bar = c.y + 5.0 * unit;
        rasterizer.draw_line(
            Point::new(c.x - shaft, bar),
            Point::new(c.x + shaft, bar),
            glyph,
            1.2,
        );
    }
    fn radius(&self) -> f32 {
        self.base.radius()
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
        None
    }

    fn draw_panel(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        rasterizer.fill_round_rect(rect, self.radius(), self.surface());
    }

    fn checkbox_side(&self) -> f32 {
        18.0
    }

    fn checkbox_gap(&self) -> f32 {
        3.0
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
        let gap = 6.0;
        let side = rect.height.min(rect.width).min(18.0).max(14.0);
        let x = rect.x;
        let y = rect.y + (rect.height - side) / 2.0;
        let box_rect = Rect::new(x, y, side, side);
        let radius = 3.0;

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
                Point::new(box_rect.x + side * 0.22, cy),
                Point::new(box_rect.x + side * 0.78, cy),
                mark_color,
                1.8,
            );
        } else if checked {
            let cx = box_rect.x + side * 0.5;
            let cy = box_rect.y + side * 0.52;
            let p1 = Point::new(cx - side * 0.28, cy - side * 0.02);
            let p2 = Point::new(cx - side * 0.08, cy + side * 0.20);
            let p3 = Point::new(cx + side * 0.30, cy - side * 0.26);
            rasterizer.draw_line(p1, p2, mark_color, 1.8);
            rasterizer.draw_line(p2, p3, mark_color, 1.8);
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
    /// The selection is blue while the grid has the focus, grey when it does
    /// not; there is no hover highlight and no cursor ring.
    fn draw_grid_item_background(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        state: crate::theme::GridItemState,
    ) {
        let rect = rect.inset_all(1.0);
        if state.selected {
            let fill = if state.focused {
                self.accent()
            } else {
                self.surface_pressed()
            };
            rasterizer.fill_round_rect(rect, self.radius(), fill);
        }
    }

    /// A translucent accent fill with an accent outline.
    fn draw_rubber_band(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        rasterizer.fill_rect(rect, self.accent().with_alpha(40));
        rasterizer.stroke_rect(rect, self.accent(), 1.0);
    }

    fn grid_item_text(&self, state: crate::theme::GridItemState) -> Color {
        if state.selected && state.focused {
            self.accent_text()
        } else {
            self.text()
        }
    }
}
