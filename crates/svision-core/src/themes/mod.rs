// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

pub mod gnome;
pub mod macos;
pub mod material;
pub mod plasma;
pub mod windows11;
pub mod windows95;

use std::rc::Rc;

use crate::{Palette, Theme};

/// A visual style: a family of related themes.
///
/// A style picks the implementation and the appearance. The concrete themes
/// live next to this module and own everything that differs between operating
/// systems.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    /// The modern Fluent look: rounded corners and a blue accent.
    Windows11,
    /// The classic look: square corners, silver surfaces and navy accent.
    Windows95,
    /// KDE Plasma 6 / Breeze-inspired look.
    Plasma,
    /// GNOME / Adwaita-inspired look.
    Gnome,
    /// macOS-inspired look.
    MacOS,
    /// Material-inspired look.
    Material,
}

// FIXME: This feels very hardcoded, all this module is smells like cannot
// FIXME: be upgraded, added at runtime by consumers of this library.

impl Style {
    /// All built-in styles.
    pub const ALL: [Style; 6] = [
        Style::Windows11,
        Style::Windows95,
        Style::Plasma,
        Style::Gnome,
        Style::MacOS,
        Style::Material,
    ];

    /// Display name for this style.
    pub const fn name(self) -> &'static str {
        match self {
            Style::Windows11 => "Windows 11",
            Style::Windows95 => "Windows 95",
            Style::Plasma => "Plasma",
            Style::Gnome => "GNOME",
            Style::MacOS => "macOS",
            Style::Material => "Material",
        }
    }

    /// The default palette for this style in the requested appearance.
    pub fn palette(self, dark: bool) -> Palette {
        match self {
            Style::Windows11 => {
                if dark {
                    windows11::DARK_PALETTE
                } else {
                    windows11::LIGHT_PALETTE
                }
            }
            Style::Windows95 => {
                if dark {
                    windows95::DARK_PALETTE
                } else {
                    windows95::LIGHT_PALETTE
                }
            }
            Style::Plasma => {
                if dark {
                    plasma::DARK_PALETTE
                } else {
                    plasma::LIGHT_PALETTE
                }
            }
            Style::Gnome => {
                if dark {
                    gnome::DARK_PALETTE
                } else {
                    gnome::LIGHT_PALETTE
                }
            }
            Style::MacOS => {
                if dark {
                    macos::DARK_PALETTE
                } else {
                    macos::LIGHT_PALETTE
                }
            }
            Style::Material => {
                if dark {
                    material::DARK_PALETTE
                } else {
                    material::LIGHT_PALETTE
                }
            }
        }
    }

    /// The corner radius used by this style.
    pub fn radius(self) -> f32 {
        match self {
            Style::Windows11 => windows11::RADIUS,
            Style::Windows95 => windows95::RADIUS,
            Style::Plasma => plasma::RADIUS,
            Style::Gnome => gnome::RADIUS,
            Style::MacOS => macos::RADIUS,
            Style::Material => material::RADIUS,
        }
    }

    /// The theme for this style in the requested appearance, with its text
    /// at the default size.
    pub fn theme(self, dark: bool) -> Rc<dyn Theme> {
        self.theme_sized(dark, DEFAULT_FONT_SIZE)
    }

    /// The theme for this style in the requested appearance, with its text
    /// at `font_size` pixels (see [`Theme::font_size`]).
    pub fn theme_sized(self, dark: bool, font_size: f32) -> Rc<dyn Theme> {
        match self {
            Style::Windows11 => {
                if dark {
                    Rc::new(windows11::Windows11Theme::dark().with_font_size(font_size))
                } else {
                    Rc::new(windows11::Windows11Theme::light().with_font_size(font_size))
                }
            }
            Style::Windows95 => {
                if dark {
                    Rc::new(windows95::Windows95Theme::dark().with_font_size(font_size))
                } else {
                    Rc::new(windows95::Windows95Theme::light().with_font_size(font_size))
                }
            }
            Style::Plasma => {
                if dark {
                    Rc::new(plasma::PlasmaTheme::dark().with_font_size(font_size))
                } else {
                    Rc::new(plasma::PlasmaTheme::light().with_font_size(font_size))
                }
            }
            Style::Gnome => {
                if dark {
                    Rc::new(gnome::GnomeTheme::dark().with_font_size(font_size))
                } else {
                    Rc::new(gnome::GnomeTheme::light().with_font_size(font_size))
                }
            }
            Style::MacOS => {
                if dark {
                    Rc::new(macos::MacOSTheme::dark().with_font_size(font_size))
                } else {
                    Rc::new(macos::MacOSTheme::light().with_font_size(font_size))
                }
            }
            Style::Material => {
                if dark {
                    Rc::new(material::MaterialTheme::dark().with_font_size(font_size))
                } else {
                    Rc::new(material::MaterialTheme::light().with_font_size(font_size))
                }
            }
        }
    }
}

/// The text size of the themes, in pixels, when none is given.
pub const DEFAULT_FONT_SIZE: f32 = 16.0;

/// The theme used when none is requested: Plasma, light.
pub fn default_theme() -> Rc<dyn Theme> {
    Style::Plasma.theme(false)
}
