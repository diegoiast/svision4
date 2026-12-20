// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The desktop's look, read from the system's own settings: which style
//! fits it, whether it is dark, and its UI font.
//!
//! An application calls [`detect`] once, and gives the result to its themes
//! ([`DesktopLook::style_or`], [`Style::theme_sized`]). Whatever cannot be
//! read is `None`: the application then picks its own default.
//!
//! Icons: [`find_icon`] looks in the folders the application adds with
//! [`add_icon_dir`], then in the desktop's icon theme (Linux).
//!
//! - Windows: the registry (light or dark) and the message font, from
//!   PowerShell.
//! - macOS: `defaults` (light or dark); the system font is not named, so
//!   only its usual size is known.
//! - Linux and the BSDs: the desktop named by `XDG_CURRENT_DESKTOP`. KDE
//!   Plasma: `kdeglobals`. GNOME (and Unity, Budgie): `gsettings`.

mod icons;

pub use icons::{add_icon_dir, find_icon};

use std::{rc::Rc, sync::OnceLock};

use svision_core::{DEFAULT_FONT_SIZE, DefaultFace, Style, Theme, set_default_face};

/// The desktop's font: its family, its size in points, and its face.
#[derive(Clone, Debug, PartialEq)]
pub struct DesktopFont {
    /// The family's name, as the system names it (`"Noto Sans"`).
    pub family: Option<String>,
    /// The size, in points (1 pt is 1/72 inch).
    pub size_pt: Option<f32>,
    /// Whether the face is bold.
    pub bold: bool,
    /// Whether the face is italic.
    pub italic: bool,
}

/// What the desktop looks like. Each part is `None` when it is not known.
#[derive(Clone, Debug, PartialEq)]
pub struct DesktopLook {
    /// The theme style that fits the desktop.
    pub style: Option<Style>,
    /// Whether the desktop is dark.
    pub dark: Option<bool>,
    /// The UI font.
    pub font: Option<DesktopFont>,
    /// The icon theme's name (`"breeze"`, `"Yaru"`), as XDG icon lookups
    /// use it.
    pub icon_theme: Option<String>,
}

impl DesktopLook {
    /// Nothing known.
    pub const UNKNOWN: DesktopLook = DesktopLook {
        style: None,
        dark: None,
        font: None,
        icon_theme: None,
    };

    /// The style to use: the desktop's, or `fallback` when it is not known.
    pub fn style_or(&self, fallback: Style) -> Style {
        self.style.unwrap_or(fallback)
    }

    /// The font size in pixels, at 96 dpi, if the desktop names one.
    pub fn font_size_px(&self) -> Option<f32> {
        self.font
            .as_ref()
            .and_then(|font| font.size_pt)
            .map(points_to_pixels)
    }

    /// The font size, in the window's pixels, on a screen scaled by `scale`:
    /// the desktop's size, scaled as Qt scales its fonts, or the theme's own
    /// size where the desktop names none.
    pub fn font_size(&self, scale: f32) -> f32 {
        self.font_size_px()
            .map_or(DEFAULT_FONT_SIZE, |px| px * scale)
    }

    /// The file of the icon called `name` (`"document-open"`), at `size`
    /// pixels, from the desktop's icon theme and the ones it inherits, as
    /// the XDG icon theme specification finds it. `None` when no theme has
    /// it, or on a platform without XDG icon themes (Windows, macOS).
    pub fn find_icon(&self, name: &str, size: u16) -> Option<std::path::PathBuf> {
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let theme = self.icon_theme.as_deref().unwrap_or("hicolor");
            freedesktop_icons::lookup(name)
                .with_size(size)
                .with_theme(theme)
                .with_cache()
                .find()
        }
        #[cfg(not(all(unix, not(target_os = "macos"))))]
        {
            let _ = (name, size);
            None
        }
    }

    /// The theme this desktop calls for: its style, its light or dark
    /// scheme, and its font size at `scale`. Material, light, and the theme's
    /// own size where the desktop does not say.
    pub fn theme(&self, scale: f32) -> Rc<dyn Theme> {
        self.style_or(Style::Material)
            .theme_sized(self.dark.unwrap_or(false), self.font_size(scale))
    }
}

/// The desktop's look, detected once. Its font becomes the default face
/// ([`svision_core::set_default_face`]), so the rasterizers draw with it:
/// this is called by `svision-winit`'s `run` before any window is made.
pub fn look() -> &'static DesktopLook {
    static LOOK: OnceLock<DesktopLook> = OnceLock::new();
    LOOK.get_or_init(|| {
        let look = detect();
        if let Some(font) = &look.font {
            set_default_face(DefaultFace {
                family: font.family.clone(),
                bold: font.bold,
                italic: font.italic,
            });
        }
        look
    })
}

