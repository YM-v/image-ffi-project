use std::{
    ffi::{CStr, c_char},
    str::SplitWhitespace,
};

use anyhow::{Context, anyhow};
use clap::Parser;

/// Flips an image horizontally, vertically, or both.
///
/// Supported parameters:
/// --horizontal    flip horizontally
/// --vertical      flip vertically
///
/// Parsing of parameters is performed using the clap crate.
///
/// # Safety
///
/// The caller must ensure that the arguments passed to the function are valid:
/// 1. The rgba_data pointer must point to a memory buffer of size width * height * 4 bytes.
/// 2. The params pointer may be NULL or point to a null-terminated UTF-8 parameter string.
///
/// If conditions 1 and/or 2 are not met, the function's behavior is undefined.
///
/// It is guaranteed that if width or height is zero, the function will not access the
/// rgba_data and params pointers and will return immediately.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn process_image(
    width: u32,
    height: u32,
    rgba_data: *mut u8,
    params: *const c_char,
) {
    if let Err(e) = unsafe {
        process_image_impl(width, height, rgba_data, params).context("Image processing failed")
    } {
        eprintln!("{e:?}");
    }
}

unsafe fn process_image_impl(
    width: u32,
    height: u32,
    rgba_data: *mut u8,
    params: *const c_char,
) -> anyhow::Result<()> {
    if width == 0 || height == 0 {
        return Ok(());
    }

    let width = width as usize;
    let height = height as usize;

    let params = if !params.is_null() {
        // SAFETY: The params pointer must point to a null-terminated UTF-8 parameter string.
        unsafe { CStr::from_ptr(params) }
            .to_str()
            .context("Failed to parse parameters")?
    } else {
        ""
    };
    let params =
        Params::try_parse_from(ParamsIter::new(params)).context("Failed to parse parameters")?;

    if rgba_data.is_null() {
        return Err(anyhow!("Image data pointer is null"));
    }

    // SAFETY: The rgba_data pointer must point to a memory area of size
    // width * height * 4 bytes.
    match (params.horizontal, params.vertical) {
        (true, true) => unsafe { flip_hv(width, height, rgba_data) },
        (true, false) => unsafe { flip_h(width, height, rgba_data) },
        (false, true) => unsafe { flip_v(width, height, rgba_data) },
        _ => {}
    }

    Ok(())
}

#[derive(Debug, clap::Parser)]
#[command(disable_help_flag = true)]
#[command(disable_help_subcommand = true)]
struct Params {
    #[arg(long)]
    horizontal: bool,

    #[arg(long)]
    vertical: bool,
}

struct ParamsIter<'a> {
    first_call: bool,
    params: SplitWhitespace<'a>,
}

impl<'a> ParamsIter<'a> {
    fn new(params: &'a str) -> Self {
        Self {
            first_call: true,
            params: params.split_whitespace(),
        }
    }
}

impl<'a> Iterator for ParamsIter<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        if self.first_call {
            self.first_call = false;
            Some("Supported parameters:")
        } else {
            self.params.next()
        }
    }
}

unsafe fn flip_h(width: usize, height: usize, rgba_data: *mut u8) {
    unsafe {
        let mut p = rgba_data;
        let mut q = rgba_data.add(4 * width * (height - 1));
        while p < q {
            for _ in 0..(4 * width) {
                std::ptr::swap(p, q);
                p = p.add(1);
                q = q.add(1);
            }
            q = q.sub(8 * width);
        }
    }
}

unsafe fn flip_v(width: usize, height: usize, rgba_data: *mut u8) {
    unsafe {
        for col in 0..height {
            let mut p = rgba_data.add(4 * width * col);
            let mut q = p.add(4 * (width - 1));
            while p < q {
                std::ptr::swap(p, q);
                std::ptr::swap(p.add(1), q.add(1));
                std::ptr::swap(p.add(2), q.add(2));
                std::ptr::swap(p.add(3), q.add(3));
                p = p.add(4);
                q = q.sub(4);
            }
        }
    }
}

