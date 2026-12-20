// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Windows' image codecs, through GDI+ (as svision3 does).
//!
//! Uses `windows-sys` (the raw bindings winit, arboard and softbuffer
//! already bring in). It has no COM wrappers, so the three `IStream` calls
//! needed go through the object's function table ([`Stream`]).

use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    rc::Rc,
    sync::OnceLock,
};

use windows_sys::{
    Win32::{
        Graphics::GdiPlus as gp,
        System::Com::{STREAM_SEEK_END, STREAM_SEEK_SET, StructuredStorage::CreateStreamOnHGlobal},
        UI::Shell::SHCreateMemStream,
    },
    core::{GUID, HRESULT},
};

use super::{
    CodecOp, EncodeOptions, FormatSupport, Image, ImageCodec, ImageError, ImageLimits, MediaType,
};

/// GDI+'s `PixelFormat32bppARGB`: B, G, R, A bytes, alpha not premultiplied.
const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;
/// What the JPEG encoder uses when [`EncodeOptions::quality`] is not set.
const DEFAULT_QUALITY: f32 = 0.9;

pub(super) fn codecs() -> Vec<Rc<dyn ImageCodec>> {
    if !started() {
        return Vec::new();
    }
    // SAFETY: GDI+ is started.
    let (decoders, encoders) = unsafe { (codec_list(false), codec_list(true)) };
    vec![Rc::new(GdiPlusCodec { decoders, encoders })]
}

/// Starts GDI+ once for the process (it is never shut down: images may be
/// read until the program ends). Starting it again elsewhere, as the GDI+
/// backend does, is fine: GDI+ counts the starts.
fn started() -> bool {
    static STARTED: OnceLock<bool> = OnceLock::new();
    *STARTED.get_or_init(|| {
        let input = gp::GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 0,
        };
        let mut token = 0;
        // SAFETY: plain out-parameters.
        let status = unsafe { gp::GdiplusStartup(&mut token, &input, null_mut()) };
        status == gp::Ok
    })
}

// ---- IStream, by hand ----

/// The start of `IStream`'s function table: `IUnknown`'s three functions,
/// then `ISequentialStream`'s two, then `Seek` (the rest is not needed).
/// This layout is part of Windows' binary interface.
#[repr(C)]
struct StreamVtbl {
    query_interface: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(this: *mut c_void) -> u32,
    read: unsafe extern "system" fn(
        this: *mut c_void,
        pv: *mut c_void,
        cb: u32,
        read: *mut u32,
    ) -> HRESULT,
    write: usize,
    seek: unsafe extern "system" fn(
        this: *mut c_void,
        offset: i64,
        origin: u32,
        position: *mut u64,
    ) -> HRESULT,
}

/// An owned `IStream`, released when dropped. Never null.
struct Stream(*mut c_void);

impl Stream {
    fn vtbl(&self) -> &StreamVtbl {
        // SAFETY: a COM object starts with a pointer to its function table.
        unsafe { &**(self.0 as *const *const StreamVtbl) }
    }

    /// A stream reading a copy of `bytes`.
    fn reading(bytes: &[u8]) -> Option<Self> {
        let length = u32::try_from(bytes.len()).ok()?;
        // SAFETY: copies `bytes`.
        let stream = unsafe { SHCreateMemStream(bytes.as_ptr(), length) };
        (!stream.is_null()).then_some(Self(stream))
    }

    /// An empty stream to write to, growing as needed.
    fn writing() -> Option<Self> {
        let mut stream = null_mut();
        // SAFETY: GDI+ allocates the memory; it is freed with the stream.
        let result = unsafe { CreateStreamOnHGlobal(null_mut(), 1, &mut stream) };
        (result >= 0 && !stream.is_null()).then_some(Self(stream))
    }

    /// Everything written to it. (Its memory block may be larger than what
    /// was written, so the size comes from the stream.)
    fn contents(&self) -> Result<Vec<u8>, ImageError> {
        let failed = |what: &str, result: HRESULT| {
            ImageError::Invalid(format!("stream {what} failed (0x{result:08X})"))
        };
        let vtbl = self.vtbl();
        let mut size = 0u64;
        // SAFETY: a valid stream; out-parameters.
        let result = unsafe { (vtbl.seek)(self.0, 0, STREAM_SEEK_END, &mut size) };
        if result < 0 {
            return Err(failed("seek", result));
        }
        let result = unsafe { (vtbl.seek)(self.0, 0, STREAM_SEEK_SET, null_mut()) };
        if result < 0 {
            return Err(failed("seek", result));
        }
        let size = u32::try_from(size).map_err(|_| ImageError::Invalid("over 4 GB".into()))?;
        let mut bytes = vec![0u8; size as usize];
        let mut read = 0u32;
        // SAFETY: reads at most `size` bytes into `bytes`.
        let result =
            unsafe { (vtbl.read)(self.0, bytes.as_mut_ptr() as *mut c_void, size, &mut read) };
        if result < 0 {
            return Err(failed("read", result));
        }
        bytes.truncate(read as usize);
        Ok(bytes)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: owned, released once.
        unsafe { (self.vtbl().release)(self.0) };
    }
}

