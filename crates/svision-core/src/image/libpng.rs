// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! PNG through the system's libpng, loaded at run time: nothing is linked,
//! and without libpng 1.6 there is simply no codec.
//!
//! Uses libpng's "simplified" API (1.6+), which reports errors as return
//! values: libpng's other API reports them with `longjmp`, which Rust cannot
//! use safely.

use std::{
    ffi::{CStr, c_char, c_int, c_void},
    ptr::{null, null_mut},
    rc::Rc,
    sync::OnceLock,
};

use libloading::Library;

use super::{EncodeOptions, FormatSupport, Image, ImageCodec, ImageError, ImageLimits, MediaType};

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_IMAGE_VERSION: u32 = 1;
const PNG_FORMAT_RGB: u32 = 0x02; // PNG_FORMAT_FLAG_COLOR
const PNG_FORMAT_RGBA: u32 = 0x03; // ... | PNG_FORMAT_FLAG_ALPHA
const PNG_IMAGE_FLAG_FAST: u32 = 0x02;
/// Writing to memory came with libpng 1.6.29.
const WRITE_TO_MEMORY_SINCE: u32 = 10629;

/// libpng's `png_image`.
#[repr(C)]
struct PngImage {
    opaque: *mut c_void,
    version: u32,
    width: u32,
    height: u32,
    format: u32,
    flags: u32,
    colormap_entries: u32,
    warning_or_error: u32,
    message: [c_char; 64],
}

impl PngImage {
    fn new() -> Self {
        Self {
            opaque: null_mut(),
            version: PNG_IMAGE_VERSION,
            width: 0,
            height: 0,
            format: 0,
            flags: 0,
            colormap_entries: 0,
            warning_or_error: 0,
            message: [0; 64],
        }
    }

    fn error(&self, what: &str) -> ImageError {
        // SAFETY: libpng keeps `message` NUL-terminated.
        let message = unsafe { CStr::from_ptr(self.message.as_ptr()) };
        ImageError::Invalid(format!("libpng {what}: {}", message.to_string_lossy()))
    }
}

type BeginRead = unsafe extern "C" fn(*mut PngImage, *const c_void, usize) -> c_int;
type FinishRead =
    unsafe extern "C" fn(*mut PngImage, *const c_void, *mut c_void, i32, *mut c_void) -> c_int;
type Free = unsafe extern "C" fn(*mut PngImage);
type WriteToMemory = unsafe extern "C" fn(
    *mut PngImage,
    *mut c_void,
    *mut usize,
    c_int,
    *const c_void,
    i32,
    *const c_void,
) -> c_int;
type Version = unsafe extern "C" fn() -> u32;

/// The functions used, from the library loaded once for the process.
struct Lib {
    begin_read: BeginRead,
    finish_read: FinishRead,
    free: Free,
    /// `None` before libpng 1.6.29: reading only.
    write_to_memory: Option<WriteToMemory>,
    _library: Library,
}

fn lib() -> Option<&'static Lib> {
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    LIB.get_or_init(|| {
        // SAFETY: libpng's initializers have no requirements.
        let library = unsafe { Library::new("libpng16.so.16") }.ok()?;
        // SAFETY: the declared types are libpng 1.6's.
        unsafe {
            let version = *library
                .get::<Version>(b"png_access_version_number\0")
                .ok()?;
            let write_to_memory = if version() >= WRITE_TO_MEMORY_SINCE {
                library
                    .get::<WriteToMemory>(b"png_image_write_to_memory\0")
                    .ok()
                    .map(|f| *f)
            } else {
                None
            };
            Some(Lib {
                begin_read: *library.get(b"png_image_begin_read_from_memory\0").ok()?,
                finish_read: *library.get(b"png_image_finish_read\0").ok()?,
                free: *library.get(b"png_image_free\0").ok()?,
                write_to_memory,
                _library: library,
            })
        }
    })
    .as_ref()
}

