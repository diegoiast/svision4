// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! JPEG through the system's libjpeg (in practice libjpeg-turbo), loaded at
//! run time: nothing is linked, and without it there is simply no codec.
//!
//! Distributions ship one of two ABIs: `libjpeg.so.8` (Debian, Ubuntu) and
//! `libjpeg.so.62` (Fedora, Arch, openSUSE). Their structures differ, so
//! they are declared once, generic over the ABI ([`Abi`]).
//!
//! libjpeg reports errors by calling `error_exit`, which must not return.
//! C programs `longjmp` out of it; here it unwinds instead (the `C-unwind`
//! ABI), and the codec catches that and returns an error. This needs
//! unwinding: with `panic = "abort"` the codec is not offered at all, as a
//! damaged file would end the program.

use std::{
    ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CStr},
    marker::PhantomData,
    mem::{size_of, zeroed},
    panic::{catch_unwind, resume_unwind, AssertUnwindSafe},
    ptr::null_mut,
    rc::Rc,
    sync::OnceLock,
};

use libloading::Library;

use super::{EncodeOptions, FormatSupport, Image, ImageCodec, ImageError, ImageLimits, MediaType};

/// What the encoder uses when [`EncodeOptions::quality`] is not set.
const DEFAULT_QUALITY: f32 = 0.9;

type Boolean = c_int;
type JDimension = c_uint;
const TRUE: Boolean = 1;

// J_COLOR_SPACE
const JCS_GRAYSCALE: c_int = 1;
const JCS_RGB: c_int = 2;
const JCS_CMYK: c_int = 4;
const JCS_YCCK: c_int = 5;

/// What differs between the two ABIs: fields that only the newer one has
/// are `()` in the older, which takes no room in a `repr(C)` structure.
trait Abi: 'static {
    const VERSION: c_int;
    const LIBRARY: &'static str;
    type Int70: Copy;
    type Uint70: Copy;
    type Bool70: Copy;
    type Tables70: Copy;
    type Int80: Copy;
    type Ptr80: Copy;
    type Bool80: Copy;
}

/// libjpeg 8's ABI (`JPEG_LIB_VERSION` 80).
struct V80;
/// libjpeg 6b's ABI (`JPEG_LIB_VERSION` 62).
struct V62;

impl Abi for V80 {
    const VERSION: c_int = 80;
    const LIBRARY: &'static str = "libjpeg.so.8";
    type Int70 = c_int;
    type Uint70 = c_uint;
    type Bool70 = Boolean;
    type Tables70 = [c_int; 4];
    type Int80 = c_int;
    type Ptr80 = *const c_int;
    type Bool80 = Boolean;
}

impl Abi for V62 {
    const VERSION: c_int = 62;
    const LIBRARY: &'static str = "libjpeg.so.62";
    type Int70 = ();
    type Uint70 = ();
    type Bool70 = ();
    type Tables70 = ();
    type Int80 = ();
    type Ptr80 = ();
    type Bool80 = ();
}

type Ptr = *mut c_void;

/// `struct jpeg_error_mgr`, the same in both ABIs.
#[repr(C)]
struct ErrorMgr {
    error_exit: Option<unsafe extern "C-unwind" fn(*mut Common)>,
    emit_message: Option<unsafe extern "C-unwind" fn(*mut Common, c_int)>,
    output_message: Option<unsafe extern "C-unwind" fn(*mut Common)>,
    format_message: Option<unsafe extern "C-unwind" fn(*mut Common, *mut c_char)>,
    reset_error_mgr: Option<unsafe extern "C-unwind" fn(*mut Common)>,
    msg_code: c_int,
    /// `union { int i[8]; char s[80]; }`
    msg_parm: [c_int; 20],
    trace_level: c_int,
    num_warnings: c_long,
    jpeg_message_table: *const *const c_char,
    last_jpeg_message: c_int,
    addon_message_table: *const *const c_char,
    first_addon_message: c_int,
    last_addon_message: c_int,
}

/// `jpeg_common_fields`, which both structures start with.
#[repr(C)]
struct Common {
    err: *mut ErrorMgr,
    mem: Ptr,
    progress: Ptr,
    client_data: Ptr,
    is_decompressor: Boolean,
    global_state: c_int,
}

