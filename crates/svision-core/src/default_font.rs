// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The default face: the family and style of the text that a [`FontSpec`]
//! naming none is drawn in. The desktop sets it (`svision-desktop`), and the
//! rasterizers read it when they make their fonts.

use std::sync::Mutex;

/// The default face.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefaultFace {
    /// The family, as the system names it (`"Noto Sans"`); `None` for the
    /// built-in choice.
    pub family: Option<String>,
    pub bold: bool,
    pub italic: bool,
}

static DEFAULT_FACE: Mutex<DefaultFace> = Mutex::new(DefaultFace {
    family: None,
    bold: false,
    italic: false,
});

/// Sets the default face. Rasterizers made after this call use it.
pub fn set_default_face(face: DefaultFace) {
    if let Ok(mut current) = DEFAULT_FACE.lock() {
        *current = face;
    }
}

/// The default face, as last set.
pub fn default_face() -> DefaultFace {
    DEFAULT_FACE
        .lock()
        .map(|face| face.clone())
        .unwrap_or_default()
}
