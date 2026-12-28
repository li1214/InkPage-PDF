#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod files;
mod model;
mod pdf;
mod pictures;
mod platform;
#[cfg(any(windows, test))]
mod print_layout;
#[cfg(test)]
mod tests;
mod ui;
mod worker;
use anyhow::{Context, Result};
use std::{path::PathBuf, sync::OnceLock};
fn resources() -> Result<PathBuf> {
    if cfg!(test) {
        return Ok(PathBuf::from(env!("INKPAGE_TEST_RESOURCES")));
    }
    let exe = std::env::current_exe()?;
    let dir = exe.parent().context("无法定位应用")?;
    let root = if dir.ends_with("MacOS") {
        dir.parent().context("无法定位资源")?
    } else {
        dir
    };
    Ok(root.join("Resources"))
}
fn runtime_library(name: &str) -> Result<PathBuf> {
    let dir = resources()?;
    #[cfg(target_os = "macos")]
    if dir.parent().is_some_and(|p| p.ends_with("Contents")) {
        return Ok(dir.with_file_name("Frameworks").join(name));
    }
    Ok(dir.join(name))
}
fn font() -> Result<&'static [u8]> {
    static FONT: OnceLock<Vec<u8>> = OnceLock::new();
    if let Some(font) = FONT.get() {
        return Ok(font);
    }
    let bytes =
        std::fs::read(resources()?.join("NotoSansSC-Regular.ttf")).context("无法读取内置字体")?;
    Ok(FONT.get_or_init(|| bytes))
}
fn launch() -> Result<()> {
    use eframe::egui;
    #[cfg(target_os = "macos")]
    crate::platform::prepare();
    let mut paths = Vec::new();
    for arg in std::env::args_os().skip(1) {
        let path = PathBuf::from(arg);
        if path.is_absolute() && matches!(pictures::ext(&path).as_str(), "pdf" | "inkpage") {
            paths.push(path)
        }
    }
    #[cfg(all(windows, not(feature = "qa")))]
    let Some(_session) = platform::acquire(&paths)? else {
        return Ok(());
    };
    let bytes = std::fs::read(resources()?.join("icon-small.png"))?;
    let app_icon =
        image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)?.into_rgba8();
    let icon = egui::IconData {
        width: app_icon.width(),
        height: app_icon.height(),
        rgba: app_icon.into_vec(),
    };
    let viewport = egui::ViewportBuilder::default()
        .with_title("InkPage PDF")
        .with_inner_size([1280., 830.])
        .with_min_inner_size([940., 620.])
        .with_icon(icon.clone())
        .with_active(!cfg!(feature = "qa"))
        .with_drag_and_drop(true);
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "InkPage PDF",
        options,
        Box::new(move |cc| {
            #[cfg(windows)]
            platform::bind_window(cc)?;
            Ok(Box::new(ui::App::new(&cc.egui_ctx, icon, paths)?))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}
fn main() {
    #[cfg(feature = "qa")]
    ui::start_test_clock();
    if let Err(error) = launch() {
        eprintln!("{error:#}");
        #[cfg(not(feature = "qa"))]
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("无法启动 InkPage PDF")
            .set_description(format!("{error:#}"))
            .show();
        std::process::exit(1);
    }
}
