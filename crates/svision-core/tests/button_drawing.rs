// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! How themes draw buttons: the Windows 95 theme's classic states,
//! Plasma's flat buttons drawn as push buttons once shown, Material's as
//! text buttons, and every other button left on the default drawing.

use std::rc::Rc;

use svision_core::prelude::*;
use svision_core::{ButtonSpec, Palette};

// Helpers used by the tests below; not tests themselves.

/// Helper: one drawing call.
#[derive(Clone, Debug, PartialEq)]
enum Op {
    Fill(Rect, Color),
    Stroke(Rect, Color),
    FillRound(Rect, Color),
    StrokeRound(Rect, Color),
    Ellipse(Rect, Color),
    Line(Point, Point, Color),
    Text(String, Point, Color),
}

/// Helper: records every drawing call, in order.
#[derive(Default)]
struct Recorder {
    ops: Vec<Op>,
}

impl Painter for Recorder {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.ops.push(Op::Fill(rect, color));
    }
    fn stroke_rect(&mut self, rect: Rect, color: Color, _width: f32) {
        self.ops.push(Op::Stroke(rect, color));
    }
    fn fill_round_rect(&mut self, rect: Rect, _radius: f32, color: Color) {
        self.ops.push(Op::FillRound(rect, color));
    }
    fn stroke_round_rect(&mut self, rect: Rect, _radius: f32, color: Color, _width: f32) {
        self.ops.push(Op::StrokeRound(rect, color));
    }
    fn fill_ellipse(&mut self, rect: Rect, color: Color) {
        self.ops.push(Op::Ellipse(rect, color));
    }
    fn draw_line(&mut self, from: Point, to: Point, color: Color, _width: f32) {
        self.ops.push(Op::Line(from, to, color));
    }
    fn push_clip(&mut self, _rect: Rect) {}
    fn pop_clip(&mut self) {}
}

impl TextRasterizer for Recorder {
    fn draw_text(&mut self, text: &str, origin: Point, _font: &FontSpec, color: Color) {
        self.ops.push(Op::Text(text.to_string(), origin, color));
    }
}

/// Helper: the button's place; its text (40×16) centres at (30, 14).
const RECT: Rect = Rect::new(10.0, 10.0, 80.0, 24.0);
const TEXT_AT: Point = Point::new(30.0, 14.0);

/// Helper: a button's state.
#[derive(Clone, Copy, Default)]
struct State {
    flat: bool,
    disabled: bool,
    hovered: bool,
    pressed: bool,
    checked: bool,
    primary: bool,
}

/// Helper: every state worth drawing.
fn states() -> Vec<State> {
    let mut all = Vec::new();
    for bits in 0..64u8 {
        let bit = |n: u8| bits & (1 << n) != 0;
        all.push(State {
            flat: bit(0),
            disabled: bit(1),
            hovered: bit(2),
            pressed: bit(3),
            checked: bit(4),
            primary: bit(5),
        });
    }
    all
}

fn spec(state: State) -> ButtonSpec<'static> {
    ButtonSpec {
        text: "Button",
        mnemonic: None,
        text_size: Size::new(40.0, 16.0),
        font: FontSpec::new(13.0),
        enabled: !state.disabled,
        focused: false,
        hovered: state.hovered,
        pressed: state.pressed,
        checked: state.checked,
        primary: state.primary,
        flat: state.flat,
        menu: false,
        icon: None,
    }
}

/// Helper: what `theme` draws for a button in `state`.
fn draw(theme: &dyn Theme, state: State) -> Vec<Op> {
    let mut recorder = Recorder::default();
    theme.draw_button(&mut recorder, RECT, &spec(state));
    recorder.ops
}

/// Helper: what the default drawing does for a button in `state`.
fn draw_default(theme: &dyn Theme, state: State) -> Vec<Op> {
    let mut recorder = Recorder::default();
    svision_core::draw_button(theme, &mut recorder, RECT, &spec(state));
    recorder.ops
}

