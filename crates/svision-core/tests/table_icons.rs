// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A table cell's icon is drawn before its text, and the text moves past it.
//! The sizes come from the theme's table metrics.

use svision_core::prelude::*;
use svision_core::{Icon, ImageFilter, TableCellSpec, TableRowSpec};

/// Records the icons and texts drawn, with where they are.
#[derive(Default)]
struct Drawn {
    images: Vec<Rect>,
    texts: Vec<(String, Point)>,
}

impl Painter for Drawn {
    fn begin_frame(&mut self, _size: Size) {}
    fn clear(&mut self, _color: Color) {}
    fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
    fn stroke_rect(&mut self, _rect: Rect, _color: Color, _width: f32) {}
    fn fill_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color) {}
    fn stroke_round_rect(&mut self, _rect: Rect, _radius: f32, _color: Color, _width: f32) {}
    fn fill_ellipse(&mut self, _rect: Rect, _color: Color) {}
    fn draw_line(&mut self, _from: Point, _to: Point, _color: Color, _width: f32) {}
    fn draw_image(&mut self, _image: &Image, dest: Rect, _filter: ImageFilter) {
        self.images.push(dest);
    }
    fn push_clip(&mut self, _rect: Rect) {}
    fn pop_clip(&mut self) {}
}

impl TextRasterizer for Drawn {
    fn draw_text(&mut self, text: &str, origin: Point, _font: &FontSpec, _color: Color) {
        self.texts.push((text.to_string(), origin));
    }
}

#[test]
fn an_icon_is_drawn_before_its_cells_text_and_the_text_moves_past_it() {
    let ui = Ui::new();
    let theme = ui.theme();
    let metrics = theme.table_metrics();
    let image = Image::new(1, 1, vec![0, 0, 0, 255]).expect("a pixel");
    // Cells are placed in the row by their own x, as the table view gives them.
    let rect = Rect::new(10.0, 20.0, 300.0, 30.0);
    let texts = ["Zeta".to_string(), "2".to_string()];
    let cells = [
        TableCellSpec {
            x: 0.0,
            width: 200.0,
            text: &texts[0],
            icon: Some(Icon {
                image: &image,
                size: metrics.icon_size,
            }),
        },
        TableCellSpec {
            x: 200.0,
            width: 100.0,
            text: &texts[1],
            icon: None,
        },
    ];
    let spec = TableRowSpec {
        index: 0,
        selected: false,
        alternating: false,
        font: FontSpec::new(theme.font_size()),
        cells: &cells,
    };
    let mut drawn = Drawn::default();
    theme.draw_table_row(&mut drawn, rect, &spec);

    assert_eq!(drawn.images.len(), 1, "only the first cell has an icon");
    let icon = drawn.images[0];
    assert_eq!(icon.x, metrics.cell_inset);
    assert_eq!(icon.width, metrics.icon_size);
    assert_eq!(icon.height, metrics.icon_size);

    let zeta = drawn
        .texts
        .iter()
        .find(|(text, _)| text == "Zeta")
        .expect("Zeta");
    assert_eq!(
        zeta.1.x,
        metrics.cell_inset + metrics.icon_size + metrics.icon_gap,
        "the text starts after the icon and its gap"
    );

    let two = drawn.texts.iter().find(|(text, _)| text == "2").expect("2");
    assert_eq!(
        two.1.x,
        200.0 + metrics.cell_inset,
        "a cell without an icon is not moved"
    );
}