// ---- GDI+ ----

/// One of GDI+'s decoders or encoders.
struct CodecInfo {
    clsid: GUID,
    mime: String,
    extensions: Vec<String>,
    /// Magic numbers: (pattern, mask) pairs.
    signatures: Vec<(Vec<u8>, Vec<u8>)>,
}

impl CodecInfo {
    fn matches(&self, head: &[u8]) -> bool {
        self.signatures.iter().any(|(pattern, mask)| {
            head.len() >= pattern.len()
                && pattern
                    .iter()
                    .zip(mask)
                    .zip(head)
                    .all(|((p, m), h)| h & m == *p)
        })
    }
}

/// A NUL-terminated UTF-16 string's text.
///
/// # Safety
/// `text` is null or a valid NUL-terminated string.
unsafe fn wide(text: *const u16) -> Option<String> {
    if text.is_null() {
        return None;
    }
    let mut length = 0;
    // SAFETY: NUL-terminated.
    while unsafe { *text.add(length) } != 0 {
        length += 1;
    }
    String::from_utf16(unsafe { std::slice::from_raw_parts(text, length) }).ok()
}

/// GDI+'s decoders (or encoders).
///
/// # Safety
/// GDI+ must be started.
unsafe fn codec_list(encoders: bool) -> Vec<CodecInfo> {
    let (mut count, mut size) = (0u32, 0u32);
    let status = unsafe {
        if encoders {
            gp::GdipGetImageEncodersSize(&mut count, &mut size)
        } else {
            gp::GdipGetImageDecodersSize(&mut count, &mut size)
        }
    };
    if status != gp::Ok || count == 0 || size == 0 {
        return Vec::new();
    }
    // The array is followed by the strings and signatures it points to;
    // u64s keep it aligned.
    let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
    let infos = buffer.as_mut_ptr() as *mut gp::ImageCodecInfo;
    let status = unsafe {
        if encoders {
            gp::GdipGetImageEncoders(count, size, infos)
        } else {
            gp::GdipGetImageDecoders(count, size, infos)
        }
    };
    if status != gp::Ok {
        return Vec::new();
    }
    let mut list = Vec::new();
    for index in 0..count as usize {
        // SAFETY: GDI+ filled `count` entries, pointing into `buffer`.
        let info = unsafe { &*infos.add(index) };
        let Some(mime) = (unsafe { wide(info.MimeType) }) else {
            continue;
        };
        // "*.BMP;*.DIB;*.RLE"
        let extensions = unsafe { wide(info.FilenameExtension) }
            .unwrap_or_default()
            .split(';')
            .map(|e| e.trim().trim_start_matches("*.").to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        let mut signatures = Vec::new();
        let length = info.SigSize as usize;
        if !info.SigPattern.is_null() && !info.SigMask.is_null() {
            for s in 0..info.SigCount as usize {
                // SAFETY: SigCount patterns and masks of SigSize bytes each.
                let (pattern, mask) = unsafe {
                    (
                        std::slice::from_raw_parts(info.SigPattern.add(s * length), length),
                        std::slice::from_raw_parts(info.SigMask.add(s * length), length),
                    )
                };
                signatures.push((pattern.to_vec(), mask.to_vec()));
            }
        }
        list.push(CodecInfo {
            clsid: info.Clsid,
            mime: mime.to_ascii_lowercase(),
            extensions,
            signatures,
        });
    }
    list
}

/// A GDI+ bitmap, disposed when dropped.
struct Bitmap(*mut gp::GpBitmap);

impl Drop for Bitmap {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: created by GDI+, disposed once.
            unsafe { gp::GdipDisposeImage(self.0 as *mut gp::GpImage) };
        }
    }
}

fn failed(what: &str, status: gp::Status) -> ImageError {
    ImageError::Invalid(format!("GDI+ {what} failed (status {status})"))
}

struct GdiPlusCodec {
    decoders: Vec<CodecInfo>,
    encoders: Vec<CodecInfo>,
}

impl ImageCodec for GdiPlusCodec {
    fn name(&self) -> &str {
        "gdiplus"
    }

    fn formats(&self) -> Vec<FormatSupport> {
        let mut formats: Vec<FormatSupport> = Vec::new();
        for (info, encode) in self
            .decoders
            .iter()
            .map(|i| (i, false))
            .chain(self.encoders.iter().map(|i| (i, true)))
        {
            let index = match formats.iter().position(|f| f.mime == info.mime) {
                Some(index) => index,
                None => {
                    formats.push(FormatSupport::new(&info.mime).extensions(&info.extensions));
                    formats.len() - 1
                }
            };
            let format = &mut formats[index];
            if encode {
                format.encode = true;
            } else {
                format.decode = true;
            }
        }
        formats
    }