fn windows95() -> (Windows95Theme, Palette) {
    let theme = Windows95Theme::light();
    let palette = theme.palette();
    (theme, palette)
}

fn texts(ops: &[Op]) -> Vec<(Point, Color)> {
    ops.iter()
        .filter_map(|op| match op {
            Op::Text(_, at, color) => Some((*at, *color)),
            _ => None,
        })
        .collect()
}

/// Helper: the colours of a one-pixel edge around `rect`, as
/// (top, left, bottom, right); `None` without one.
fn edge(ops: &[Op], rect: Rect) -> Option<(Color, Color, Color, Color)> {
    let fill = |r: Rect| {
        ops.iter().rev().find_map(|op| match op {
            Op::Fill(at, color) if *at == r => Some(*color),
            _ => None,
        })
    };
    let (w, h) = (rect.width, rect.height);
    Some((
        fill(Rect::new(rect.x, rect.y, w, 1.0))?,
        fill(Rect::new(rect.x, rect.y, 1.0, h))?,
        fill(Rect::new(rect.x, rect.bottom() - 1.0, w, 1.0))?,
        fill(Rect::new(rect.right() - 1.0, rect.y, 1.0, h))?,
    ))
}

/// Helper: whether the face is dithered: one-pixel dots of `color`.
fn dithered(ops: &[Op], color: Color) -> bool {
    let dots = ops.iter().filter(
        |op| matches!(op, Op::Fill(r, c) if r.width == 1.0 && r.height == 1.0 && *c == color),
    );
    dots.count() > 100
}

#[test]
fn a_flat_button_at_rest_is_only_its_text() {
    let (theme, p) = windows95();
    let ops = draw(
        &theme,
        State {
            flat: true,
            ..State::default()
        },
    );
    assert_eq!(ops, [Op::Text("Button".into(), TEXT_AT, p.text)]);
}

#[test]
fn a_hovered_flat_button_gets_a_thin_raised_edge() {
    let (theme, p) = windows95();
    let ops = draw(
        &theme,
        State {
            flat: true,
            hovered: true,
            ..State::default()
        },
    );
    let (light, dark) = (p.frame_highlight, p.frame_shadow);
    assert_eq!(edge(&ops, RECT), Some((light, light, dark, dark)));
    assert_eq!(texts(&ops), [(TEXT_AT, p.text)], "the text stays put");
    assert_eq!(ops.len(), 5, "one edge, no fill, no second frame");
}

#[test]
fn a_pressed_flat_button_is_sunken_and_its_text_pushed_in() {
    let (theme, p) = windows95();
    let state = State {
        flat: true,
        hovered: true,
        pressed: true,
        ..State::default()
    };
    let ops = draw(&theme, state);
    let (light, dark) = (p.frame_highlight, p.frame_shadow);
    assert_eq!(edge(&ops, RECT), Some((dark, dark, light, light)));
    let pushed = Point::new(TEXT_AT.x + 1.0, TEXT_AT.y + 1.0);
    assert_eq!(texts(&ops), [(pushed, p.text_pressed)]);
}

#[test]
fn a_checked_flat_button_stays_sunken_and_dithered_at_rest() {
    let (theme, p) = windows95();
    for hovered in [false, true] {
        let ops = draw(
            &theme,
            State {
                flat: true,
                checked: true,
                hovered,
                ..State::default()
            },
        );
        let (light, dark) = (p.frame_highlight, p.frame_shadow);
        assert_eq!(
            edge(&ops, RECT),
            Some((dark, dark, light, light)),
            "hovered {hovered}"
        );
        assert!(dithered(&ops, p.background), "hovered {hovered}");
        let pushed = Point::new(TEXT_AT.x + 1.0, TEXT_AT.y + 1.0);
        assert_eq!(texts(&ops), [(pushed, p.text_pressed)]);
    }
}

