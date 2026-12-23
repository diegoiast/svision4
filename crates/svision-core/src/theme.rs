// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com
// SPDX-License-Identifier: MIT

use crate::{
    Color, Duration, FontSpec, Image, ImageFilter, Insets, Point, Rect, Size, TAB_HEIGHT,
    TextOrientation,
};

use crate::button_state::ButtonState;
use crate::painter::Painter;
use crate::text::TextRasterizer;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Palette {
    pub background: Color,
    pub surface: Color,
    pub surface_hover: Color,
    pub surface_pressed: Color,
    pub border: Color,
    pub frame: Color,
    pub frame_highlight: Color,
    pub frame_shadow: Color,

    pub text: Color,
    pub text_muted: Color,
    pub text_pressed: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_pressed: Color,
    pub accent_text: Color,
    pub focus: Color,
    pub focused: Color,

    pub tab_background: Color,
    pub tab_selected_background: Color,
}

/// Visual constants shared by the built-in widgets.
///
/// Backends may use these or ignore them; widgets read the active theme through
/// their paint/measure contexts.
/// Style of a control frame drawn by [`Theme::draw_frame`].

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FrameKind {
    #[default]
    Normal,
    /// Default button: Windows 95 draws a triple frame.
    Default,
}

/// Scroll/control orientation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Orientation {
    #[default]
    Horizontal,
    Vertical,
}

/// Horizontal text alignment. `Start` and `End` follow the paragraph's
/// direction: start is the left for left-to-right text, the right for
/// right-to-left text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
    #[default]
    Start,
    End,
}

/// A push button, as drawn by [`Theme::draw_button`].
#[derive(Clone, Debug)]
pub struct ButtonSpec<'a> {
    /// The text, without the mnemonic marker.
    pub text: &'a str,
    /// Where under the text the mnemonic's underline goes, when shown:
    /// from its left, and how wide ([`draw_text_with_mnemonic`]).
    pub mnemonic: Option<(f32, f32)>,
    pub text_size: Size,
    pub font: FontSpec,
    pub enabled: bool,
    pub focused: bool,
    pub hovered: bool,
    pub pressed: bool,
    pub checked: bool,
    pub primary: bool,
    /// No background or frame until hovered, pressed or checked.
    pub flat: bool,
    /// The button opens a menu: an arrow at its end
    /// ([`Theme::draw_menu_indicator`]), the text centered beside it
    /// ([`button_label_rect`]).
    pub menu: bool,
    /// The button's icon, drawn before its text, centred with it
    /// ([`button_icon_rect`]).
    pub icon: Option<Icon<'a>>,
}

/// A single-line text input, as drawn by [`Theme::draw_input`].
#[derive(Clone, Debug)]
pub struct InputSpec<'a> {
    /// The text as shown: already masked for password fields.
    pub text: &'a str,
    pub placeholder: Option<&'a str>,
    pub font: FontSpec,
    pub text_size: Size,
    /// Cursor position from the start of the text.
    pub cursor_x: f32,
    /// How far the text is scrolled left (the cursor stays in view).
    pub scroll: f32,
    /// How far the text is moved right to sit at the right edge (right-to-left
    /// text in a field wider than it).
    pub align_offset: f32,
    /// The selection's visual spans (left, right), one per run of text
    /// that is drawn together; several for mixed-direction text.
    pub selection: Vec<(f32, f32)>,
    pub enabled: bool,
    pub focused: bool,
    /// Whether the caret is drawn now: false in the off phase of its blink.
    pub caret_visible: bool,
    /// The text cannot be edited.
    pub readonly: bool,
    /// The text fails validation (in notify mode): mark the field.
    pub invalid: bool,
    /// Buttons on the right side; the text is clipped before them.
    pub buttons: &'a [InputButton],
}

/// What a button on the side of an input does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InputButtonKind {
    /// Empties the field.
    Clear,
    /// Shows or hides a password.
    Reveal,
    /// Shows that caps lock is on; an indicator, not clickable.
    CapsLock,
}

/// One of a spin box's step buttons, as drawn by
/// [`Theme::draw_spin_button`].
#[derive(Clone, Copy, Debug)]
pub struct SpinButtonSpec {
    pub rect: Rect,
    /// The "+" button (steps up); otherwise the "−" one.
    pub up: bool,
    pub hovered: bool,
    pub pressed: bool,
    pub enabled: bool,
}

/// A button on the side of an input, as drawn by
/// [`Theme::draw_input_button`].
#[derive(Clone, Copy, Debug)]
pub struct InputButton {
    pub kind: InputButtonKind,
    pub rect: Rect,
    pub hovered: bool,
    pub pressed: bool,
    pub enabled: bool,
    /// For [`InputButtonKind::Reveal`]: the password is shown.
    pub revealed: bool,
    /// The input is read-only (its background differs).
    pub readonly: bool,
}

/// A text label, as drawn by [`Theme::draw_label`].
#[derive(Clone, Debug)]
pub struct LabelSpec<'a> {
    /// The text, without the mnemonic marker.
    pub text: &'a str,
    /// Where under the text the mnemonic's underline goes, when shown:
    /// from its left, and how wide.
    pub mnemonic: Option<(f32, f32)>,
    pub font: FontSpec,
    pub text_size: Size,
    pub color: Option<Color>,
    pub muted: bool,
    pub align: TextAlign,
}

/// A tooltip, as drawn by [`Theme::draw_tooltip`].
#[derive(Clone, Debug)]
pub struct TooltipSpec<'a> {
    /// The text; one line per `\n`.
    pub text: &'a str,
    pub font: FontSpec,
    /// The height of one line of text.
    pub line_height: f32,
}

/// The drop-down arrow of a closed combo box; see
/// [`Theme::combo_arrow_metrics`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComboArrowMetrics {
    /// The room reserved at the right end for the arrow, in pixels.
    pub width: f32,
    /// How far the arrow's centre is from the right edge.
    pub inset: f32,
    /// How far the arrow's arms reach from its centre, left and right.
    pub half_width: f32,
}

impl Default for ComboArrowMetrics {
    fn default() -> Self {
        Self {
            width: 10.0,
            inset: 8.0,
            half_width: 2.5,
        }
    }
}

/// How a menu bar lays out its titles; see [`Theme::menubar_metrics`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuBarMetrics {
    /// Around the titles, inside the bar: left and right, above and below.
    pub padding: Size,
    /// Around a title's text: left and right of it, and above and below.
    pub item_padding: Size,
    /// Between two titles, at each side of each.
    pub item_margin: Size,
    /// The radius of the highlight's corners.
    pub item_radius: f32,
}

impl Default for MenuBarMetrics {
    fn default() -> Self {
        Self {
            padding: Size::new(2.0, 2.0),
            item_padding: Size::new(8.0, 3.0),
            item_margin: Size::new(0.0, 0.0),
            item_radius: 0.0,
        }
    }
}

/// A menu bar's title, as drawn by [`Theme::draw_menubar_item`].
#[derive(Clone, Debug)]
pub struct MenuBarItemSpec<'a> {
    /// The title, without the mnemonic marker.
    pub label: &'a str,
    /// Where under the label the mnemonic's underline goes: from its left,
    /// and how wide; `None` where the mnemonics are not shown.
    pub mnemonic: Option<(f32, f32)>,
    /// Whether the title opens a menu with something to choose.
    pub enabled: bool,
    /// Under the pointer, or chosen by the keyboard.
    pub highlighted: bool,
    /// Its menu is open.
    pub open: bool,
    pub font: FontSpec,
    /// The height of one line of text.
    pub line_height: f32,
    /// Around the text ([`MenuBarMetrics::item_padding`]).
    pub item_padding: Size,
}

/// A menu item, as drawn by [`Theme::draw_menu_item`].
#[derive(Clone, Debug)]
pub struct MenuItemSpec<'a> {
    /// The title, without the mnemonic marker.
    pub label: &'a str,
    /// Where under the label the mnemonic's underline goes: from its
    /// left, and how wide.
    pub mnemonic: Option<(f32, f32)>,
    /// The first shortcut, as the platform writes it; `None` also when the
    /// theme hides shortcuts ([`MenuMetrics::shows_shortcuts`]).
    pub shortcut: Option<&'a str>,
    /// How wide the shortcut's text is, to right-align it.
    pub shortcut_width: f32,
    /// How wide the menu's widest shortcut is, to align shortcuts to the
    /// left of their column ([`MenuMetrics::shortcuts_left_aligned`]).
    pub shortcut_column: f32,
    pub enabled: bool,
    /// `None`: not checkable; else whether it is checked.
    pub checked: Option<bool>,
    /// The column left of the labels for check marks
    /// ([`MenuMetrics::check_width`]); 0 in a menu with nothing checkable.
    pub check_width: f32,
    /// Under the pointer, or chosen by the keyboard.
    pub highlighted: bool,
    pub font: FontSpec,
    /// The height of one line of text.
    pub line_height: f32,
    /// The height of one line of the shortcut's font
    /// ([`Theme::menu_shortcut_font`]).
    pub shortcut_line_height: f32,
    /// Around the text ([`MenuMetrics::item_padding`] of the menu's kind:
    /// [`Theme::menu_metrics`] or [`Theme::list_metrics`]).
    pub item_padding: Size,
    /// The item opens a submenu: no shortcut, an arrow at its end
    /// ([`Theme::draw_menu_submenu_arrow`]).
    pub submenu: bool,
    /// The layout direction: the label starts at the right in
    /// right-to-left, and so do the check mark and the shortcut's column.
    pub direction: crate::LayoutDirection,
    /// How wide the label is, to place it from the end in right-to-left.
    pub label_width: f32,
    /// The item's icon, if it has one ([`Theme::icon_size`]).
    pub icon: Option<Icon<'a>>,
    /// The column of icons left of the labels, in the menu: the icon's
    /// width and the gap, or 0 where no item has an icon.
    pub icon_column: f32,
}

/// Draws a check mark (✓) filling the square `rect`.
pub fn draw_check_mark(rasterizer: &mut dyn TextRasterizer, rect: Rect, color: Color) {
    let side = rect.width.min(rect.height);
    let width = (side * 0.14).max(1.5);
    let start = Point::new(rect.x + side * 0.15, rect.y + side * 0.52);
    let corner = Point::new(rect.x + side * 0.4, rect.y + side * 0.77);
    let end = Point::new(rect.x + side * 0.87, rect.y + side * 0.22);
    rasterizer.draw_line(start, corner, color, width);
    rasterizer.draw_line(corner, end, color, width);
}

/// How a menu is laid out and what it shows; see
/// [`Theme::menu_metrics`]. A theme changes what differs from the default:
///
/// ```
/// use svision_core::MenuMetrics;
///
/// let metrics = MenuMetrics {
///     item_radius: 4.0,
///     ..Default::default()
/// };
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuMetrics {
    /// Between a menu's outline and its items, on each side.
    pub padding: Size,
    /// Around an item's text: left and right of it, and above and below.
    pub item_padding: Size,
    /// Around an item, outside its highlight: at each side, and above and
    /// below.
    pub item_margin: Size,
    /// An item's least height, without its margin.
    pub item_min_height: f32,
    /// The radius of the highlight's corners.
    pub item_radius: f32,
    /// The column left of the labels for check marks, when an item is
    /// checkable ([`Action::checkable`](crate::Action::checkable)); 0 when
    /// `item_padding` holds them, as menus that always leave room do.
    pub check_width: f32,
    /// Between an item's title and its shortcut, at least.
    pub shortcut_gap: f32,
    /// A separator's height.
    pub separator_height: f32,
    /// How far a separator's line stays from the item's sides.
    pub separator_inset: f32,
    /// Whether items show their shortcuts.
    pub shows_shortcuts: bool,
    /// Whether shortcuts line up at the left of their column (Windows 95),
    /// or each at the right.
    pub shortcuts_left_aligned: bool,
    /// When the mnemonics are underlined; labels follow it too.
    pub mnemonics: MnemonicDisplay,
    /// The room at a submenu's row's end for its arrow, when a menu has
    /// submenus.
    pub submenu_arrow_width: f32,
}

impl Default for MenuMetrics {
    fn default() -> Self {
        Self {
            padding: Size::new(4.0, 4.0),
            item_padding: Size::new(24.0, 5.0),
            item_margin: Size::ZERO,
            item_min_height: 0.0,
            item_radius: 0.0,
            check_width: 22.0,
            shortcut_gap: 32.0,
            separator_height: 9.0,
            separator_inset: 12.0,
            shows_shortcuts: true,
            shortcuts_left_aligned: false,
            mnemonics: MnemonicDisplay::Always,
            submenu_arrow_width: 16.0,
        }
    }
}