    fn sniff(&self, head: &[u8]) -> Option<MediaType> {
        let info = self.decoders.iter().find(|info| info.matches(head))?;
        info.mime.parse().ok()
    }

    fn decode(
        &self,
        bytes: &[u8],
        _mime: Option<&MediaType>,
        limits: &ImageLimits,
    ) -> Result<Image, ImageError> {
        // The stream must outlive the bitmap read from it: declared first,
        // dropped last.
        let stream =
            Stream::reading(bytes).ok_or_else(|| ImageError::Invalid("no memory stream".into()))?;
        let mut bitmap = Bitmap(null_mut());
        // SAFETY: a valid stream; out-parameter.
        let status = unsafe { gp::GdipCreateBitmapFromStream(stream.0, &mut bitmap.0) };
        if status != gp::Ok {
            return Err(failed("reading", status));
        }
        let image = bitmap.0 as *mut gp::GpImage;
        let (mut width, mut height) = (0u32, 0u32);
        unsafe {
            gp::GdipGetImageWidth(image, &mut width);
            gp::GdipGetImageHeight(image, &mut height);
        }
        limits.check(width, height)?;
        let rect = gp::Rect {
            X: 0,
            Y: 0,
            Width: width as i32,
            Height: height as i32,
        };
        // SAFETY: plain data; all zeroes is valid.
        let mut data: gp::BitmapData = unsafe { std::mem::zeroed() };
        let status = unsafe {
            gp::GdipBitmapLockBits(
                bitmap.0,
                &rect,
                gp::ImageLockModeRead as u32,
                PIXEL_FORMAT_32BPP_ARGB,
                &mut data,
            )
        };
        if status != gp::Ok {
            return Err(failed("locking", status));
        }
        let row_bytes = width as usize * 4;
        let mut pixels = Vec::with_capacity(row_bytes * height as usize);
        for y in 0..height as isize {
            // SAFETY: the locked rows, `Stride` bytes apart (it may be
            // negative for bottom-up bitmaps).
            let row = unsafe {
                std::slice::from_raw_parts(
                    (data.Scan0 as *const u8).offset(y * data.Stride as isize),
                    row_bytes,
                )
            };
            for p in row.as_chunks::<4>().0 {
                pixels.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
            }
        }
        unsafe { gp::GdipBitmapUnlockBits(bitmap.0, &mut data) };
        drop(bitmap);
        drop(stream);
        Image::new(width, height, pixels)
    }

    fn encode(
        &self,
        image: &Image,
        mime: &MediaType,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, ImageError> {
        let jpeg = mime.is("image/jpeg");
        let encoder = self
            .encoders
            .iter()
            .find(|info| mime.is(&info.mime))
            .ok_or_else(|| ImageError::NoCodec {
                format: mime.essence().to_string(),
                op: CodecOp::Encode,
            })?;
        let image = if jpeg {
            image.for_opaque_format(options)?
        } else {
            image.clone()
        };
        let bgra: Vec<u8> = image
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[2], p[1], p[0], p[3]])
            .collect();
        // The bitmap reads `bgra` until disposed.
        let mut bitmap = Bitmap(null_mut());
        let status = unsafe {
            gp::GdipCreateBitmapFromScan0(
                image.width() as i32,
                image.height() as i32,
                image.width() as i32 * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                bgra.as_ptr(),
                &mut bitmap.0,
            )
        };
        if status != gp::Ok {
            return Err(failed("creating a bitmap", status));
        }
        let stream =
            Stream::writing().ok_or_else(|| ImageError::Invalid("no memory stream".into()))?;

        let mut quality =
            (options.quality.unwrap_or(DEFAULT_QUALITY).clamp(0.0, 1.0) * 100.0).round() as u32;
        let parameters = gp::EncoderParameters {
            Count: 1,
            Parameter: [gp::EncoderParameter {
                Guid: gp::EncoderQuality,
                NumberOfValues: 1,
                Type: gp::EncoderParameterValueTypeLong as u32,
                Value: &mut quality as *mut u32 as *mut c_void,
            }],
        };
        let parameters = if jpeg {
            &parameters as *const gp::EncoderParameters
        } else {
            null()
        };
        // SAFETY: valid bitmap, stream and encoder id; `parameters` (and
        // `quality`) live until the call returns.
        let status = unsafe {
            gp::GdipSaveImageToStream(
                bitmap.0 as *mut gp::GpImage,
                stream.0,
                &encoder.clsid,
                parameters,
            )
        };
        drop(bitmap);
        drop(bgra);
        if status != gp::Ok {
            return Err(failed("writing", status));
        }
        stream.contents()
    }
}
