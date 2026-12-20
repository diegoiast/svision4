use std::{cell::RefCell, collections::HashMap, env, fs, path::PathBuf, rc::Rc};

use fontdue::{Font, FontSettings};
use svision_core::{DefaultFace, FontSpec, Size, TextEngine};

/// Loads the default UI font: the default face (see
/// [`svision_core::set_default_face`]) if it is found, else a platform font.
pub fn load_default_font() -> Option<Rc<Font>> {
    let face = svision_core::default_face();
    if let Some(font) = face
        .family
        .as_deref()
        .and_then(|family| load_face(family, face.bold, face.italic))
    {
        return Some(font);
    }
    for path in font_candidates() {
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        if let Ok(font) = Font::from_bytes(bytes, FontSettings::default()) {
            return Some(Rc::new(font));
        }
    }
    None
}

/// The font of a family the system names (`"Noto Sans"`), in its regular
/// face. See [`load_face`].
pub fn load_font_family(family: &str) -> Option<Rc<Font>> {
    load_face(family, false, false)
}

/// The font of a family the system names, in the bold and italic face
/// asked for, found with fontconfig (`fc-match`) on Unix. `None` when the
/// family is not installed (fontconfig would substitute another, which is
/// refused).
#[cfg(not(windows))]
pub fn load_face(family: &str, bold: bool, italic: bool) -> Option<Rc<Font>> {
    let mut pattern = family.to_string();
    if bold {
        pattern.push_str(":bold");
    }
    if italic {
        pattern.push_str(":italic");
    }
    let output = std::process::Command::new("fc-match")
        .args(["--format=%{file}\t%{family}", &pattern])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let (path, families) = line.split_once('\t')?;
    if !families
        .split(',')
        .any(|name| name.trim().eq_ignore_ascii_case(family))
    {
        return None;
    }
    let bytes = fs::read(PathBuf::from(path)).ok()?;
    Font::from_bytes(bytes, FontSettings::default())
        .ok()
        .map(Rc::new)
}

/// The font of a family the system names. Windows has no fontconfig, so no
/// family is looked up there and the default font is used.
#[cfg(windows)]
pub fn load_face(_family: &str, _bold: bool, _italic: bool) -> Option<Rc<Font>> {
    None
}

fn font_candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();

    if let Ok(windir) = env::var("WINDIR") {
        let fonts = PathBuf::from(windir).join("Fonts");
        paths.push(fonts.join("segoeui.ttf"));
        paths.push(fonts.join("arial.ttf"));
        paths.push(fonts.join("tahoma.ttf"));
    }

    paths.push(PathBuf::from("C:/Windows/Fonts/segoeui.ttf"));
    paths.push(PathBuf::from("C:/Windows/Fonts/arial.ttf"));

    #[cfg(target_os = "linux")]
    {
        paths.push(PathBuf::from(
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ));
        paths.push(PathBuf::from(
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ));
        paths.push(PathBuf::from("/usr/share/fonts/TTF/DejaVuSans.ttf"));
    }

    #[cfg(target_os = "macos")]
    {
        paths.push(PathBuf::from(
            "/System/Library/Fonts/Supplemental/Arial.ttf",
        ));
        paths.push(PathBuf::from("/Library/Fonts/Arial.ttf"));
    }

    paths
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct FaceKey {
    family: String,
    bold: bool,
    italic: bool,
}

/// The faces a rasterizer draws and measures with: the default face, and the
/// others a [`FontSpec`] asks for (another family, bold or italic), loaded
/// once each.
pub struct FaceCache {
    base: Rc<Font>,
    default: DefaultFace,
    faces: RefCell<HashMap<FaceKey, Rc<Font>>>,
}

impl FaceCache {
    /// The cache for the default font, or `None` when no font is found.
    pub fn new() -> Option<Self> {
        let base = load_default_font()?;
        Some(Self {
            base,
            default: svision_core::default_face(),
            faces: RefCell::new(HashMap::new()),
        })
    }

    /// A cache that draws everything with `font`, whatever the spec asks.
    pub fn with_base(font: Rc<Font>) -> Self {
        Self {
            base: font,
            default: DefaultFace::default(),
            faces: RefCell::new(HashMap::new()),
        }
    }

    /// The default face.
    pub fn base(&self) -> &Font {
        &self.base
    }

    /// The face `spec` asks for. Its family, and bold or italic, are the
    /// spec's, or the default's where it names none. When the family is not
    /// installed, or has no such face, the default face is used.
    pub fn face(&self, spec: &FontSpec) -> Rc<Font> {
        let family = spec.family.clone().or_else(|| self.default.family.clone());
        let bold = spec.bold || self.default.bold;
        let italic = spec.italic || self.default.italic;
        let Some(family) = family else {
            return self.base.clone();
        };
        let key = FaceKey {
            family,
            bold,
            italic,
        };
        if let Some(face) = self.faces.borrow().get(&key) {
            return face.clone();
        }
        let face = load_face(&key.family, bold, italic).unwrap_or_else(|| self.base.clone());
        self.faces.borrow_mut().insert(key, face.clone());
        face
    }
}

/// [`TextEngine`] backed by fontdue metrics.
#[derive(Clone)]
pub struct FontdueTextEngine {
    faces: Rc<FaceCache>,
}

impl FontdueTextEngine {
    pub fn new() -> Option<Self> {
        FaceCache::new().map(|faces| Self {
            faces: Rc::new(faces),
        })
    }

    pub fn from_font(font: Rc<Font>) -> Self {
        Self {
            faces: Rc::new(FaceCache::with_base(font)),
        }
    }

    pub(crate) fn from_faces(faces: Rc<FaceCache>) -> Self {
        Self { faces }
    }

    /// The default face.
    pub fn font(&self) -> &Font {
        self.faces.base()
    }
}

impl TextEngine for FontdueTextEngine {
    fn measure(&self, text: &str, font: &FontSpec) -> Size {
        measure_with_font(&self.faces.face(font), text, font.size)
    }
}

pub(crate) fn measure_with_font(font: &Font, text: &str, px: f32) -> Size {
    let px = px.max(1.0);
    let metrics = font.horizontal_line_metrics(px);
    let line_height = metrics
        .as_ref()
        .map(|metrics| metrics.new_line_size)
        .unwrap_or(px * 1.25)
        .max(px * 0.5);

    let mut max_width = 0.0f32;
    let mut lines = 0usize;

    for line in text.lines() {
        lines += 1;
        let mut width = 0.0f32;
        for character in line.chars() {
            width += font.metrics(character, px).advance_width;
        }
        max_width = max_width.max(width);
    }

    if lines == 0 {
        lines = 1;
    }

    Size::new(max_width, lines as f32 * line_height)
}
