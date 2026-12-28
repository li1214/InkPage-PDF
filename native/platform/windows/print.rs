//! All GDI and PDFium handles live on the PDF worker. UI commands remain
//! blocked until the system dialog is cancelled or the spooler accepts the job.
use super::{Ordering, WINDOW};
use crate::{
    pdf::{Document, Engine},
    print_layout::{Layout, layout},
};
use anyhow::{Result, ensure};
use std::{mem::size_of, ptr::null_mut, sync::Arc};
#[cfg(not(feature = "qa"))]
use windows_sys::Win32::Storage::Xps::*;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::Controls::Dialogs::*};

struct Selection(PRINTDLGW);
impl Drop for Selection {
    fn drop(&mut self) {
        unsafe {
            if !self.0.hDC.is_null() {
                DeleteDC(self.0.hDC);
            }
            for allocation in [self.0.hDevMode, self.0.hDevNames] {
                if !allocation.is_null() {
                    GlobalFree(allocation);
                }
            }
        }
    }
}

fn info(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    }
}
fn draw(doc: &Document, page: usize, dc: HDC, layout: &Layout) -> Result<()> {
    let [w, h] = layout.source;
    let bytes = doc.print_pixels(page, layout.rotate, w, h)?;
    let bitmap = info(w as i32, h as i32);
    unsafe {
        SetStretchBltMode(dc, HALFTONE);
        SetBrushOrgEx(dc, 0, 0, null_mut());
        let rows = StretchDIBits(
            dc,
            layout.offset[0],
            layout.offset[1],
            layout.target[0],
            layout.target[1],
            0,
            0,
            w as i32,
            h as i32,
            bytes.as_ptr().cast(),
            &bitmap,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        ensure!(rows > 0, "无法绘制打印稿第 {} 页。", page + 1);
    }
    Ok(())
}

#[cfg(not(feature = "qa"))]
fn spool(doc: &Document, pd: &PRINTDLGW, title: &str) -> Result<bool> {
    let dc = pd.hDC;
    ensure!(!dc.is_null(), "无法连接所选打印机。");
    let (first, last) = if pd.Flags & PD_PAGENUMS != 0 {
        (pd.nFromPage as usize, pd.nToPage as usize)
    } else {
        (1, doc.count())
    };
    ensure!(
        first > 0 && first <= last && last <= doc.count(),
        "打印页码超出范围。"
    );
    let title: Vec<_> = title.replace('\0', "").encode_utf16().chain([0]).collect();
    let job = DOCINFOW {
        cbSize: size_of::<DOCINFOW>() as i32,
        lpszDocName: title.as_ptr(),
        ..Default::default()
    };
    let started = unsafe { StartDocW(dc, &job) };
    if started <= 0 && unsafe { GetLastError() } == ERROR_CANCELLED {
        return Ok(false);
    }
    ensure!(started > 0, "无法开始打印，请检查打印机及队列。");
    struct Active(HDC);
    impl Drop for Active {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    AbortDoc(self.0);
                }
            }
        }
    }
    let mut active = Active(dc);
    for i in first - 1..last {
        let size = doc.print_size(i)?;
        let cap = |index: u32| unsafe { GetDeviceCaps(dc, index as i32) };
        let fit = layout(
            size,
            [cap(HORZRES), cap(VERTRES)],
            [cap(LOGPIXELSX), cap(LOGPIXELSY)],
        )?;
        ensure!(unsafe { StartPage(dc) } > 0, "无法开始第 {} 页。", i + 1);
        draw(doc, i, dc, &fit)?;
        ensure!(unsafe { EndPage(dc) } > 0, "无法完成第 {} 页。", i + 1);
    }
    ensure!(unsafe { EndDoc(dc) } > 0, "打印机未接收任务。");
    active.0 = null_mut();
    Ok(true)
}

// The QA executable contains no spool function. Draw into a memory DC instead
// and cancel the native dialog at initialization, including on CI.
#[cfg(feature = "qa")]
unsafe extern "system" fn cancel(hwnd: HWND, msg: u32, _: WPARAM, _: LPARAM) -> usize {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if msg == WM_INITDIALOG {
        unsafe {
            PostMessageW(hwnd, WM_COMMAND, IDCANCEL as usize, 0);
        }
        eprintln!("INKPAGE_QA_PRINT_CANCEL Win32");
    }
    0
}

#[cfg(feature = "qa")]
fn memory_proof(doc: &Document) -> Result<()> {
    let (w, h) = (620, 860);
    let settings = layout(doc.print_size(0)?, [w, h], [72, 72])?;
    let mut pixels = null_mut();
    let dc = unsafe { CreateCompatibleDC(null_mut()) };
    ensure!(!dc.is_null(), "Memory DC");
    let bitmap =
        unsafe { CreateDIBSection(dc, &info(w, h), DIB_RGB_COLORS, &mut pixels, null_mut(), 0) };
    if bitmap.is_null() || pixels.is_null() {
        unsafe {
            DeleteDC(dc);
        }
        anyhow::bail!("DIB failed")
    }
    let previous = unsafe { SelectObject(dc, bitmap) };
    let result = draw(doc, 0, dc, &settings);
    let mut proof = unsafe {
        GdiFlush();
        let copy = std::slice::from_raw_parts(pixels.cast::<u8>(), (w * h * 4) as usize).to_vec();
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        copy
    };
    result?;
    for pixel in proof.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    let path =
        std::path::PathBuf::from(std::env::var_os("INKPAGE_QA_DIR").unwrap()).join("gdi.png");
    image::save_buffer(path, &proof, w as u32, h as u32, image::ColorType::Rgba8)?;
    Ok(())
}

pub fn print(engine: &mut Engine, bytes: Arc<[u8]>, title: &str) -> Result<bool> {
    let doc = engine.print_document(bytes)?;
    let max = doc.count() as u16;
    let mut panel = Selection(PRINTDLGW {
        lStructSize: size_of::<PRINTDLGW>() as u32,
        hwndOwner: WINDOW.load(Ordering::Acquire),
        Flags: PD_RETURNDC
            | PD_NOSELECTION
            | PD_USEDEVMODECOPIESANDCOLLATE
            | PD_HIDEPRINTTOFILE
            | PD_NOWARNING,
        nMinPage: 1,
        nMaxPage: max,
        nFromPage: 1,
        nToPage: max,
        nCopies: 1,
        ..Default::default()
    });
    #[cfg(feature = "qa")]
    {
        let _ = title;
        memory_proof(&doc)?;
        panel.0.Flags |= PD_ENABLEPRINTHOOK;
        panel.0.lpfnPrintHook = Some(cancel);
    }
    if unsafe { PrintDlgW(&mut panel.0) } == 0 {
        let reason = unsafe { CommDlgExtendedError() };
        if reason == 0 {
            return Ok(false);
        }
        #[cfg(feature = "qa")]
        if matches!(
            reason,
            PDERR_NODEVICES | PDERR_NODEFAULTPRN | PDERR_PRINTERNOTFOUND
        ) {
            eprintln!("INKPAGE_QA_NO_PRINTER {reason}");
            return Ok(false);
        }
        anyhow::bail!("无法显示系统打印窗口，请检查打印机设置（{reason}）。");
    }
    #[cfg(feature = "qa")]
    anyhow::bail!("测试版禁止提交打印任务。");
    #[cfg(not(feature = "qa"))]
    spool(&doc, &panel.0, title)
}