/// `struct jpeg_decompress_struct`.
#[repr(C)]
#[allow(non_snake_case)]
struct Decompress<A: Abi> {
    common: Common,
    src: Ptr,
    image_width: JDimension,
    image_height: JDimension,
    num_components: c_int,
    jpeg_color_space: c_int,
    out_color_space: c_int,
    scale_num: c_uint,
    scale_denom: c_uint,
    output_gamma: f64,
    buffered_image: Boolean,
    raw_data_out: Boolean,
    dct_method: c_int,
    do_fancy_upsampling: Boolean,
    do_block_smoothing: Boolean,
    quantize_colors: Boolean,
    dither_mode: c_int,
    two_pass_quantize: Boolean,
    desired_number_of_colors: c_int,
    enable_1pass_quant: Boolean,
    enable_external_quant: Boolean,
    enable_2pass_quant: Boolean,
    output_width: JDimension,
    output_height: JDimension,
    out_color_components: c_int,
    output_components: c_int,
    rec_outbuf_height: c_int,
    actual_number_of_colors: c_int,
    colormap: Ptr,
    output_scanline: JDimension,
    input_scan_number: c_int,
    input_iMCU_row: JDimension,
    output_scan_number: c_int,
    output_iMCU_row: JDimension,
    coef_bits: Ptr,
    quant_tbl_ptrs: [Ptr; 4],
    dc_huff_tbl_ptrs: [Ptr; 4],
    ac_huff_tbl_ptrs: [Ptr; 4],
    data_precision: c_int,
    comp_info: Ptr,
    is_baseline: A::Bool80,
    progressive_mode: Boolean,
    arith_code: Boolean,
    arith_dc_L: [u8; 16],
    arith_dc_U: [u8; 16],
    arith_ac_K: [u8; 16],
    restart_interval: c_uint,
    saw_JFIF_marker: Boolean,
    JFIF_major_version: u8,
    JFIF_minor_version: u8,
    density_unit: u8,
    X_density: u16,
    Y_density: u16,
    saw_Adobe_marker: Boolean,
    Adobe_transform: u8,
    CCIR601_sampling: Boolean,
    marker_list: Ptr,
    max_h_samp_factor: c_int,
    max_v_samp_factor: c_int,
    /// `min_DCT_h_scaled_size` (`min_DCT_scaled_size` in 6b).
    min_DCT_scaled_size: c_int,
    min_DCT_v_scaled_size: A::Int70,
    total_iMCU_rows: JDimension,
    sample_range_limit: Ptr,
    comps_in_scan: c_int,
    cur_comp_info: [Ptr; 4],
    MCUs_per_row: JDimension,
    MCU_rows_in_scan: JDimension,
    blocks_in_MCU: c_int,
    MCU_membership: [c_int; 10],
    Ss: c_int,
    Se: c_int,
    Ah: c_int,
    Al: c_int,
    block_size: A::Int80,
    natural_order: A::Ptr80,
    lim_Se: A::Int80,
    unread_marker: c_int,
    master: Ptr,
    main: Ptr,
    coef: Ptr,
    post: Ptr,
    inputctl: Ptr,
    marker: Ptr,
    entropy: Ptr,
    idct: Ptr,
    upsample: Ptr,
    cconvert: Ptr,
    cquantize: Ptr,
}

/// `struct jpeg_compress_struct`.
#[repr(C)]
#[allow(non_snake_case)]
struct Compress<A: Abi> {
    common: Common,
    dest: Ptr,
    image_width: JDimension,
    image_height: JDimension,
    input_components: c_int,
    in_color_space: c_int,
    input_gamma: f64,
    scale_num: A::Uint70,
    scale_denom: A::Uint70,
    jpeg_width: A::Uint70,
    jpeg_height: A::Uint70,
    data_precision: c_int,
    num_components: c_int,
    jpeg_color_space: c_int,
    comp_info: Ptr,
    quant_tbl_ptrs: [Ptr; 4],
    q_scale_factor: A::Tables70,
    dc_huff_tbl_ptrs: [Ptr; 4],
    ac_huff_tbl_ptrs: [Ptr; 4],
    arith_dc_L: [u8; 16],
    arith_dc_U: [u8; 16],
    arith_ac_K: [u8; 16],
    num_scans: c_int,
    scan_info: Ptr,
    raw_data_in: Boolean,
    arith_code: Boolean,
    optimize_coding: Boolean,
    CCIR601_sampling: Boolean,
    do_fancy_downsampling: A::Bool70,
    smoothing_factor: c_int,
    dct_method: c_int,
    restart_interval: c_uint,
    restart_in_rows: c_int,
    write_JFIF_header: Boolean,
    JFIF_major_version: u8,
    JFIF_minor_version: u8,
    density_unit: u8,
    X_density: u16,
    Y_density: u16,
    write_Adobe_marker: Boolean,
    next_scanline: JDimension,
    progressive_mode: Boolean,
    max_h_samp_factor: c_int,
    max_v_samp_factor: c_int,
    min_DCT_h_scaled_size: A::Int70,
    min_DCT_v_scaled_size: A::Int70,
    total_iMCU_rows: JDimension,
    comps_in_scan: c_int,
    cur_comp_info: [Ptr; 4],
    MCUs_per_row: JDimension,
    MCU_rows_in_scan: JDimension,
    blocks_in_MCU: c_int,
    MCU_membership: [c_int; 10],
    Ss: c_int,
    Se: c_int,
    Ah: c_int,
    Al: c_int,
    block_size: A::Int80,
    natural_order: A::Ptr80,
    lim_Se: A::Int80,
    master: Ptr,
    main: Ptr,
    prep: Ptr,
    coef: Ptr,
    marker: Ptr,
    cconvert: Ptr,
    downsample: Ptr,
    fdct: Ptr,
    entropy: Ptr,
    script_space: Ptr,
    script_space_size: c_int,
}