/// Points to pixels at the 96 dpi that toolkits assume.
pub fn points_to_pixels(points: f32) -> f32 {
    points * 96.0 / 72.0
}

/// Reads the desktop's look. Never fails: what cannot be read is `None`.
pub fn detect() -> DesktopLook {
    #[cfg(windows)]
    return windows::detect();
    #[cfg(target_os = "macos")]
    return macos::detect();
    #[cfg(all(unix, not(target_os = "macos")))]
    return linux::detect();
    #[cfg(not(any(windows, unix)))]
    return DesktopLook::UNKNOWN;
}

/// The value of `key` in the `[section]` of an INI file (as KDE writes
/// them), without its spaces around `=`.
pub fn ini_value<'a>(text: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let mut in_section = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            in_section = name == section;
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((k, v)) = line.split_once('=')
            && k.trim() == key
        {
            return Some(v.trim());
        }
    }
    None
}

/// A font as KDE writes it (Qt's font string): `Noto Sans,10,-1,5,400,0,0,0,0,0`:
/// the family, the size in points, then the weight and the italic flag (the
/// fifth and sixth fields). Qt 6 weighs bold 700; Qt 5, 75 (0 to 99).
pub fn parse_kde_font(value: &str) -> Option<DesktopFont> {
    let fields: Vec<&str> = value.split(',').map(str::trim).collect();
    let family = *fields.first()?;
    let size_pt = fields.get(1).and_then(|size| size.parse::<f32>().ok());
    let weight = fields.get(4).and_then(|weight| weight.parse::<u32>().ok());
    let bold = weight.is_some_and(|weight| {
        if weight > 99 {
            weight >= 600
        } else {
            weight >= 63
        }
    });
    let italic = fields.get(5).is_some_and(|flag| *flag == "1");
    Some(DesktopFont {
        family: (!family.is_empty()).then(|| family.to_string()),
        size_pt,
        bold,
        italic,
    })
}

/// A font as GNOME's `font-name` writes it: `'Cantarell Bold 11'`: the
/// family, then the size in points, last. Style words after the family
/// (`Bold`, `Italic`) are the face, not part of the name.
pub fn parse_gnome_font(value: &str) -> Option<DesktopFont> {
    let value = value.trim().trim_matches('\'');
    let (family, size) = value.rsplit_once(' ')?;
    let size_pt = size.trim().parse::<f32>().ok()?;
    let (family, bold, italic) = split_face(family.trim());
    Some(DesktopFont {
        family: Some(family),
        size_pt: Some(size_pt),
        bold,
        italic,
    })
}

/// Splits the style words off the end of a family name: `"Sans Serif Bold"`
/// is `"Sans Serif"`, bold. The weights other than bold are dropped too.
fn split_face(name: &str) -> (String, bool, bool) {
    let mut words: Vec<&str> = name.split_whitespace().collect();
    let (mut bold, mut italic) = (false, false);
    while let Some(word) = words.last() {
        match word.to_ascii_lowercase().as_str() {
            "bold" | "black" | "heavy" => bold = true,
            "italic" | "oblique" => italic = true,
            "regular" | "book" | "light" | "medium" | "semibold" | "thin" => {}
            _ => break,
        }
        words.pop();
    }
    (words.join(" "), bold, italic)
}

/// Whether a colour scheme or theme name is a dark one: `BreezeDark`,
/// `Adwaita-dark`.
pub fn is_dark_name(name: &str) -> bool {
    name.to_ascii_lowercase().contains("dark")
}

/// The style for a desktop, from `XDG_CURRENT_DESKTOP` (a list separated by
/// `:`), or `None` when it is not one with its own style here.
pub fn style_for_desktops(desktops: &str) -> Option<Style> {
    let names: Vec<String> = desktops
        .split(':')
        .map(|name| name.trim().to_ascii_uppercase())
        .collect();
    if names.iter().any(|name| name.contains("KDE")) {
        Some(Style::Plasma)
    } else if names
        .iter()
        .any(|name| matches!(name.as_str(), "GNOME" | "UNITY" | "BUDGIE"))
    {
        Some(Style::Gnome)
    } else {
        None
    }
}

/// The user's settings directory: `$XDG_CONFIG_HOME`, or `~/.config`.
#[cfg(all(unix, not(target_os = "macos")))]
fn config_dir() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
}

/// Runs a program and returns its standard output, if it succeeded.
#[cfg(any(windows, unix))]
fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = std::process::Command::new(program)
        .args(args)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(all(unix, not(target_os = "macos")))]
mod linux {
    use super::*;

