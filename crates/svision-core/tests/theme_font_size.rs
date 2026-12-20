// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A style's theme takes the text size the application gives it, in both
//! appearances, and keeps the default size when none is given.

use svision_core::{DEFAULT_FONT_SIZE, Style};

#[test]
fn every_style_takes_the_text_size_it_is_given() {
    for style in Style::ALL {
        for dark in [false, true] {
            let theme = style.theme_sized(dark, 20.0);
            assert_eq!(theme.font_size(), 20.0, "{} dark={dark}", style.name());
        }
    }
}

#[test]
fn a_theme_without_a_size_has_the_default_one() {
    for style in Style::ALL {
        assert_eq!(style.theme(false).font_size(), DEFAULT_FONT_SIZE);
    }
}
