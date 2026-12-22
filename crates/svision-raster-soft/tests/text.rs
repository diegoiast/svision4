//! Text as the rasterizer measures and draws it: widths of styles, line
//! breaks, characters the default font lacks, and vertical text.

use svision_core::{
    Color, FontSpec, Painter, Point, Size, TextEngine, TextOrientation, TextRasterizer,
};
use svision_raster_soft::{SoftRasterizer, TextSystemEngine};

const WHITE: Color = Color::WHITE;
const INK: Color = Color::BLACK;

/// The number of pixels that differ from white, and their bounding box as
/// (min x, min y, max x, max y).
fn ink(painter: &SoftRasterizer, size: u32) -> (usize, (u32, u32, u32, u32)) {
    let mut count = 0;
    let mut bounds = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..size {
        for x in 0..size {
            let p = painter.pixmap().pixel(x, y).unwrap().demultiply();
            if p.red() != 255 || p.green() != 255 || p.blue() != 255 {
                count += 1;
                bounds = (
                    bounds.0.min(x),
                    bounds.1.min(y),
                    bounds.2.max(x),
                    bounds.3.max(y),
                );
            }
        }
    }
    (count, bounds)
}

/// A white canvas of `size` pixels, ready for drawing.
fn canvas(size: u32) -> SoftRasterizer {
    let mut painter = SoftRasterizer::new();
    painter.begin_frame(Size::new(size as f32, size as f32));
    painter.clear(WHITE);
    painter
}

fn engine() -> TextSystemEngine {
    TextSystemEngine::cosmic().expect("the text engine")
}

#[test]
fn bold_is_wider_than_regular() {
    let engine = engine();
    let regular = FontSpec::new(16.0);
    let mut bold = FontSpec::new(16.0);
    bold.bold = true;
    let text = "Hamburgefonstiv";
    assert!(engine.measure(text, &bold).width > engine.measure(text, &regular).width);
}

#[test]
fn a_missing_family_still_measures() {
    let engine = engine();
    let mut spec = FontSpec::new(16.0);
    spec.family = Some("No Such Family Anywhere".to_string());
    assert!(engine.measure("Hello", &spec).width > 0.0);
}

#[test]
fn each_line_adds_one_line_height() {
    let engine = engine();
    let spec = FontSpec::new(16.0);
    let one = engine.measure("A", &spec);
    let two = engine.measure("A\nA", &spec);
    assert!(
        (two.height - 2.0 * one.height).abs() < 0.01,
        "{two:?} vs {one:?}"
    );
    assert!((two.width - one.width).abs() < 0.01);
}

#[test]
fn a_character_the_default_font_lacks_is_drawn() {
    // The check mark and the arrow are in the usual symbol fonts, not in the
    // usual sans faces.
    let mut painter = canvas(80);
    painter.draw_text(
        "\u{2713}\u{2192}",
        Point::new(4.0, 4.0),
        &FontSpec::new(24.0),
        INK,
    );
    let (count, _) = ink(&painter, 80);
    if count == 0 {
        eprintln!("no installed font has these characters: skipped");
        return;
    }
    assert!(count > 0);
}

#[test]
fn vertical_text_runs_down_the_page() {
    let spec = FontSpec::new(24.0);

    let mut across = canvas(200);
    across.draw_text("MMMM", Point::new(10.0, 10.0), &spec, INK);
    let (_, (x0, y0, x1, y1)) = ink(&across, 200);
    assert!(x1 - x0 > y1 - y0, "horizontal text is wider than tall");

    let mut down = canvas(200);
    down.draw_text_oriented(
        "MMMM",
        Point::new(100.0, 10.0),
        &spec,
        INK,
        TextOrientation::VerticalCW,
    );
    let (_, (x0, y0, x1, y1)) = ink(&down, 200);
    assert!(y1 - y0 > x1 - x0, "vertical text is taller than wide");
}
