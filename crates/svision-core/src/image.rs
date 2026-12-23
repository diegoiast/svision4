// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Images, and the codecs that read and write them.
//!
//! The toolkit has no image decoders of its own: an [`Image`] is plain
//! pixels, and turning files or clipboard data into one (and back) is the
//! job of [`ImageCodec`]s that the program installs in the [`Ui`]'s
//! [`ImageCodecs`] at startup: the operating system's
//! ([`ImageCodecs::add_platform`]) and any others it chooses. Nothing is
//! installed by default.
//!
//! Several codecs may handle the same format: each [`FormatSupport`] a codec
//! lists has its own priority, which the program can change per format
//! ([`ImageCodecs::set`], [`ImageCodecs::prefer`], [`ImageCodecs::disable`]).
//!
//! Decoding is two steps: find the format (from the given media type,
//! checked against the bytes, or from the bytes alone), then try that
//! format's codecs in priority order until one succeeds. Encoding uses the
//! best codec only: a failed encode is reported, not retried elsewhere,
//! since another codec would write a different file than asked for.
//!
//! [`Ui`]: crate::Ui

use std::{
    cell::RefCell,
    fmt,
    path::Path,
    rc::Rc,
    str::FromStr,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::{Color, Size};

/// Identifies an image's pixels, for renderers that cache a converted copy.
/// Never reused; clones of an [`Image`] share it, as they share the pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImageId(u64);

impl ImageId {
    fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// How an image is resampled when drawn at another size than its own
/// ([`Painter::draw_image`](crate::Painter::draw_image)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageFilter {
    /// Each screen pixel blends the image pixels around it: soft when
    /// enlarged, clean when shrunk. For photos.
    #[default]
    Smooth,
    /// Each screen pixel takes the nearest image pixel: enlarged pixels stay
    /// sharp squares. For pixel art, icons, and looking at pixels closely.
    Pixelated,
}

/// A picture: `width` × `height` pixels, each R, G, B, A bytes (alpha not
/// premultiplied), rows top to bottom.
///
/// The pixels cannot change after creation, so cloning is cheap (they are
/// shared) and a renderer's cache, keyed by [`id`](Self::id), never goes
/// stale.
#[derive(Clone)]
pub struct Image {
    width: u32,
    height: u32,
    pixels: Rc<[u8]>,
    id: ImageId,
    /// The file it was read from, by [`ImageCodecs::load`].
    source: Option<std::path::PathBuf>,
}

impl Image {
    /// The file this image was read from, if it was read from one
    /// ([`ImageCodecs::load`]).
    pub fn source(&self) -> Option<&Path> {
        self.source.as_deref()
    }

    /// Remembers `path` as the file this image came from.
    pub(crate) fn with_source(mut self, path: &Path) -> Self {
        self.source = Some(path.to_path_buf());
        self
    }

    /// An image from RGBA pixels; `pixels` must hold exactly
    /// `width * height * 4` bytes.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, ImageError> {
        let expected = (width as u64) * (height as u64) * 4;
        if pixels.len() as u64 != expected {
            return Err(ImageError::Invalid(format!(
                "{width}x{height} needs {expected} bytes of RGBA, got {}",
                pixels.len()
            )));
        }
        Ok(Self {
            width,
            height,
            pixels: pixels.into(),
            id: ImageId::next(),
            source: None,
        })
    }

    /// An image of one color.
    pub fn filled(width: u32, height: u32, color: Color) -> Self {
        let count = (width as usize) * (height as usize);
        let pixels = [color.r, color.g, color.b, color.a].repeat(count);
        Self::new(width, height, pixels).expect("sized to fit")
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn size(&self) -> Size {
        Size::new(self.width as f32, self.height as f32)
    }

    /// The RGBA bytes, rows top to bottom.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// The pixel at (`x`, `y`), or `None` outside the image.
    pub fn pixel(&self, x: u32, y: u32) -> Option<Color> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let at = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        let p = &self.pixels[at..at + 4];
        Some(Color {
            r: p[0],
            g: p[1],
            b: p[2],
            a: p[3],
        })
    }

    /// Whether any pixel is not fully opaque.
    pub fn has_transparency(&self) -> bool {
        self.pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 255)
    }

    pub fn id(&self) -> ImageId {
        self.id
    }

    /// This image blended onto `background`: fully opaque, for formats
    /// without transparency (JPEG).
    pub fn flatten(&self, background: Color) -> Image {
        let blend = |c: u8, b: u8, a: u8| {
            let (c, b, a) = (c as u32, b as u32, a as u32);
            ((c * a + b * (255 - a) + 127) / 255) as u8
        };
        let pixels = self
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                [
                    blend(p[0], background.r, p[3]),
                    blend(p[1], background.g, p[3]),
                    blend(p[2], background.b, p[3]),
                    255,
                ]
            })
            .collect();
        Image::new(self.width, self.height, pixels).expect("same size")
    }

    /// The image to write in a format without transparency: itself when
    /// opaque, flattened onto [`EncodeOptions::background`] when not, refused
    /// when there is no background (rather than silently black).
    pub fn for_opaque_format(&self, options: &EncodeOptions) -> Result<Image, ImageError> {
        if !self.has_transparency() {
            return Ok(self.clone());
        }
        match options.background {
            Some(background) => Ok(self.flatten(background)),
            None => Err(ImageError::Unsupported(
                "the format has no transparency: set EncodeOptions::background".into(),
            )),
        }
    }
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Image")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// A media (MIME) type, such as `image/png` or `image/svg+xml; charset=utf-8`:
/// the `type/subtype` part ([`essence`](Self::essence)) lower-cased, and the
/// parameters.
///
/// ```
/// use svision_core::image::MediaType;
///
/// let svg: MediaType = "Image/SVG+XML; Charset=\"UTF-8\"".parse().unwrap();
/// assert_eq!(svg.essence(), "image/svg+xml");
/// assert_eq!(svg.param("charset"), Some("UTF-8"));
/// assert!(svg.is("image/svg+xml"));
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MediaType {
    essence: String,
    params: Vec<(String, String)>,
}