/// How a toolbar lays out its items; see [`Theme::toolbar_metrics`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolBarMetrics {
    /// Around the items, inside the bar: left and right, above and below.
    pub padding: Size,
    /// Between items.
    pub spacing: f32,
    /// Around a tool button's text: left and right, above and below.
    pub button_padding: Size,
    /// A space's width more left and right of a tool button's text, as Qt's
    /// `QToolButton` adds before the style's margins.
    pub button_text_spaces: bool,
    /// A tool button's least height: 0 to fit its text and padding, or
    /// [`Button::DEFAULT_MIN_HEIGHT`](crate::Button::DEFAULT_MIN_HEIGHT),
    /// with the push button's padding above and below, for tool buttons as
    /// tall as push buttons.
    pub button_min_height: f32,
    /// A separator's width, its line in the middle.
    pub separator_width: f32,
}

impl Default for ToolBarMetrics {
    fn default() -> Self {
        Self {
            padding: Size::new(4.0, 3.0),
            spacing: 2.0,
            button_padding: Size::new(10.0, 5.0),
            button_text_spaces: false,
            button_min_height: 0.0,
            separator_width: 9.0,
        }
    }
}

/// Whether `color` is dark: a dark style's background.
pub(crate) fn is_dark(color: Color) -> bool {
    let luma = 0.299 * color.r as f32 + 0.587 * color.g as f32 + 0.114 * color.b as f32;
    luma < 128.0
}

/// When menus underline their items' mnemonics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MnemonicDisplay {
    /// Always (Windows 95, KDE).
    Always,
    /// While Alt is held (GNOME, Windows 2000 and later).
    WithAlt,
    /// Never: the platform has none (macOS, Material).
    Never,
}

/// The default push button ([`Theme::draw_button`]): filled, framed with
/// [`Theme::draw_frame`] (the accent for checked and primary ones); a flat
/// one is only tinted while hovered, pressed or checked.
pub fn draw_button<T: Theme + ?Sized>(
    theme: &T,
    rasterizer: &mut dyn TextRasterizer,
    rect: Rect,
    spec: &ButtonSpec<'_>,
) {
    let background = if !spec.enabled {
        theme.surface()
    } else if spec.checked {
        if spec.pressed {
            theme.accent_pressed()
        } else if spec.primary && spec.hovered {
            theme.accent()
        } else if spec.hovered {
            theme.accent_hover()
        } else {
            theme.accent()
        }
    } else if spec.primary && spec.pressed {
        theme.accent_pressed()
    } else if spec.pressed {
        theme.surface_pressed()
    } else if spec.primary && spec.hovered {
        theme.accent()
    } else if spec.hovered {
        theme.accent_hover()
    } else if spec.primary {
        theme.accent()
    } else {
        theme.surface()
    };

    if spec.flat {
        // Only interaction shows the button: hover and press tint it, a
        // checked toggle keeps its accent. No frame.
        let tint = if !spec.enabled {
            None
        } else if spec.checked {
            Some(background)
        } else if spec.pressed {
            Some(theme.surface_pressed())
        } else if spec.hovered {
            Some(theme.surface_hover())
        } else {
            None
        };
        if let Some(tint) = tint {
            rasterizer.fill_round_rect(rect, theme.button_radius(), tint);
        }
    } else {
        rasterizer.fill_round_rect(rect, theme.button_radius(), background);
        let frame_kind = if spec.primary {
            FrameKind::Default
        } else {
            FrameKind::Normal
        };
        theme.draw_frame(
            rasterizer as &mut dyn Painter,
            rect,
            frame_kind,
            spec.focused,
        );
    }

    let text_color = if !spec.enabled {
        theme.text_muted()
    } else if spec.pressed {
        theme.text_pressed()
    } else if spec.checked || spec.primary {
        theme.accent_text()
    } else {
        theme.text()
    };
    let label = button_label_rect(theme, rect, spec);
    let x = label.x + (label.width - spec.text_size.width) * 0.5;
    let y = rect.y + (rect.height - spec.text_size.height) * 0.5;
    draw_text_with_mnemonic(
        rasterizer,
        spec.text,
        Point::new(x, y),
        spec.text_size.height,
        &spec.font,
        text_color,
        spec.mnemonic,
    );
    draw_button_icon(theme, rasterizer, rect, spec);
    if spec.menu {
        theme.draw_menu_indicator(rasterizer, rect, text_color);
    }
}

/// An icon of a button or a menu item: its image, drawn square at `size`
/// logical pixels. The image is at the screen's resolution
/// ([`Ui::icon`](crate::Ui::icon)), so it is drawn at its own pixels.
#[derive(Clone, Copy, Debug)]
pub struct Icon<'a> {
    pub image: &'a Image,
    pub size: f32,
}

/// Where a button's text is centered: all of `rect`, but for the room
/// at its end that a menu's arrow takes ([`ButtonSpec::menu`],
/// [`Theme::menu_indicator_width`]).
pub fn button_label_rect<T: Theme + ?Sized>(theme: &T, rect: Rect, spec: &ButtonSpec<'_>) -> Rect {
    let area = button_text_area(theme, rect, spec);
    let Some(icon) = spec.icon else {
        return area;
    };
    // The text's rectangle, beside the icon: the two are centred together.
    let start = icon_group_start(theme, area, spec, icon);
    let text_x = start + icon.size + theme.icon_gap();
    Rect::new(text_x, rect.y, spec.text_size.width, rect.height)
}

/// Where a button's text may go: all of `rect`, but for a menu's arrow.
fn button_text_area<T: Theme + ?Sized>(theme: &T, rect: Rect, spec: &ButtonSpec<'_>) -> Rect {
    if !spec.menu {
        return rect;
    }
    let width = (rect.width - theme.menu_indicator_width()).max(0.0);
    Rect::new(rect.x, rect.y, width, rect.height)
}

/// Where the icon and the text start, from the left, so that both are
/// centred in `area`.
fn icon_group_start<T: Theme + ?Sized>(
    theme: &T,
    area: Rect,
    spec: &ButtonSpec<'_>,
    icon: Icon<'_>,
) -> f32 {
    let group = icon.size + theme.icon_gap() + spec.text_size.width;
    area.x + (area.width - group).max(0.0) * 0.5
}

/// Where a button's icon goes, when it has one: centred vertically, beside
/// its text ([`button_label_rect`]).
pub fn button_icon_rect<T: Theme + ?Sized>(
    theme: &T,
    rect: Rect,
    spec: &ButtonSpec<'_>,
) -> Option<Rect> {
    let icon = spec.icon?;
    let area = button_text_area(theme, rect, spec);
    let start = icon_group_start(theme, area, spec, icon);
    let (width, height) = (icon.size, icon.size);
    Some(Rect::new(
        start,
        rect.y + (rect.height - height) * 0.5,
        width,
        height,
    ))
}

/// Draws a button's icon, if it has one ([`button_icon_rect`]).
pub fn draw_button_icon<T: Theme + ?Sized>(
    theme: &T,
    rasterizer: &mut dyn TextRasterizer,
    rect: Rect,
    spec: &ButtonSpec<'_>,
) {
    if let (Some(icon), Some(dest)) = (spec.icon, button_icon_rect(theme, rect, spec)) {
        rasterizer.draw_image(icon.image, dest, ImageFilter::Pixelated);
    }
}

/// Draws `text` at `origin` in `color`, and a line under its mnemonic,
/// if shown: `mnemonic` is where the letter is from the text's left, and
/// how wide; `height` the text's. For the labels of buttons, check boxes
/// and radio buttons ([`ButtonSpec::mnemonic`]).

/// The space between the text of a line input or combo box and its edges:
/// the same as a push button's, so the fields look as substantial.

/// The top of a line of `font` whose capitals are centred on `centre_y`.
///
/// A line's box is taller than its capitals: it has room below the baseline
/// for descenders, so centring the box puts the capitals low. Capitals are
/// about 70% of the font size tall, so their centre is 35% above the
/// baseline.
pub fn cap_centred_top(rasterizer: &dyn TextRasterizer, centre_y: f32, font: &FontSpec) -> f32 {
    let baseline = centre_y + font.size * 0.35;
    baseline - rasterizer.ascent(font)
}

/// Draws `text` at `origin` (its line's top), underlining the mnemonic at
/// `mnemonic` (its offset and width). The underline sits just under the
/// baseline; `height` (the line's height) is not used for that.
pub fn draw_text_with_mnemonic(
    rasterizer: &mut dyn TextRasterizer,
    text: &str,
    origin: Point,
    height: f32,
    font: &FontSpec,
    color: Color,
    mnemonic: Option<(f32, f32)>,
) {
    let _ = height;
    rasterizer.draw_text(text, origin, font, color);
    if let Some((offset, width)) = mnemonic {
        let baseline = origin.y + rasterizer.ascent(font);
        let underline_y = (baseline + 2.0).round();
        rasterizer.fill_rect(Rect::new(origin.x + offset, underline_y, width, 1.0), color);
    }
}

/// Draws a menu item's title and shortcut in `rect` with `color` and
/// `shortcut_color`, moved by `offset`; for themes drawing their own item
/// around it ([`Theme::draw_menu_item`]).
pub fn draw_menu_item_text<T: Theme + ?Sized>(
    theme: &T,
    rasterizer: &mut dyn TextRasterizer,
    rect: Rect,
    spec: &MenuItemSpec<'_>,
    colors: (Color, Color),
    offset: Point,
) {
    let (color, shortcut_color) = colors;
    let metrics = theme.menu_metrics();
    let padding = spec.item_padding;
    let rtl = spec.direction.is_rtl();
    let text_y = rect.y + ((rect.height - spec.line_height) * 0.5).round() + offset.y;
    // The check column is at the start edge: its padding and the check.
    let column_width = padding.width + spec.check_width;
    if let Some(checked) = spec.checked {
        let x = if rtl {
            rect.right() - column_width
        } else {
            rect.x
        };
        let column = Rect::new(x + offset.x, rect.y + offset.y, column_width, rect.height);
        theme.draw_menu_check(rasterizer, column, checked, color);
    }
    // The icon sits at the start edge, with half the item's padding; after
    // the check column, when the menu has checks.
    if let Some(icon) = spec.icon {
        let width = icon.size;
        let inset = if spec.check_width > 0.0 {
            column_width
        } else {
            padding.width * 0.5
        };
        let x = if rtl {
            rect.right() - inset - width
        } else {
            rect.x + inset
        };
        let y = rect.y + (rect.height - icon.size) * 0.5;
        rasterizer.draw_image(
            icon.image,
            Rect::new(x + offset.x, y + offset.y, width, icon.size),
            ImageFilter::Pixelated,
        );
    }
    let column_width = column_width + spec.icon_column;
    let left = if rtl {
        rect.right() - column_width - spec.label_width + offset.x
    } else {
        rect.x + column_width + offset.x
    };
    let origin = Point::new(left, text_y);
    rasterizer.draw_text(spec.label, origin, &spec.font, color);
    if let Some((x, width)) = spec.mnemonic {
        let underline_y = (text_y + spec.line_height - 2.0).round();
        rasterizer.fill_rect(Rect::new(origin.x + x, underline_y, width, 1.0), color);
    }
    if let Some(shortcut) = spec.shortcut {
        let y = rect.y + ((rect.height - spec.shortcut_line_height) * 0.5).round() + offset.y;
        let font = theme.menu_shortcut_font();
        let x = match (rtl, metrics.shortcuts_left_aligned) {
            // The end edge is the left one in right-to-left.
            (true, true) => rect.x + padding.width + (spec.shortcut_column - spec.shortcut_width),
            (true, false) => rect.x + padding.width,
            (false, true) => rect.right() - padding.width - spec.shortcut_column,
            (false, false) => rect.right() - padding.width - spec.shortcut_width,
        };
        rasterizer.draw_text(shortcut, Point::new(x + offset.x, y), &font, shortcut_color);
    }
}

/// A table cell, as drawn by [`Theme::draw_table_row`] and
/// [`Theme::draw_table_header`]: its column's place and width in the table's
/// content, and its text.
#[derive(Clone, Debug)]
pub struct TableCellSpec<'a> {
    pub x: f32,
    pub width: f32,
    pub text: &'a str,
    /// The cell's icon, drawn before its text, if it has one.
    pub icon: Option<Icon<'a>>,
}

/// A table row, as drawn by [`Theme::draw_table_row`].
#[derive(Clone, Debug)]
pub struct TableRowSpec<'a> {
    pub index: usize,
    pub selected: bool,
    pub alternating: bool,
    pub font: FontSpec,
    pub cells: &'a [TableCellSpec<'a>],
}

/// A table's header, as drawn by [`Theme::draw_table_header`]; `sort` is the
/// sorted column's index and its order.
#[derive(Clone, Debug)]
pub struct TableHeaderSpec<'a> {
    pub font: FontSpec,
    pub cells: &'a [TableCellSpec<'a>],
    pub sort: Option<(usize, crate::table_model::SortOrder)>,
}

