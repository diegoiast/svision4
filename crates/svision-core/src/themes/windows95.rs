// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

use crate::{
    Color, FontSpec, Point, Rect, Size,
    button_state::ButtonState,
    painter::Painter,
    text::TextRasterizer,
    theme::{
        BaseTheme, ButtonSpec, FrameKind, Palette, ProgressBarSpec, RadioButtonSpec, ScrollBarSpec,
        SliderMetrics, SliderSpec, StatusBarMetrics, StatusBarSpec, TabOrientation, TabSpec, Theme,
        draw_scroll_arrow, draw_status_texts, slider_groove_rect, slider_handle_rect,
    },
};

/// The Windows 95 light palette: silver surfaces, hard edges, navy accent.
pub const LIGHT_PALETTE: Palette = Palette {
    background: Color::hex(0xc0c0c0),
    surface: Color::hex(0xffffff),
    surface_hover: Color::hex(0xd4d0c8),
    surface_pressed: Color::hex(0xb0aca4),
    border: Color::hex(0x808080),
    frame: Color::hex(0x808080),
    frame_highlight: Color::hex(0xffffff),
    frame_shadow: Color::hex(0x808080),
    text: Color::hex(0x1b1b1b),
    text_muted: Color::hex(0x616161),
    text_pressed: Color::hex(0x000000),
    accent: Color::hex(0x0000a8),
    accent_hover: Color::hex(0x3a6ea5),
    accent_pressed: Color::hex(0x000080),
    accent_text: Color::hex(0xffffff),
    focus: Color::hex(0x0000a8),
    focused: Color::hex(0xffffff),
    tab_background: Color::hex(0xc0c0c0),
    tab_selected_background: Color::hex(0xc0c0c0),
};

/// The Windows 95 dark palette: the high-contrast black scheme.
///
/// Same hard edges and 3D bevels as the light scheme, but with dark grey
/// surfaces and light text.
pub const DARK_PALETTE: Palette = Palette {
    background: Color::hex(0x1a1a1a),
    surface: Color::hex(0x262626),
    surface_hover: Color::hex(0x333333),
    surface_pressed: Color::hex(0x1a1a1a),
    border: Color::hex(0x3a3a3a),
    frame: Color::hex(0x3a3a3a),
    frame_highlight: Color::hex(0x808080),
    frame_shadow: Color::hex(0x000000),
    text: Color::hex(0xe8e8e8),
    text_muted: Color::hex(0x999999),
    text_pressed: Color::hex(0xffffff),
    accent: Color::hex(0x0827f5),
    accent_hover: Color::hex(0x1a3fd0),
    accent_pressed: Color::hex(0x0622a8),
    accent_text: Color::hex(0xffffff),
    focus: Color::hex(0x0827f5),
    focused: Color::hex(0xffffff),
    tab_background: Color::hex(0x1a1a1a),
    tab_selected_background: Color::hex(0x1a1a1a),
};

/// Windows 95 has square corners.
pub const RADIUS: f32 = 0.0;

/// The Windows 95 theme: raised, square, classic controls.
#[derive(Clone, Copy, Debug)]
pub struct Windows95Theme {
    base: BaseTheme,
}

impl Windows95Theme {
    /// The Windows 95 theme in the light appearance.
    pub fn light() -> Self {
        Self {
            base: BaseTheme::new(LIGHT_PALETTE, RADIUS),
        }
    }

    /// The Windows 95 theme in the dark (high contrast black) appearance.
    pub fn dark() -> Self {
        Self {
            base: BaseTheme::new(DARK_PALETTE, RADIUS),
        }
    }

    /// The Windows 95 theme with an explicit palette.
    pub fn with_palette(palette: Palette) -> Self {
        Self {
            base: BaseTheme::new(palette, RADIUS),
        }
    }

    /// Shared theme infrastructure (palette + base metrics).
    /// The same theme with its text at `size` pixels.
    pub const fn with_font_size(self, size: f32) -> Self {
        Self {
            base: self.base.with_font_size(size),
        }
    }
    pub const fn base(&self) -> &BaseTheme {
        &self.base
    }