#[test]
fn a_disabled_flat_button_ignores_the_pointer_and_its_text_is_engraved() {
    let (theme, p) = windows95();
    let state = State {
        flat: true,
        disabled: true,
        hovered: true,
        pressed: true,
        checked: true,
        ..State::default()
    };
    let ops = draw(&theme, state);
    let below = Point::new(TEXT_AT.x + 1.0, TEXT_AT.y + 1.0);
    assert_eq!(
        texts(&ops),
        [(below, p.frame_highlight), (TEXT_AT, p.text_muted)]
    );
    assert_eq!(ops.len(), 2, "no edge, no face");
}

#[test]
fn a_disabled_push_button_is_raised_with_engraved_text() {
    let (theme, p) = windows95();
    let ops = draw(
        &theme,
        State {
            disabled: true,
            ..State::default()
        },
    );
    assert_eq!(ops[0], Op::Fill(RECT, p.surface));
    assert!(ops.contains(&Op::Line(
        Point::new(10.0, 10.0),
        Point::new(90.0, 10.0),
        p.frame_highlight
    )));
    let below = Point::new(TEXT_AT.x + 1.0, TEXT_AT.y + 1.0);
    assert_eq!(
        texts(&ops),
        [(below, p.frame_highlight), (TEXT_AT, p.text_muted)]
    );
}

#[test]
fn a_pressed_push_button_has_a_black_outline_and_a_shadow_inside() {
    let (theme, p) = windows95();
    for primary in [false, true] {
        let ops = draw(
            &theme,
            State {
                hovered: true,
                pressed: true,
                primary,
                ..State::default()
            },
        );
        let black = Color::BLACK;
        assert_eq!(edge(&ops, RECT), Some((black, black, black, black)));
        let shadow = p.frame_shadow;
        assert_eq!(
            edge(&ops, RECT.inset_all(1.0)),
            Some((shadow, shadow, shadow, shadow))
        );
        let pushed = Point::new(TEXT_AT.x + 1.0, TEXT_AT.y + 1.0);
        assert_eq!(texts(&ops), [(pushed, p.text_pressed)], "primary {primary}");
    }
}

#[test]
fn a_checked_push_button_is_sunken_over_the_dithered_face() {
    let (theme, p) = windows95();
    let ops = draw(
        &theme,
        State {
            checked: true,
            ..State::default()
        },
    );
    let (light, dark) = (p.frame_highlight, p.frame_shadow);
    assert_eq!(edge(&ops, RECT), Some((dark, dark, light, light)));
    let inner = edge(&ops, RECT.inset_all(1.0));
    assert_eq!(
        inner,
        Some((Color::BLACK, Color::BLACK, p.background, p.background))
    );
    assert!(dithered(&ops, p.background));
}

#[test]
fn other_windows95_push_buttons_keep_the_default_drawing() {
    for theme in [Windows95Theme::light(), Windows95Theme::dark()] {
        for state in states() {
            if state.flat || state.disabled || state.pressed || state.checked {
                continue;
            }
            assert_eq!(draw(&theme, state), draw_default(&theme, state));
        }
    }
}

#[test]
fn windows95_dark_draws_the_same_states() {
    let theme = Windows95Theme::dark();
    let p = theme.palette();
    let ops = draw(
        &theme,
        State {
            flat: true,
            hovered: true,
            ..State::default()
        },
    );
    let (light, dark) = (p.frame_highlight, p.frame_shadow);
    assert_eq!(edge(&ops, RECT), Some((light, light, dark, dark)));
}

#[test]
fn a_thin_edge_lands_on_whole_pixels() {
    let (theme, p) = windows95();
    let mut recorder = Recorder::default();
    let state = State {
        flat: true,
        hovered: true,
        ..State::default()
    };
    let rect = Rect::new(10.4, 9.6, 80.0, 24.0);
    theme.draw_button(&mut recorder, rect, &spec(state));
    let snapped = Rect::new(10.0, 10.0, 80.0, 24.0);
    let (light, dark) = (p.frame_highlight, p.frame_shadow);
    assert_eq!(
        edge(&recorder.ops, snapped),
        Some((light, light, dark, dark))
    );
}

