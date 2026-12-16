use crate::{
    Color, FontSpec, Point, Rect,
    button_state::ButtonState,
    painter::Painter,
    text::TextRasterizer,
    theme::{
        BaseTheme, CheckboxSpec, FrameKind, Palette, RadioButtonSpec, TabSpec, TabOrientation, Theme,
        draw_dotted_rect,
    },
};

/// Material light palette (ported from svision3 MaterialTheme).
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
};

/// Material dark palette (ported from svision3 MaterialTheme).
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
};

pub const RADIUS: f32 = 10.0;

/// Material-like theme.
#[derive(Clone, Copy, Debug)]
pub struct MaterialTheme {
    base: BaseTheme,
}

impl MaterialTheme {
    pub fn light() -> Self { Self { base: BaseTheme::new(LIGHT_PALETTE, RADIUS) } }
    pub fn dark() -> Self { Self { base: BaseTheme::new(DARK_PALETTE, RADIUS) } }
    pub fn with_palette(palette: Palette) -> Self { Self { base: BaseTheme::new(palette, RADIUS) } }
    pub const fn base(&self) -> &BaseTheme { &self.base }
}

impl Theme for MaterialTheme {
    fn palette(&self) -> Palette { self.base.palette() }
    fn radius(&self) -> f32 { self.base.radius() }

    fn draw_frame(&self, painter: &mut dyn Painter, rect: Rect, _kind: FrameKind, focused: bool) {
        let color = if focused { self.focus() } else { self.palette().frame };
        painter.stroke_round_rect(rect, self.radius(), color, 1.0);
    }

    fn draw_panel(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        rasterizer.fill_round_rect(rect, self.radius(), self.surface());
    }

    fn draw_checkbox(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect, spec: &CheckboxSpec<'_>) {
        let CheckboxSpec { label, label_size, checked, enabled, interaction, focused } = *spec;
        let gap = 4.0;
        let side = rect.height.min(rect.width).min(28.0);
        let box_rect = Rect::new(rect.x, rect.y + (rect.height - side) / 2.0, side, side);
        let bg = if !enabled { if checked { self.surface_pressed() } else { self.surface() } }
        else if checked { match interaction { ButtonState::ClickedInside => self.accent_pressed(), ButtonState::Hovered => self.accent_hover(), _ => self.accent() } }
        else { match interaction { ButtonState::ClickedInside => self.surface_pressed(), ButtonState::Hovered => self.surface_hover(), _ => self.surface() } };
        rasterizer.fill_round_rect(box_rect, 3.0, bg);
        let border_color = if !enabled { self.border() } else if checked || matches!(interaction, ButtonState::Hovered | ButtonState::ClickedInside) { self.accent() } else { self.border() };
        rasterizer.stroke_round_rect(box_rect, 3.0, border_color, 1.0);
        if checked {
            let cx = rect.x + side / 2.0; let cy = rect.y + side / 2.0;
            let mark_color = if enabled { self.accent_text() } else { self.text_muted() };
            rasterizer.draw_line(Point::new(cx - side * 0.28, cy - side * 0.10), Point::new(cx - side * 0.08, cy + side * 0.22), mark_color, 2.0);
            rasterizer.draw_line(Point::new(cx - side * 0.08, cy + side * 0.22), Point::new(cx + side * 0.28, cy - side * 0.30), mark_color, 2.0);
        }
        if !label.is_empty() {
            let font = FontSpec::new(self.font_size());
            let text_x = rect.x + side + gap;
            let text_y = rect.y + (rect.height - label_size.height) / 2.0;
            let color = if enabled { self.text() } else { self.text_muted() };
            rasterizer.draw_text(label, Point::new(text_x, text_y), &font, color);
        }
        if enabled && focused { draw_dotted_rect(rasterizer, rect, self.focus(), 1.0); }
    }

    fn draw_radio_button(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect, spec: &RadioButtonSpec<'_>) {
        let RadioButtonSpec { label, label_size, checked, enabled, interaction, focused } = *spec;
        let gap = 8.0;
        let side = rect.height.min(rect.width).min(24.0);
        let outer = Rect::new(rect.x, rect.y + (rect.height - side) / 2.0, side, side);
        let pad = side * 0.30;
        let inner = Rect::new(rect.x + pad, rect.y + (rect.height - side) / 2.0 + pad, side - pad * 2.0, side - pad * 2.0);
        let outer_color = if !enabled { self.border() } else if checked || matches!(interaction, ButtonState::Hovered | ButtonState::ClickedInside) { self.accent() } else { self.border() };
        rasterizer.fill_ellipse(outer, outer_color);
        let inner_bg = if !enabled { self.surface() } else if checked { match interaction { ButtonState::ClickedInside => self.accent_pressed(), ButtonState::Hovered => self.accent_hover(), _ => self.accent() } } else { match interaction { ButtonState::ClickedInside => self.surface_pressed(), ButtonState::Hovered => self.surface_hover(), _ => self.surface() } };
        rasterizer.fill_ellipse(inner, inner_bg);
        if !label.is_empty() {
            let font = FontSpec::new(self.font_size());
            let text_x = rect.x + side + gap;
            let text_y = rect.y + (rect.height - label_size.height) / 2.0;
            let color = if enabled { self.text() } else { self.text_muted() };
            rasterizer.draw_text(label, Point::new(text_x, text_y), &font, color);
        }
        if enabled && focused { draw_dotted_rect(rasterizer, rect, self.focus(), 1.0); }
    }

    fn draw_tabs(&self, rasterizer: &mut dyn TextRasterizer, tabs: &[TabSpec<'_>], selected: usize, hovered: Option<usize>, font: &FontSpec, orientation: TabOrientation) {
        let bold = FontSpec::new(font.size).bold(true);
        for (index, tab) in tabs.iter().enumerate() {
            let is_selected = index == selected;
            let is_hovered = hovered == Some(index);
            let text_x = tab.rect.x + (tab.rect.width - tab.size.width) * 0.5;
            let text_y = tab.rect.y + (tab.rect.height - tab.size.height) * 0.5;
            if is_hovered && !is_selected {
                let hover = Rect::new(tab.rect.x, tab.rect.y, tab.rect.width, tab.rect.height);
                rasterizer.fill_round_rect(hover, self.radius(), self.surface_hover());
            }
            let label_font = if is_selected { &bold } else { font };
            let color = if is_selected || is_hovered { self.text() } else { self.text_muted() };
            rasterizer.draw_text(tab.title, Point::new(text_x, text_y), label_font, color);
            if is_selected {
                let indicator = match orientation {
                    TabOrientation::North => Rect::new(tab.rect.x + 8.0, tab.rect.bottom() - 3.0, (tab.rect.width - 16.0).max(0.0), 3.0),
                    TabOrientation::South => Rect::new(tab.rect.x + 8.0, tab.rect.y, (tab.rect.width - 16.0).max(0.0), 3.0),
                    TabOrientation::West => Rect::new(tab.rect.right() - 3.0, tab.rect.y + 6.0, 3.0, (tab.rect.height - 12.0).max(0.0)),
                    TabOrientation::East => Rect::new(tab.rect.x, tab.rect.y + 6.0, 3.0, (tab.rect.height - 12.0).max(0.0)),
                };
                rasterizer.fill_round_rect(indicator, 1.5, self.accent());
            }
        }
    }
}
