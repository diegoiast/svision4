// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! macOS's image codecs, through ImageIO. The few CoreFoundation,
//! CoreGraphics, ImageIO and CoreServices functions needed are declared
//! here, so this needs no crates.

use std::{
    ffi::{c_char, c_void},
    ptr::null,
    rc::Rc,
};

use super::{
    CodecOp, EncodeOptions, FormatSupport, Image, ImageCodec, ImageError, ImageLimits, MediaType,
};

/// What the JPEG (and other lossy) encoders use when
/// [`EncodeOptions::quality`] is not set.
const DEFAULT_QUALITY: f32 = 0.9;

pub(super) fn codecs() -> Vec<Rc<dyn ImageCodec>> {
    let formats = list_formats();
    if formats.is_empty() {
        return Vec::new();
    }
    vec![Rc::new(ImageIoCodec { formats })]
}

// ---- The system's functions ----

type CFTypeRef = *const c_void;
type CFIndex = isize;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

const UTF8: u32 = 0x0800_0100; // kCFStringEncodingUTF8
const FLOAT64: CFIndex = 6; // kCFNumberFloat64Type
/// R, G, B, A bytes.
const ALPHA_PREMULTIPLIED_LAST: u32 = 1; // kCGImageAlphaPremultipliedLast
const ALPHA_LAST: u32 = 3; // kCGImageAlphaLast (not premultiplied)
const ALPHA_NONE_SKIP_LAST: u32 = 5; // kCGImageAlphaNoneSkipLast
const RENDERING_INTENT_DEFAULT: i32 = 0;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(cf: CFTypeRef);
    fn CFDataCreate(allocator: CFTypeRef, bytes: *const u8, length: CFIndex) -> CFTypeRef;
    fn CFDataCreateMutable(allocator: CFTypeRef, capacity: CFIndex) -> CFTypeRef;
    fn CFDataGetLength(data: CFTypeRef) -> CFIndex;
    fn CFDataGetBytePtr(data: CFTypeRef) -> *const u8;
    fn CFStringCreateWithBytes(
        allocator: CFTypeRef,
        bytes: *const u8,
        length: CFIndex,
        encoding: u32,
        external: u8,
    ) -> CFTypeRef;
    fn CFStringGetCString(
        string: CFTypeRef,
        buffer: *mut c_char,
        size: CFIndex,
        encoding: u32,
    ) -> u8;
    fn CFArrayGetCount(array: CFTypeRef) -> CFIndex;
    fn CFArrayGetValueAtIndex(array: CFTypeRef, index: CFIndex) -> CFTypeRef;
    fn CFNumberCreate(allocator: CFTypeRef, kind: CFIndex, value: *const c_void) -> CFTypeRef;
    fn CFDictionaryCreate(
        allocator: CFTypeRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        count: CFIndex,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFTypeRef;
    static kCFTypeDictionaryKeyCallBacks: [usize; 6];
    static kCFTypeDictionaryValueCallBacks: [usize; 5];
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: CFTypeRef;
    fn CGColorSpaceCreateWithName(name: CFTypeRef) -> CFTypeRef;
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: CFTypeRef,
        bitmap_info: u32,
    ) -> CFTypeRef;
    fn CGContextDrawImage(context: CFTypeRef, rect: CGRect, image: CFTypeRef);
    fn CGImageGetWidth(image: CFTypeRef) -> usize;
    fn CGImageGetHeight(image: CFTypeRef) -> usize;
    fn CGDataProviderCreateWithCFData(data: CFTypeRef) -> CFTypeRef;
    #[allow(clippy::too_many_arguments)]
    fn CGImageCreate(
        width: usize,
        height: usize,
        bits_per_component: usize,
        bits_per_pixel: usize,
        bytes_per_row: usize,
        space: CFTypeRef,
        bitmap_info: u32,
        provider: CFTypeRef,
        decode: *const f64,
        should_interpolate: bool,
        intent: i32,
    ) -> CFTypeRef;
}