/// A list view row, as drawn by [`Theme::draw_list_item`].
#[derive(Clone, Debug)]
pub struct ListItemSpec<'a> {
    pub text: &'a str,
    pub index: usize,
    pub selected: bool,
    pub hovered: bool,
    pub alternating: bool,
    pub font: FontSpec,
}

/// `outer` less `hole`: up to four rectangles, the bands above, below,
/// left and right of it.
fn rect_minus(outer: Rect, hole: Rect) -> Vec<Rect> {
    let Some(hole) = outer.intersect(hole) else {
        return vec![outer];
    };
    [
        Rect::new(outer.x, outer.y, outer.width, hole.y - outer.y),
        Rect::new(
            outer.x,
            hole.bottom(),
            outer.width,
            outer.bottom() - hole.bottom(),
        ),
        Rect::new(outer.x, hole.y, hole.x - outer.x, hole.height),
        Rect::new(
            hole.right(),
            hole.y,
            outer.right() - hole.right(),
            hole.height,
        ),
    ]
    .into_iter()
    .filter(|band| !band.size().is_empty())
    .collect()
}

/// An image view, as drawn by [`Theme::draw_image_view`]. The widget draws
/// the image itself, over this.
#[derive(Clone, Copy, Debug)]
pub struct ImageViewSpec {
    /// Where content shows: inside the frame, less the scroll bars.
    pub viewport: Rect,
    /// Where the image will be drawn (empty when there is none); it may
    /// reach outside the viewport.
    pub image: Rect,
    /// Fill the viewport with a checkerboard, which also shows through
    /// transparent parts of the image.
    pub checkerboard: bool,
    /// The image has no transparent pixels: what it covers needs no
    /// checkerboard.
    pub image_opaque: bool,
}

/// A combo box, as drawn by [`Theme::draw_combobox_header`]: its current
/// item, or its placeholder. Its list is a popup menu
/// ([`Theme::draw_menu_item`]).
#[derive(Clone, Debug)]
pub struct ComboBoxHeaderSpec<'a> {
    /// The current item, or the placeholder without one.
    pub text: &'a str,
    /// An item is selected: `text` is not the placeholder.
    pub has_selection: bool,
    pub font: FontSpec,
    pub focused: bool,
    /// Its list shows.
    pub open: bool,
}

/// A scroll bar, as drawn by [`Theme::draw_scrollbar`].
#[derive(Clone, Copy, Debug)]
pub struct ScrollBarSpec {
    pub orientation: Orientation,
    pub track: Rect,
    pub thumb: Rect,
    pub start_button: Rect,
    pub end_button: Rect,
    pub hovered_start: bool,
    pub hovered_end: bool,
    pub hovered_thumb: bool,
    pub pressed_start: bool,
    pub pressed_end: bool,
    pub dragging_thumb: bool,
    pub focused: bool,
}

/// Where a tab strip is placed relative to content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabOrientation {
    #[default]
    North,
    South,
    /// Left side, vertical rotated text.
    West,
    /// Right side, vertical rotated text.
    East,
    /// Left side, horizontal text.
    WestVertical,
    /// Right side, horizontal text.
    EastVertical,
}

impl TabOrientation {
    pub fn is_vertical(self) -> bool {
        matches!(
            self,
            Self::West | Self::East | Self::WestVertical | Self::EastVertical
        )
    }

    /// Whether labels are rotated (vertical text) for this orientation.
    pub fn is_rotated(self) -> bool {
        matches!(self, Self::West | Self::East)
    }
}

/// A tab of a tab strip, as drawn by [`Theme::draw_tabs`].
#[derive(Clone, Copy, Debug)]
pub struct TabSpec<'a> {
    /// The label of the tab.
    pub title: &'a str,
    /// The measured size of the label.
    pub size: Size,
    /// The rectangle the tab occupies in the strip.
    pub rect: Rect,
    /// The tab's own background color, replacing the theme's.
    pub background: Option<Color>,
    /// The tab's close button, if it has one.
    pub close: Option<TabClose>,
}

/// A tree view's sizes, from [`Theme::tree_metrics`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeMetrics {
    /// The rows a tree is given when it is not given a height.
    pub default_rows: f32,
    /// From the left edge of the tree to the first level's expander.
    pub inset: f32,
    /// How far each level is indented; an expander fills the first part of
    /// its level, and the text follows it.
    pub indent: f32,
    /// The size of an expander's chevron.
    pub expander_size: f32,
    /// The narrowest a tree gets.
    pub min_width: f32,
    /// How far a notch of the wheel scrolls.
    pub wheel_step: f32,
    /// The width of the connecting lines and of the frame.
    pub line_width: f32,
    /// The width of the chevron's strokes.
    pub chevron_width: f32,
    /// From a level's connector stub to the icon or text.
    pub text_gap: f32,
    /// The side of a row's icon.
    pub icon_size: f32,
    /// From a row's icon to its text.
    pub icon_gap: f32,
}

impl Default for TreeMetrics {
    fn default() -> Self {
        Self {
            default_rows: 4.0,
            inset: 4.0,
            indent: 16.0,
            expander_size: 8.0,
            min_width: 160.0,
            wheel_step: 24.0,
            line_width: 1.0,
            chevron_width: 1.5,
            text_gap: 4.0,
            icon_size: 16.0,
            icon_gap: 4.0,
        }
    }
}

/// One row of a tree view, from [`Theme::draw_tree_row`].
#[derive(Clone, Debug)]
pub struct TreeRowSpec<'a> {
    pub text: &'a str,
    pub index: usize,
    /// How many levels the row is below the top.
    pub depth: usize,
    /// `None` for a leaf; for a branch, whether it is open.
    pub expander: Option<bool>,
    /// For each level above this row, whether a line runs down it through
    /// this row (the level's node has a later sibling).
    pub guides: &'a [bool],
    /// Whether this row's own level has a later sibling below it.
    pub sibling_below: bool,
    /// The row's icon, if its node has one (loaded by the view at its
    /// [`TreeMetrics::icon_size`]).
    pub icon: Option<Icon<'a>>,
    pub selected: bool,
    pub alternating: bool,
    pub font: FontSpec,
}

/// A table's sizes, from [`Theme::table_metrics`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableMetrics {
    /// The rows a table is given when it is not given a height.
    pub default_rows: f32,
    /// A cell's text, from its left edge.
    pub cell_inset: f32,
    /// A sort arrow, from a cell's right edge.
    pub arrow_inset: f32,
    /// The room a header keeps for its sort arrow, beside its title.
    pub arrow_room: f32,
    /// The narrowest a fitted column gets.
    pub min_column_width: f32,
    /// The narrowest a table gets.
    pub min_width: f32,
    /// How far a notch of the wheel scrolls.
    pub wheel_step: f32,
    /// How many rows are read to fit a column's width: the first ones, so a
    /// large model is not read whole.
    pub fit_sample_rows: usize,
    /// How close the pointer must be to a header divider to drag it.
    pub divider_grip: f32,
    /// Two presses on a header divider this close together fit its column.
    pub double_click: Duration,
    /// The side of a cell's icon.
    pub icon_size: f32,
    /// The room between a cell's icon and its text.
    pub icon_gap: f32,
}

impl Default for TableMetrics {
    fn default() -> Self {
        Self {
            default_rows: 4.0,
            cell_inset: 8.0,
            arrow_inset: 14.0,
            arrow_room: 24.0,
            min_column_width: 40.0,
            min_width: 160.0,
            wheel_step: 24.0,
            fit_sample_rows: 200,
            divider_grip: 4.0,
            double_click: Duration::from_millis(500),
            icon_size: 16.0,
            icon_gap: 4.0,
        }
    }
}

/// Sizes of a slider, from [`Theme::slider_metrics`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderMetrics {
    /// Size of the handle along the groove.
    pub handle_length: f32,
    /// Size of the handle across the groove.
    pub handle_thickness: f32,
    /// Thickness of the groove.
    pub groove_thickness: f32,
    /// Size of the whole slider across the groove (at least the handle's).
    pub thickness: f32,
    /// Length the slider asks for along the groove.
    pub preferred_length: f32,
}

impl SliderMetrics {
    /// Metrics for a square handle of `handle` and a groove of `groove`,
    /// with 2px around the handle and the default preferred length.
    pub const fn square(handle: f32, groove: f32) -> Self {
        Self {
            handle_length: handle,
            handle_thickness: handle,
            groove_thickness: groove,
            thickness: handle + 4.0,
            preferred_length: 100.0,
        }
    }
}

impl Default for SliderMetrics {
    fn default() -> Self {
        Self::square(16.0, 4.0)
    }
}

/// A slider, as drawn by [`Theme::draw_slider`].
#[derive(Clone, Copy, Debug)]
pub struct SliderSpec {
    /// Where the value sits in the range, from 0.0 to 1.0.
    pub ratio: f32,
    pub orientation: Orientation,
    pub enabled: bool,
    pub focused: bool,
    pub hovered: bool,
    pub pressed: bool,
}

/// Where a slider's handle sits in `rect` for a value at `ratio` (0.0 to
/// 1.0) of its range. Vertical sliders grow upwards. Shared by the slider,
/// to map clicks to values, and the themes, to draw it.
pub fn slider_handle_rect(
    rect: Rect,
    ratio: f32,
    orientation: Orientation,
    metrics: SliderMetrics,
) -> Rect {
    let ratio = ratio.clamp(0.0, 1.0);
    let (along, across) = (metrics.handle_length, metrics.handle_thickness);
    match orientation {
        Orientation::Horizontal => {
            let travel = (rect.width - along).max(0.0);
            Rect::new(
                rect.x + travel * ratio,
                rect.y + (rect.height - across) / 2.0,
                along,
                across,
            )
        }
        Orientation::Vertical => {
            let travel = (rect.height - along).max(0.0);
            Rect::new(
                rect.x + (rect.width - across) / 2.0,
                rect.y + travel * (1.0 - ratio),
                across,
                along,
            )
        }
    }
}

/// A slider's groove: centred across `rect`, along its whole length.
pub fn slider_groove_rect(rect: Rect, orientation: Orientation, metrics: SliderMetrics) -> Rect {
    let thickness = metrics.groove_thickness;
    match orientation {
        Orientation::Horizontal => Rect::new(
            rect.x,
            rect.y + (rect.height - thickness) / 2.0,
            rect.width,
            thickness,
        ),
        Orientation::Vertical => Rect::new(
            rect.x + (rect.width - thickness) / 2.0,
            rect.y,
            thickness,
            rect.height,
        ),
    }
}

/// How a status bar lays out its sections; see
/// [`Theme::status_bar_metrics`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatusBarMetrics {
    /// Before the first section.
    pub margin: f32,
    /// Between sections.
    pub gap: f32,
    /// Inside a section, left and right of its text.
    pub section_padding: f32,
    /// Above and below a section, inside the bar.
    pub section_inset: f32,
    /// Above and below the text: the bar's height is a line plus twice this.
    pub vertical_padding: f32,
}

/// One section of a status bar, laid out.
#[derive(Clone, Copy, Debug)]
pub struct StatusSectionSpec<'a> {
    /// The text as shown now (an effect may show part of it).
    pub text: &'a str,
    pub text_size: Size,
    /// Where the section is: sized for its whole text.
    pub rect: Rect,
}

/// A status bar, as drawn by [`Theme::draw_status_bar`].
#[derive(Clone, Debug)]
pub struct StatusBarSpec<'a> {
    /// The visible sections, left to right.
    pub sections: &'a [StatusSectionSpec<'a>],
    pub font: FontSpec,
    pub enabled: bool,
    pub window_active: bool,
}

/// A progress bar, as drawn by [`Theme::draw_progress_bar`].
#[derive(Clone, Copy, Debug)]
pub struct ProgressBarSpec {
    /// How far along, in `0.0..=1.0`.
    pub value: f32,
    pub enabled: bool,
}

/// The close button of a tab, as drawn by [`Theme::draw_tab_close`].
#[derive(Clone, Copy, Debug)]
pub struct TabClose {
    /// Where the button is, in the same coordinates as the tab.
    pub rect: Rect,
    /// Whether the pointer is over it.
    pub hovered: bool,
    /// Whether it is held down with the pointer over it: the tab closes
    /// when it is released there.
    pub pressed: bool,
}

/// Visual state of a checkbox.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckState {
    #[default]
    Unchecked,
    Checked,
    PartiallyChecked,
}

impl CheckState {
    pub fn is_checked(self) -> bool {
        matches!(self, Self::Checked | Self::PartiallyChecked)
    }
}