    /// The dithered face of a checked button: white and the face colour in
    /// one-pixel dots, as the scroll bar's track.
    fn fill_dithered(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        let p = self.palette();
        let (light, dark) = (p.frame_highlight, p.background);
        rasterizer.fill_checkerboard(rect, rect.origin(), 1.0, light, dark);
    }

    fn draw_tab_bevel(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        is_selected: bool,
        orientation: TabOrientation,
    ) {
        let p = self.palette();
        let tl_outer = p.frame_highlight;
        let tl_inner = Color::lerp(p.frame_highlight, p.background, 0.3);
        let br_inner = p.frame_shadow;
        let br_outer = p.frame_shadow;

        let mut draw_top = true;
        let mut draw_bottom = true;
        let mut draw_left = true;
        let mut draw_right = true;
        if is_selected {
            match orientation {
                TabOrientation::North => draw_bottom = false,
                TabOrientation::South => draw_top = false,
                TabOrientation::West | TabOrientation::WestVertical => draw_right = false,
                TabOrientation::East | TabOrientation::EastVertical => draw_left = false,
            }
        }

        let x = rect.x;
        let y = rect.y;
        let w = rect.width;
        let h = rect.height;

        let tx1 = if draw_left { x } else { x + 1.0 };
        let tx2 = if draw_right { x + w - 1.0 } else { x + w - 2.0 };
        let bx1 = if draw_left { x } else { x + 1.0 };
        let bx2 = if draw_right { x + w - 1.0 } else { x + w - 2.0 };
        let ly1 = if draw_top { y } else { y + 1.0 };
        let ly2 = if draw_bottom {
            y + h - 1.0
        } else {
            y + h - 2.0
        };
        let ry1 = if draw_top { y } else { y + 1.0 };
        let ry2 = if draw_bottom {
            y + h - 1.0
        } else {
            y + h - 2.0
        };

        if draw_top {
            rasterizer.draw_line(Point::new(tx1, y), Point::new(tx2, y), tl_outer, 1.0);
            rasterizer.draw_line(
                Point::new(tx1 + 1.0, y + 1.0),
                Point::new(tx2 - 1.0, y + 1.0),
                tl_inner,
                1.0,
            );
        }
        if draw_left {
            rasterizer.draw_line(Point::new(x, ly1), Point::new(x, ly2), tl_outer, 1.0);
            rasterizer.draw_line(
                Point::new(x + 1.0, ly1 + 1.0),
                Point::new(x + 1.0, ly2 - 1.0),
                tl_inner,
                1.0,
            );
        }
        if draw_bottom {
            rasterizer.draw_line(
                Point::new(bx1, y + h - 1.0),
                Point::new(bx2, y + h - 1.0),
                br_outer,
                1.0,
            );
            rasterizer.draw_line(
                Point::new(bx1 + 1.0, y + h - 2.0),
                Point::new(bx2 - 1.0, y + h - 2.0),
                br_inner,
                1.0,
            );
        }
        if draw_right {
            rasterizer.draw_line(
                Point::new(x + w - 1.0, ry1),
                Point::new(x + w - 1.0, ry2),
                br_outer,
                1.0,
            );
            rasterizer.draw_line(
                Point::new(x + w - 2.0, ry1 + 1.0),
                Point::new(x + w - 2.0, ry2 - 1.0),
                br_inner,
                1.0,
            );
        }
    }
}

/// A one-pixel edge: `light` along the top and left, `dark` along the
/// bottom and right (raised; swapped, sunken). On whole pixels, so it stays
/// sharp wherever layout put the button.
fn thin_edge(rasterizer: &mut dyn TextRasterizer, rect: Rect, light: Color, dark: Color) {
    let (left, top) = (rect.x.round(), rect.y.round());
    let (right, bottom) = (rect.right().round(), rect.bottom().round());
    let (width, height) = (right - left, bottom - top);
    if width < 2.0 || height < 2.0 {
        return;
    }
    rasterizer.fill_rect(Rect::new(left, top, width, 1.0), light);
    rasterizer.fill_rect(Rect::new(left, top, 1.0, height), light);
    rasterizer.fill_rect(Rect::new(left, bottom - 1.0, width, 1.0), dark);
    rasterizer.fill_rect(Rect::new(right - 1.0, top, 1.0, height), dark);
}