#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    static kCGImageDestinationLossyCompressionQuality: CFTypeRef;
    fn CGImageSourceCopyTypeIdentifiers() -> CFTypeRef;
    fn CGImageDestinationCopyTypeIdentifiers() -> CFTypeRef;
    fn CGImageSourceCreateWithData(data: CFTypeRef, options: CFTypeRef) -> CFTypeRef;
    fn CGImageSourceGetType(source: CFTypeRef) -> CFTypeRef;
    fn CGImageSourceCreateImageAtIndex(
        source: CFTypeRef,
        index: usize,
        options: CFTypeRef,
    ) -> CFTypeRef;
    fn CGImageDestinationCreateWithData(
        data: CFTypeRef,
        kind: CFTypeRef,
        count: usize,
        options: CFTypeRef,
    ) -> CFTypeRef;
    fn CGImageDestinationAddImage(destination: CFTypeRef, image: CFTypeRef, properties: CFTypeRef);
    fn CGImageDestinationFinalize(destination: CFTypeRef) -> bool;
}

// The UTType C functions: deprecated in favor of the Swift/Objective-C
// UTType class, but still there, and plain C.
#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    static kUTTagClassMIMEType: CFTypeRef;
    static kUTTagClassFilenameExtension: CFTypeRef;
    fn UTTypeCopyPreferredTagWithClass(uti: CFTypeRef, class: CFTypeRef) -> CFTypeRef;
    fn UTTypeCopyAllTagsWithClass(uti: CFTypeRef, class: CFTypeRef) -> CFTypeRef;
}

/// An owned CoreFoundation (or CoreGraphics, ImageIO) object, released when
/// dropped. Never null.
struct Cf(CFTypeRef);

impl Cf {
    /// Takes ownership of a "Create" or "Copy" result.
    fn new(object: CFTypeRef) -> Option<Self> {
        (!object.is_null()).then_some(Self(object))
    }

    fn string(text: &str) -> Option<Self> {
        // SAFETY: `text` is valid UTF-8 for its length.
        Self::new(unsafe {
            CFStringCreateWithBytes(null(), text.as_ptr(), text.len() as CFIndex, UTF8, 0)
        })
    }

    fn data(bytes: &[u8]) -> Option<Self> {
        // SAFETY: copies `bytes`.
        Self::new(unsafe { CFDataCreate(null(), bytes.as_ptr(), bytes.len() as CFIndex) })
    }
}

impl Drop for Cf {
    fn drop(&mut self) {
        // SAFETY: owned, non-null.
        unsafe { CFRelease(self.0) };
    }
}

/// A CFString's text.
fn text(string: CFTypeRef) -> Option<String> {
    if string.is_null() {
        return None;
    }
    let mut buffer = [0 as c_char; 512];
    // SAFETY: writes at most `buffer.len()` bytes, NUL-terminated.
    let ok =
        unsafe { CFStringGetCString(string, buffer.as_mut_ptr(), buffer.len() as CFIndex, UTF8) };
    if ok == 0 {
        return None;
    }
    // SAFETY: NUL-terminated by CFStringGetCString.
    let text = unsafe { std::ffi::CStr::from_ptr(buffer.as_ptr()) };
    text.to_str().ok().map(str::to_string)
}

/// The strings in a CFArray of CFStrings (not owned).
fn texts(array: CFTypeRef) -> Vec<String> {
    if array.is_null() {
        return Vec::new();
    }
    // SAFETY: a valid array.
    let count = unsafe { CFArrayGetCount(array) };
    (0..count)
        .filter_map(|i| text(unsafe { CFArrayGetValueAtIndex(array, i) }))
        .collect()
}

// ---- Formats ----

/// A format ImageIO handles: its type identifier (UTI), and its MIME type.
struct Format {
    uti: String,
    mime: String,
    extensions: Vec<String>,
    decode: bool,
    encode: bool,
}