/// A check box, as drawn by [`Theme::draw_checkbox`].
#[derive(Clone, Copy, Debug)]
pub struct CheckboxSpec<'a> {
    /// The label drawn next to the box, without the mnemonic marker.
    pub label: &'a str,
    /// Where under the label the mnemonic's underline goes, when shown:
    /// from its left, and how wide ([`draw_text_with_mnemonic`]).
    pub mnemonic: Option<(f32, f32)>,
    /// The measured size of the label.
    pub label_size: Size,
    /// The check state.
    pub state: CheckState,
    /// Whether the control accepts input.
    pub enabled: bool,
    /// The current pointer interaction state.
    pub interaction: ButtonState,
    /// Whether the control has keyboard focus.
    pub focused: bool,
}

/// A radio button, as drawn by [`Theme::draw_radio_button`].
#[derive(Clone, Copy, Debug)]
pub struct RadioButtonSpec<'a> {
    /// The label drawn next to the mark, without the mnemonic marker.
    pub label: &'a str,
    /// Where under the label the mnemonic's underline goes, when shown:
    /// from its left, and how wide ([`draw_text_with_mnemonic`]).
    pub mnemonic: Option<(f32, f32)>,
    /// The measured size of the label.
    pub label_size: Size,
    /// Whether the button is selected.
    pub checked: bool,
    /// Whether the control accepts input.
    pub enabled: bool,
    /// The current pointer interaction state.
    pub interaction: ButtonState,
    /// Whether the control has keyboard focus.
    pub focused: bool,
}

/// Shared theme infrastructure used by concrete themes.
///
/// It holds the common state (palette + base metrics) that every concrete
/// theme needs, while the
/// [`Theme`] trait remains the abstract interface used by widgets.
///
/// Concrete themes embed a `BaseTheme` and delegate common accessors to it,
/// overriding only the drawing/metric behavior that differs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BaseTheme {
    pub palette: Palette,
    pub radius: f32,
    /// The size of the theme's text, in pixels: [`Theme::font_size`].
    pub font_size: f32,
}

impl BaseTheme {
    /// Creates a base theme with the given palette and corner radius.
    pub const fn new(palette: Palette, radius: f32) -> Self {
        Self {
            palette,
            radius,
            font_size: 16.0,
        }
    }

    /// The same theme with its text at `size` pixels.
    pub const fn with_font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    /// The colours of this theme.
    pub const fn palette(&self) -> Palette {
        self.palette
    }

    /// The corner radius used by controls.
    pub const fn radius(&self) -> f32 {
        self.radius
    }
}

/// An icon grid's item, as its theme draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridItemState {
    /// The item is selected.
    pub selected: bool,
    /// The pointer is on the item.
    pub hovered: bool,
    /// The item is the keyboard cursor.
    pub cursor: bool,
    /// The grid has the keyboard focus (and its window is active).
    pub focused: bool,
}

/// The look of the user interface.
///
/// This is the base of the theme hierarchy. It declares how each control is
/// drawn; the concrete implementations live in the [`themes`](crate::themes)
/// module and are responsible for everything that differs between operating
/// systems — the shape of a check mark, whether a frame is raised or flat, and
/// so on.
///
/// Colours and metrics have a sensible default derived from the palette, so an
/// implementation only has to provide the parts that are actually special.
pub trait Theme {
    /// The colours of this theme.
    fn palette(&self) -> Palette;

    /// The corner radius used by the controls of this theme.
    ///
    /// A radius of `0` means square corners.
    fn radius(&self) -> f32;

    /// Draws the frame (border) of a control.
    fn draw_frame(&self, painter: &mut dyn Painter, rect: Rect, kind: FrameKind, focused: bool);

    /// The inside of the frame [`draw_frame`](Self::draw_frame) draws
    /// around `rect`, and the radius of its corners: what a widget clips
    /// the items it draws inside its frame to (a list's rows, an image
    /// view's image), so they do not paint over the frame or its rounded
    /// corners. Inside a one-pixel line by default.
    fn frame_inside(&self, rect: Rect, kind: FrameKind) -> (Rect, f32) {
        let _ = kind;
        let width = self.frame_width();
        (rect.inset_all(width), (self.radius() - width).max(0.0))
    }

    /// The width of the outlines of controls, in pixels: their frames,
    /// checkboxes and menus.
    fn frame_width(&self) -> f32 {
        0.5
    }

    /// The room the arrow of a button opening a menu takes at its end,
    /// beside the text ([`ButtonSpec::menu`]); the button is that much
    /// wider.
    fn menu_indicator_width(&self) -> f32 {
        9.0
    }

    /// Draws the arrow of a button opening a menu, at the end of `rect`
    /// (the button's), in `color` (the text's): a chevron pointing down.
    fn draw_menu_indicator(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect, color: Color) {
        let room = self.menu_indicator_width();
        let center = Point::new(rect.right() - room * 0.5 - 2.0, rect.center().y);
        let arm = 4.0;
        let tip = Point::new(center.x, center.y + arm * 0.5);
        for side in [-1.0, 1.0] {
            let end = Point::new(center.x + side * arm, center.y - arm * 0.5);
            rasterizer.draw_line(end, tip, color, 1.5);
        }
    }

    /// Draws a panel: the background of a content area.
    fn draw_panel(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect);

    /// Draws a check box with an optional label to its right.
    /// The corner radius of a checkbox's box, in pixels.
    fn checkbox_radius(&self) -> f32 {
        1.5
    }

    /// The largest a checkbox's box is drawn, in pixels: its widget reserves
    /// this much for it.
    fn checkbox_side(&self) -> f32 {
        18.0
    }

    /// The smallest a checkbox's box is drawn, in pixels.
    fn checkbox_min_side(&self) -> f32 {
        18.0
    }

    /// The space between a checkbox's box and its label, in pixels.
    fn checkbox_gap(&self) -> f32 {
        4.0
    }

    /// The space between the text of a line input or combo box and its left
    /// edge, in pixels: close to the edge, as a list's items are.
    fn field_text_inset(&self) -> f32 {
        6.0
    }

    /// The fill of a checked checkbox, if it has one: its mark is then drawn
    /// in [`Theme::accent_text`]. None (the default) for a plain box.
    fn checkbox_checked_fill(&self) -> Option<Color> {
        None
    }

    /// The corner radius of a push button, in pixels: [`radius`](Self::radius)
    /// by default.
    fn button_radius(&self) -> f32 {
        self.radius()
    }

    /// The space around a push button's text. A line input and a combo box
    /// keep their text this far in too, so they match.
    fn button_padding(&self) -> Insets {
        crate::Button::DEFAULT_PADDING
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
        let partial = matches!(state, CheckState::PartiallyChecked);
        let hovered = matches!(
            interaction,
            ButtonState::Hovered | ButtonState::ClickedInside
        );
        let pressed = matches!(interaction, ButtonState::ClickedInside);

        // Shared checkbox layout used by all themes.
        let side = rect
            .height
            .min(self.checkbox_side())
            .max(self.checkbox_min_side());
        let box_y = rect.y + (rect.height - side) / 2.0;
        let box_rect = Rect::new(rect.x, box_y, side, side);

        let border = if focused { self.focus() } else { self.border() };
        let checked = matches!(state, CheckState::Checked);
        let checked_fill = if checked && enabled {
            self.checkbox_checked_fill()
        } else {
            None
        };
        let mut bg = self.surface();
        if enabled {
            if pressed {
                bg = self.surface_pressed();
            } else if hovered {
                bg = self.surface_hover();
            }
        }
        if let Some(fill) = checked_fill {
            bg = if pressed {
                self.accent_pressed()
            } else if hovered {
                self.accent_hover()
            } else {
                fill
            };
        }
        // The outline is centred on the inside's edge, so the fill stops at its
        // middle: none of it shows outside the outline.
        let width = self.frame_width();
        let outline = box_rect.inset_all(width / 2.0);
        let radius = (self.checkbox_radius() - width / 2.0).max(0.0);
        rasterizer.fill_round_rect(outline, radius, bg);
        rasterizer.stroke_round_rect(outline, radius, border, width);

        if checked {
            // The mark, as fractions of the box, shrunk towards its middle.
            const MARK_SCALE: f32 = 0.75;
            let at = |fx: f32, fy: f32| {
                Point::new(
                    box_rect.x + side * (0.5 + (fx - 0.5) * MARK_SCALE),
                    box_rect.y + side * (0.5 + (fy - 0.5) * MARK_SCALE),
                )
            };
            let lw = (1.5_f32).max(side * 0.14);
            let mark_color = if checked_fill.is_some() {
                self.accent_text()
            } else if enabled {
                self.text()
            } else {
                self.text_muted()
            };
            rasterizer.draw_line(at(0.22, 0.5), at(0.40, 0.70), mark_color, lw);
            rasterizer.draw_line(at(0.40, 0.70), at(0.77, 0.25), mark_color, lw);
        } else if partial {
            let gap = side * 0.25;
            let inner = Rect::new(
                box_rect.x + gap,
                box_rect.y + gap,
                (side - gap * 2.0).max(0.0),
                (side - gap * 2.0).max(0.0),
            );
            rasterizer.fill_rect(inner, self.text_muted());
        }

        if !label.is_empty() {
            let font = FontSpec::new(self.font_size());
            let text_x = rect.x + side + self.checkbox_gap();
            let text_y = cap_centred_top(rasterizer, rect.y + rect.height / 2.0, &font);
            let color = if enabled {
                self.text()
            } else {
                self.text_muted()
            };
            draw_text_with_mnemonic(
                rasterizer,
                label,
                Point::new(text_x, text_y),
                label_size.height,
                &font,
                color,
                mnemonic,
            );
        }
    }

    /// Draws a radio button with an optional label to its right.
    fn draw_radio_button(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &RadioButtonSpec<'_>,
    );

    /// Horizontal padding inside a tab header.
    fn tab_padding_h(&self) -> f32 {
        16.0
    }

    /// Vertical padding inside a tab header.
    fn tab_padding_v(&self) -> f32 {
        6.0
    }

    /// Selection indicator weight for the active tab.
    ///
    /// `Some(w)` with `w > 0.0` draws a bar on the edge facing the content,
    /// `Some(w)` with `w < 0.0` draws a bar on the outer edge, and `None` or
    /// `Some(0.0)` draws no indicator.
    fn tab_indicator_weight(&self) -> Option<f32> {
        None
    }

    /// Background color for inactive tab headers / tab strip.
    fn tab_background(&self) -> Color {
        self.palette().tab_background
    }

    /// Background color for the selected tab header.
    fn tab_selected_background(&self) -> Color {
        self.palette().tab_selected_background
    }

    /// Background color for the tab widget content area.
    fn tab_content_background(&self) -> Color {
        self.background()
    }

