//! Native file handoff and high-DPI pointer coordinates. The incoming payload
//! can only contain paths for the same open workflow as a manual file choice.
use super::{NativeEvent, post};
use anyhow::{Result, ensure};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicPtr, Ordering},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::DataExchange::COPYDATASTRUCT,
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

mod print;
pub use print::print;
mod avif;
pub use avif::avif;
static WINDOW: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
const MARKER: *const u16 = w!("io.github.li1214.inkpagepdf.window.2");
const OPEN: usize = 0x49504E32;

pub fn bind_window(cc: &eframe::CreationContext<'_>) -> Result<()> {
    let RawWindowHandle::Win32(window) = cc.window_handle()?.as_raw() else {
        anyhow::bail!("无法获取 InkPage PDF 主窗口。")
    };
    let hwnd = window.hwnd.get() as HWND;
    let delay = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
    if delay > 0 {
        cc.egui_ctx.options_mut(|options| {
            options.input_options.max_double_click_delay = delay as f64 / 1000.
        })
    }
    unsafe {
        ensure!(
            SetWindowSubclass(hwnd, Some(subclass), OPEN, 0) != 0,
            "无法接收文件打开请求。"
        );
        ensure!(SetPropW(hwnd, MARKER, hwnd) != 0, "无法注册应用窗口。");
    }
    WINDOW.store(hwnd, Ordering::Release);
    Ok(())
}
unsafe extern "system" fn subclass(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        if msg == WM_NCDESTROY {
            WINDOW.store(std::ptr::null_mut(), Ordering::Release);
            RemovePropW(hwnd, MARKER);
            RemoveWindowSubclass(hwnd, Some(subclass), id);
        }
        if msg == WM_COPYDATA && l != 0 {
            let packet = &*(l as *const COPYDATASTRUCT);
            if packet.dwData != OPEN
                || packet.lpData.is_null()
                || !(2..=4_194_304).contains(&packet.cbData)
            {
                return 0;
            }
            // Windows owns these bytes until the window procedure returns.
            let bytes =
                std::slice::from_raw_parts(packet.lpData.cast::<u8>(), packet.cbData as usize);
            let Ok(paths) = serde_json::from_slice::<Vec<PathBuf>>(bytes) else {
                return 0;
            };
            if paths.len() > 100
                || paths.iter().any(|p| {
                    !p.is_absolute()
                        || !matches!(crate::pictures::ext(p).as_str(), "pdf" | "inkpage")
                })
            {
                return 0;
            }
            if !paths.is_empty() {
                post(NativeEvent::Files(paths))
            }
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd);
            return 1;
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

#[cfg(not(feature = "qa"))]
pub fn drop_point() -> Option<eframe::egui::Pos2> {
    use windows_sys::Win32::{Graphics::Gdi::ScreenToClient, UI::HiDpi::GetDpiForWindow};
    let hwnd = WINDOW.load(Ordering::Acquire);
    let mut point = POINT::default();
    unsafe {
        if hwnd.is_null() || GetCursorPos(&mut point) == 0 || ScreenToClient(hwnd, &mut point) == 0
        {
            return None;
        }
        let scale = GetDpiForWindow(hwnd) as f32 / 96.;
        (scale > 0.).then(|| eframe::egui::pos2(point.x as f32 / scale, point.y as f32 / scale))
    }
}

#[cfg(not(feature = "qa"))]
mod session {
    use super::*;
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr::null, thread, time::Duration};
    use windows_sys::Win32::System::Threading::*;
    pub struct Guard(HANDLE);
    impl Drop for Guard {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    unsafe extern "system" fn find(hwnd: HWND, out: LPARAM) -> i32 {
        unsafe {
            if GetPropW(hwnd, MARKER) == hwnd {
                *(out as *mut HWND) = hwnd;
                return 0;
            }
            1
        }
    }
    pub fn acquire(paths: &[PathBuf]) -> Result<Option<Guard>> {
        // Keep the handle alive while the owner runs, even during cold startup.
        let (guard, existing) = unsafe {
            let handle = CreateMutexW(
                null(),
                0,
                w!("Local\\io.github.li1214.inkpagepdf.session.2"),
            );
            let existing = GetLastError() == ERROR_ALREADY_EXISTS;
            ensure!(!handle.is_null(), "无法初始化应用会话。");
            (Guard(handle), existing)
        };
        if !existing {
            return Ok(Some(guard));
        }
        let mut hwnd: HWND = std::ptr::null_mut();
        for _ in 0..100 {
            unsafe {
                EnumWindows(Some(find), std::ptr::addr_of_mut!(hwnd) as LPARAM);
            }
            if !hwnd.is_null() {
                break;
            }
            thread::sleep(Duration::from_millis(40));
        }
        ensure!(!hwnd.is_null(), "另一个 InkPage PDF 正在启动，请稍后再试。");
        let mut bytes = serde_json::to_vec(paths)?;
        let packet = COPYDATASTRUCT {
            dwData: OPEN,
            cbData: bytes.len().try_into()?,
            lpData: bytes.as_mut_ptr().cast(),
        };
        let mut accepted = 0usize;
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let process = Guard(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid));
            ensure!(!process.0.is_null(), "无法确认运行中的 InkPage PDF。");
            let mut buf = vec![0u16; 32768];
            let mut len = buf.len() as u32;
            ensure!(
                QueryFullProcessImageNameW(process.0, 0, buf.as_mut_ptr(), &mut len) != 0,
                "无法确认应用路径。"
            );
            let other = PathBuf::from(OsString::from_wide(&buf[..len as usize]));
            if !same_file::is_same_file(std::env::current_exe()?, other)? {
                // The installed and portable editions must not send each
                // other document names without an explicit open command.
                anyhow::bail!("已从另一位置启动 InkPage PDF，请先关闭另一个版本。")
            }
            AllowSetForegroundWindow(pid);
            let delivered = SendMessageTimeoutW(
                hwnd,
                WM_COPYDATA,
                0,
                std::ptr::addr_of!(packet) as LPARAM,
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                5000,
                &mut accepted,
            );
            ensure!(
                delivered != 0 && accepted == 1,
                "无法把文件交给正在运行的编辑器，请在应用内打开。"
            )
        }
        Ok(None)
    }
}
#[cfg(not(feature = "qa"))]
pub use session::acquire;