/// The MIME type and extensions of a UTI, or `None` without a MIME type.
fn describe(uti: &str) -> Option<(String, Vec<String>)> {
    let uti = Cf::string(uti)?;
    // SAFETY: valid CFStrings; the results are owned ("Copy").
    let mime = Cf::new(unsafe { UTTypeCopyPreferredTagWithClass(uti.0, kUTTagClassMIMEType) })?;
    let mime = text(mime.0)?.to_ascii_lowercase();
    let extensions =
        Cf::new(unsafe { UTTypeCopyAllTagsWithClass(uti.0, kUTTagClassFilenameExtension) })
            .map(|tags| texts(tags.0))
            .unwrap_or_default();
    Some((mime, extensions))
}

fn list_formats() -> Vec<Format> {
    // SAFETY: owned ("Copy") arrays of UTI strings.
    let readable = Cf::new(unsafe { CGImageSourceCopyTypeIdentifiers() })
        .map(|a| texts(a.0))
        .unwrap_or_default();
    let writable = Cf::new(unsafe { CGImageDestinationCopyTypeIdentifiers() })
        .map(|a| texts(a.0))
        .unwrap_or_default();
    let mut formats: Vec<Format> = Vec::new();
    for (uti, encode) in readable
        .iter()
        .map(|u| (u, false))
        .chain(writable.iter().map(|u| (u, true)))
    {
        // Camera raw formats and the like have no MIME type: skipped.
        let Some((mime, extensions)) = describe(uti) else {
            continue;
        };
        // Several UTIs may share a MIME type: the first one is used.
        let format = match formats.iter().position(|f| f.mime == mime) {
            Some(index) => &mut formats[index],
            None => {
                formats.push(Format {
                    uti: uti.clone(),
                    mime,
                    extensions,
                    decode: false,
                    encode: false,
                });
                formats.last_mut().expect("just pushed")
            }
        };
        if encode {
            format.encode = true;
        } else {
            format.decode = true;
        }
    }
    formats
}

// ---- The codec ----

struct ImageIoCodec {
    formats: Vec<Format>,
}

fn invalid(what: &str) -> ImageError {
    ImageError::Invalid(format!("ImageIO: {what}"))
}

impl ImageCodec for ImageIoCodec {
    fn name(&self) -> &str {
        "imageio"
    }

    fn formats(&self) -> Vec<FormatSupport> {
        self.formats
            .iter()
            .map(|f| {
                let mut support = FormatSupport::new(&f.mime).extensions(&f.extensions);
                support.decode = f.decode;
                support.encode = f.encode;
                support
            })
            .collect()
    }

    /// ImageIO recognizes the data itself.
    fn sniff(&self, head: &[u8]) -> Option<MediaType> {
        let data = Cf::data(head)?;
        // SAFETY: valid data; the source is owned, its type is not.
        let source = Cf::new(unsafe { CGImageSourceCreateWithData(data.0, null()) })?;
        let uti = text(unsafe { CGImageSourceGetType(source.0) })?;
        let format = self.formats.iter().find(|f| f.uti == uti && f.decode)?;
        format.mime.parse().ok()
    }

    fn decode(
        &self,
        bytes: &[u8],
        _mime: Option<&MediaType>,
        limits: &ImageLimits,
    ) -> Result<Image, ImageError> {
        let data = Cf::data(bytes).ok_or_else(|| invalid("no memory"))?;
        // SAFETY: valid objects throughout; owned results wrapped in Cf.
        let source = Cf::new(unsafe { CGImageSourceCreateWithData(data.0, null()) })
            .ok_or_else(|| invalid("unreadable data"))?;
        // Decoding is deferred until drawn: the size is checked first.
        let image = Cf::new(unsafe { CGImageSourceCreateImageAtIndex(source.0, 0, null()) })
            .ok_or_else(|| invalid("no image in the data"))?;
        let (width, height) = unsafe { (CGImageGetWidth(image.0), CGImageGetHeight(image.0)) };
        let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) else {
            return Err(ImageError::TooLarge {
                width: u32::MAX,
                height: u32::MAX,
            });
        };
        limits.check(width, height)?;