    /// Draws a strip of tabs.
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
            self.draw_tab_item(
                rasterizer,
                tab.rect,
                tab,
                is_selected,
                is_hovered,
                font,
                &bold,
                orientation,
            );
        }
    }

    /// Draws the label of a single tab, aligned for its orientation.
    fn draw_tab_label(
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
        let label_font = if is_selected { bold } else { font };
        let color = if is_selected || is_hovered {
            self.text()
        } else {
            self.text_muted()
        };
        match orientation {
            TabOrientation::North
            | TabOrientation::South
            | TabOrientation::WestVertical
            | TabOrientation::EastVertical => {
                let origin = Point::new(
                    rect.x + self.tab_padding_h(),
                    rect.y + (rect.height - tab.size.height) / 2.0,
                );
                rasterizer.draw_text(tab.title, origin, label_font, color);
            }
            TabOrientation::West | TabOrientation::East => {
                // West labels start near the bottom and advance upward;
                // East labels start near the top and advance downward. The
                // x anchor includes the font ascent so glyphs are centred
                // across the narrow strip.
                let text_padding = self.tab_padding_h();
                let ascent = font.size * 0.8;
                let line_height = tab.size.height;
                let baseline = match orientation {
                    TabOrientation::West => Point::new(
                        rect.x + (rect.width - line_height) / 2.0 + ascent,
                        rect.bottom() - text_padding,
                    ),
                    TabOrientation::East => Point::new(
                        rect.x + (rect.width + line_height) / 2.0 - ascent,
                        rect.y + text_padding,
                    ),
                    _ => unreachable!(),
                };
                let text_orientation = if orientation == TabOrientation::West {
                    TextOrientation::VerticalCCW
                } else {
                    TextOrientation::VerticalCW
                };
                rasterizer.draw_text_oriented(
                    tab.title,
                    baseline,
                    label_font,
                    color,
                    text_orientation,
                );
            }
        }
    }

    /// Draws a tab's close button: a light "x", turning white on a red tile
    /// while hovered, a darker one while pressed.
    fn draw_tab_close(&self, rasterizer: &mut dyn TextRasterizer, close: &TabClose) {
        let rect = close.rect;
        let color = if close.pressed {
            rasterizer.fill_round_rect(rect, 4.0, Color::rgb(176, 32, 32));
            Color::WHITE
        } else if close.hovered {
            rasterizer.fill_round_rect(rect, 4.0, Color::rgb(229, 51, 51));
            Color::WHITE
        } else {
            self.text_muted()
        };
        let center = rect.center();
        let arm = rect.width * 0.3;
        rasterizer.draw_line(
            Point::new(center.x - arm, center.y - arm),
            Point::new(center.x + arm, center.y + arm),
            color,
            1.5,
        );
        rasterizer.draw_line(
            Point::new(center.x + arm, center.y - arm),
            Point::new(center.x - arm, center.y + arm),
            color,
            1.5,
        );
    }

    /// Background of one tab. A tab with its own color keeps it whether
    /// selected or not (the label, indicator or bevel still show the
    /// selection); hovering blends it towards the hover color.
    fn tab_item_background(&self, tab: &TabSpec<'_>, is_selected: bool, is_hovered: bool) -> Color {
        match (tab.background, is_selected, is_hovered) {
            (Some(color), _, false) => color,
            (Some(color), _, true) => Color::lerp(color, self.surface_hover(), 0.3),
            (None, true, false) => self.tab_selected_background(),
            (None, true, true) => {
                Color::lerp(self.tab_selected_background(), self.surface_hover(), 0.5)
            }
            (None, false, true) => self.surface_hover(),
            (None, false, false) => self.tab_background(),
        }
    }

    /// Draws a single tab header: background, label, and selection indicator.
    ///
    /// This is the shared implementation used by the modern themes. A theme
    /// with a distinct tab look (such as the classic beveled one) overrides
    /// [`Theme::draw_tabs`] instead of this method.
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

        let bg = self.tab_item_background(tab, is_selected, is_hovered);
        rasterizer.fill_rect(rect, bg);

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

        if is_selected {
            if let Some(indicator_weight) = self.tab_indicator_weight() {
                if indicator_weight != 0.0 {
                    let on_inner = indicator_weight > 0.0;
                    let iw = indicator_weight.abs();
                    let bar: Rect = match orientation {
                        TabOrientation::North => Rect::new(
                            rect.x + 4.0,
                            if on_inner { rect.bottom() - iw } else { rect.y },
                            (rect.width - 8.0).max(0.0),
                            iw,
                        ),
                        TabOrientation::South => Rect::new(
                            rect.x + 4.0,
                            if on_inner { rect.y } else { rect.bottom() - iw },
                            (rect.width - 8.0).max(0.0),
                            iw,
                        ),
                        TabOrientation::West | TabOrientation::WestVertical => {
                            // West strip sits on the left; outer edge is its right side.
                            Rect::new(
                                if on_inner { rect.right() - iw } else { rect.x },
                                rect.y + 4.0,
                                iw,
                                (rect.height - 8.0).max(0.0),
                            )
                        }
                        TabOrientation::East | TabOrientation::EastVertical => {
                            // East strip sits on the right; outer edge is its left side.
                            Rect::new(
                                if on_inner { rect.x } else { rect.right() - iw },
                                rect.y + 4.0,
                                iw,
                                (rect.height - 8.0).max(0.0),
                            )
                        }
                    };
                    rasterizer.fill_rect(bar, self.accent());
                }
            }
        }
    }

    /// The background colour of a popup (a combo box drop-down, a menu).
    fn popup_surface(&self) -> Color {
        self.palette().surface
    }

    /// A tooltip's background colour.
    fn tooltip_background(&self) -> Color {
        self.popup_surface()
    }

    /// A tooltip's text colour.
    fn tooltip_text(&self) -> Color {
        self.text()
    }

    /// A tooltip's outline colour.
    fn tooltip_border(&self) -> Color {
        self.border()
    }

    /// A tooltip's font.
    fn tooltip_font(&self) -> FontSpec {
        FontSpec::new(self.font_size())
    }

    /// The space between a tooltip's outline and its text, on each side.
    fn tooltip_padding(&self) -> Size {
        Size::new(3.0, 2.0)
    }

    /// A menu's background colour.
    fn menu_background(&self) -> Color {
        self.popup_surface()
    }

    /// A menu's outline colour.
    fn menu_border(&self) -> Color {
        self.border()
    }

    /// A menu item's text colour.
    fn menu_text(&self) -> Color {
        self.text()
    }

    /// A disabled menu item's text colour.
    fn menu_disabled_text(&self) -> Color {
        self.text_muted()
    }

    /// The highlighted menu item's background colour.
    fn menu_highlight(&self) -> Color {
        self.accent()
    }

    /// The highlighted menu item's text colour.
    fn menu_highlight_text(&self) -> Color {
        self.accent_text()
    }

    /// A shortcut's colour, when its item is not highlighted (or the
    /// highlight keeps the text's colour).
    fn menu_shortcut_text(&self) -> Color {
        self.menu_text()
    }

    /// A separator's colour.
    fn menu_separator(&self) -> Color {
        self.menu_border()
    }

    /// A menu's font.
    fn menu_font(&self) -> FontSpec {
        FontSpec::new(self.font_size())
    }

    /// The font of the shortcuts.
    fn menu_shortcut_font(&self) -> FontSpec {
        self.menu_font()
    }

    /// A menu's sizes and display rules ([`MenuMetrics`]).
    fn menu_metrics(&self) -> MenuMetrics {
        MenuMetrics::default()
    }

    /// Draws a checkable menu item's check: `rect` is the space left of
    /// its label, the item's height; `color`, its text's. Draws a check
    /// mark when checked, nothing when not.
    fn draw_menu_check(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        checked: bool,
        color: Color,
    ) {
        if checked {
            let side = rect.height.min(rect.width).min(14.0);
            let mark = Rect::new(
                rect.x + ((rect.width - side) * 0.5).round(),
                rect.y + ((rect.height - side) * 0.5).round(),
                side,
                side,
            );
            draw_check_mark(rasterizer, mark, color);
        }
    }

    /// Draws a menu's background and outline, filling `rect`, its window.
    fn draw_menu_frame(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        rasterizer.fill_rect(rect, self.menu_background());
        rasterizer.stroke_rect(rect, self.menu_border(), 1.0);
    }

    /// A list view's row height, in logical pixels: the text's line and
    /// the room around it.
    fn list_item_height(&self) -> f32 {
        32.0
    }

    /// A combo box's list's background ([`MenuKind::List`](crate::MenuKind)):
    /// a menu's by default.
    fn list_background(&self) -> Color {
        self.menu_background()
    }

    /// A combo box's list's sizes ([`MenuKind::List`](crate::MenuKind)): a
    /// menu's by default.
    fn list_metrics(&self) -> MenuMetrics {
        self.menu_metrics()
    }

    /// Draws a combo box's list's background and outline
    /// ([`MenuKind::List`](crate::MenuKind)), filling `rect`, its window: a
    /// menu's by default.
    fn draw_list_frame(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        self.draw_menu_frame(rasterizer, rect);
    }

    /// Draws a menu item in `rect` (its row, margin included): its
    /// highlight, the title with the mnemonic underlined, and the shortcut.
    fn draw_menu_item(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &MenuItemSpec<'_>,
    ) {
        let metrics = self.menu_metrics();
        let margin = metrics.item_margin;
        let item = Rect::new(
            rect.x + margin.width,
            rect.y + margin.height,
            rect.width - 2.0 * margin.width,
            rect.height - 2.0 * margin.height,
        );
        let colors = if !spec.enabled {
            (self.menu_disabled_text(), self.menu_disabled_text())
        } else if spec.highlighted {
            let radius = metrics.item_radius;
            if radius > 0.0 {
                rasterizer.fill_round_rect(item, radius, self.menu_highlight());
            } else {
                rasterizer.fill_rect(item, self.menu_highlight());
            }
            let text = self.menu_highlight_text();
            if text == self.menu_text() {
                (text, self.menu_shortcut_text())
            } else {
                (text, text)
            }
        } else {
            (self.menu_text(), self.menu_shortcut_text())
        };
        draw_menu_item_text(self, rasterizer, item, spec, colors, Point::ZERO);
        if spec.submenu {
            let width = metrics.submenu_arrow_width;
            let arrow = if spec.direction.is_rtl() {
                Rect::new(item.x, item.y, width, item.height)
            } else {
                Rect::new(item.right() - width, item.y, width, item.height)
            };
            self.draw_menu_submenu_arrow(rasterizer, arrow, colors.0, spec.direction);
        }
    }

    /// Draws a submenu's arrow in `rect`, the room at the end of its row,
    /// in `color` (the item's text's): a chevron pointing forward (right in
    /// left-to-right, left in right-to-left).
    fn draw_menu_submenu_arrow(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        color: Color,
        direction: crate::LayoutDirection,
    ) {
        let arm = 4.0;
        let tip_x = rect.center().x + direction.sign() * arm * 0.5;
        let tip = Point::new(tip_x, rect.center().y);
        for side in [-1.0, 1.0] {
            let end = Point::new(tip_x - direction.sign() * arm, tip.y + side * arm);
            rasterizer.draw_line(end, tip, color, 1.5);
        }
    }

    /// Draws a menu separator: a line across the middle of `rect`.
    fn draw_menu_separator(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        let y = (rect.y + rect.height * 0.5).floor();
        let inset = self.menu_metrics().separator_inset;
        let line = Rect::new(rect.x + inset, y, (rect.width - 2.0 * inset).max(0.0), 1.0);
        rasterizer.fill_rect(line, self.menu_separator());
    }

    /// A menu bar's sizes ([`MenuBarMetrics`]).
    fn menubar_metrics(&self) -> MenuBarMetrics {
        MenuBarMetrics::default()
    }

    /// A closed combo box's drop-down arrow ([`ComboArrowMetrics`]).
    fn combo_arrow_metrics(&self) -> ComboArrowMetrics {
        ComboArrowMetrics::default()
    }

    /// Draws a menu bar's background filling `rect`: the window's, with a
    /// line under it.
    fn draw_menubar(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        rasterizer.fill_rect(rect, self.background());
        let line = Rect::new(rect.x, rect.bottom() - 1.0, rect.width, 1.0);
        rasterizer.fill_rect(line, self.menu_border());
    }

    /// Draws a menu bar's title in `rect` (its box, margin included): its
    /// highlight when highlighted or open, the title with the mnemonic
    /// underlined.
    fn draw_menubar_item(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &MenuBarItemSpec<'_>,
    ) {
        let metrics = self.menubar_metrics();
        let (color, underline) = if !spec.enabled {
            (self.menu_disabled_text(), self.menu_disabled_text())
        } else if spec.highlighted || spec.open {
            let radius = metrics.item_radius;
            if radius > 0.0 {
                rasterizer.fill_round_rect(rect, radius, self.menu_highlight());
            } else {
                rasterizer.fill_rect(rect, self.menu_highlight());
            }
            let text = self.menu_highlight_text();
            (text, text)
        } else {
            (self.menu_text(), self.menu_text())
        };
        let padding = spec.item_padding;
        let y = rect.y + ((rect.height - spec.line_height) * 0.5).round();
        let origin = Point::new(rect.x + padding.width, y);
        rasterizer.draw_text(spec.label, origin, &spec.font, color);
        if let Some((x, width)) = spec.mnemonic {
            let underline_y = (y + spec.line_height - 2.0).round();
            rasterizer.fill_rect(Rect::new(origin.x + x, underline_y, width, 1.0), underline);
        }
    }

    /// Draws a tooltip filling `rect`, its window: the background, an
    /// outline and the text, a line per `\n`.
    fn draw_tooltip(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &TooltipSpec<'_>,
    ) {
        rasterizer.fill_rect(rect, self.tooltip_background());
        rasterizer.stroke_rect(rect, self.tooltip_border(), 1.0);
        let padding = self.tooltip_padding();
        let color = self.tooltip_text();
        for (index, line) in spec.text.split('\n').enumerate() {
            let origin = Point::new(
                rect.x + 1.0 + padding.width,
                rect.y + 1.0 + padding.height + index as f32 * spec.line_height,
            );
            rasterizer.draw_text(line, origin, &spec.font, color);
        }
    }

    /// Color for errors, such as invalid input.
    fn error(&self) -> Color {
        Color::rgb(0xB3, 0x26, 0x1E)
    }

    /// Color for warnings.
    fn warning(&self) -> Color {
        Color::rgb(0xB2, 0x6A, 0x00)
    }

    /// Color for success, such as valid input.
    fn success(&self) -> Color {
        Color::rgb(0x2E, 0x7D, 0x32)
    }

    fn background(&self) -> Color {
        self.palette().background
    }

    fn surface(&self) -> Color {
        self.palette().surface
    }

    fn surface_hover(&self) -> Color {
        self.palette().surface_hover
    }

    fn surface_pressed(&self) -> Color {
        self.palette().surface_pressed
    }

    fn border(&self) -> Color {
        self.palette().border
    }

    fn text(&self) -> Color {
        self.palette().text
    }

    fn text_muted(&self) -> Color {
        self.palette().text_muted
    }

    fn text_pressed(&self) -> Color {
        self.palette().text_pressed
    }

    fn accent(&self) -> Color {
        self.palette().accent
    }

    fn accent_hover(&self) -> Color {
        self.palette().accent_hover
    }

    fn accent_pressed(&self) -> Color {
        self.palette().accent_pressed
    }

    fn accent_text(&self) -> Color {
        self.palette().accent_text
    }

    fn focus(&self) -> Color {
        self.palette().focus
    }

    fn focused(&self) -> Color {
        self.palette().focused
    }

    fn font_size(&self) -> f32 {
        16.0
    }

    fn spacing(&self) -> f32 {
        5.0
    }

    fn padding(&self) -> f32 {
        7.0
    }

    /// Draws a push button. The default is [`draw_button`], which a
    /// theme can call for the cases it does not draw itself.
    fn draw_button(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect, spec: &ButtonSpec<'_>) {
        draw_button(self, rasterizer, rect, spec);
    }

    /// Draws a single-line input field.
    /// Draws a single-line input. A read-only one sits on the window
    /// background instead of the editable surface (as classic toolkits do)
    /// and its caret is muted. Invalid text (notify validation) tints the
    /// field and outlines it in the error color. Selected text sits on the
    /// accent color while focused, on a muted background otherwise.
    /// The background of an input's field, or of its buttons: read-only and
    /// disabled inputs may differ from editable ones.
    fn input_background(&self, readonly: bool, _enabled: bool) -> Color {
        if readonly {
            self.background()
        } else {
            self.surface()
        }
    }

    fn draw_input(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect, spec: &InputSpec<'_>) {
        let background = self.input_background(spec.readonly, spec.enabled);
        // Invalid text tints the field towards the error color.
        let background = if spec.invalid {
            Color::lerp(background, self.error(), 0.15)
        } else {
            background
        };
        rasterizer.fill_round_rect(rect, self.radius(), background);
        self.draw_frame(
            rasterizer as &mut dyn Painter,
            rect,
            FrameKind::Normal,
            spec.focused,
        );
        if spec.invalid {
            rasterizer.stroke_round_rect(rect, self.radius(), self.error(), 1.5);
        }

        let inner = rect.inset_all(1.0);
        let text_color = if spec.enabled {
            self.text()
        } else {
            self.text_muted()
        };
        let shown = if spec.text.is_empty() {
            spec.placeholder.unwrap_or("")
        } else {
            spec.text
        };
        let shown_color = if spec.text.is_empty() {
            self.text_muted()
        } else {
            text_color
        };

        let buttons: Vec<Rect> = spec.buttons.iter().map(|button| button.rect).collect();
        let area = self.input_text_rect(rect, &buttons);
        let text_x = area.x + spec.align_offset - spec.scroll;
        let text_y = area.y + (area.height - spec.text_size.height) * 0.5;
        // The selection: accent behind the text, its text redrawn in the
        // accent's text color. Without focus it stays, muted.
        let highlights: Vec<Rect> = spec
            .selection
            .iter()
            .filter_map(|&(from, to)| {
                let left = (text_x + from).max(area.x);
                let right = (text_x + to).min(area.right());
                (right > left)
                    .then(|| Rect::new(left, inner.y + 3.0, right - left, inner.height - 6.0))
            })
            .collect();
        let color = if spec.focused {
            self.accent()
        } else {
            self.surface_pressed()
        };
        for highlight in &highlights {
            rasterizer.fill_rect(*highlight, color);
        }
        rasterizer.push_clip(area);
        rasterizer.draw_text(shown, Point::new(text_x, text_y), &spec.font, shown_color);
        rasterizer.pop_clip();
        if spec.focused {
            for highlight in &highlights {
                rasterizer.push_clip(*highlight);
                rasterizer.draw_text(
                    shown,
                    Point::new(text_x, text_y),
                    &spec.font,
                    self.palette().accent_text,
                );
                rasterizer.pop_clip();
            }
        }
        for button in spec.buttons {
            self.draw_input_button(rasterizer, button);
        }

        let cx = text_x + spec.cursor_x;
        if spec.focused && spec.caret_visible && cx >= area.x - 1.0 && cx <= area.right() + 1.0 {
            let caret = if spec.readonly {
                self.text_muted()
            } else {
                text_color
            };
            rasterizer.draw_line(
                Point::new(cx, inner.y + 4.0),
                Point::new(cx, inner.bottom() - 4.0),
                caret,
                1.0,
            );
        }
    }

    /// Where an input's text goes inside `rect`: inset from the frame and
    /// ending a little before the side `buttons` (their rectangles), so text
    /// never runs under them. Longer text scrolls within it.
    fn input_text_rect(&self, rect: Rect, buttons: &[Rect]) -> Rect {
        // Measured from the outer edge, as a combo box's text is, so both
        // start at the same distance.
        let pad = self.field_text_inset();
        let inner = rect.inset_all(1.0);
        let left = rect.x + pad;
        let right = buttons
            .iter()
            .map(|button| button.x - pad)
            .fold(rect.right() - pad, f32::min);
        Rect::new(left, inner.y, (right - left).max(0.0), inner.height)
    }

    /// Size of the (square) buttons on the side of an input.
    fn input_button_size(&self) -> f32 {
        18.0
    }

    /// The character a password field shows for each character typed.
    fn password_mask(&self) -> char {
        '\u{2022}'
    }

    /// Draws the caps lock indicator of an input: an upward chevron over a
    /// bar, in the full text color.
    fn draw_caps_lock_indicator(&self, rasterizer: &mut dyn TextRasterizer, button: &InputButton) {
        let rect = button.rect;
        let center = rect.center();
        let color = if button.enabled {
            self.text()
        } else {
            self.text_muted()
        };
        let arm = rect.width * 0.28;
        let top = center.y - arm;
        let base = center.y + arm * 0.2;
        rasterizer.draw_line(
            Point::new(center.x - arm, base),
            Point::new(center.x, top),
            color,
            1.5,
        );
        rasterizer.draw_line(
            Point::new(center.x, top),
            Point::new(center.x + arm, base),
            color,
            1.5,
        );
        let bar = center.y + arm * 0.9;
        rasterizer.draw_line(
            Point::new(center.x - arm * 0.7, bar),
            Point::new(center.x + arm * 0.7, bar),
            color,
            1.5,
        );
    }

    /// Draws a button on the side of an input: a cross for clear, an eye
    /// for reveal (struck through while the password is hidden), and an
    /// indicator from [`Theme::draw_caps_lock_indicator`]. Hovering shades a
    /// round background behind the buttons.
    /// Splits a spin box into its text field and its step buttons:
    /// `(field, up, down)`. By default a square column on the right, as
    /// wide as the box is tall, holds "+" above "−".
    fn spinbox_rects(&self, rect: Rect) -> (Rect, Rect, Rect) {
        let column = rect.height.min(rect.width);
        let x = rect.right() - column;
        let half = (rect.height / 2.0).floor();
        let field = Rect::new(rect.x, rect.y, rect.width - column, rect.height);
        let up = Rect::new(x, rect.y, column, half);
        let down = Rect::new(x, rect.y + half, column, rect.height - half);
        (field, up, down)
    }

    /// Draws a spin box step button: flat, with a "+" or "−", shaded while
    /// hovered or pressed.
    fn draw_spin_button(&self, rasterizer: &mut dyn TextRasterizer, spec: &SpinButtonSpec) {
        let rect = spec.rect.inset_all(1.0);
        if spec.enabled && (spec.hovered || spec.pressed) {
            let background = if spec.pressed {
                self.surface_pressed()
            } else {
                self.surface_hover()
            };
            rasterizer.fill_round_rect(rect, 3.0, background);
        }
        let color = if spec.enabled {
            self.text()
        } else {
            self.text_muted()
        };
        let center = rect.center();
        let arm = (rect.width.min(rect.height) * 0.25).round();
        rasterizer.draw_line(
            Point::new(center.x - arm, center.y),
            Point::new(center.x + arm, center.y),
            color,
            1.5,
        );
        if spec.up {
            rasterizer.draw_line(
                Point::new(center.x, center.y - arm),
                Point::new(center.x, center.y + arm),
                color,
                1.5,
            );
        }
    }

    fn draw_input_button(&self, rasterizer: &mut dyn TextRasterizer, button: &InputButton) {
        let rect = button.rect;
        let mut background = self.input_background(button.readonly, button.enabled);
        if button.enabled && (button.hovered || button.pressed) {
            background = if button.pressed {
                self.surface_pressed()
            } else {
                self.surface_hover()
            };
            rasterizer.fill_round_rect(rect, rect.width.min(rect.height) / 2.0, background);
        }
        let color = if button.enabled && button.hovered {
            self.text()
        } else {
            self.text_muted()
        };
        let center = rect.center();
        match button.kind {
            InputButtonKind::Clear => {
                let arm = rect.width * 0.22;
                rasterizer.draw_line(
                    Point::new(center.x - arm, center.y - arm),
                    Point::new(center.x + arm, center.y + arm),
                    color,
                    1.5,
                );
                rasterizer.draw_line(
                    Point::new(center.x + arm, center.y - arm),
                    Point::new(center.x - arm, center.y + arm),
                    color,
                    1.5,
                );
            }
            InputButtonKind::CapsLock => self.draw_caps_lock_indicator(rasterizer, button),
            InputButtonKind::Reveal => {
                let (w, h) = (rect.width * 0.8, rect.height * 0.5);
                let eye = Rect::new(center.x - w / 2.0, center.y - h / 2.0, w, h);
                rasterizer.fill_ellipse(eye, color);
                rasterizer.fill_ellipse(eye.inset_all(1.5), background);
                let pupil = rect.height * 0.22;
                rasterizer.fill_ellipse(
                    Rect::new(center.x - pupil / 2.0, center.y - pupil / 2.0, pupil, pupil),
                    color,
                );
                if !button.revealed {
                    let arm = rect.width * 0.35;
                    rasterizer.draw_line(
                        Point::new(center.x - arm, center.y + arm),
                        Point::new(center.x + arm, center.y - arm),
                        color,
                        1.5,
                    );
                }
            }
        }
    }

    /// Height of a progress bar.
    fn progress_bar_height(&self) -> f32 {
        3.0
    }

    /// Draws a progress bar: a rounded track with the done part filled in
    /// the accent color.
    /// Status bar layout: text sections left to right, 16 apart, with no
    /// frames, as svision3 has it.
    fn status_bar_metrics(&self) -> StatusBarMetrics {
        StatusBarMetrics {
            margin: 4.0,
            gap: 16.0,
            section_padding: 0.0,
            section_inset: 0.0,
            vertical_padding: 3.0,
        }
    }

    /// Draws a status bar: the window background, and each section's text.
    fn draw_status_bar(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &StatusBarSpec,
    ) {
        rasterizer.fill_rect(rect, self.background());
        draw_status_texts(self, rasterizer, spec);
    }

    fn draw_progress_bar(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &ProgressBarSpec,
    ) {
        let radius = self.radius().min(rect.height / 2.0);
        rasterizer.fill_round_rect(rect, radius, self.surface_pressed());
        let width = rect.width * spec.value.clamp(0.0, 1.0);
        if width <= 0.0 {
            return;
        }
        let fill = if spec.enabled {
            self.accent()
        } else {
            self.text_muted()
        };
        // Keep a sliver of progress round instead of a squashed pill.
        let radius = radius.min(width / 2.0);
        rasterizer.fill_round_rect(Rect::new(rect.x, rect.y, width, rect.height), radius, fill);
    }

    /// Draws a tree row: the lines that join the levels, its expander as a
    /// chevron (`>` shut, `v` open), its icon, and its text.
    fn draw_tree_row(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &TreeRowSpec<'_>,
    ) {
        let metrics = self.tree_metrics();
        let line = metrics.line_width;
        let background = if spec.selected {
            self.accent()
        } else if spec.alternating && spec.index % 2 == 1 {
            self.surface_pressed()
        } else {
            self.surface()
        };
        // The whole row takes the background, so no edge of the list shows
        // through; a selected row has no outline.
        rasterizer.fill_rect(rect, background);

        // Each level's column is centred in its indent; the connectors run
        // through the middle of it.
        let column = |level: usize| {
            rect.x + metrics.inset + level as f32 * metrics.indent + metrics.indent * 0.5
        };
        let connector = self.border();
        let middle = rect.y + rect.height * 0.5;
        let mut vertical = |x: f32, from: f32, to: f32| {
            rasterizer.draw_line(Point::new(x, from), Point::new(x, to), connector, line);
        };
        for (level, &continues) in spec.guides.iter().enumerate() {
            if continues {
                vertical(column(level), rect.y, rect.bottom());
            }
        }
        // A row below its parent joins it from above, so its line starts at
        // the top; a row with a later sibling runs the whole height.
        let own = column(spec.depth);
        if spec.sibling_below {
            vertical(own, rect.y, rect.bottom());
        } else if spec.depth > 0 {
            vertical(own, rect.y, middle);
        }

        // The stub starts at the expander's reach, so it does not run into it.
        let stub_start = if spec.expander.is_some() {
            own + self.tree_expander_reach()
        } else {
            own
        };
        let stub_end = own + metrics.indent * 0.5;
        rasterizer.draw_line(
            Point::new(stub_start, middle),
            Point::new(stub_end, middle),
            connector,
            line,
        );

        if let Some(expanded) = spec.expander {
            let colour = if spec.selected {
                self.accent_text()
            } else {
                self.text()
            };
            self.draw_tree_expander(rasterizer, Point::new(own, middle), expanded, colour);
        }

        // The icon, if the row has one, sits after the stub and before the text.
        let mut text_x = stub_end + metrics.text_gap;
        if let Some(icon) = spec.icon {
            let size = metrics.icon_size;
            let dest = Rect::new(text_x, rect.y + (rect.height - size) * 0.5, size, size);
            rasterizer.draw_image(icon.image, dest, ImageFilter::Pixelated);
            text_x += size + metrics.icon_gap;
        }

        let text_color = if spec.selected {
            self.accent_text()
        } else {
            self.text()
        };
        let text_y = rect.y + (rect.height - spec.font.size * 1.25) * 0.5;
        rasterizer.draw_text(
            spec.text,
            Point::new(text_x, text_y),
            &spec.font,
            text_color,
        );
    }

    /// Draws a tree row's expander centred on `centre`: `expanded` for an
    /// open branch, shut otherwise. The default is a chevron (`v` open, `>`
    /// shut) with its ends on the lines above and below.
    fn draw_tree_expander(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        centre: Point,
        expanded: bool,
        color: Color,
    ) {
        let metrics = self.tree_metrics();
        let half = metrics.expander_size * 0.5;
        let slope = metrics.expander_size * 0.3;
        let width = metrics.chevron_width;
        let (own, middle) = (centre.x, centre.y);
        if expanded {
            rasterizer.draw_line(
                Point::new(own - half, middle - slope),
                Point::new(own, middle + half),
                color,
                width,
            );
            rasterizer.draw_line(
                Point::new(own, middle + half),
                Point::new(own + half, middle - slope),
                color,
                width,
            );
        } else {
            rasterizer.draw_line(
                Point::new(own, middle - half),
                Point::new(own + half, middle),
                color,
                width,
            );
            rasterizer.draw_line(
                Point::new(own, middle + half),
                Point::new(own + half, middle),
                color,
                width,
            );
        }
    }

    /// How far a tree expander reaches right of its level's centre when
    /// shut: where the row's line stub starts.
    fn tree_expander_reach(&self) -> f32 {
        self.tree_metrics().expander_size * 0.5
    }

    /// A tree view's sizes ([`TreeMetrics`]).
    fn tree_metrics(&self) -> TreeMetrics {
        TreeMetrics::default()
    }

    /// A table's sizes ([`TableMetrics`]).
    fn table_metrics(&self) -> TableMetrics {
        TableMetrics::default()
    }

    /// The longest gap between two presses that makes a double click.
    fn double_click_time(&self) -> Duration {
        Duration::from_millis(500)
    }

    /// An icon grid's sizes ([`IconGridMetrics`]).
    fn icon_grid_metrics(&self) -> IconGridMetrics {
        IconGridMetrics::default()
    }

    /// Sizes of a slider's handle and groove.
    fn slider_metrics(&self) -> SliderMetrics {
        SliderMetrics::default()
    }

    /// Draws a slider: a rounded groove, accent-filled up to the handle, and
    /// a rounded handle that is outlined in the accent color while hovered,
    /// pressed or focused.
    fn draw_slider(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect, spec: &SliderSpec) {
        let metrics = self.slider_metrics();
        let groove = slider_groove_rect(rect, spec.orientation, metrics);
        let handle = slider_handle_rect(rect, spec.ratio, spec.orientation, metrics);
        let groove_radius = metrics.groove_thickness / 2.0;
        rasterizer.fill_round_rect(groove, groove_radius, self.border());

        // The part of the groove up to the handle's centre counts as done.
        if spec.enabled {
            let center = handle.center();
            let done = match spec.orientation {
                Orientation::Horizontal => {
                    Rect::new(groove.x, groove.y, center.x - groove.x, groove.height)
                }
                Orientation::Vertical => {
                    Rect::new(groove.x, center.y, groove.width, groove.bottom() - center.y)
                }
            };
            if done.width > 0.0 && done.height > 0.0 {
                rasterizer.fill_round_rect(done, groove_radius, self.accent());
            }
        }

        let background = match (spec.enabled, spec.pressed, spec.hovered) {
            (true, true, _) => self.surface_pressed(),
            (true, false, true) => self.surface_hover(),
            _ => self.surface(),
        };
        let outline = if spec.enabled && (spec.hovered || spec.pressed || spec.focused) {
            self.accent()
        } else {
            self.border()
        };
        let radius = metrics.handle_length.min(metrics.handle_thickness) / 4.0;
        rasterizer.fill_round_rect(handle, radius, background);
        rasterizer.stroke_round_rect(handle, radius, outline, 1.0);
    }

    /// Draws a text label.
    fn draw_label(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect, spec: &LabelSpec<'_>) {
        // Labels resolve Start and End to Left or Right before drawing.
        let x = match spec.align {
            TextAlign::Left | TextAlign::Start => rect.x,
            TextAlign::Center => rect.x + (rect.width - spec.text_size.width) * 0.5,
            TextAlign::Right | TextAlign::End => rect.right() - spec.text_size.width,
        };
        let y = rect.y + (rect.height - spec.text_size.height) * 0.5;
        let color = spec.color.unwrap_or(if spec.muted {
            self.text_muted()
        } else {
            self.text()
        });
        rasterizer.draw_text(spec.text, Point::new(x, y), &spec.font, color);
        if let Some((offset, width)) = spec.mnemonic {
            let underline_y = (y + spec.text_size.height - 2.0).round();
            rasterizer.fill_rect(Rect::new(x + offset, underline_y, width, 1.0), color);
        }
    }

    /// A toolbar's sizes ([`ToolBarMetrics`]).
    fn toolbar_metrics(&self) -> ToolBarMetrics {
        ToolBarMetrics::default()
    }

    /// Draws a toolbar's background, filling `rect`: a line along its
    /// bottom, between it and what is below.
    fn draw_toolbar(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        let line = Rect::new(rect.x, rect.bottom() - 1.0, rect.width, 1.0);
        rasterizer.fill_rect(line, self.border());
    }

    /// Draws a toolbar separator: a line down the middle of `rect`, short
    /// of its ends.
    fn draw_toolbar_separator(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        let x = (rect.x + rect.width * 0.5).floor();
        let inset = (rect.height * 0.2).round();
        let line = Rect::new(x, rect.y + inset, 1.0, (rect.height - 2.0 * inset).max(0.0));
        rasterizer.fill_rect(line, self.border());
    }

    /// Draws a list view background/frame.
    fn draw_list_background(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect, focused: bool) {
        rasterizer.fill_round_rect(rect, self.radius(), self.surface());
        self.draw_frame(
            rasterizer as &mut dyn Painter,
            rect,
            FrameKind::Normal,
            focused,
        );
    }

    /// Draws an image view's background (the window's, as around other
    /// widgets) and frame, and the checkerboard over the viewport: light
    /// and darker gray squares, aligned to the image so they scroll with
    /// it.
    ///
    /// Only what shows is painted: the background where neither the image
    /// nor the checkerboard will be, the checkerboard where the image will
    /// not hide it. Each pass over a large view costs milliseconds.
    fn draw_image_view(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &ImageViewSpec,
    ) {
        let background = self.background();
        // An opaque image hides what is under it. Only the whole pixels
        // it covers, so no gap shows where it is drawn rounded.
        let covered = if spec.image_opaque {
            let (x0, y0) = (spec.image.x.ceil(), spec.image.y.ceil());
            let (x1, y1) = (spec.image.right().floor(), spec.image.bottom().floor());
            Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
        } else {
            Rect::ZERO
        };

        // Around the viewport: the frame's ring and the scroll bars'
        // corner. The rounded corners are quarter circles, so a circle in
        // each; their insides fall in the viewport, which is painted over.
        let radius = self
            .radius()
            .min(rect.width / 2.0)
            .min(rect.height / 2.0)
            .max(0.0);
        let strips = [
            Rect::new(
                rect.x + radius,
                rect.y,
                rect.width - 2.0 * radius,
                rect.height,
            ),
            Rect::new(rect.x, rect.y + radius, radius, rect.height - 2.0 * radius),
            Rect::new(
                rect.right() - radius,
                rect.y + radius,
                radius,
                rect.height - 2.0 * radius,
            ),
        ];
        for strip in strips {
            for band in rect_minus(strip, spec.viewport) {
                rasterizer.fill_rect(band, background);
            }
        }
        if radius > 0.0 {
            let side = 2.0 * radius;
            for (x, y) in [
                (rect.x, rect.y),
                (rect.right() - side, rect.y),
                (rect.x, rect.bottom() - side),
                (rect.right() - side, rect.bottom() - side),
            ] {
                rasterizer.fill_round_rect(Rect::new(x, y, side, side), radius, background);
            }
        }
        // No focus ring: the view takes keys, but shows no focus.
        self.draw_frame(
            rasterizer as &mut dyn Painter,
            rect,
            FrameKind::Normal,
            false,
        );
        // The viewport, inside the frame: not over its rounded corners.
        let (inside, inside_radius) = self.frame_inside(rect, FrameKind::Normal);
        rasterizer.push_round_clip(inside, inside_radius);
        if !spec.checkerboard {
            for area in rect_minus(spec.viewport, covered) {
                rasterizer.fill_rect(area, background);
            }
            rasterizer.pop_clip();
            return;
        }
        let origin = if spec.image.size().is_empty() {
            spec.viewport.origin()
        } else {
            spec.image.origin()
        };
        let light = Color {
            r: 230,
            g: 230,
            b: 230,
            a: 255,
        };
        let dark = Color {
            r: 179,
            g: 179,
            b: 179,
            a: 255,
        };
        for area in rect_minus(spec.viewport, covered) {
            rasterizer.fill_checkerboard(area, origin, 10.0, light, dark);
        }
        rasterizer.pop_clip();
    }

    /// Draws a single list view item.
    /// Draws the background of an icon grid's item, for its state (see
    /// [`GridItemState`]). The default: the accent when it is selected (inset,
    /// outlined, as a list's), the hover surface when the pointer is on it.
    fn draw_grid_item_background(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        state: GridItemState,
    ) {
        if state.selected {
            rasterizer.fill_rect(rect.inset_all(2.0), self.accent());
            rasterizer.stroke_rect(rect, self.accent_text(), 1.0);
        } else if state.hovered {
            rasterizer.fill_rect(rect, self.surface_hover());
        }
    }

    /// Draws an icon grid's rubber band: the rectangle a drag over empty
    /// space selects with.
    fn draw_rubber_band(&self, rasterizer: &mut dyn TextRasterizer, rect: Rect) {
        rasterizer.stroke_rect(rect, self.accent(), 1.0);
    }

    /// The colour of an icon grid's item's text, for its state.
    fn grid_item_text(&self, state: GridItemState) -> Color {
        if state.selected {
            self.accent_text()
        } else {
            self.text()
        }
    }

    /// Draws a table row in `rect`: its background as a list item's, and
    /// each cell's text inside the cell's column, clipped to it.
    fn draw_table_row(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &TableRowSpec<'_>,
    ) {
        let background = if spec.selected {
            self.accent()
        } else if spec.alternating && spec.index % 2 == 1 {
            self.surface_pressed()
        } else {
            self.surface()
        };
        // The whole row takes the background, so no edge of the table shows
        // through; a selected row has no outline.
        rasterizer.fill_rect(rect, background);
        let text_color = if spec.selected {
            self.accent_text()
        } else {
            self.text()
        };
        let text_y = rect.y + (rect.height - spec.font.size * 1.25) * 0.5;
        let metrics = self.table_metrics();
        let inset = metrics.cell_inset;
        for cell in spec.cells {
            rasterizer.push_clip(Rect::new(cell.x, rect.y, cell.width, rect.height));
            let mut text_x = cell.x + inset;
            if let Some(icon) = cell.icon {
                let size = icon.size;
                let dest = Rect::new(text_x, rect.y + (rect.height - size) * 0.5, size, size);
                rasterizer.draw_image(icon.image, dest, ImageFilter::Pixelated);
                text_x += size + metrics.icon_gap;
            }
            rasterizer.draw_text(
                cell.text,
                Point::new(text_x, text_y),
                &spec.font,
                text_color,
            );
            rasterizer.pop_clip();
        }
    }

    /// Draws a table's header in `rect`: each column's title, a divider after
    /// it, and an arrow on the sorted column.
    fn draw_table_header(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &TableHeaderSpec<'_>,
    ) {
        rasterizer.fill_rect(rect, self.surface_hover());
        let bottom = rect.bottom() - 0.5;
        rasterizer.draw_line(
            Point::new(rect.x, bottom),
            Point::new(rect.right(), bottom),
            self.border(),
            1.0,
        );
        let text_y = rect.y + (rect.height - spec.font.size * 1.25) * 0.5;
        let metrics = self.table_metrics();
        for (column, cell) in spec.cells.iter().enumerate() {
            let divider = cell.x + cell.width - 0.5;
            rasterizer.draw_line(
                Point::new(divider, rect.y),
                Point::new(divider, rect.bottom()),
                self.border(),
                1.0,
            );
            let clip = Rect::new(cell.x, rect.y, cell.width, rect.height);
            rasterizer.push_clip(clip);
            rasterizer.draw_text(
                cell.text,
                Point::new(cell.x + metrics.cell_inset, text_y),
                &spec.font,
                self.text(),
            );
            if let Some((sorted, order)) = spec.sort
                && sorted == column
            {
                let arrow = match order {
                    crate::table_model::SortOrder::Ascending => "\u{25B2}",
                    crate::table_model::SortOrder::Descending => "\u{25BC}",
                };
                rasterizer.draw_text(
                    arrow,
                    Point::new(cell.x + cell.width - metrics.arrow_inset, text_y),
                    &spec.font,
                    self.text_muted(),
                );
            }
            rasterizer.pop_clip();
        }
    }

    fn draw_list_item(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &ListItemSpec<'_>,
    ) {
        let background = if spec.selected {
            self.accent()
        } else if spec.hovered {
            self.surface_hover()
        } else if spec.alternating && spec.index % 2 == 1 {
            self.surface_pressed()
        } else {
            self.surface()
        };

        if spec.selected {
            let fill = rect.inset_all(2.0);
            rasterizer.fill_rect(fill, background);
            rasterizer.stroke_rect(rect, self.accent_text(), 1.0);
        } else {
            rasterizer.fill_rect(rect, background);
        }

        let text_color = if spec.selected {
            self.accent_text()
        } else {
            self.text()
        };
        let text_y = rect.y + (rect.height - spec.font.size * 1.25) * 0.5;
        rasterizer.draw_text(
            spec.text,
            Point::new(rect.x + 12.0, text_y),
            &spec.font,
            text_color,
        );
    }

    /// Draws the closed/header part of a combo box.
    fn draw_combobox_header(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &ComboBoxHeaderSpec<'_>,
    ) {
        // Its corners are a push button's: the same fill and frame.
        rasterizer.fill_round_rect(rect, self.button_radius(), self.surface());
        self.draw_frame(
            rasterizer as &mut dyn Painter,
            rect,
            FrameKind::Normal,
            spec.focused,
        );

        // The placeholder muted, as an input's.
        let color = if spec.has_selection {
            self.text()
        } else {
            self.text_muted()
        };
        // The text starts close to the edge, as the list's items do, and its
        // capitals are centred vertically.
        let x = rect.x + self.field_text_inset();
        let y = cap_centred_top(rasterizer, rect.y + rect.height / 2.0, &spec.font);
        rasterizer.draw_text(spec.text, Point::new(x, y), &spec.font, color);

        let arrow = self.combo_arrow_metrics();
        let chevron_x = rect.right() - arrow.inset;
        let chevron_y = rect.y + rect.height * 0.5;
        let chevron_color = self.text_muted();
        rasterizer.draw_line(
            Point::new(chevron_x - arrow.half_width, chevron_y - 2.0),
            Point::new(chevron_x, chevron_y + 3.0),
            chevron_color,
            1.5,
        );
        rasterizer.draw_line(
            Point::new(chevron_x, chevron_y + 3.0),
            Point::new(chevron_x + arrow.half_width, chevron_y - 2.0),
            chevron_color,
            1.5,
        );

        if spec.focused {
            rasterizer.stroke_round_rect(
                rect.inset_all(2.0),
                (self.radius() - 2.0).max(0.0),
                self.focus(),
                1.5,
            );
        }
    }

    /// Whether scroll bars have arrow buttons at their ends. Without them
    /// the handle travels the whole length.
    fn scrollbar_buttons(&self) -> bool {
        true
    }

    /// The space between an icon and the text beside it, in pixels.
    fn icon_gap(&self) -> f32 {
        3.0
    }

    /// The size of the icons of buttons and menus, in pixels: the file
    /// the host finds for it has this size ([`Ui::icon`](crate::Ui::icon)).
    fn icon_size(&self) -> u16 {
        16
    }

    /// The size of the toolbar buttons, in pixels.
    fn toolbar_icon_size(&self) -> u16 {
        22
    }

    /// The size of a message box's icon, in pixels: svision3's 32.
    fn message_icon_size(&self) -> u16 {
        32
    }

    /// How thick scroll bars are: a vertical one's width, a horizontal
    /// one's height. Their arrow buttons are squares this wide.
    fn scrollbar_thickness(&self) -> f32 {
        8.0
    }

    /// Draws a scroll bar: a track, a thumb (the accent, darker while the
    /// pointer is on it or it is dragged), and arrow buttons whose arrows fit
    /// inside them.
    fn draw_scrollbar(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        spec: &ScrollBarSpec,
    ) {
        rasterizer.fill_round_rect(rect, self.radius(), self.surface());
        rasterizer.fill_round_rect(spec.track, self.radius(), self.surface_pressed());
        let thumb_color = if spec.dragging_thumb {
            self.accent_pressed()
        } else if spec.hovered_thumb {
            self.accent_hover()
        } else {
            self.accent()
        };
        rasterizer.fill_round_rect(spec.thumb, self.radius(), thumb_color);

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
            let fill = if pressed {
                self.surface_pressed()
            } else if hovered {
                self.surface_hover()
            } else {
                self.surface()
            };
            rasterizer.fill_round_rect(button, self.radius(), fill);
            draw_scroll_arrow(
                rasterizer as &mut dyn Painter,
                button,
                spec.orientation,
                start,
                3,
                self.text(),
            );
        }
    }

    /// Draws a plain container background.
    fn draw_container_background(
        &self,
        rasterizer: &mut dyn TextRasterizer,
        rect: Rect,
        color: Color,
    ) {
        rasterizer.fill_rect(rect, color);
    }
}

