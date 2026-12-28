#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::*;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

use eframe::egui;
use std::{path::PathBuf, sync::Mutex};

#[cfg_attr(windows, allow(dead_code))]
#[derive(Debug)]
pub enum NativeEvent {
    Menu(i32),
    Files(Vec<PathBuf>),
    Paste(String),
}
static INBOX: Mutex<(Vec<NativeEvent>, Option<egui::Context>)> = Mutex::new((Vec::new(), None));
pub fn connect(ctx: egui::Context) {
    #[cfg(target_os = "macos")]
    setup_menu(&ctx);
    INBOX.lock().unwrap().1 = Some(ctx);
}
fn post(event: NativeEvent) {
    let mut q = INBOX.lock().unwrap();
    match event {
        NativeEvent::Files(files) if matches!(q.0.last(), Some(NativeEvent::Files(_))) => {
            if let Some(NativeEvent::Files(prev)) = q.0.last_mut() {
                prev.extend(files)
            }
        }
        event => q.0.push(event),
    }
    let ctx = q.1.clone();
    drop(q);
    if let Some(ctx) = ctx {
        ctx.request_repaint()
    }
}
pub fn events() -> Vec<NativeEvent> {
    std::mem::take(&mut INBOX.lock().unwrap().0)
}
