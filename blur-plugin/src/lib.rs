use std::{
    f64::consts::PI,
    ffi::{CStr, c_char},
    slice,
    str::SplitWhitespace,
};

use anyhow::{Context, anyhow};
use clap::Parser;

/// Gaussian blur.
///
/// Supported parameters:
/// --radius=<VALUE>        blur radius in pixels (default is 3)
/// --sigma=<VALUE>         standard deviation (default value depends on the radius)
/// --iterations=<VALUE>    number of iterations (default is 1)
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

    let rgba_data_sz = 4 * width * height;

    let sigma = params
        .sigma
        .unwrap_or_else(|| -0.25f64.exp2() * (params.radius as f64) / 3.0);

    let gf = calculate_gauss_func(params.radius, sigma);

    let mut tmp_rgba_data = vec![0u8; rgba_data_sz];

    // SAFETY: The rgba_data pointer must point to a memory area of size
    // width * height * 4 bytes and meet all the conditions of the
    // slice::from_raw_parts_mut function.
    let rgba_data: &mut [u8] = unsafe { slice::from_raw_parts_mut(rgba_data, rgba_data_sz) };

    for _ in 0..params.iterations {
        gaussian_blur(
            width,
            height,
            rgba_data,
            &mut tmp_rgba_data,
            params.radius,
            &gf,
        );
    }

    Ok(())
}

#[derive(Debug, clap::Parser)]
#[command(disable_help_flag = true)]
#[command(disable_help_subcommand = true)]
struct Params {
    #[arg(long)]
    #[arg(default_value_t = 3)]
    radius: usize,

    #[arg(long)]
    sigma: Option<f64>,