/// The functions used. Every one of them may call `error_exit`, so they are
/// all `C-unwind`.
struct Lib {
    std_error: unsafe extern "C-unwind" fn(*mut ErrorMgr) -> *mut ErrorMgr,
    create_decompress: unsafe extern "C-unwind" fn(Ptr, c_int, usize),
    mem_src: unsafe extern "C-unwind" fn(Ptr, *const u8, c_ulong),
    read_header: unsafe extern "C-unwind" fn(Ptr, Boolean) -> c_int,
    start_decompress: unsafe extern "C-unwind" fn(Ptr) -> Boolean,
    read_scanlines: unsafe extern "C-unwind" fn(Ptr, *mut *mut u8, JDimension) -> JDimension,
    finish_decompress: unsafe extern "C-unwind" fn(Ptr) -> Boolean,
    destroy_decompress: unsafe extern "C-unwind" fn(Ptr),
    create_compress: unsafe extern "C-unwind" fn(Ptr, c_int, usize),
    mem_dest: unsafe extern "C-unwind" fn(Ptr, *mut *mut u8, *mut c_ulong),
    set_defaults: unsafe extern "C-unwind" fn(Ptr),
    set_quality: unsafe extern "C-unwind" fn(Ptr, c_int, Boolean),
    simple_progression: unsafe extern "C-unwind" fn(Ptr),
    start_compress: unsafe extern "C-unwind" fn(Ptr, Boolean),
    write_scanlines: unsafe extern "C-unwind" fn(Ptr, *const *const u8, JDimension) -> JDimension,
    finish_compress: unsafe extern "C-unwind" fn(Ptr),
    destroy_compress: unsafe extern "C-unwind" fn(Ptr),
    _library: Library,
}

impl Lib {
    fn load(name: &str) -> Option<Self> {
        // SAFETY: libjpeg's initializers have no requirements.
        let library = unsafe { Library::new(name) }.ok()?;
        // SAFETY: the declared types are libjpeg's; the in-memory source and
        // destination are in libjpeg 8 and in libjpeg-turbo's 6b ABI.
        unsafe {
            Some(Self {
                std_error: *library.get(b"jpeg_std_error\0").ok()?,
                create_decompress: *library.get(b"jpeg_CreateDecompress\0").ok()?,
                mem_src: *library.get(b"jpeg_mem_src\0").ok()?,
                read_header: *library.get(b"jpeg_read_header\0").ok()?,
                start_decompress: *library.get(b"jpeg_start_decompress\0").ok()?,
                read_scanlines: *library.get(b"jpeg_read_scanlines\0").ok()?,
                finish_decompress: *library.get(b"jpeg_finish_decompress\0").ok()?,
                destroy_decompress: *library.get(b"jpeg_destroy_decompress\0").ok()?,
                create_compress: *library.get(b"jpeg_CreateCompress\0").ok()?,
                mem_dest: *library.get(b"jpeg_mem_dest\0").ok()?,
                set_defaults: *library.get(b"jpeg_set_defaults\0").ok()?,
                set_quality: *library.get(b"jpeg_set_quality\0").ok()?,
                simple_progression: *library.get(b"jpeg_simple_progression\0").ok()?,
                start_compress: *library.get(b"jpeg_start_compress\0").ok()?,
                write_scanlines: *library.get(b"jpeg_write_scanlines\0").ok()?,
                finish_compress: *library.get(b"jpeg_finish_compress\0").ok()?,
                destroy_compress: *library.get(b"jpeg_destroy_compress\0").ok()?,
                _library: library,
            })
        }
    }
}