        // Bitmap contexts only take premultiplied alpha: draw, then undo it.
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        let space = Cf::new(unsafe { CGColorSpaceCreateWithName(kCGColorSpaceSRGB) })
            .ok_or_else(|| invalid("no sRGB color space"))?;
        let context = Cf::new(unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr() as *mut c_void,
                width as usize,
                height as usize,
                8,
                width as usize * 4,
                space.0,
                ALPHA_PREMULTIPLIED_LAST,
            )
        })
        .ok_or_else(|| invalid("no bitmap context"))?;
        let rect = CGRect {
            x: 0.0,
            y: 0.0,
            width: width as f64,
            height: height as f64,
        };
        unsafe { CGContextDrawImage(context.0, rect, image.0) };
        drop(context);
        unpremultiply(&mut pixels);
        Image::new(width, height, pixels)
    }

    fn encode(
        &self,
        image: &Image,
        mime: &MediaType,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, ImageError> {
        let format = self
            .formats
            .iter()
            .find(|f| f.encode && mime.is(&f.mime))
            .ok_or_else(|| ImageError::NoCodec {
                format: mime.essence().to_string(),
                op: CodecOp::Encode,
            })?;
        let jpeg = mime.is("image/jpeg");
        let image = if jpeg {
            image.for_opaque_format(options)?
        } else {
            image.clone()
        };
        let alpha = if image.has_transparency() {
            ALPHA_LAST
        } else {
            ALPHA_NONE_SKIP_LAST
        };

        // SAFETY: valid objects throughout; owned results wrapped in Cf.
        let pixels = Cf::data(image.pixels()).ok_or_else(|| invalid("no memory"))?;
        let provider = Cf::new(unsafe { CGDataProviderCreateWithCFData(pixels.0) })
            .ok_or_else(|| invalid("no data provider"))?;
        let space = Cf::new(unsafe { CGColorSpaceCreateWithName(kCGColorSpaceSRGB) })
            .ok_or_else(|| invalid("no sRGB color space"))?;
        let picture = Cf::new(unsafe {
            CGImageCreate(
                image.width() as usize,
                image.height() as usize,
                8,
                32,
                image.width() as usize * 4,
                space.0,
                alpha,
                provider.0,
                null(),
                false,
                RENDERING_INTENT_DEFAULT,
            )
        })
        .ok_or_else(|| invalid("cannot make an image"))?;

        let out = Cf::new(unsafe { CFDataCreateMutable(null(), 0) })
            .ok_or_else(|| invalid("no memory"))?;
        let uti = Cf::string(&format.uti).ok_or_else(|| invalid("bad type"))?;
        let destination =
            Cf::new(unsafe { CGImageDestinationCreateWithData(out.0, uti.0, 1, null()) })
                .ok_or_else(|| invalid("cannot write this format"))?;

        // Lossy formats take a quality; others ignore it.
        let quality = options.quality.unwrap_or(DEFAULT_QUALITY).clamp(0.0, 1.0) as f64;
        let quality = Cf::new(unsafe {
            CFNumberCreate(null(), FLOAT64, &quality as *const f64 as *const c_void)
        })
        .ok_or_else(|| invalid("no memory"))?;
        let keys = [unsafe { kCGImageDestinationLossyCompressionQuality }];
        let values = [quality.0];
        let properties = Cf::new(unsafe {
            CFDictionaryCreate(
                null(),
                keys.as_ptr(),
                values.as_ptr(),
                1,
                &raw const kCFTypeDictionaryKeyCallBacks as *const c_void,
                &raw const kCFTypeDictionaryValueCallBacks as *const c_void,
            )
        })
        .ok_or_else(|| invalid("no memory"))?;

        unsafe { CGImageDestinationAddImage(destination.0, picture.0, properties.0) };
        if !unsafe { CGImageDestinationFinalize(destination.0) } {
            return Err(invalid("writing failed"));
        }
        drop(destination);
        // SAFETY: `out` holds `length` bytes.
        let bytes = unsafe {
            let length = CFDataGetLength(out.0) as usize;
            std::slice::from_raw_parts(CFDataGetBytePtr(out.0), length).to_vec()
        };
        Ok(bytes)
    }
}

/// Premultiplied RGBA to straight RGBA, in place.
fn unpremultiply(pixels: &mut [u8]) {
    for p in pixels.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        if a != 0 && a != 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}
