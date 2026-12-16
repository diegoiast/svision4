use crate::{
    Color, FontSpec, Point, Rect,
    button_state::ButtonState,
    painter::Painter,
    text::TextRasterizer,
    theme::{
        BaseTheme, CheckboxSpec, FrameKind, Palette, RadioButtonSpec, TabOrientation, TabSpec, Theme,
        draw_dotted_rect,
    },
};

/// macOS light palette (ported from svision3 MacOSTheme).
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
};

/// macOS dark palette (ported from svision3 MacOSTheme).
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
};

pub const RADIUS: f32 = 6.0;

/// macOS-like theme.
#[derive(Clone, Copy, Debug)]
pub struct MacOSTheme {
    base: BaseTheme,
}

impl MacOSTheme {
    pub fn light() -> Self {
        Self { base: BaseTheme::new(LIGHT_PALETTE, RADIUS) }
    }

    pub fn dark() -> Self {
        Self { base: BaseTheme::new(DARK_PALETTE, RADIUS) }
    }

    pub fn with_palette(palette: Palette) -> Self {
        Self { base: BaseTheme::new(palette, RADIUS) }
    }

    pub const fn base(&self) -> &BaseTheme {
        &self.base
    }
}

impl Theme for MacOSTheme {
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
        let CheckboxSpec { label, label_size, state, enabled, interaction, focused } = *spec;
        let checked = state.is_checked();
        let partial = matches!(state, crate::CheckState::PartiallyChecked);
        let gap = 6.0;
        let side = rect.height.min(rect.width).min(18.0).max(14.0);
        let x = rect.x;
        let y = rect.y + (rect.height - side) / 2.0;
        let box_rect = Rect::new(x, y, side, side);
        let radius = 3.0;

        let bg = if !enabled {
            if checked { self.surface_pressed() } else { self.surface() }
        } else if checked {
            match interaction { ButtonState::ClickedInside => self.accent_pressed(), ButtonState::Hovered => self.accent_hover(), _ => self.accent() }
        } else {
            match interaction { ButtonState::ClickedInside => self.surface_pressed(), ButtonState::Hovered => self.surface_hover(), _ => self.surface() }
        };
        rasterizer.fill_round_rect(box_rect, radius, bg);

        let border_color = if !enabled { self.border() } else if checked || matches!(interaction, ButtonState::Hovered | ButtonState::ClickedInside) { self.accent() } else { self.border() };
        rasterizer.stroke_round_rect(box_rect, radius, border_color, 1.0);

        let mark_color = if enabled { self.accent_text() } else { self.text_muted() };
        if partial {
            let cy = box_rect.y + side / 2.0;
            rasterizer.draw_line(Point::new(box_rect.x + side * 0.22, cy), Point::new(box_rect.x + side * 0.78, cy), mark_color, 1.8);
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
            let text_y = rect.y + (rect.height - label_size.height) / 2.0;
            let color = if enabled { self.text() } else { self.text_muted() };
            rasterizer.draw_text(label, Point::new(text_x, text_y), &font, color);
        }
        if enabled && focused {
            let ring = Rect::new(box_rect.x - 2.0, box_rect.y - 2.0, box_rect.width + 4.0, box_rect.height + 4.0);
            rasterizer.stroke_round_rect(ring, radius + 2.0, self.focus(), 2.0);
        }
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
        let inner_bg = if !enabled { self.surface() } else if checked {
            match interaction { ButtonState::ClickedInside => self.accent_pressed(), ButtonState::Hovered => self.accent_hover(), _ => self.accent() }
        } else {
            match interaction { ButtonState::ClickedInside => self.surface_pressed(), ButtonState::Hovered => self.surface_hover(), _ => self.surface() }
        };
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
                let hover = Rect::new(text_x - 8.0, tab.rect.y + 4.0, tab.size.width + 16.0, tab.rect.height - 8.0);
                rasterizer.fill_round_rect(hover, self.radius(), self.surface_hover());
            }
            let label_font = if is_selected { &bold } else { font };
            let color = if is_selected || is_hovered { self.text() } else { self.text_muted() };
            rasterizer.draw_text(tab.title, Point::new(text_x, text_y), label_font, color);
            if is_selected {
                let indicator = match orientation {
                    TabOrientation::North => Rect::new(text_x, tab.rect.bottom() - 3.0, tab.size.width, 3.0),
                    TabOrientation::South => Rect::new(text_x, tab.rect.y, tab.size.width, 3.0),
                    TabOrientation::West => Rect::new(tab.rect.right() - 3.0, text_y, 3.0, tab.size.height),
                    TabOrientation::East => Rect::new(tab.rect.x, text_y, 3.0, tab.size.height),
                };
                rasterizer.fill_round_rect(indicator, 1.5, self.accent());
            }
        }
    }
}