/// A scroll bar arrow as a solid triangle, `rows` pixels deep, centred in
/// `button` and pointing up or left (`start`), or down or right. Drawn as
/// whole-pixel rows, so it stays crisp at any size.
pub(crate) fn draw_scroll_arrow(
    painter: &mut dyn Painter,
    button: Rect,
    orientation: Orientation,
    start: bool,
    rows: u32,
    color: Color,
) {
    let rows = rows.max(1) as i32;
    let (cx, cy) = (button.center().x.floor(), button.center().y.floor());
    for row in 0..rows {
        // Row 0 is the tip; each row is a pixel wider on both sides.
        let along = if start {
            row - rows / 2
        } else {
            rows / 2 - row
        } as f32;
        let half = row as f32;
        let line = match orientation {
            Orientation::Vertical => Rect::new(cx - half, cy + along, 2.0 * half + 1.0, 1.0),
            Orientation::Horizontal => Rect::new(cx + along, cy - half, 1.0, 2.0 * half + 1.0),
        };
        painter.fill_rect(line, color);
    }
}

/// Fills a filled expander, a triangle centred on `centre`: pointing down
/// when `expanded`, else right. Used by the themes whose expanders are solid
/// (GNOME and Windows 11).
pub(crate) fn draw_filled_expander(
    rasterizer: &mut dyn TextRasterizer,
    centre: Point,
    size: f32,
    expanded: bool,
    color: Color,
) {
    let (x, y) = (centre.x, centre.y);
    let points = if expanded {
        [
            Point::new(x - size * 0.5, y - size * 0.25),
            Point::new(x + size * 0.5, y - size * 0.25),
            Point::new(x, y + size * 0.25),
        ]
    } else {
        [
            Point::new(x - size * 0.25, y - size * 0.5),
            Point::new(x - size * 0.25, y + size * 0.5),
            Point::new(x + size * 0.25, y),
        ]
    };
    fill_triangle(rasterizer, points, color);
}