impl MediaType {
    /// `type/subtype`, lower-cased.
    pub fn essence(&self) -> &str {
        &self.essence
    }

    /// A parameter's value; names are matched ignoring case.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn params(&self) -> impl Iterator<Item = (&str, &str)> {
        self.params.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Whether the essence is `essence` (ignoring case and parameters).
    pub fn is(&self, essence: &str) -> bool {
        self.essence.eq_ignore_ascii_case(essence.trim())
    }
}

impl FromStr for MediaType {
    type Err = ImageError;

    fn from_str(text: &str) -> Result<Self, ImageError> {
        let invalid = || ImageError::InvalidMediaType(text.to_string());
        let mut parts = text.split(';');
        let essence = parts.next().unwrap_or_default().trim().to_ascii_lowercase();
        let Some((kind, subtype)) = essence.split_once('/') else {
            return Err(invalid());
        };
        let token = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "!#$&-^_.+".contains(c))
        };
        if !token(kind) || !token(subtype) {
            return Err(invalid());
        }
        let mut params = Vec::new();
        for param in parts {
            let param = param.trim();
            if param.is_empty() {
                continue;
            }
            let (name, value) = param.split_once('=').ok_or_else(invalid)?;
            let name = name.trim().to_ascii_lowercase();
            if !token(&name) {
                return Err(invalid());
            }
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value);
            params.push((name, value.to_string()));
        }
        Ok(Self { essence, params })
    }
}

impl fmt::Display for MediaType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.essence)?;
        for (name, value) in &self.params {
            write!(f, "; {name}={value}")?;
        }
        Ok(())
    }
}

