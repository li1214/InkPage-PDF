use anyhow::{Context, Result, ensure};
use image::{DynamicImage, RgbaImage};

unsafe extern "C" {
    fn ink_avif(data: *const u8, size: usize, width: *mut u32, height: *mut u32) -> *mut u8;
    fn ink_free(data: *mut u8);
}
pub fn avif(bytes: &[u8]) -> Result<DynamicImage> {
    let (mut w, mut h) = (0, 0);
    let data = unsafe { ink_avif(bytes.as_ptr(), bytes.len(), &mut w, &mut h) };
    ensure!(!data.is_null(), "系统无法解码这张图片，请尝试转换为 PNG。");
    // CoreGraphics supplies premultiplied sRGB pixels in row order, while the
    // portable project stores straight alpha. Copy before freeing the C buffer.
    let mut bytes = unsafe { std::slice::from_raw_parts(data, (w * h * 4) as usize) }.to_vec();
    unsafe { ink_free(data) };
    for pixel in bytes.as_chunks_mut::<4>().0 {
        let a = pixel[3] as u32;
        if a > 0 && a < 255 {
            for n in &mut pixel[..3] {
                *n = ((u32::from(*n) * 255 + a / 2) / a).min(255) as u8
            }
        }
    }
    Ok(DynamicImage::ImageRgba8(
        RgbaImage::from_vec(w, h, bytes).context("无效图片")?,
    ))
}

use super::{NativeEvent, post};
#[cfg(not(feature = "qa"))]
use eframe::egui::Pos2;
use std::{
    ffi::{CStr, CString, c_char},
    path::PathBuf,
    sync::Arc,
};
unsafe extern "C" {
    fn ink_prepare(callback: extern "C" fn(i32, *const c_char));
    fn ink_menu();
    fn ink_click_interval() -> f64;
    #[cfg(not(feature = "qa"))]
    fn ink_pointer(x: *mut f64, y: *mut f64) -> bool;
    fn ink_print(data: *const u8, length: usize, title: *const c_char) -> i32;
}
extern "C" fn receive(code: i32, buf: *const c_char) {
    let s = || {
        unsafe { CStr::from_ptr(buf) }
            .to_string_lossy()
            .into_owned()
    };
    match code {
        0 if !buf.is_null() => post(NativeEvent::Files(vec![PathBuf::from(s())])),
        16 if !buf.is_null() => post(NativeEvent::Paste(s())),
        1..=32 => post(NativeEvent::Menu(code)),
        _ => {}
    }
}
pub fn prepare() {
    unsafe { ink_prepare(receive) }
}
pub fn setup_menu(ctx: &eframe::egui::Context) {
    unsafe { ink_menu() }
    let delay = unsafe { ink_click_interval() };
    if delay > 0. {
        ctx.options_mut(|options| options.input_options.max_double_click_delay = delay)
    }
}
#[cfg(not(feature = "qa"))]
pub fn drop_point() -> Option<Pos2> {
    let (mut x, mut y) = (0., 0.);
    unsafe { ink_pointer(&mut x, &mut y) }.then(|| Pos2::new(x as f32, y as f32))
}
pub fn print(pdf: Arc<[u8]>, name: &str) -> Result<bool> {
    let title = CString::new(name.replace('\0', ""))?;
    let printed = unsafe { ink_print(pdf.as_ptr(), pdf.len(), title.as_ptr()) };
    ensure!(printed >= 0, "无法创建打印任务，请检查系统打印设置。");
    Ok(printed > 0)
}

#[cfg(feature = "qa")]
pub fn test_drop(path: &std::path::Path) -> bool {
    unsafe extern "C" {
        fn ink_test_drop(file: *const c_char) -> bool;
    }
    let file = CString::new(path.to_string_lossy().as_bytes()).unwrap();
    unsafe { ink_test_drop(file.as_ptr()) }
}

#[cfg(feature = "qa")]
pub fn test_menu(tag: i32) {
    unsafe extern "C" {
        fn ink_test_menu(tag: i32);
    }
    unsafe { ink_test_menu(tag) }
}