    #[arg(long)]
    #[arg(default_value_t = 1)]
    iterations: usize,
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

fn calculate_gauss_func(radius: usize, sigma: f64) -> Vec<f64> {
    let t1 = 2.0 * sigma * sigma;
    let t2 = (PI * t1).sqrt();

    let mut gf = vec![0.0; 2 * radius + 1];
    gf[radius] = 1.0 / t2;

    let mut sum = gf[radius];

    for i in 0..radius {
        let val = (-(((radius - i) * (radius - i)) as f64) / t1).exp() / t2;
        gf[i] = val;
        gf[2 * radius - i] = val;
        sum += val + val;
    }

    for val in &mut gf {
        *val /= sum;
    }

    gf
}

#[inline]
fn gaussian_blur(
    width: usize,
    height: usize,
    rgba_data: &mut [u8],
    tmp_rgba_data: &mut [u8],
    radius: usize,
    gf: &[f64],
) {
    horizontal_convolution(width, height, rgba_data, tmp_rgba_data, radius, gf);
    vertical_convolution(width, height, tmp_rgba_data, rgba_data, radius, gf);
}

fn horizontal_convolution(
    width: usize,
    height: usize,
    rgba_data_src: &[u8],
    rgba_data_dst: &mut [u8],
    radius: usize,
    gf: &[f64],
) {
    debug_assert_eq!(rgba_data_src.len(), 4 * width * height);
    debug_assert_eq!(rgba_data_dst.len(), 4 * width * height);
    debug_assert_eq!(gf.len(), 2 * radius + 1);

    let mut offset = 0;
    for _row in 0..height {
        for col in 0..width {
            let mut vals = [0f64; 4];
            for i in 0..=(2 * radius) {
                let index = offset
                    + if col + i >= radius {
                        4 * (col + i - radius).min(width - 1)
                    } else {
                        0
                    };
                // SAFETY: To speed up the work, index access is used here without checks,
                // and out-of-bounds is excluded.
                unsafe {
                    let gf = gf.get_unchecked(i);
                    *vals.get_unchecked_mut(0) += *rgba_data_src.get_unchecked(index) as f64 * gf;
                    *vals.get_unchecked_mut(1) +=
                        *rgba_data_src.get_unchecked(index + 1) as f64 * gf;
                    *vals.get_unchecked_mut(2) +=
                        *rgba_data_src.get_unchecked(index + 2) as f64 * gf;
                    *vals.get_unchecked_mut(3) +=
                        *rgba_data_src.get_unchecked(index + 3) as f64 * gf;
                }
            }
            let index = offset + 4 * col;
            // SAFETY: To speed up the work, index access is used here without checks,
            // and out-of-bounds is excluded.
            unsafe {
                *rgba_data_dst.get_unchecked_mut(index) = vals.get_unchecked(0).round() as u8;
                *rgba_data_dst.get_unchecked_mut(index + 1) = vals.get_unchecked(1).round() as u8;
                *rgba_data_dst.get_unchecked_mut(index + 2) = vals.get_unchecked(2).round() as u8;
                *rgba_data_dst.get_unchecked_mut(index + 3) = vals.get_unchecked(3).round() as u8;
            }
        }
        offset += 4 * width;
    }
}

fn vertical_convolution(
    width: usize,
    height: usize,
    rgba_data_src: &[u8],
    rgba_data_dst: &mut [u8],
    radius: usize,
    gf: &[f64],
) {
    debug_assert_eq!(rgba_data_src.len(), 4 * width * height);
    debug_assert_eq!(rgba_data_dst.len(), 4 * width * height);
    debug_assert_eq!(gf.len(), 2 * radius + 1);

    for col in 0..(4 * width) {
        for row in 0..height {
            let mut val = 0f64;
            for i in 0..=(2 * radius) {
                let r = if row + i >= radius {
                    (row + i - radius).min(height - 1)
                } else {
                    0
                };
                // SAFETY: To speed up the work, index access is used here without checks,
                // and out-of-bounds is excluded.
                unsafe {
                    val += *rgba_data_src.get_unchecked(4 * r * width + col) as f64
                        * gf.get_unchecked(i);
                }
            }
            // SAFETY: To speed up the work, index access is used here without checks,
            // and out-of-bounds is excluded.
            unsafe {
                *rgba_data_dst.get_unchecked_mut(4 * row * width + col) = val.round() as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculate_gauss_func_test() {
        let gf = calculate_gauss_func(3, 0.84089642);

        assert!((gf.iter().sum::<f64>() - 1.0).abs() < f64::EPSILON);

        // build matrix (gf)' * (gf)
        let sz = gf.len();
        let mut gm = vec![0f64; sz * sz];
        for row in 0..sz {
            for col in 0..sz {
                gm[row * sz + col] = gf[row] * gf[col];
            }
        }

        // Expected values and comparison method taken from
        // https://github.com/boostorg/gil/blob/develop/test/core/image_processing/simple_kernels.cpp

        #[rustfmt::skip]
        let expected_gm = [
            6.67847706e-7, 2.29160778e-5, 1.91169232e-4, 3.87713181e-4, 1.91169232e-4, 2.29160778e-5, 6.67847706e-7,
            2.29160778e-5, 7.86326905e-4, 6.55965268e-3, 1.33037298e-2, 6.55965268e-3, 7.86326905e-4, 2.29160778e-5,
            1.91169232e-4, 6.55965268e-3, 5.47215706e-2, 1.10981636e-1, 5.47215706e-2, 6.55965268e-3, 1.91169232e-4,
            3.87713181e-4, 1.33037298e-2, 1.10981636e-1, 2.25083518e-1, 1.10981636e-1, 1.33037298e-2, 3.87713181e-4,
            1.91169232e-4, 6.55965268e-3, 5.47215706e-2, 1.10981636e-1, 5.47215706e-2, 6.55965268e-3, 1.91169232e-4,
            2.29160778e-5, 7.86326905e-4, 6.55965268e-3, 1.33037298e-2, 6.55965268e-3, 7.86326905e-4, 2.29160778e-5,
            6.67847706e-7, 2.29160778e-5, 1.91169232e-4, 3.87713181e-4, 1.91169232e-4, 2.29160778e-5, 6.67847706e-7,
        ];

        assert_eq!(gm.len(), expected_gm.len());

        assert!(
            gm.iter()
                .zip(expected_gm.iter())
                .map(|(a, b)| (a - b).abs() / b)
                .max_by(|a, b| a.total_cmp(b))
                .unwrap()
                < 1.0
        )
    }

    // DATA_1 (Generated and verified with Python NumPy)

    #[rustfmt::skip]
    const DATA_1: [u8; 4 * 3 * 5] = [
         55, 174, 192,  16, 154,  10,  87,  35,  86,   2, 151,  44,
        173, 210,  23,  79, 242,  19, 145, 212, 224, 151, 204,  66,
         29, 250,   9, 233,  12, 118, 233, 246,   1, 243,  12, 137,
        217,  92, 199, 126, 145,   7, 230, 192, 221, 140, 253, 137,
        201, 205, 179, 178,  98, 158,  88, 122,  66,  94, 128, 228,
    ];

    const GF_1: [f64; 3] = [0.25, 0.5, 0.25];

    #[rustfmt::skip]
    const DATA_1_H: [u8; 4 * 3 * 5] = [
         80, 133, 166,  21, 112,  49, 129,  33, 103,   4, 135,  42,
        190, 162,  53, 112, 220, 100, 129, 142, 229, 118, 189, 103,
         25, 217,  65, 236,  13, 182, 122, 216,   4, 212,  67, 164,
        199,  71, 207, 143, 182,  62, 228, 162, 202, 107, 247, 151,
        175, 193, 156, 164, 116, 154, 121, 163,  74, 110, 118, 202,
    ];

    #[rustfmt::skip]
    const DATA_1_V: [u8; 4 * 3 * 5] = [
         85, 183, 150,  32, 176,  12, 102,  79, 121,  39, 164,  49,
        108, 211,  62, 102, 163,  42, 153, 176, 134, 137, 143,  78,
        112, 201,  60, 168, 103,  66, 210, 224, 112, 194, 120, 119,
        166, 160, 147, 166, 100,  73, 195, 188, 127, 154, 162, 160,
        205, 177, 184, 165, 110, 120, 124, 140, 105, 106, 159, 205,
    ];

    #[rustfmt::skip]
    const DATA_1_H_V: [u8; 4 * 3 * 5] = [
        108, 140, 138,  44, 139,  62, 129,  60, 135,  33, 149,  57,
        121, 169,  84, 120, 141, 108, 127, 133, 141, 113, 145, 103,
        110, 167,  98, 182, 107, 132, 150, 184, 110, 162, 143, 146,
        150, 138, 159, 171, 123, 115, 175, 176, 121, 134, 170, 167,
        181, 163, 169, 159, 133, 131, 148, 163, 106, 109, 150, 189,
    ];

    fn check(d1: &[u8], d2: &[u8]) -> bool {
        // due to the use of real numbers and rounding,
        // the result may have an error of up to 1.
        d1.iter()
            .zip(d2)
            .map(|(a, b)| if a > b { a - b } else { b - a })
            .max()
            .unwrap()
            <= 1
    }

    #[test]
    fn horizontal_convolution_test_1_1() {
        let mut buf = vec![0u8; 4 * 3 * 5];
        horizontal_convolution(3, 5, &DATA_1, &mut buf, 1, &GF_1);
        assert!(check(&buf, &DATA_1_H));
    }

    #[test]
    fn horizontal_convolution_test_1_2() {
        let mut buf = vec![0u8; 4 * 3 * 5];
        horizontal_convolution(3, 5, &DATA_1_V, &mut buf, 1, &GF_1);
        assert!(check(&buf, &DATA_1_H_V));
    }

    #[test]
    fn vertical_convolution_test_1_1() {
        let mut buf = vec![0u8; 4 * 3 * 5];
        vertical_convolution(3, 5, &DATA_1, &mut buf, 1, &GF_1);
        assert!(check(&buf, &DATA_1_V));
    }

    #[test]
    fn vertical_convolution_test_1_2() {
        let mut buf = vec![0u8; 4 * 3 * 5];
        vertical_convolution(3, 5, &DATA_1_H, &mut buf, 1, &GF_1);
        assert!(check(&buf, &DATA_1_H_V));
    }

    // DATA 2
    #[rustfmt::skip]
    const DATA_2: [u8; 4 * 1 * 1] = [
         55, 174, 192,  16,
    ];

    const GF_2: [f64; 3] = [0.1, 0.8, 0.1];

    #[test]
    fn horizontal_convolution_test_2_1() {
        let mut buf = vec![0u8; 4 * 1 * 1];
        horizontal_convolution(1, 1, &DATA_2, &mut buf, 1, &GF_2);
        assert_eq!(buf, DATA_2);
    }

    #[test]
    fn vertical_convolution_test_2_1() {
        let mut buf = vec![0u8; 4 * 1 * 1];
        vertical_convolution(1, 1, &DATA_2, &mut buf, 1, &GF_2);
        assert_eq!(buf, DATA_2);
    }
}