/// Why an image could not be read or written.
#[derive(Debug)]
pub enum ImageError {
    /// The bytes are in no format an installed codec recognizes.
    UnknownFormat,
    /// Not a valid media type.
    InvalidMediaType(String),
    /// No installed codec reads (or writes) this format.
    NoCodec {
        format: String,
        op: CodecOp,
    },
    /// Larger than the [`ImageLimits`] allow.
    TooLarge {
        width: u32,
        height: u32,
    },
    /// The format cannot hold this (alpha in JPEG, ...) or the codec does not
    /// support it.
    Unsupported(String),
    /// Malformed data, or pixels that do not match the size.
    Invalid(String),
    Io(std::io::Error),
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownFormat => f.write_str("unknown image format"),
            Self::InvalidMediaType(text) => write!(f, "invalid media type: {text:?}"),
            Self::NoCodec { format, op } => write!(f, "no codec to {op} {format}"),
            Self::TooLarge { width, height } => write!(f, "image too large: {width}x{height}"),
            Self::Unsupported(what) => write!(f, "unsupported: {what}"),
            Self::Invalid(what) => write!(f, "invalid image: {what}"),
            Self::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ImageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for ImageError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// The largest image decoders may create. A codec checks the size from the
/// header ([`check`](Self::check)) before allocating, so a broken or hostile
/// file cannot ask for gigabytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageLimits {
    pub max_width: u32,
    pub max_height: u32,
    /// Width × height.
    pub max_pixels: u64,
}

impl ImageLimits {
    pub fn check(&self, width: u32, height: u32) -> Result<(), ImageError> {
        let pixels = (width as u64) * (height as u64);
        if width > self.max_width || height > self.max_height || pixels > self.max_pixels {
            return Err(ImageError::TooLarge { width, height });
        }
        Ok(())
    }
}

impl Default for ImageLimits {
    /// 32768 pixels a side, 64 Mpx (256 MB of RGBA) in all.
    fn default() -> Self {
        Self {
            max_width: 32_768,
            max_height: 32_768,
            max_pixels: 1 << 26,
        }
    }
}

/// Settings for writing an image. Values are normalized (0.0 – 1.0), each
/// codec maps them to its own scale; `None` leaves the codec's default.
/// Settings a format has no use for are ignored.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EncodeOptions {
    /// Lossy formats (JPEG, WebP, AVIF): 0.0 smallest, 1.0 best.
    pub quality: Option<f32>,
    /// Formats with both modes (WebP, JPEG XL).
    pub lossless: Option<bool>,
    /// Effort: 0.0 fastest, 1.0 smallest file (PNG, ...).
    pub compression: Option<f32>,
    /// For formats without alpha (JPEG): blend onto this color. Without it,
    /// writing an image with transparency there is an error, rather than
    /// silently black.
    pub background: Option<Color>,
    /// Settings only one codec knows, keyed with the format or codec as a
    /// prefix (`"jpeg.progressive"`); others ignore them.
    pub extra: Vec<(String, String)>,
}

impl EncodeOptions {
    pub fn extra(&self, key: &str) -> Option<&str> {
        self.extra
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// Reading or writing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodecOp {
    Decode,
    Encode,
}

impl fmt::Display for CodecOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Decode => "decode",
            Self::Encode => "encode",
        })
    }
}

/// One format a codec handles, and how much it should be preferred for it.
///
/// ```
/// use svision_core::image::FormatSupport;
///
/// let png = FormatSupport::new("image/png").extensions(["png"]).decode().encode().priority(20);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatSupport {
    /// The media type's essence, such as `image/png`.
    pub mime: String,
    /// File extensions, without the dot.
    pub extensions: Vec<String>,
    pub decode: bool,
    pub encode: bool,
    /// The codec's suggestion; the program can change it
    /// ([`ImageCodecs::set`]). Higher wins.
    pub priority: i32,
}

impl FormatSupport {
    pub fn new(mime: &str) -> Self {
        Self {
            mime: mime.trim().to_ascii_lowercase(),
            extensions: Vec::new(),
            decode: false,
            encode: false,
            priority: 0,
        }
    }

    pub fn extensions<S: AsRef<str>>(mut self, extensions: impl IntoIterator<Item = S>) -> Self {
        self.extensions = extensions
            .into_iter()
            .map(|e| e.as_ref().trim_start_matches('.').to_ascii_lowercase())
            .collect();
        self
    }

    pub fn decode(mut self) -> Self {
        self.decode = true;
        self
    }

    pub fn encode(mut self) -> Self {
        self.encode = true;
        self
    }

    pub fn priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }
}

/// Reads and writes some image formats.
///
/// A codec says which formats it handles ([`formats`](Self::formats)); the
/// [`ImageCodecs`] registry decides which codec gets which data.
pub trait ImageCodec {
    /// A short, unique name ("png-rs", "wic"), used to change its priorities
    /// and in messages.
    fn name(&self) -> &str;