impl Theme for Windows95Theme {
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
        20.0
    }

    fn font_size(&self) -> f32 {
        self.base().font_size
    }

    // Menus as Windows 95 drew them (Win32's classic menus, as ReactOS
    // does): the button face, a raised two-pixel edge, the highlight across
    // the whole item in the selection colour, disabled text engraved (white
    // one pixel down and right, the shadow over it), etched separators,
    // shortcuts left-aligned in a column after the widest title,
    // mnemonics always underlined.
    fn menu_background(&self) -> Color {
        self.background()
    }

    fn menu_disabled_text(&self) -> Color {
        self.palette().frame_shadow
    }

    fn menu_metrics(&self) -> crate::theme::MenuMetrics {
        crate::theme::MenuMetrics {
            padding: Size::new(2.0, 2.0),
            // Four pixels and the check mark's column (13) on the left; the
            // submenu arrow's on the right.
            item_padding: Size::new(17.0, 2.0),
            // The check goes in the left padding, always there.
            check_width: 0.0,
            shortcut_gap: 12.0,
            separator_height: 9.0,
            separator_inset: 1.0,
            shortcuts_left_aligned: true,
            mnemonics: crate::theme::MnemonicDisplay::Always,
            ..Default::default()
        }
    }

    /// The classic 7×7 check, centred in the column.
    fn draw_menu_check(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        checked: bool,
        color: Color,
    ) {
        const CHECK: [&str; 7] = [
            "......#", ".....##", "#...###", "##.###.", "#####..", ".###...", "..#....",
        ];
        if !checked {
            return;
        }
        let x = rect.x + ((rect.width - 7.0) * 0.5).round();
        let y = rect.y + ((rect.height - 7.0) * 0.5).round();
        for (row, line) in CHECK.iter().enumerate() {
            for (column, pixel) in line.bytes().enumerate() {
                if pixel == b'#' {
                    let dot = Rect::new(x + column as f32, y + row as f32, 1.0, 1.0);
                    rasterizer.fill_rect(dot, color);
                }
            }
        }
    }

    /// `EDGE_RAISED`: face and white on the top and left, black and shadow
    /// on the bottom and right.
    fn draw_menu_frame(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        let palette = self.palette();
        rasterizer.fill_rect(rect, self.menu_background());
        let inner = rect.inset_all(1.0);
        // FIXME: use colors from palette
        let edges = [
            (rect, self.background(), Color::BLACK),
            (inner, palette.frame_highlight, palette.frame_shadow),
        ];
        for (r, light, dark) in edges {
            rasterizer.fill_rect(Rect::new(r.x, r.y, r.width, 1.0), light);
            rasterizer.fill_rect(Rect::new(r.x, r.y, 1.0, r.height), light);
            rasterizer.fill_rect(Rect::new(r.x, r.bottom() - 1.0, r.width, 1.0), dark);
            rasterizer.fill_rect(Rect::new(r.right() - 1.0, r.y, 1.0, r.height), dark);
        }
    }

    fn draw_menu_item(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &crate::theme::MenuItemSpec<'_>,
    ) {
        use crate::theme::draw_menu_item_text as text;
        if spec.highlighted && spec.enabled {
            rasterizer.fill_rect(rect, self.menu_highlight());
            let color = self.menu_highlight_text();
            text(self, rasterizer, rect, spec, (color, color), Point::ZERO);
        } else if spec.enabled {
            let color = self.menu_text();
            text(self, rasterizer, rect, spec, (color, color), Point::ZERO);
        } else {
            let palette = self.palette();
            let (white, gray) = (palette.frame_highlight, palette.frame_shadow);
            let offset = Point::new(1.0, 1.0);
            text(self, rasterizer, rect, spec, (white, white), offset);
            text(self, rasterizer, rect, spec, (gray, gray), Point::ZERO);
        }
    }

    /// A combo box's list is a list box: the window colour (white), items
    /// close together and close to the left, no check column, shortcuts or
    /// mnemonics.
    fn list_background(&self) -> Color {
        self.surface()
    }

    fn list_metrics(&self) -> crate::theme::MenuMetrics {
        crate::theme::MenuMetrics {
            padding: Size::ZERO,
            item_padding: Size::new(3.0, 1.0),
            check_width: 0.0,
            shows_shortcuts: false,
            mnemonics: crate::theme::MnemonicDisplay::Never,
            ..Default::default()
        }
    }

    /// `WS_BORDER`: a one-pixel line in the window frame colour (black;
    /// white in the high contrast black scheme).
    fn draw_list_frame(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        let line = self.palette().text;
        rasterizer.fill_rect(rect, self.list_background());
        let (w, h) = (rect.width, rect.height);
        rasterizer.fill_rect(Rect::new(rect.x, rect.y, w, 1.0), line);
        rasterizer.fill_rect(Rect::new(rect.x, rect.y, 1.0, h), line);
        rasterizer.fill_rect(Rect::new(rect.x, rect.bottom() - 1.0, w, 1.0), line);
        rasterizer.fill_rect(Rect::new(rect.right() - 1.0, rect.y, 1.0, h), line);
    }

    /// `EDGE_ETCHED`: the shadow, and white under it.
    fn draw_menu_separator(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        let palette = self.palette();
        let inset = self.menu_metrics().separator_inset;
        let y = (rect.y + rect.height * 0.5).floor() - 1.0;
        let width = (rect.width - 2.0 * inset).max(0.0);
        let x = rect.x + inset;
        rasterizer.fill_rect(Rect::new(x, y, width, 1.0), palette.frame_shadow);
        rasterizer.fill_rect(Rect::new(x, y + 1.0, width, 1.0), palette.frame_highlight);
    }

    fn palette(&self) -> Palette {
        self.base.palette()
    }

    /// Etched, as its menu separators: a groove along the bottom.
    fn draw_toolbar(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        let palette = self.palette();
        let y = rect.bottom() - 2.0;
        rasterizer.fill_rect(Rect::new(rect.x, y, rect.width, 1.0), palette.frame_shadow);
        rasterizer.fill_rect(
            Rect::new(rect.x, y + 1.0, rect.width, 1.0),
            palette.frame_highlight,
        );
    }

    /// An etched groove down the middle.
    fn draw_toolbar_separator(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        let palette = self.palette();
        let x = (rect.x + rect.width * 0.5).floor() - 1.0;
        let inset = (rect.height * 0.15).round();
        let height = (rect.height - 2.0 * inset).max(0.0);
        rasterizer.fill_rect(
            Rect::new(x, rect.y + inset, 1.0, height),
            palette.frame_shadow,
        );
        rasterizer.fill_rect(
            Rect::new(x + 1.0, rect.y + inset, 1.0, height),
            palette.frame_highlight,
        );
    }

    fn progress_bar_height(&self) -> f32 {
        10.0
    }

    /// Classic password fields show asterisks.
    fn password_mask(&self) -> char {
        '*'
    }

    /// The classic trackbar thumb: narrow along the groove, tall across.
    fn slider_metrics(&self) -> SliderMetrics {
        SliderMetrics {
            handle_length: 11.0,
            handle_thickness: 21.0,
            groove_thickness: 4.0,
            thickness: 24.0,
            preferred_length: 100.0,
        }
    }

    /// Classic trackbar: a sunken groove and a raised rectangular thumb.
    fn draw_slider(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect, spec: &SliderSpec) {
        let p = self.palette();
        let metrics = self.slider_metrics();
        let groove = slider_groove_rect(rect, spec.orientation, metrics);
        let (left, top) = (groove.x, groove.y);
        let (right, bottom) = (groove.right() - 1.0, groove.bottom() - 1.0);
        rasterizer.fill_rect(groove, p.surface);
        rasterizer.draw_line(
            Point::new(left, top),
            Point::new(right, top),
            p.frame_shadow,
            1.0,
        );
        rasterizer.draw_line(
            Point::new(left, top),
            Point::new(left, bottom),
            p.frame_shadow,
            1.0,
        );
        rasterizer.draw_line(
            Point::new(left, bottom),
            Point::new(right, bottom),
            p.frame_highlight,
            1.0,
        );
        rasterizer.draw_line(
            Point::new(right, top),
            Point::new(right, bottom),
            p.frame_highlight,
            1.0,
        );

        let handle = slider_handle_rect(rect, spec.ratio, spec.orientation, metrics);
        let face = if spec.pressed && spec.enabled {
            p.surface_pressed
        } else {
            p.background
        };
        rasterizer.fill_rect(handle, face);
        self.draw_frame(
            rasterizer as &mut dyn Painter,
            handle,
            FrameKind::Normal,
            false,
        );

        // Focus: a dotted outline around the whole control, as classic
        // Windows did.
        if spec.focused {
            dotted_rect(rasterizer, rect.inset_all(1.0), p.text);
        }
    }

    /// An icon grid's item, as classic Explorer: a selected item is filled
    /// with the highlight and no outline; the keyboard cursor is a dotted
    /// rectangle inside the item, the highlight's colour when the item is
    /// selected. Nothing shows the pointer.
    fn draw_grid_item_background(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        state: crate::theme::GridItemState,
    ) {
        if state.selected {
            rasterizer.fill_rect(rect, self.accent());
        }
        if state.cursor && state.focused {
            let color = if state.selected {
                self.accent_text()
            } else {
                self.text()
            };
            dotted_rect(rasterizer as &mut dyn Painter, rect.inset_all(2.0), color);
        }
    }

    /// The rubber band of classic Explorer: a dotted rectangle.
    fn draw_rubber_band(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        dotted_rect(rasterizer as &mut dyn Painter, rect, self.text());
    }

    /// Classic progress bar: a sunken well filled with separate blocks.
    fn status_bar_metrics(&self) -> StatusBarMetrics {
        StatusBarMetrics {
            margin: 2.0,
            gap: 2.0,
            section_padding: 4.0,
            section_inset: 2.0,
            vertical_padding: 5.0,
        }
    }

    /// Each section in a sunken panel, like Windows 95.
    fn draw_status_bar(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &StatusBarSpec,
    ) {
        let p = self.palette();
        rasterizer.fill_rect(rect, p.background);
        for section in spec.sections {
            let r = section.rect;
            let (left, top, right, bottom) = (r.x, r.y, r.right() - 1.0, r.bottom() - 1.0);
            rasterizer.draw_line(
                Point::new(left, top),
                Point::new(right, top),
                p.frame_shadow,
                1.0,
            );
            rasterizer.draw_line(
                Point::new(left, top),
                Point::new(left, bottom),
                p.frame_shadow,
                1.0,
            );
            rasterizer.draw_line(
                Point::new(left, bottom),
                Point::new(right, bottom),
                p.frame_highlight,
                1.0,
            );
            rasterizer.draw_line(
                Point::new(right, top),
                Point::new(right, bottom),
                p.frame_highlight,
                1.0,
            );
        }
        draw_status_texts(self, rasterizer, spec);
    }

    fn draw_progress_bar(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &ProgressBarSpec,
    ) {
        const BLOCK: f32 = 8.0;
        const GAP: f32 = 2.0;
        let p = self.palette();
        rasterizer.fill_rect(rect, p.background);

        // Sunken: dark top/left edges, light bottom/right.
        let (left, top, right, bottom) = (rect.x, rect.y, rect.right() - 1.0, rect.bottom() - 1.0);
        rasterizer.draw_line(
            Point::new(left, top),
            Point::new(right, top),
            p.frame_shadow,
            1.0,
        );
        rasterizer.draw_line(
            Point::new(left, top),
            Point::new(left, bottom),
            p.frame_shadow,
            1.0,
        );
        rasterizer.draw_line(
            Point::new(left, bottom),
            Point::new(right, bottom),
            p.frame_highlight,
            1.0,
        );
        rasterizer.draw_line(
            Point::new(right, top),
            Point::new(right, bottom),
            p.frame_highlight,
            1.0,
        );

        let inner = rect.inset_all(2.0);
        let done = inner.width * spec.value.clamp(0.0, 1.0);
        let color = if spec.enabled { p.accent } else { p.text_muted };
        // Only whole blocks: a block shows once the value reaches its end.
        let mut x = inner.x;
        while x + BLOCK <= inner.x + done + 0.01 {
            rasterizer.fill_rect(Rect::new(x, inner.y, BLOCK, inner.height), color);
            x += BLOCK + GAP;
        }
    }

    fn radius(&self) -> f32 {
        self.base.radius()
    }

    fn popup_surface(&self) -> Color {
        // Classic popups were plain white.
        Color::hex(0xffffff)
    }

    // TODO: this should be in the palette... no?
    /// The classic tooltip: pale yellow, outlined in black.
    fn tooltip_background(&self) -> Color {
        Color::hex(0xffffe1)
    }

    // TODO: this should be in the palette... no?
    fn tooltip_text(&self) -> Color {
        Color::hex(0x000000)
    }

    // TODO: this should be in the palette... no?
    fn tooltip_border(&self) -> Color {
        Color::hex(0x000000)
    }

    fn tooltip_padding(&self) -> Size {
        Size::new(1.5, 0.5)
    }

    /// Inside the two lines (three for the default button); square.
    fn frame_inside(&self, rect: Rect, kind: FrameKind) -> (Rect, f32) {
        let lines = match kind {
            FrameKind::Normal => 2.0,
            FrameKind::Default => 3.0,
        };
        (rect.inset_all(lines), 0.0)
    }

    fn draw_frame(&self, painter: &mut dyn Painter, rect: Rect, kind: FrameKind, _focused: bool) {
        // Windows 95: raised border — top/left edges are light (highlight),
        // bottom/right edges are dark (shadow). Double frame for normal
        // buttons, triple frame for default buttons.
        let width = 1.0;
        let layers = match kind {
            FrameKind::Normal => 2,
            FrameKind::Default => 3,
        };
        for i in 0..layers {
            let inset = i as f32 * width;
            let r = rect.inset_all(inset);
            // FIXME: use colors from palette
            // Default buttons draw their outermost frame in black.
            let black = kind == FrameKind::Default && i == 0;
            let color = if black {
                Color::BLACK
            } else {
                self.palette().frame_highlight
            };
            painter.draw_line(
                Point::new(r.x, r.y),
                Point::new(r.right(), r.y),
                color,
                width,
            );
            painter.draw_line(
                Point::new(r.x, r.y),
                Point::new(r.x, r.bottom()),
                color,
                width,
            );
            painter.draw_line(
                Point::new(r.x, r.bottom()),
                Point::new(r.right(), r.bottom()),
                if black {
                    Color::BLACK
                } else {
                    self.palette().frame_shadow
                },
                width,
            );
            painter.draw_line(
                Point::new(r.right(), r.y),
                Point::new(r.right(), r.bottom()),
                if black {
                    Color::BLACK
                } else {
                    self.palette().frame_shadow
                },
                width,
            );
        }
    }

    /// Push buttons as the default, but where classic Windows differs:
    /// pressed, a black outline with a shadow one inside it and the text a
    /// pixel down and right; checked (a toggle), sunken over the dithered
    /// face; disabled, the text engraved. Flat (toolbar) buttons show only
    /// their text until hovered, then a thin raised edge; pressed or
    /// checked, a thin sunken one, checked over the dithered face
    /// (`TBSTYLE_FLAT`).
    fn draw_button(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect, spec: &ButtonSpec<'_>) {
        let p = self.palette();
        let pressed = spec.enabled && spec.pressed;
        let checked = spec.enabled && spec.checked;
        if spec.flat {
            if checked {
                self.fill_dithered(rasterizer, rect.inset_all(1.0));
            }
            if pressed || checked {
                thin_edge(rasterizer, rect, p.frame_shadow, p.frame_highlight);
            } else if spec.enabled && spec.hovered {
                thin_edge(rasterizer, rect, p.frame_highlight, p.frame_shadow);
            }
        } else if pressed {
            // FIXME: use colors from palette
            rasterizer.fill_rect(rect, self.surface());
            thin_edge(rasterizer, rect, Color::BLACK, Color::BLACK);
            let inner = rect.inset_all(1.0);
            thin_edge(rasterizer, inner, p.frame_shadow, p.frame_shadow);
        } else if checked {
            // EDGE_SUNKEN over the dithered face.
            self.fill_dithered(rasterizer, rect);
            thin_edge(rasterizer, rect, p.frame_shadow, p.frame_highlight);
            // FIXME: use colors from palette
            let inner = rect.inset_all(1.0);
            thin_edge(rasterizer, inner, Color::BLACK, self.background());
        } else if spec.enabled {
            crate::theme::draw_button(self, rasterizer, rect, spec);
            return;
        } else {
            rasterizer.fill_rect(rect, self.surface());
            let painter = rasterizer as &mut dyn Painter;
            self.draw_frame(painter, rect, FrameKind::Normal, false);
        }

        let label = crate::theme::button_label_rect(self, rect, spec);
        let x = label.x + ((label.width - spec.text_size.width) * 0.5).round();
        let y = rect.y + ((rect.height - spec.text_size.height) * 0.5).round();
        let (text, font) = (spec.text, &spec.font);
        let height = spec.text_size.height;
        let mut draw = |origin: Point, color: Color| {
            crate::theme::draw_text_with_mnemonic(
                rasterizer,
                text,
                origin,
                height,
                font,
                color,
                spec.mnemonic,
            );
        };
        if !spec.enabled {
            // Engraved: a white copy a pixel down and right, the grey over it.
            draw(Point::new(x + 1.0, y + 1.0), p.frame_highlight);
            draw(Point::new(x, y), p.text_muted);
        } else if pressed || checked {
            draw(Point::new(x + 1.0, y + 1.0), p.text_pressed);
        } else {
            draw(Point::new(x, y), p.text);
        }
        crate::theme::draw_button_icon(self, rasterizer, rect, spec);
        if spec.menu {
            // As the text: pushed in with it, engraved when disabled.
            let pushed = Rect::new(rect.x + 1.0, rect.y + 1.0, rect.width, rect.height);
            if !spec.enabled {
                self.draw_menu_indicator(rasterizer, pushed, p.frame_highlight);
                self.draw_menu_indicator(rasterizer, rect, p.text_muted);
            } else if pressed || checked {
                self.draw_menu_indicator(rasterizer, pushed, p.text_pressed);
            } else {
                self.draw_menu_indicator(rasterizer, rect, p.text);
            }
        }
    }

    /// The classic scroll bar: raised buttons with black arrows, a raised
    /// handle, and a track dotted in white and the face colour.
    /// Classic scroll bars are 16 pixels thick, with square buttons that
    /// size.
    fn scrollbar_thickness(&self) -> f32 {
        16.0
    }

    fn draw_scrollbar(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &ScrollBarSpec,
    ) {
        let p = self.palette();
        // The dithered track: one-pixel dots (the painter draws them at the
        // screen's scale, so a dense screen still shows dots, not flat grey).
        let dot = 1.0;
        rasterizer.fill_checkerboard(rect, rect.origin(), dot, p.frame_highlight, p.background);

        let buttons = [
            (spec.start_button, spec.pressed_start, true),
            (spec.end_button, spec.pressed_end, false),
        ];
        for (button, pressed, start) in buttons {
            if button.width <= 0.0 || button.height <= 0.0 {
                continue;
            }
            rasterizer.fill_rect(button, p.background);
            let arrow = if pressed {
                // Pressed: a flat shadow edge, the arrow pushed in a pixel.
                rasterizer.stroke_rect(button, p.frame_shadow, 1.0);
                button.translated(Point::new(1.0, 1.0))
            } else {
                let painter = rasterizer as &mut dyn Painter;
                self.draw_frame(painter, button, FrameKind::Normal, false);
                button
            };
            let painter = rasterizer as &mut dyn Painter;
            draw_scroll_arrow(painter, arrow, spec.orientation, start, 4, p.text_pressed);
        }

        if spec.thumb.width > 0.0 && spec.thumb.height > 0.0 {
            rasterizer.fill_rect(spec.thumb, p.background);
            let painter = rasterizer as &mut dyn Painter;
            self.draw_frame(painter, spec.thumb, FrameKind::Normal, false);
        }

        // Focus: a dotted rectangle inside the handle only, as classic
        // Windows did; no ring around the whole bar.
        if spec.focused && spec.thumb.width > 6.0 && spec.thumb.height > 6.0 {
            // A very light grey, so the dots barely mark the handle.
            let dots = p.background.lerp(p.frame_highlight, 0.6);
            dotted_rect(rasterizer, spec.thumb.inset_all(3.0), dots);
        }
    }

    fn draw_panel(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        // Classic panels have square corners.
        rasterizer.fill_rect(rect, self.surface());
    }

    /// Classic tabs: inactive tabs are inset so the selected one looks raised,
    /// and every tab carries a 3D bevel with the edge facing the content hidden
    /// on the selected tab.
    fn draw_tabs(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        tabs: &[TabSpec<'_>],
        selected: usize,
        hovered: Option<usize>,
        font: &FontSpec,
        orientation: TabOrientation,
    ) {
        let bold = FontSpec::new(font.size).bold(true);
        for (index, tab) in tabs.iter().enumerate() {
            let is_selected = index == selected;
            let is_hovered = hovered == Some(index);

            let mut rect = tab.rect;
            if !is_selected {
                match orientation {
                    TabOrientation::North => {
                        rect.y += 4.0;
                        rect.height -= 4.0;
                    }
                    TabOrientation::South => {
                        rect.height -= 4.0;
                    }
                    TabOrientation::West | TabOrientation::WestVertical => {
                        rect.x += 4.0;
                        rect.width -= 4.0;
                    }
                    TabOrientation::East | TabOrientation::EastVertical => {
                        rect.width -= 4.0;
                    }
                }
            }

            self.draw_tab_item(
                rasterizer,
                rect,
                tab,
                is_selected,
                is_hovered,
                font,
                &bold,
                orientation,
            );
            self.draw_tab_bevel(rasterizer, rect, is_selected, orientation);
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

        // The outer ring is sunken, the inner dot marks the selection.
        let outer_color = if checked {
            self.accent()
        } else {
            self.palette().frame_shadow
        };
        rasterizer.fill_ellipse(outer, outer_color);

        let inner_bg = if checked {
            match interaction {
                ButtonState::ClickedInside => self.accent_pressed(),
                ButtonState::Hovered => self.accent_hover(),
                _ => self.accent(),
            }
        } else {
            self.surface()
        };
        rasterizer.fill_ellipse(inner, inner_bg);

        // The label text to the right of the circle.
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

        // Windows 95 does not use a dotted focus frame.
        let _ = focused;
    }
}

/// Windows 95's focus frame: one-pixel dots with one-pixel gaps (not dashes).
fn dotted_rect(rasterizer: &mut dyn Painter, rect: Rect, color: Color) {
    crate::theme::draw_dashed_rect(rasterizer, rect, color, 1.0, 1.0, 1.0);
}