fn lib<A: Abi>() -> Option<&'static Lib> {
    // One per ABI (a static in a generic function is shared by all).
    static V80_LIB: OnceLock<Option<Lib>> = OnceLock::new();
    static V62_LIB: OnceLock<Option<Lib>> = OnceLock::new();
    let cell = if A::VERSION == V80::VERSION {
        &V80_LIB
    } else {
        &V62_LIB
    };
    cell.get_or_init(|| Lib::load(A::LIBRARY)).as_ref()
}

pub(super) fn codec() -> Option<Rc<dyn ImageCodec>> {
    if cfg!(panic = "abort") {
        return None;
    }
    fn make<A: Abi>() -> Option<Rc<dyn ImageCodec>> {
        let lib = lib::<A>()?;
        Some(Rc::new(LibJpegCodec::<A> {
            lib,
            abi: PhantomData,
        }))
    }
    make::<V80>().or_else(make::<V62>)
}

/// What `error_exit` unwinds with.
struct Failure(String);

unsafe extern "C-unwind" fn error_exit(cinfo: *mut Common) {
    let mut buffer = [0 as c_char; 200]; // JMSG_LENGTH_MAX
                                         // SAFETY: libjpeg passes its own structure, with our error manager.
    let message = unsafe {
        if let Some(format) = (*(*cinfo).err).format_message {
            format(cinfo, buffer.as_mut_ptr());
        }
        CStr::from_ptr(buffer.as_ptr())
            .to_string_lossy()
            .into_owned()
    };
    // Not `panic!`: no panic message is printed.
    resume_unwind(Box::new(Failure(message)));
}

/// Warnings (such as a truncated file, whose missing part reads as gray)
/// are not printed.
unsafe extern "C-unwind" fn output_message(_cinfo: *mut Common) {}

/// Runs `work` on libjpeg's structure, turning `error_exit` into an error.
/// The structure is destroyed afterwards, whatever happened.
///
/// libjpeg changes the structure while it works (the scanline count), so it
/// is only reached through one raw pointer, never a reference.
fn guarded<S, R>(
    cinfo: Box<S>,
    destroy: unsafe extern "C-unwind" fn(Ptr),
    work: impl FnOnce(*mut S) -> Result<R, ImageError>,
) -> Result<R, ImageError> {
    let cinfo = Box::into_raw(cinfo);
    let result = catch_unwind(AssertUnwindSafe(|| work(cinfo)));
    // SAFETY: destroying is what libjpeg asks for after an error too, and is
    // harmless on a structure that was never created (all zeroes). The box
    // is then freed.
    unsafe {
        destroy(cinfo.cast());
        drop(Box::from_raw(cinfo));
    }
    match result {
        Ok(result) => result,
        Err(payload) => match payload.downcast::<Failure>() {
            Ok(failure) => Err(ImageError::Invalid(format!("libjpeg: {}", failure.0))),
            Err(payload) => resume_unwind(payload),
        },
    }
}

/// An error manager reporting through [`error_exit`].
fn error_manager(lib: &Lib) -> Box<ErrorMgr> {
    // SAFETY: plain data; all zeroes is valid, and std_error fills it in.
    let mut err: Box<ErrorMgr> = Box::new(unsafe { zeroed() });
    unsafe { (lib.std_error)(&mut *err) };
    err.error_exit = Some(error_exit);
    err.output_message = Some(output_message);
    err
}

struct LibJpegCodec<A: Abi> {
    lib: &'static Lib,
    abi: PhantomData<A>,
}

impl<A: Abi> ImageCodec for LibJpegCodec<A> {
    fn name(&self) -> &str {
        "libjpeg"
    }

    fn formats(&self) -> Vec<FormatSupport> {
        vec![FormatSupport::new("image/jpeg")
            .extensions(["jpg", "jpeg", "jpe", "jfif"])
            .decode()
            .encode()]
    }

    fn sniff(&self, head: &[u8]) -> Option<MediaType> {
        head.starts_with(&[0xFF, 0xD8, 0xFF])
            .then(|| "image/jpeg".parse().ok())
            .flatten()
    }