    /// The formats it reads or writes. Called once, when the codec is added;
    /// platform codecs may list what the system has installed.
    fn formats(&self) -> Vec<FormatSupport>;

    /// Recognizes one of its formats from the first bytes (magic numbers),
    /// returning which. Only formats that can be recognized this way should
    /// answer; the default recognizes nothing.
    fn sniff(&self, _head: &[u8]) -> Option<MediaType> {
        None
    }

    /// Reads an image. `mime` is the format when known (one of its own),
    /// `None` for bytes of unknown type: the codec then works out which of its
    /// formats this is. Check the size against `limits` before allocating.
    fn decode(
        &self,
        bytes: &[u8],
        mime: Option<&MediaType>,
        limits: &ImageLimits,
    ) -> Result<Image, ImageError>;

    /// Reads an image wanted `longest` pixels along its longer side, for
    /// formats that have no size of their own (vector images). The default
    /// ignores the size: [`decode`](Self::decode).
    fn decode_at(
        &self,
        bytes: &[u8],
        mime: Option<&MediaType>,
        limits: &ImageLimits,
        _longest: Option<u32>,
    ) -> Result<Image, ImageError> {
        self.decode(bytes, mime, limits)
    }

    /// Writes `image` as `mime` (one it listed as encodable).
    fn encode(
        &self,
        _image: &Image,
        mime: &MediaType,
        _options: &EncodeOptions,
    ) -> Result<Vec<u8>, ImageError> {
        Err(ImageError::NoCodec {
            format: mime.essence().to_string(),
            op: CodecOp::Encode,
        })
    }
}

/// One line of [`ImageCodecs::entries`]: a codec's priority for a format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodecEntry {
    pub codec: String,
    pub format: String,
    pub op: CodecOp,
    /// `None`: disabled.
    pub priority: Option<i32>,
}

struct Entry {
    codec: Rc<dyn ImageCodec>,
    name: String,
    format: String,
    extensions: Vec<String>,
    op: CodecOp,
    priority: Option<i32>,
    /// When it was added: among equal priorities the later wins.
    seq: u64,
}

#[derive(Default)]
struct Registry {
    /// In the order added.
    codecs: Vec<Rc<dyn ImageCodec>>,
    entries: Vec<Entry>,
    next_seq: u64,
    limits: ImageLimits,
}

impl Registry {
    /// The enabled codecs for `format` and `op`, best first.
    fn ranked(&self, format: &str, op: CodecOp) -> Vec<(&Entry, i32)> {
        let mut found: Vec<(&Entry, i32)> = self
            .entries
            .iter()
            .filter(|e| e.op == op && e.format == format)
            .filter_map(|e| e.priority.map(|p| (e, p)))
            .collect();
        found.sort_by(|(a, pa), (b, pb)| pb.cmp(pa).then(b.seq.cmp(&a.seq)));
        found
    }
}

/// The installed image codecs, and which one handles which format.
///
/// Empty until the program adds codecs; then each format has, for decoding
/// and for encoding, a list of codecs ordered by priority (higher first;
/// among equal priorities, the codec added last). Change it after adding
/// the codecs: a codec added later comes with its own suggested priorities.
///
/// ```
/// use svision_core::{image::*, Ui};
///
/// let ui = Ui::new();
/// let codecs = ui.image_codecs();
/// // codecs.add(Rc::new(PngCodec)); codecs.add(Rc::new(WicCodec)); ...
/// codecs.prefer("image/png", &["png-rs", "wic"]);
/// codecs.disable("wic", "image/gif");
/// assert!(matches!(codecs.decode(b"???", None), Err(ImageError::UnknownFormat)));
/// ```
#[derive(Default)]
pub struct ImageCodecs {
    inner: RefCell<Registry>,
}

impl ImageCodecs {
    pub fn new() -> Self {
        Self::default()
    }