/// Fills the triangle `points` one whole pixel row at a time, so it stays
/// crisp at any size.
fn fill_triangle(rasterizer: &mut dyn TextRasterizer, points: [Point; 3], color: Color) {
    let top = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let bottom = points.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
    let mut y = top.floor();
    while y < bottom {
        // Where the triangle's edges cross the middle of this row.
        let sample = y + 0.5;
        let mut crossings = Vec::with_capacity(2);
        for i in 0..3 {
            let (a, b) = (points[i], points[(i + 1) % 3]);
            if (a.y <= sample && b.y > sample) || (b.y <= sample && a.y > sample) {
                crossings.push(a.x + (sample - a.y) * (b.x - a.x) / (b.y - a.y));
            }
        }
        if crossings.len() >= 2 {
            let left = crossings.iter().copied().fold(f32::INFINITY, f32::min);
            let right = crossings.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            rasterizer.fill_rect(Rect::new(left, y, right - left, 1.0), color);
        }
        y += 1.0;
    }
}

/// Draws a dotted (dashed) rectangle outline using short line segments.
///
/// This is used for focus indicators on Windows themes, where Windows 95
/// (zero corner radius) intentionally does not get a dotted frame.
pub(crate) fn draw_dotted_rect(rasterizer: &mut dyn Painter, rect: Rect, color: Color, width: f32) {
    draw_dashed_rect(rasterizer, rect, color, width, 4.0, 4.0);
}