pub(super) fn codec() -> Option<Rc<dyn ImageCodec>> {
    lib().map(|lib| Rc::new(LibPngCodec { lib }) as Rc<dyn ImageCodec>)
}

struct LibPngCodec {
    lib: &'static Lib,
}

impl ImageCodec for LibPngCodec {
    fn name(&self) -> &str {
        "libpng"
    }

    fn formats(&self) -> Vec<FormatSupport> {
        let png = FormatSupport::new("image/png").extensions(["png"]).decode();
        vec![if self.lib.write_to_memory.is_some() {
            png.encode()
        } else {
            png
        }]
    }

    fn sniff(&self, head: &[u8]) -> Option<MediaType> {
        head.starts_with(SIGNATURE)
            .then(|| "image/png".parse().ok())
            .flatten()
    }

    fn decode(
        &self,
        bytes: &[u8],
        _mime: Option<&MediaType>,
        limits: &ImageLimits,
    ) -> Result<Image, ImageError> {
        let mut png = PngImage::new();
        // SAFETY: `png` is set up as libpng asks; `bytes` outlives the read.
        let ok = unsafe { (self.lib.begin_read)(&mut png, bytes.as_ptr().cast(), bytes.len()) };
        if ok == 0 {
            return Err(png.error("reading"));
        }
        if let Err(error) = limits.check(png.width, png.height) {
            // SAFETY: frees what begin_read allocated.
            unsafe { (self.lib.free)(&mut png) };
            return Err(error);
        }
        // 8-bit sRGB, alpha not premultiplied, whatever the file holds.
        png.format = PNG_FORMAT_RGBA;
        let (width, height) = (png.width, png.height);
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        // SAFETY: `pixels` holds height rows of width RGBA pixels; a zero
        // stride means rows are packed. libpng frees its state either way.
        let ok = unsafe {
            (self.lib.finish_read)(&mut png, null(), pixels.as_mut_ptr().cast(), 0, null_mut())
        };
        if ok == 0 {
            return Err(png.error("reading"));
        }
        Image::new(width, height, pixels)
    }

    fn encode(
        &self,
        image: &Image,
        mime: &MediaType,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, ImageError> {
        let Some(write_to_memory) = self.lib.write_to_memory else {
            return Err(ImageError::NoCodec {
                format: mime.essence().to_string(),
                op: super::CodecOp::Encode,
            });
        };
        let alpha = image.has_transparency();
        let rgb: Vec<u8>;
        let buffer: &[u8] = if alpha {
            image.pixels()
        } else {
            rgb = image
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect();
            &rgb
        };
        let mut png = PngImage::new();
        png.width = image.width();
        png.height = image.height();
        png.format = if alpha {
            PNG_FORMAT_RGBA
        } else {
            PNG_FORMAT_RGB
        };
        // The simplified API has a single choice: fast, or the default.
        if options.compression.is_some_and(|c| c < 0.5) {
            png.flags = PNG_IMAGE_FLAG_FAST;
        }

        // Room for the pixels uncompressed: almost always enough. If not,
        // libpng says how much is needed and the write is done again.
        let mut out = vec![0u8; buffer.len() + image.height() as usize + 1024];
        for _ in 0..2 {
            let mut size = out.len();
            // SAFETY: `out` has `size` writable bytes; `buffer` holds the
            // rows in `png.format`, packed (zero stride).
            let ok = unsafe {
                write_to_memory(
                    &mut png,
                    out.as_mut_ptr().cast(),
                    &mut size,
                    0,
                    buffer.as_ptr().cast(),
                    0,
                    null(),
                )
            };
            if ok != 0 {
                out.truncate(size);
                return Ok(out);
            }
            if size <= out.len() {
                break; // an error, not a short buffer
            }
            out.resize(size, 0);
            png = PngImage {
                message: [0; 64],
                warning_or_error: 0,
                ..png
            };
        }
        Err(png.error("writing"))
    }
}