    /// Installs a codec for every format it lists, with its suggested
    /// priorities. A codec with the same name is replaced.
    pub fn add(&self, codec: Rc<dyn ImageCodec>) {
        let name = codec.name().to_string();
        self.remove(&name);
        let formats = codec.formats();
        let mut inner = self.inner.borrow_mut();
        let seq = inner.next_seq;
        inner.next_seq += 1;
        for format in formats {
            let ops = [
                (format.decode, CodecOp::Decode),
                (format.encode, CodecOp::Encode),
            ];
            for op in ops.into_iter().filter(|(on, _)| *on).map(|(_, op)| op) {
                inner.entries.push(Entry {
                    codec: codec.clone(),
                    name: name.clone(),
                    format: format.mime.clone(),
                    extensions: format.extensions.clone(),
                    op,
                    priority: Some(format.priority),
                    seq,
                });
            }
        }
        inner.codecs.push(codec);
    }

    /// Installs the operating system's codecs, with their suggested
    /// priorities (0: other codecs added for a format usually outrank them).
    /// Call it at startup if the program wants them; nothing installs them
    /// otherwise.
    ///
    /// - Windows: GDI+ ("gdiplus"): BMP, GIF, JPEG, PNG, TIFF, ICO, EMF, WMF;
    ///   writes BMP, GIF, JPEG, PNG, TIFF.
    /// - macOS: ImageIO ("imageio"): whatever the system reads and writes
    ///   (PNG, JPEG, GIF, TIFF, HEIC, WebP, ...).
    /// - Linux: PNG through libpng 1.6 ("libpng") and JPEG through libjpeg
    ///   ("libjpeg", the `.so.8` or `.so.62` ABI), loaded at run time: the
    ///   program does not link them, and a library that is missing just
    ///   leaves its format out. Built with `panic = "abort"`, libjpeg is left
    ///   out too: its errors are reported by unwinding.
    pub fn add_platform(&self) {
        for codec in platform_codecs() {
            self.add(codec);
        }
    }

    /// Uninstalls a codec. Returns whether there was one by that name.
    pub fn remove(&self, codec: &str) -> bool {
        let mut inner = self.inner.borrow_mut();
        let before = inner.codecs.len();
        inner.codecs.retain(|c| c.name() != codec);
        inner.entries.retain(|e| e.name != codec);
        inner.codecs.len() != before
    }

    /// Sets a codec's priority for one format and operation; `None` disables
    /// it there. Returns whether the codec handles that (nothing changes
    /// otherwise).
    pub fn set(&self, codec: &str, format: &str, op: CodecOp, priority: Option<i32>) -> bool {
        let format = essence(format);
        let mut changed = false;
        for entry in self.inner.borrow_mut().entries.iter_mut() {
            if entry.name == codec && entry.format == format && entry.op == op {
                entry.priority = priority;
                changed = true;
            }
        }
        changed
    }

    /// Stops a codec handling a format, for reading and writing; its other
    /// formats stay. Returns whether it handled it.
    pub fn disable(&self, codec: &str, format: &str) -> bool {
        let decode = self.set(codec, format, CodecOp::Decode, None);
        let encode = self.set(codec, format, CodecOp::Encode, None);
        decode || encode
    }

    /// Puts `codecs` first for `format`, in this order, for reading and
    /// writing; the others keep their order after them. Names that do not
    /// handle the format are skipped. Enables a disabled codec it names.
    pub fn prefer(&self, format: &str, codecs: &[&str]) {
        let format = essence(format);
        for op in [CodecOp::Decode, CodecOp::Encode] {
            let top = {
                let inner = self.inner.borrow();
                inner
                    .entries
                    .iter()
                    .filter(|e| {
                        e.op == op && e.format == format && !codecs.contains(&e.name.as_str())
                    })
                    .filter_map(|e| e.priority)
                    .max()
                    .unwrap_or(0)
            };
            let count = codecs.len() as i32;
            for (rank, codec) in codecs.iter().enumerate() {
                self.set(
                    codec,
                    &format,
                    op,
                    Some(top.saturating_add(count - rank as i32)),
                );
            }
        }
    }