/// Draws a rectangle outline of dashes `dash` long with gaps `gap` long.
pub(crate) fn draw_dashed_rect(
    rasterizer: &mut dyn Painter,
    rect: Rect,
    color: Color,
    width: f32,
    dash: f32,
    gap: f32,
) {
    // Top and bottom edges.
    let mut x = rect.x;
    while x < rect.right() {
        let x1 = x;
        let x2 = (x + dash).min(rect.right());
        rasterizer.draw_line(Point::new(x1, rect.y), Point::new(x2, rect.y), color, width);
        rasterizer.draw_line(
            Point::new(x1, rect.bottom()),
            Point::new(x2, rect.bottom()),
            color,
            width,
        );
        x += dash + gap;
    }

    // Left and right edges.
    let mut y = rect.y;
    while y < rect.bottom() {
        let y1 = y;
        let y2 = (y + dash).min(rect.bottom());
        rasterizer.draw_line(Point::new(rect.x, y1), Point::new(rect.x, y2), color, width);
        rasterizer.draw_line(
            Point::new(rect.right(), y1),
            Point::new(rect.right(), y2),
            color,
            width,
        );
        y += dash + gap;
    }
}

/// The outline the layout debug view draws around each widget: red, one
/// pixel. Layouts and tab widgets get a dotted one, other widgets a dashed
/// one (as svision3's).
pub(crate) fn draw_debug_outline(rasterizer: &mut dyn Painter, rect: Rect, dotted: bool) {
    let red = Color::rgb(255, 0, 0);
    if dotted {
        draw_dashed_rect(rasterizer, rect, red, 1.0, 2.0, 2.0);
    } else {
        draw_dashed_rect(rasterizer, rect, red, 1.0, 8.0, 4.0);
    }
}

/// Draws the texts of a status bar's sections, vertically centred, after
/// the section padding. For [`Theme::draw_status_bar`] implementations.
pub fn draw_status_texts<T: Theme + ?Sized>(
    theme: &T,
    rasterizer: &mut dyn TextRasterizer,
    spec: &StatusBarSpec,
) {
    let padding = theme.status_bar_metrics().section_padding;
    let color = if spec.enabled {
        theme.text()
    } else {
        theme.text_muted()
    };
    for section in spec.sections {
        let rect = section.rect;
        let y = rect.y + (rect.height - section.text_size.height) * 0.5;
        rasterizer.push_clip(rect);
        rasterizer.draw_text(
            section.text,
            Point::new(rect.x + padding, y),
            &spec.font,
            color,
        );
        rasterizer.pop_clip();
    }
}

/// An icon grid's sizes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconGridMetrics {
    /// The widest a label is; a longer one is cut short with an ellipsis,
    /// except the selected item, which shows its whole name.
    pub max_label_width: f32,
}

impl Default for IconGridMetrics {
    fn default() -> Self {
        Self {
            max_label_width: 120.0,
        }
    }
}