unsafe fn flip_hv(width: usize, height: usize, rgba_data: *mut u8) {
    unsafe {
        let mut p = rgba_data;
        let mut q = rgba_data.add(4 * (width * height - 1));
        while p < q {
            std::ptr::swap(p, q);
            std::ptr::swap(p.add(1), q.add(1));
            std::ptr::swap(p.add(2), q.add(2));
            std::ptr::swap(p.add(3), q.add(3));
            p = p.add(4);
            q = q.sub(4);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // DATA_1

    #[rustfmt::skip]
    const DATA_1: [u8; 4 * 3 * 5] = [
         0,  1,  2,  3,  4,  5,  6,  7,  8,  9, 10, 11,
        12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
        24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35,
        36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
        48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59,
    ];

    #[rustfmt::skip]
    const DATA_1_FLIP_H: [u8; 4 * 3 * 5] = [
        48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59,
        36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
        24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35,
        12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
         0,  1,  2,  3,  4,  5,  6,  7,  8,  9, 10, 11,
    ];

    #[rustfmt::skip]
    const DATA_1_FLIP_V: [u8; 4 * 3 * 5] = [
         8,  9, 10, 11,  4,  5,  6,  7,  0,  1,  2,  3,
        20, 21, 22, 23, 16, 17, 18, 19, 12, 13, 14, 15,
        32, 33, 34, 35, 28, 29, 30, 31, 24, 25, 26, 27,
        44, 45, 46, 47, 40, 41, 42, 43, 36, 37, 38, 39,
        56, 57, 58, 59, 52, 53, 54, 55, 48, 49, 50, 51,
    ];

    #[rustfmt::skip]
    const DATA_1_FLIP_HV: [u8; 4 * 3 * 5] = [
        56, 57, 58, 59, 52, 53, 54, 55, 48, 49, 50, 51,
        44, 45, 46, 47, 40, 41, 42, 43, 36, 37, 38, 39,
        32, 33, 34, 35, 28, 29, 30, 31, 24, 25, 26, 27,
        20, 21, 22, 23, 16, 17, 18, 19, 12, 13, 14, 15,
         8,  9, 10, 11,  4,  5,  6,  7,  0,  1,  2,  3,
    ];

    #[test]
    fn flip_h_test_1() {
        let mut rgba_data = DATA_1;
        unsafe { flip_h(3, 5, rgba_data.as_mut_ptr()) };
        assert_eq!(rgba_data, DATA_1_FLIP_H);
    }

    #[test]
    fn flip_v_test_1() {
        let mut rgba_data = DATA_1;
        unsafe { flip_v(3, 5, rgba_data.as_mut_ptr()) };
        assert_eq!(rgba_data, DATA_1_FLIP_V);
    }

    #[test]
    fn flip_hv_test_1() {
        let mut rgba_data = DATA_1;
        unsafe { flip_hv(3, 5, rgba_data.as_mut_ptr()) };
        assert_eq!(rgba_data, DATA_1_FLIP_HV);
    }

    // DATA_2

    #[rustfmt::skip]
    const DATA_2: [u8; 4 * 4 * 6] = [
         0,  1,  2,  3,  4,  5,  6,  7,  8,  9, 10, 11, 12, 13, 14, 15,
        16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
        32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
        48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
        64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79,
        80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95,
    ];

    #[rustfmt::skip]
    const DATA_2_FLIP_H: [u8; 4 * 4 * 6] = [
        80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95,
        64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79,
        48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
        32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
        16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
         0,  1,  2,  3,  4,  5,  6,  7,  8,  9, 10, 11, 12, 13, 14, 15,
    ];

    #[rustfmt::skip]
    const DATA_2_FLIP_V: [u8; 4 * 4 * 6] = [
        12, 13, 14, 15,  8,  9, 10, 11,  4,  5,  6,  7,  0,  1,  2,  3,
        28, 29, 30, 31, 24, 25, 26, 27, 20, 21, 22, 23, 16, 17, 18, 19,
        44, 45, 46, 47, 40, 41, 42, 43, 36, 37, 38, 39, 32, 33, 34, 35,
        60, 61, 62, 63, 56, 57, 58, 59, 52, 53, 54, 55, 48, 49, 50, 51,
        76, 77, 78, 79, 72, 73, 74, 75, 68, 69, 70, 71, 64, 65, 66, 67,
        92, 93, 94, 95, 88, 89, 90, 91, 84, 85, 86, 87, 80, 81, 82, 83,
    ];

    #[rustfmt::skip]
    const DATA_2_FLIP_HV: [u8; 4 * 4 * 6] = [
        92, 93, 94, 95, 88, 89, 90, 91, 84, 85, 86, 87, 80, 81, 82, 83,
        76, 77, 78, 79, 72, 73, 74, 75, 68, 69, 70, 71, 64, 65, 66, 67,
        60, 61, 62, 63, 56, 57, 58, 59, 52, 53, 54, 55, 48, 49, 50, 51,
        44, 45, 46, 47, 40, 41, 42, 43, 36, 37, 38, 39, 32, 33, 34, 35,
        28, 29, 30, 31, 24, 25, 26, 27, 20, 21, 22, 23, 16, 17, 18, 19,
        12, 13, 14, 15,  8,  9, 10, 11,  4,  5,  6,  7,  0,  1,  2,  3,
    ];

    #[test]
    fn flip_h_test_2() {
        let mut rgba_data = DATA_2;
        unsafe { flip_h(4, 6, rgba_data.as_mut_ptr()) };
        assert_eq!(rgba_data, DATA_2_FLIP_H);
    }

    #[test]
    fn flip_v_test_2() {
        let mut rgba_data = DATA_2;
        unsafe { flip_v(4, 6, rgba_data.as_mut_ptr()) };
        assert_eq!(rgba_data, DATA_2_FLIP_V);
    }

    #[test]
    fn flip_hv_test_2() {
        let mut rgba_data = DATA_2;
        unsafe { flip_hv(4, 6, rgba_data.as_mut_ptr()) };
        assert_eq!(rgba_data, DATA_2_FLIP_HV);
    }
}