    /// Every codec's priority for every format, grouped by format and
    /// operation, best first: for a list of supported formats, or debugging.
    pub fn entries(&self) -> Vec<CodecEntry> {
        let inner = self.inner.borrow();
        let mut keys: Vec<(&str, CodecOp)> = inner
            .entries
            .iter()
            .map(|e| (e.format.as_str(), e.op))
            .collect();
        keys.sort_by(|a, b| {
            a.0.cmp(b.0)
                .then((a.1 == CodecOp::Encode).cmp(&(b.1 == CodecOp::Encode)))
        });
        keys.dedup();
        let mut out = Vec::new();
        for (format, op) in keys {
            let ranked = inner.ranked(format, op);
            let disabled = inner
                .entries
                .iter()
                .filter(|e| e.op == op && e.format == format && e.priority.is_none());
            for entry in ranked.iter().map(|(e, _)| *e).chain(disabled) {
                out.push(CodecEntry {
                    codec: entry.name.clone(),
                    format: entry.format.clone(),
                    op,
                    priority: entry.priority,
                });
            }
        }
        out
    }

    /// The codecs that would be tried for `format`, in order.
    pub fn chosen(&self, format: &str, op: CodecOp) -> Vec<String> {
        let format = essence(format);
        self.inner
            .borrow()
            .ranked(&format, op)
            .into_iter()
            .map(|(e, _)| e.name.clone())
            .collect()
    }

    /// Whether some codec reads (or writes) `format`.
    pub fn supports(&self, format: &str, op: CodecOp) -> bool {
        !self.chosen(format, op).is_empty()
    }

    /// The extensions (lowercase, without dots, sorted) of the formats the
    /// installed codecs can read: what a file dialog should offer.
    pub fn decodable_extensions(&self) -> Vec<String> {
        let inner = self.inner.borrow();
        let mut extensions: Vec<String> = inner
            .entries
            .iter()
            .filter(|e| e.op == CodecOp::Decode && e.priority.is_some())
            .flat_map(|e| e.extensions.iter().cloned())
            .collect();
        extensions.sort();
        extensions.dedup();
        extensions
    }

    /// The format for a file extension (`"jpg"`, `".PNG"`), from the
    /// installed codecs.
    pub fn format_for_extension(&self, extension: &str) -> Option<MediaType> {
        let extension = extension.trim_start_matches('.').to_ascii_lowercase();
        let inner = self.inner.borrow();
        let format = inner
            .entries
            .iter()
            .find(|e| e.extensions.contains(&extension))?
            .format
            .clone();
        format.parse().ok()
    }

    pub fn limits(&self) -> ImageLimits {
        self.inner.borrow().limits
    }

    pub fn set_limits(&self, limits: ImageLimits) {
        self.inner.borrow_mut().limits = limits;
    }

    /// Works out the format of `bytes`: the given type, unless the bytes are
    /// recognizably something else; from the bytes alone when no type is
    /// given. A type the bytes cannot confirm (a format without magic
    /// numbers) is trusted.
    pub fn identify(&self, bytes: &[u8], mime: Option<&str>) -> Result<MediaType, ImageError> {
        let declared = mime.map(str::parse::<MediaType>).transpose()?;
        let codecs = self.inner.borrow().codecs.clone();
        let sniffed = codecs.iter().find_map(|codec| codec.sniff(bytes));
        match (declared, sniffed) {
            // Confirmed: keep the declared one, it has the parameters.
            (Some(declared), Some(sniffed)) if declared.is(sniffed.essence()) => Ok(declared),
            (_, Some(sniffed)) => Ok(sniffed),
            (Some(declared), None) => Ok(declared),
            (None, None) => Err(ImageError::UnknownFormat),
        }
    }

    /// Reads an image. `mime` is its type when known (the clipboard, drag and
    /// drop), `None` for bytes of unknown type (a file). The format's codecs
    /// are tried in order until one succeeds; if all fail, the best one's
    /// error is returned.
    pub fn decode(&self, bytes: &[u8], mime: Option<&str>) -> Result<Image, ImageError> {
        self.decode_at(bytes, mime, None)
    }