    fn decode(
        &self,
        bytes: &[u8],
        _mime: Option<&MediaType>,
        limits: &ImageLimits,
    ) -> Result<Image, ImageError> {
        let lib = self.lib;
        let mut err = error_manager(lib);
        // SAFETY: plain data; all zeroes is what libjpeg expects before
        // jpeg_CreateDecompress.
        let mut cinfo: Box<Decompress<A>> = Box::new(unsafe { zeroed() });
        cinfo.common.err = &mut *err;
        guarded(cinfo, lib.destroy_decompress, |cinfo| unsafe {
            // SAFETY: the structure is the ABI's; `bytes` outlives it.
            let ptr: Ptr = cinfo.cast();
            (lib.create_decompress)(ptr, A::VERSION, size_of::<Decompress<A>>());
            (lib.mem_src)(ptr, bytes.as_ptr(), bytes.len() as c_ulong);
            (lib.read_header)(ptr, TRUE);
            limits.check((*cinfo).image_width, (*cinfo).image_height)?;
            (*cinfo).out_color_space = match (*cinfo).jpeg_color_space {
                JCS_GRAYSCALE => JCS_GRAYSCALE,
                JCS_CMYK | JCS_YCCK => JCS_CMYK,
                _ => JCS_RGB,
            };
            (lib.start_decompress)(ptr);
            let (width, height) = ((*cinfo).output_width, (*cinfo).output_height);
            let components = (*cinfo).output_components as usize;
            let mut row = vec![0u8; width as usize * components];
            let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
            // One scanline a call: libjpeg counts them in `output_scanline`.
            for _ in 0..height {
                let mut rows = [row.as_mut_ptr()];
                if (lib.read_scanlines)(ptr, rows.as_mut_ptr(), 1) != 1 {
                    return Err(ImageError::Invalid("libjpeg: no scanline read".into()));
                }
                match components {
                    1 => pixels.extend(row.iter().flat_map(|&v| [v, v, v, 255])),
                    3 => {
                        for p in row.as_chunks::<3>().0 {
                            pixels.extend_from_slice(&[p[0], p[1], p[2], 255]);
                        }
                    }
                    // Adobe's CMYK, stored inverted, as nearly all files are.
                    4 => {
                        for p in row.as_chunks::<4>().0 {
                            let k = p[3] as u32;
                            let ink = |c: u8| (c as u32 * k / 255) as u8;
                            pixels.extend_from_slice(&[ink(p[0]), ink(p[1]), ink(p[2]), 255]);
                        }
                    }
                    n => {
                        return Err(ImageError::Unsupported(format!(
                            "libjpeg: {n} color components"
                        )));
                    }
                }
            }
            (lib.finish_decompress)(ptr);
            Image::new(width, height, pixels)
        })
    }

    fn encode(
        &self,
        image: &Image,
        _mime: &MediaType,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, ImageError> {
        let image = image.for_opaque_format(options)?;
        let lib = self.lib;
        let quality = options.quality.unwrap_or(DEFAULT_QUALITY).clamp(0.0, 1.0);
        let quality = (quality * 99.0).round() as c_int + 1;
        let progressive = options.extra("jpeg.progressive") == Some("true");

        let mut err = error_manager(lib);
        // SAFETY: as for decoding.
        let mut cinfo: Box<Compress<A>> = Box::new(unsafe { zeroed() });
        cinfo.common.err = &mut *err;
        guarded(cinfo, lib.destroy_compress, |cinfo| unsafe {
            // SAFETY: the structure is the ABI's. libjpeg allocates the
            // output with malloc; it is freed below (and leaked on an error,
            // which only bad input to libjpeg could cause).
            let ptr: Ptr = cinfo.cast();
            (lib.create_compress)(ptr, A::VERSION, size_of::<Compress<A>>());
            let mut out: *mut u8 = null_mut();
            let mut out_size: c_ulong = 0;
            (lib.mem_dest)(ptr, &mut out, &mut out_size);
            (*cinfo).image_width = image.width();
            (*cinfo).image_height = image.height();
            (*cinfo).input_components = 3;
            (*cinfo).in_color_space = JCS_RGB;
            (lib.set_defaults)(ptr);
            (lib.set_quality)(ptr, quality, TRUE);
            if progressive {
                (lib.simple_progression)(ptr);
            }
            (lib.start_compress)(ptr, TRUE);
            let mut row = Vec::with_capacity(image.width() as usize * 3);
            for pixels in image.pixels().chunks_exact(image.width() as usize * 4) {
                row.clear();
                row.extend(
                    pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .flat_map(|p| [p[0], p[1], p[2]]),
                );
                (lib.write_scanlines)(ptr, [row.as_ptr()].as_ptr(), 1);
            }
            (lib.finish_compress)(ptr);
            let bytes = std::slice::from_raw_parts(out, out_size as usize).to_vec();
            free(out.cast());
            Ok(bytes)
        })
    }
}

unsafe extern "C" {
    fn free(ptr: *mut c_void);
}