#[test]
fn every_other_theme_draws_buttons_as_the_default() {
    for style in Style::ALL {
        if style == Style::Windows95 {
            continue;
        }
        for dark in [false, true] {
            let theme: Rc<dyn Theme> = style.theme(dark);
            for state in states() {
                let own_flat = matches!(style, Style::Plasma | Style::Material);
                if own_flat && state.flat {
                    continue;
                }
                assert_eq!(
                    draw(theme.as_ref(), state),
                    draw_default(theme.as_ref(), state),
                    "{style:?} dark {dark}"
                );
            }
        }
    }
}

fn plasma() -> (PlasmaTheme, Palette) {
    let theme = PlasmaTheme::light();
    let palette = theme.palette();
    (theme, palette)
}

#[test]
fn a_plasma_flat_button_at_rest_is_only_its_text() {
    let (theme, p) = plasma();
    let ops = draw(
        &theme,
        State {
            flat: true,
            ..State::default()
        },
    );
    assert_eq!(ops, [Op::Text("Button".into(), TEXT_AT, p.text)]);
}

#[test]
fn a_shown_plasma_flat_button_looks_like_a_push_button() {
    for theme in [PlasmaTheme::light(), PlasmaTheme::dark()] {
        for state in states() {
            if !state.flat || state.disabled {
                continue;
            }
            if !(state.hovered || state.pressed || state.checked) {
                continue;
            }
            let push = State {
                flat: false,
                ..state
            };
            assert_eq!(draw(&theme, state), draw_default(&theme, push));
        }
    }
}

#[test]
fn a_hovered_plasma_flat_button_is_filled() {
    let (theme, _) = plasma();
    let ops = draw(
        &theme,
        State {
            flat: true,
            hovered: true,
            ..State::default()
        },
    );
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::FillRound(rect, _) if *rect == RECT)),
        "filled over the whole button: {ops:?}"
    );
}

#[test]
fn a_focused_plasma_flat_button_is_shown() {
    let (theme, _) = plasma();
    let mut focused = spec(State {
        flat: true,
        ..State::default()
    });
    focused.focused = true;
    let mut recorder = Recorder::default();
    theme.draw_button(&mut recorder, RECT, &focused);
    let mut push = focused.clone();
    push.flat = false;
    let mut expected = Recorder::default();
    svision_core::draw_button(&theme, &mut expected, RECT, &push);
    assert_eq!(recorder.ops, expected.ops);
}

#[test]
fn a_disabled_plasma_flat_button_is_only_muted_text() {
    let (theme, p) = plasma();
    let state = State {
        flat: true,
        disabled: true,
        hovered: true,
        pressed: true,
        checked: true,
        ..State::default()
    };
    let ops = draw(&theme, state);
    assert_eq!(ops, [Op::Text("Button".into(), TEXT_AT, p.text_muted)]);
}

#[test]
fn plasma_push_buttons_keep_the_default_drawing() {
    for theme in [PlasmaTheme::light(), PlasmaTheme::dark()] {
        for state in states() {
            if !state.flat {
                assert_eq!(draw(&theme, state), draw_default(&theme, state));
            }
        }
    }
}

fn material() -> (MaterialTheme, Palette) {
    let theme = MaterialTheme::light();
    let palette = theme.palette();
    (theme, palette)
}

/// Helper: a pill over the whole button.
const PILL: f32 = 12.0;

#[test]
fn a_material_flat_button_at_rest_is_its_text_in_primary() {
    let (theme, p) = material();
    let ops = draw(
        &theme,
        State {
            flat: true,
            ..State::default()
        },
    );
    assert_eq!(ops, [Op::Text("Button".into(), TEXT_AT, p.accent)]);
}