    pub fn detect() -> DesktopLook {
        let desktops = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let style = style_for_desktops(&desktops);
        let kde = desktops.to_ascii_uppercase().contains("KDE");
        let (dark, font, icon_theme) = if kde {
            kde_look()
        } else if style == Some(Style::Gnome) {
            gnome_look()
        } else {
            (None, None, None)
        };
        DesktopLook {
            style,
            dark,
            font,
            icon_theme,
        }
    }

    fn kde_look() -> (Option<bool>, Option<DesktopFont>, Option<String>) {
        let Some(path) = config_dir().map(|dir| dir.join("kdeglobals")) else {
            return (None, None, None);
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return (None, None, None);
        };
        // KDE writes no ColorScheme while it uses its default, the light one.
        let dark = Some(ini_value(&text, "General", "ColorScheme").is_some_and(is_dark_name));
        let font = ini_value(&text, "General", "font")
            .and_then(parse_kde_font)
            .or_else(kde_font_from_tool)
            .or_else(|| parse_kde_font(PLASMA_DEFAULT_FONT));
        // Plasma's icon theme while the user has not picked one.
        let icon_theme = ini_value(&text, "Icons", "Theme")
            .map(str::to_string)
            .unwrap_or_else(|| "breeze".to_string());
        (dark, font, Some(icon_theme))
    }

    /// Plasma's own default font, used while the user has not picked one.
    const PLASMA_DEFAULT_FONT: &str = "Noto Sans,10";

    /// The font KDE reports through `kreadconfig6`, when it names one.
    fn kde_font_from_tool() -> Option<DesktopFont> {
        let out = run(
            "kreadconfig6",
            &[
                "--file",
                "kdeglobals",
                "--group",
                "General",
                "--key",
                "font",
            ],
        )?;
        parse_kde_font(out.trim()).filter(|font| font.family.is_some() && font.size_pt.is_some())
    }

    fn gnome_look() -> (Option<bool>, Option<DesktopFont>, Option<String>) {
        let scheme = run(
            "gsettings",
            &["get", "org.gnome.desktop.interface", "color-scheme"],
        );
        let dark = match scheme.as_deref().map(str::trim) {
            Some("'prefer-dark'") => Some(true),
            Some("'prefer-light'") | Some("'default'") => Some(false),
            _ => None,
        };
        let font = run(
            "gsettings",
            &["get", "org.gnome.desktop.interface", "font-name"],
        )
        .and_then(|value| parse_gnome_font(&value));
        let icon_theme = run(
            "gsettings",
            &["get", "org.gnome.desktop.interface", "icon-theme"],
        )
        .map(|value| value.trim().trim_matches('\'').to_string())
        .filter(|name| !name.is_empty());
        (dark, font, icon_theme)
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;

    /// The size of the system font on macOS (the Mac's "Font" default).
    const SYSTEM_FONT_PT: f32 = 13.0;

    pub fn detect() -> DesktopLook {
        // The key is only present in dark mode.
        let dark = Some(
            run("defaults", &["read", "-g", "AppleInterfaceStyle"])
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("dark")),
        );
        DesktopLook {
            style: Some(Style::MacOS),
            dark,
            font: Some(DesktopFont {
                family: None,
                size_pt: Some(SYSTEM_FONT_PT),
                bold: false,
                italic: false,
            }),
            icon_theme: None,
        }
    }
}

#[cfg(windows)]
mod windows {
    use super::*;

    pub fn detect() -> DesktopLook {
        // AppsUseLightTheme is 0x0 in dark mode.
        let dark = run(
            "reg",
            &[
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ],
        )
        .and_then(|out| parse_reg_dword(&out))
        .map(|light| light == 0);
        DesktopLook {
            // Windows 10 and 11 share the Fluent look used here.
            style: Some(Style::Windows11),
            dark,
            font: message_font(),
            icon_theme: None,
        }
    }

    /// The message font: its name and size, from PowerShell.
    fn message_font() -> Option<DesktopFont> {
        let script = "Add-Type -AssemblyName System.Drawing; \
            $f = [System.Drawing.SystemFonts]::MessageBoxFont; \
            Write-Output ($f.Name + '|' + $f.SizeInPoints.ToString([Globalization.CultureInfo]::InvariantCulture) + '|' + $f.Bold + '|' + $f.Italic)";
        let out = run("powershell", &["-NoProfile", "-Command", script])?;
        let mut parts = out.trim().split('|');
        let family = parts.next()?;
        let size = parts.next()?;
        let bold = parts.next() == Some("True");
        let italic = parts.next() == Some("True");
        Some(DesktopFont {
            family: Some(family.to_string()),
            size_pt: size.parse::<f32>().ok(),
            bold,
            italic,
        })
    }

