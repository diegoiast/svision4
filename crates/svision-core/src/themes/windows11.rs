// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::{
    button_state::ButtonState,
    painter::Painter,
    text::TextRasterizer,
    theme::{
        draw_dotted_rect, draw_scroll_arrow, BaseTheme, FrameKind, Orientation, Palette,
        RadioButtonSpec, ScrollBarSpec, Theme,
    },
    Color, FontSpec, Point, Rect,
};

/// The Windows 11 light palette.
pub const LIGHT_PALETTE: Palette = Palette {
    background: Color::hex(0xf5f5f5),
    surface: Color::hex(0xffffff),
    surface_hover: Color::hex(0xf0f0f0),
    surface_pressed: Color::hex(0xe5e5e5),
    border: Color::hex(0xd0d0d0),
    frame: Color::hex(0xd0d0d0),
    frame_highlight: Color::hex(0xd0d0d0),
    frame_shadow: Color::hex(0xd0d0d0),
    text: Color::hex(0x1b1b1b),
    text_muted: Color::hex(0x616161),
    text_pressed: Color::hex(0x000000),
    accent: Color::hex(0x0078d4),
    accent_hover: Color::hex(0x1e88e5),
    accent_pressed: Color::hex(0x005a9e),
    accent_text: Color::hex(0xffffff),
    focus: Color::hex(0x0078d4),
    focused: Color::hex(0xffffff),
    tab_background: Color::hex(0xf5f5f5),
    tab_selected_background: Color::hex(0xffffff),
};

/// The Windows 11 dark palette.
pub const DARK_PALETTE: Palette = Palette {
    background: Color::hex(0x121212),
    surface: Color::hex(0x1c1c1c),
    surface_hover: Color::hex(0x2a2a2a),
    surface_pressed: Color::hex(0x0c0c0c),
    border: Color::hex(0x3a3a3a),
    frame: Color::hex(0x3a3a3a),
    frame_highlight: Color::hex(0x3a3a3a),
    frame_shadow: Color::hex(0x3a3a3a),
    text: Color::hex(0xf3f3f3),
    text_muted: Color::hex(0xa0a0a0),
    text_pressed: Color::hex(0xffffff),
    accent: Color::hex(0x0078d4),
    accent_hover: Color::hex(0x1e88e5),
    accent_pressed: Color::hex(0x005a9e),
    accent_text: Color::hex(0xffffff),
    focus: Color::hex(0x0078d4),
    focused: Color::hex(0xffffff),
    tab_background: Color::hex(0x121212),
    tab_selected_background: Color::hex(0x1c1c1c),
};

/// Windows 11 uses slightly tighter corners than the modern default.
pub const RADIUS: f32 = 5.0;

/// The Windows 11 theme: flat, rounded, accent-coloured controls.
#[derive(Clone, Copy, Debug)]
pub struct Windows11Theme {
    base: BaseTheme,
}

impl Windows11Theme {
    /// The Windows 11 theme in the light appearance.
    pub fn light() -> Self {
        Self {
            base: BaseTheme::new(LIGHT_PALETTE, RADIUS),
        }
    }

    /// The Windows 11 theme in the dark appearance.
    pub fn dark() -> Self {
        Self {
            base: BaseTheme::new(DARK_PALETTE, RADIUS),
        }
    }

    /// The Windows 11 theme with an explicit palette.
    pub fn with_palette(palette: Palette) -> Self {
        Self {
            base: BaseTheme::new(palette, RADIUS),
        }
    }

    /// Shared theme infrastructure (palette + base metrics).
    pub const fn base(&self) -> &BaseTheme {
        &self.base
    }
}

impl Theme for Windows11Theme {
    fn palette(&self) -> Palette {
        self.base.palette()
    }

    fn radius(&self) -> f32 {
        self.base.radius()
    }

    fn tab_content_background(&self) -> Color {
        self.surface()
    }

    fn draw_frame(&self, painter: &mut dyn Painter, rect: Rect, _kind: FrameKind, focused: bool) {
        // Windows / modern: a single lined frame. When focused, the frame uses
        // the focus colour.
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

    /// Windows 11's scroll bar: a thin rounded gray handle, small solid
    /// arrows, buttons that only show when the pointer is over them.
    fn draw_scrollbar(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &ScrollBarSpec,
    ) {
        rasterizer.fill_rect(rect, self.background());
        let gray = self.text_muted();
        let handle = if spec.dragging_thumb {
            gray.lerp(self.text(), 0.5)
        } else if spec.hovered_thumb {
            gray.lerp(self.text(), 0.25)
        } else {
            gray
        };
        // The same width however wide the bar is.
        const HANDLE: f32 = 6.0;
        const ENDS: f32 = 2.0;
        let thumb = match spec.orientation {
            Orientation::Vertical => Rect::new(
                spec.thumb.center().x - HANDLE / 2.0,
                spec.thumb.y + ENDS,
                HANDLE,
                spec.thumb.height - 2.0 * ENDS,
            ),
            Orientation::Horizontal => Rect::new(
                spec.thumb.x + ENDS,
                spec.thumb.center().y - HANDLE / 2.0,
                spec.thumb.width - 2.0 * ENDS,
                HANDLE,
            ),
        };
        rasterizer.fill_round_rect(thumb, HANDLE / 2.0, handle);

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
            if pressed {
                rasterizer.fill_round_rect(button, self.radius(), self.surface_pressed());
            } else if hovered {
                rasterizer.fill_round_rect(button, self.radius(), self.surface_hover());
            }
            let painter = rasterizer as &mut dyn Painter;
            draw_scroll_arrow(painter, button, spec.orientation, start, 4, gray);
        }

        if spec.focused {
            rasterizer.stroke_round_rect(rect, self.radius(), self.focus(), 1.0);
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
            label_size,
            checked,
            enabled,
            interaction,
            focused,
        } = *spec;

        let gap = 8.0;

        // Circle mark on the left.
        let side = rect.height.min(rect.width).min(24.0);
        let outer = Rect::new(rect.x, rect.y + (rect.height - side) / 2.0, side, side);
        let pad = side * 0.30;
        let inner = Rect::new(
            rect.x + pad,
            rect.y + (rect.height - side) / 2.0 + pad,
            side - pad * 2.0,
            side - pad * 2.0,
        );

        // Outer ring: accent when checked/hovered/pressed, border otherwise.
        let outer_color = if !enabled {
            self.border()
        } else {
            match interaction {
                ButtonState::ClickedInside => self.accent_pressed(),
                ButtonState::Hovered => self.accent_hover(),
                _ => {
                    if checked {
                        self.accent()
                    } else {
                        self.border()
                    }
                }
            }
        };
        rasterizer.fill_ellipse(outer, outer_color);

        // Inner fill: accent when checked, surface/hover/pressed otherwise.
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

        // The label text to the right of the circle.
        if !label.is_empty() {
            let font = FontSpec::new(self.font_size());
            let text_x = rect.x + side + gap;
            let text_y = rect.y + (rect.height - label_size.height) / 2.0;
            let color = if enabled {
                self.text()
            } else {
                self.text_muted()
            };
            rasterizer.draw_text(label, Point::new(text_x, text_y), &font, color);
        }

        // Dotted focus frame on Windows themes (non-zero radius).
        if enabled && focused {
            draw_dotted_rect(rasterizer, rect, self.focus(), 1.0);
        }
    }
}