    /// Reads an image wanted `longest` pixels along its longer side (vector
    /// formats are drawn at that size; the others keep their own).
    pub fn decode_at(
        &self,
        bytes: &[u8],
        mime: Option<&str>,
        longest: Option<u32>,
    ) -> Result<Image, ImageError> {
        let format = self.identify(bytes, mime)?;
        let (codecs, limits) = {
            let inner = self.inner.borrow();
            let codecs: Vec<Rc<dyn ImageCodec>> = inner
                .ranked(format.essence(), CodecOp::Decode)
                .into_iter()
                .map(|(e, _)| e.codec.clone())
                .collect();
            (codecs, inner.limits)
        };
        let mut first_error = None;
        for codec in codecs {
            // The registry is not borrowed here: a codec may use it.
            match codec.decode_at(bytes, Some(&format), &limits, longest) {
                Ok(image) => {
                    limits.check(image.width(), image.height())?;
                    return Ok(image);
                }
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        Err(first_error.unwrap_or(ImageError::NoCodec {
            format: format.essence().to_string(),
            op: CodecOp::Decode,
        }))
    }

    /// Writes `image` as `mime`, with the best codec for it. Not retried with
    /// another codec on failure.
    pub fn encode(
        &self,
        image: &Image,
        mime: &str,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, ImageError> {
        let format: MediaType = mime.parse()?;
        let codec = self
            .inner
            .borrow()
            .ranked(format.essence(), CodecOp::Encode)
            .first()
            .map(|(e, _)| e.codec.clone());
        let Some(codec) = codec else {
            return Err(ImageError::NoCodec {
                format: format.essence().to_string(),
                op: CodecOp::Encode,
            });
        };
        codec.encode(image, &format, options)
    }

    /// Reads an image file; the extension hints the format, the content
    /// decides. The image remembers the path ([`Image::source`]).
    pub fn load(&self, path: impl AsRef<Path>) -> Result<Image, ImageError> {
        self.load_at(path, None)
    }

    /// Reads an image file wanted `longest` pixels along its longer side;
    /// see [`decode_at`](Self::decode_at).
    pub fn load_at(
        &self,
        path: impl AsRef<Path>,
        longest: Option<u32>,
    ) -> Result<Image, ImageError> {
        let path = path.as_ref();
        let bytes = std::fs::read(path)?;
        let hint = path
            .extension()
            .and_then(|e| e.to_str())
            .and_then(|e| self.format_for_extension(e))
            .map(|m| m.to_string());
        let result = match self.decode_at(&bytes, hint.as_deref(), longest) {
            // A wrong extension: try the bytes alone.
            Err(ImageError::NoCodec { .. }) if hint.is_some() => {
                self.decode_at(&bytes, None, longest)
            }
            result => result,
        };
        result.map(|image| image.with_source(path))
    }

    /// Writes an image file, in the format its extension names.
    pub fn save(
        &self,
        image: &Image,
        path: impl AsRef<Path>,
        options: &EncodeOptions,
    ) -> Result<(), ImageError> {
        let path = path.as_ref();
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        let format = self
            .format_for_extension(extension)
            .ok_or(ImageError::UnknownFormat)?;
        let bytes = self.encode(image, &format.to_string(), options)?;
        std::fs::write(path, bytes)?;
        Ok(())
    }
}

impl fmt::Debug for ImageCodecs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.entries()).finish()
    }
}

#[cfg(target_os = "windows")]
mod gdiplus;
#[cfg(target_os = "macos")]
mod imageio;
#[cfg(target_os = "linux")]
mod libjpeg;
#[cfg(target_os = "linux")]
mod libpng;

/// The operating system's codecs, for [`ImageCodecs::add_platform`].
#[cfg(target_os = "windows")]
fn platform_codecs() -> Vec<Rc<dyn ImageCodec>> {
    gdiplus::codecs()
}

#[cfg(target_os = "macos")]
fn platform_codecs() -> Vec<Rc<dyn ImageCodec>> {
    imageio::codecs()
}

#[cfg(target_os = "linux")]
fn platform_codecs() -> Vec<Rc<dyn ImageCodec>> {
    [libpng::codec(), libjpeg::codec()]
        .into_iter()
        .flatten()
        .collect()
}

/// Anything else: no system image library to rely on.
#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn platform_codecs() -> Vec<Rc<dyn ImageCodec>> {
    Vec::new()
}

/// `format`'s essence, lower-cased; the text itself if it does not parse.
fn essence(format: &str) -> String {
    format
        .parse::<MediaType>()
        .map(|m| m.essence)
        .unwrap_or_else(|_| format.trim().to_ascii_lowercase())
}