    /// The number in a `reg query` line such as `    AppsUseLightTheme    REG_DWORD    0x1`.
    fn parse_reg_dword(out: &str) -> Option<u32> {
        let value = out.split_whitespace().last()?;
        u32::from_str_radix(value.strip_prefix("0x")?, 16).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn an_icon_is_found_in_the_icon_theme() {
        // Needs Breeze installed (Plasma's theme): skipped where it is not.
        let look = DesktopLook {
            icon_theme: Some("breeze".to_string()),
            ..DesktopLook::UNKNOWN
        };
        let Some(path) = look.find_icon("document-open", 16) else {
            return;
        };
        assert!(path.exists(), "{path:?}");
        assert!(path.to_string_lossy().contains("breeze"), "{path:?}");
    }

    #[test]
    fn kde_font_is_family_then_size() {
        let font = parse_kde_font("Noto Sans,10,-1,5,50,0,0,0,0,0").unwrap();
        assert_eq!(font.family.as_deref(), Some("Noto Sans"));
        assert_eq!(font.size_pt, Some(10.0));
    }

    #[test]
    fn gnome_font_is_family_then_size_last() {
        let font = parse_gnome_font("'Cantarell 11'").unwrap();
        assert_eq!(font.family.as_deref(), Some("Cantarell"));
        assert_eq!(font.size_pt, Some(11.0));
        // gsettings pads the name with spaces: `'Noto Sans  10'`.
        let font = parse_gnome_font("'Noto Sans  10'").unwrap();
        assert_eq!(font.family.as_deref(), Some("Noto Sans"));
        assert_eq!(font.size_pt, Some(10.0));
        let font = parse_gnome_font("'Sans Serif Bold 9.5'").unwrap();
        assert_eq!(font.family.as_deref(), Some("Sans Serif"));
        assert!(font.bold && !font.italic);
        assert_eq!(font.size_pt, Some(9.5));
    }

    #[test]
    fn kde_font_face_is_its_weight_and_italic_flag() {
        // Qt 6 weighs bold 700, normal 400.
        let font = parse_kde_font("Noto Sans,10,-1,5,700,1,0,0,0,0").unwrap();
        assert!(font.bold && font.italic);
        let font = parse_kde_font("Noto Sans,10,-1,5,400,0,0,0,0,0").unwrap();
        assert!(!font.bold && !font.italic);
        // Qt 5 weighs bold 75.
        let font = parse_kde_font("Noto Sans,10,-1,5,75,0,0,0,0,0").unwrap();
        assert!(font.bold && !font.italic);
    }

    #[test]
    fn gnome_style_words_are_the_face_not_the_family() {
        let font = parse_gnome_font("'Cantarell Bold Italic 11'").unwrap();
        assert_eq!(font.family.as_deref(), Some("Cantarell"));
        assert!(font.bold && font.italic);
        let font = parse_gnome_font("'Cantarell Light 11'").unwrap();
        assert_eq!(font.family.as_deref(), Some("Cantarell"));
        assert!(!font.bold && !font.italic);
    }

    #[test]
    fn gnome_font_without_a_size_is_none() {
        assert!(parse_gnome_font("'Cantarell'").is_none());
    }

    #[test]
    fn ini_value_is_read_from_its_section_only() {
        let text = "[Colors:Window]\nColorScheme=Wrong\n\n[General]\nColorScheme = BreezeDark\nfont=Hack,9\n";
        assert_eq!(
            ini_value(text, "General", "ColorScheme"),
            Some("BreezeDark")
        );
        assert_eq!(ini_value(text, "General", "font"), Some("Hack,9"));
        assert_eq!(ini_value(text, "General", "missing"), None);
    }

    #[test]
    fn dark_schemes_are_recognised_by_name() {
        assert!(is_dark_name("BreezeDark"));
        assert!(is_dark_name("Adwaita-dark"));
        assert!(!is_dark_name("BreezeClassic"));
    }

    #[test]
    fn desktops_map_to_styles() {
        assert_eq!(style_for_desktops("KDE"), Some(Style::Plasma));
        assert_eq!(style_for_desktops("ubuntu:GNOME"), Some(Style::Gnome));
        assert_eq!(style_for_desktops("XFCE"), None);
        assert_eq!(style_for_desktops(""), None);
    }

    #[test]
    fn unknown_style_falls_back_to_the_given_one() {
        let look = DesktopLook::UNKNOWN;
        assert_eq!(look.style_or(Style::Material), Style::Material);
    }

    #[test]
    fn points_are_pixels_at_96_dpi() {
        let look = DesktopLook {
            style: None,
            dark: None,
            font: Some(DesktopFont {
                family: None,
                size_pt: Some(9.0),
                bold: false,
                italic: false,
            }),
            icon_theme: None,
        };
        assert_eq!(look.font_size_px(), Some(12.0));
    }
}