#[test]
fn a_hovered_material_flat_button_gets_an_8_percent_state_layer() {
    let (theme, p) = material();
    let ops = draw(
        &theme,
        State {
            flat: true,
            hovered: true,
            ..State::default()
        },
    );
    assert_eq!(
        ops,
        [
            Op::FillRound(RECT, p.accent.with_alpha(20)),
            Op::Text("Button".into(), TEXT_AT, p.accent),
        ]
    );
}

#[test]
fn a_pressed_material_flat_button_gets_a_10_percent_state_layer() {
    let (theme, p) = material();
    let state = State {
        flat: true,
        hovered: true,
        pressed: true,
        ..State::default()
    };
    let ops = draw(&theme, state);
    assert_eq!(ops[0], Op::FillRound(RECT, p.accent.with_alpha(26)));
}

#[test]
fn a_checked_material_flat_button_sits_on_the_secondary_container() {
    for (theme, container, on_container) in [
        (MaterialTheme::light(), 0xE8DEF8, 0x1D192B),
        (MaterialTheme::dark(), 0x4A4458, 0xE8DEF8),
    ] {
        let ops = draw(
            &theme,
            State {
                flat: true,
                checked: true,
                ..State::default()
            },
        );
        let (container, on) = (Color::hex(container), Color::hex(on_container));
        assert_eq!(
            ops,
            [
                Op::FillRound(RECT, container),
                Op::Text("Button".into(), TEXT_AT, on),
            ]
        );
        let state = State {
            flat: true,
            checked: true,
            hovered: true,
            ..State::default()
        };
        let ops = draw(&theme, state);
        assert_eq!(
            ops[1],
            Op::FillRound(RECT, on.with_alpha(20)),
            "its own state layer"
        );
    }
}

#[test]
fn a_focused_material_flat_button_gets_a_ring() {
    let (theme, p) = material();
    let mut focused = spec(State {
        flat: true,
        ..State::default()
    });
    focused.focused = true;
    let mut recorder = Recorder::default();
    theme.draw_button(&mut recorder, RECT, &focused);
    assert_eq!(
        recorder.ops[0],
        Op::FillRound(RECT, p.accent.with_alpha(26))
    );
    assert_eq!(
        recorder.ops[1],
        Op::StrokeRound(RECT.inset_all(1.0), p.focus)
    );
}

#[test]
fn a_disabled_material_flat_button_is_its_text_at_38_percent() {
    let (theme, p) = material();
    let state = State {
        flat: true,
        disabled: true,
        hovered: true,
        pressed: true,
        checked: true,
        ..State::default()
    };
    let ops = draw(&theme, state);
    assert_eq!(
        ops,
        [Op::Text("Button".into(), TEXT_AT, p.text.with_alpha(97))]
    );
}

#[test]
fn material_flat_buttons_are_pills_and_push_buttons_unchanged() {
    struct Radii(Vec<f32>);
    impl Painter for Radii {
        fn begin_frame(&mut self, _size: Size) {}
        fn clear(&mut self, _color: Color) {}
        fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
        fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
        fn fill_round_rect(&mut self, _rect: Rect, radius: f32, _color: Color) {
            self.0.push(radius);
        }
        fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
        fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
        fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
        fn push_clip(&mut self, _rect: Rect) {}
        fn pop_clip(&mut self) {}
    }
    impl TextRasterizer for Radii {
        fn draw_text(&mut self, _text: &str, _origin: Point, _font: &FontSpec, _color: Color) {}
    }
    for theme in [MaterialTheme::light(), MaterialTheme::dark()] {
        let mut radii = Radii(Vec::new());
        let state = State {
            flat: true,
            hovered: true,
            ..State::default()
        };
        theme.draw_button(&mut radii, RECT, &spec(state));
        assert_eq!(radii.0, [PILL], "half the height");
        for state in states() {
            if !state.flat {
                assert_eq!(draw(&theme, state), draw_default(&theme, state));
            }
        }
    }
}
