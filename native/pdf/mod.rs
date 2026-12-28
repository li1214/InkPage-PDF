//! The PDF library is single-threaded. Only immutable Rust values and complete
//! pixel buffers cross from the renderer to the UI. No PDF handles cross it.
mod ffi;
mod signatures;
mod text;
mod write;
use crate::model::*;
use anyhow::{Context, Result, bail, ensure};
use ffi::*;
use std::{
    collections::VecDeque,
    path::PathBuf,
    ptr::null,
    rc::Rc,
    sync::{Arc, Weak},
};
pub use text::{Run, Text, fold, group_runs};

pub struct Engine {
    api: Rc<Api>,
    open: VecDeque<(Weak<Source>, Document)>,
}
pub struct Document {
    api: Rc<Api>,
    raw: Ptr,
    _backing: Option<Arc<[u8]>>,
    form: Ptr,
    _callbacks: Option<Box<FormCallbacks>>,
}
struct LoadedPage<'a> {
    doc: &'a Document,
    raw: Ptr,
}
impl Drop for Document {
    fn drop(&mut self) {
        unsafe {
            if !self.form.is_null() {
                (self.api.FPDFDOC_ExitFormFillEnvironment)(self.form)
            }
            (self.api.FPDF_CloseDocument)(self.raw);
        }
    }
}
impl Drop for LoadedPage<'_> {
    fn drop(&mut self) {
        unsafe {
            if !self.doc.form.is_null() {
                (self.doc.api.FORM_OnBeforeClosePage)(self.raw, self.doc.form)
            }
            (self.doc.api.FPDF_ClosePage)(self.raw)
        }
    }
}
impl Engine {
    pub fn new() -> Result<Self> {
        let lib = if cfg!(windows) {
            "pdfium.dll"
        } else {
            "libpdfium.dylib"
        };
        Ok(Self {
            api: Api::open(&crate::runtime_library(lib)?)?,
            open: VecDeque::new(),
        })
    }
    pub fn release(&mut self) {
        self.open.retain(|(s, _)| s.strong_count() != 0)
    }
    fn remember(&mut self, src: &Arc<Source>, doc: Document) {
        self.release();
        if self.open.len() >= 8 {
            self.open.pop_front();
        }
        self.open.push_back((Arc::downgrade(src), doc));
    }
    fn doc(&mut self, source: &Arc<Source>) -> Result<&Document> {
        if let Some(i) = self
            .open
            .iter()
            .position(|(s, _)| s.as_ptr() == Arc::as_ptr(source))
        {
            let item = self.open.remove(i).unwrap();
            self.open.push_back(item);
        } else {
            let mut doc = Document::load(&self.api, source.data.clone())?;
            if source.form {
                doc.enable_form();
            }
            self.remember(source, doc)
        }
        Ok(&self.open.back().unwrap().1)
    }
    pub fn inspect(
        &mut self,
        name: String,
        data: Arc<[u8]>,
        original: Option<PathBuf>,
    ) -> Result<Arc<Source>> {
        ensure!(
            !data.is_empty() && data.len() <= MAX_DOC,
            "请打开不超过 128 MiB 的 PDF。"
        );
        ensure!(
            memchr::memmem::find(&data[..1024.min(data.len())], b"%PDF-").is_some(),
            "没有找到 PDF 文件头，请检查文件格式。"
        );
        let mut doc = Document::load(&self.api, data.clone())?;
        let n = doc.count();
        ensure!(
            (1..=MAX_PAGES).contains(&n),
            "当前支持 1 到 {MAX_PAGES} 页的文档。"
        );
        let form = unsafe { (self.api.FPDF_GetFormType)(doc.raw) > 0 };
        let signed = doc.signed(&data)?;
        let mut geometry = Vec::with_capacity(n);
        for index in 0..n {
            geometry.push(doc.page(index)?.geometry()?)
        }
        if form {
            doc.enable_form()
        }
        let source = Arc::new(Source {
            id: uid(),
            name,
            data,
            geometry,
            signed,
            form,
            original,
        });
        self.remember(&source, doc);
        Ok(source)
    }
    #[cfg(any(test, windows))]
    pub fn print_document(&self, pdf: Arc<[u8]>) -> Result<Document> {
        let mut doc = Document::load(&self.api, pdf)?;
        ensure!((1..=MAX_PAGES).contains(&doc.count()), "打印文档页数异常。");
        if unsafe { (self.api.FPDF_GetFormType)(doc.raw) > 0 } {
            doc.enable_form()
        }
        Ok(doc)
    }
    pub fn render(
        &mut self,
        source: &Arc<Source>,
        page: &Page,
        w: usize,
        h: usize,
    ) -> Result<Vec<u8>> {
        let loaded = self.doc(source)?.page(page.index)?;
        loaded.erase(&page.removed)?;
        loaded.pixels(page.turn, w, h, false)
    }
    pub fn search(&mut self, source: &Arc<Source>, page: &Page, needle: &str) -> Result<Vec<Rect>> {
        let loaded = self.doc(source)?.page(page.index)?;
        loaded.erase(&page.removed)?;
        Ok(Text {
            runs: vec![],
            glyphs: loaded.glyphs(page.geom)?,
        }
        .search(needle))
    }
    pub fn text(&mut self, source: &Arc<Source>, page: &Page) -> Result<Text> {
        let loaded = self.doc(source)?.page(page.index)?;
        // Editing indexes always refer to the unchanged page object list.
        let runs = loaded.runs(page.geom)?;
        loaded.erase(&page.removed)?;
        let glyphs = loaded.glyphs(page.geom)?;
        Ok(Text { runs, glyphs })
    }
}
impl Document {
    fn load(api: &Rc<Api>, data: Arc<[u8]>) -> Result<Self> {
        let raw = unsafe { (api.FPDF_LoadMemDocument64)(data.as_ptr(), data.len(), null()) };
        if raw.is_null() {
            if unsafe { (api.FPDF_GetLastError)() } == 4 {
                bail!("此 PDF 受密码保护，请先用有权限的阅读器另存未加密副本。")
            }
            bail!("无法解析 PDF，请检查文件是否已损坏或尚未下载完整。")
        }
        let doc = Self {
            api: api.clone(),
            raw,
            _backing: Some(data),
            form: std::ptr::null_mut(),
            _callbacks: None,
        };
        ensure!(
            unsafe { (api.FPDF_GetSecurityHandlerRevision)(raw) } < 0,
            "此 PDF 受密码保护，请先另存未加密副本。"
        );
        Ok(doc)
    }
    fn enable_form(&mut self) {
        let mut table = Box::new(FormCallbacks {
            version: 1,
            nulls: [0; 64],
        });
        self.form = unsafe { (self.api.FPDFDOC_InitFormFillEnvironment)(self.raw, &mut *table) };
        self._callbacks = Some(table);
    }
    fn signed(&self, data: &[u8]) -> Result<bool> {
        let contains = |bytes: &[u8], pat: &[u8]| memchr::memmem::find(bytes, pat).is_some();
        let flag = |bytes: &[u8]| {
            contains(bytes, b"/Perms")
                || (contains(bytes, b"/ByteRange") && contains(bytes, b"/Contents"))
        };
        if unsafe { (self.api.FPDF_GetSignatureCount)(self.raw) } > 0 || flag(data) {
            return Ok(true);
        }
        // Large scanned images need not be serialized on open. The fallback
        // keeps PDFium's normalized view for less common stream encodings.
        match signatures::permissions_in_streams(data) {
            Some(value) => Ok(value),
            None => Ok(flag(&self.save()?)),
        }
    }
    #[cfg(any(test, windows))]
    pub fn print_size(&self, index: usize) -> Result<(f32, f32)> {
        let geometry = self.page(index)?.geometry()?;
        Ok(geometry.size(geometry.turn))
    }
    #[cfg(any(test, windows))]
    pub fn print_pixels(
        &self,
        index: usize,
        rotate: bool,
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>> {
        let page = self.page(index)?;
        page.pixels(
            (page.turn() + if rotate { 90 } else { 0 }) % 360,
            width,
            height,
            true,
        )
    }
    pub fn count(&self) -> usize {
        unsafe { (self.api.FPDF_GetPageCount)(self.raw).max(0) as usize }
    }
    fn page(&self, index: usize) -> Result<LoadedPage<'_>> {
        ensure!(index < self.count(), "页码超出范围。");
        let raw = unsafe { (self.api.FPDF_LoadPage)(self.raw, index as i32) };
        ensure!(!raw.is_null(), "无法加载第 {} 页。", index + 1);
        if !self.form.is_null() {
            unsafe { (self.api.FORM_OnAfterLoadPage)(raw, self.form) }
        }
        Ok(LoadedPage { doc: self, raw })
    }
}
impl LoadedPage<'_> {
    fn turn(&self) -> u16 {
        unsafe { ((self.doc.api.FPDFPage_GetRotation)(self.raw).rem_euclid(4) * 90) as u16 }
    }
    fn geometry(&self) -> Result<Geometry> {
        let a = &self.doc.api;
        let turn = self.turn();
        let (mut left, mut bottom, mut right, mut top) = (0., 0., 0., 0.);
        unsafe {
            if (a.FPDFPage_GetMediaBox)(self.raw, &mut left, &mut bottom, &mut right, &mut top) == 0
            {
                let w = (a.FPDF_GetPageWidthF)(self.raw);
                let h = (a.FPDF_GetPageHeightF)(self.raw);
                (right, top) = if turn % 180 == 0 { (w, h) } else { (h, w) };
            }
            let (mut l, mut b, mut r, mut t) = (0., 0., 0., 0.);
            if (a.FPDFPage_GetCropBox)(self.raw, &mut l, &mut b, &mut r, &mut t) != 0 {
                left = left.max(l);
                bottom = bottom.max(b);
                right = right.min(r);
                top = top.min(t);
            }
        }
        let (width, height) = (right - left, top - bottom);
        ensure!(
            (1.0..=50000.).contains(&width)
                && (1.0..=50000.).contains(&height)
                && left.is_finite()
                && bottom.is_finite(),
            "PDF 页面尺寸无效。"
        );
        Ok(Geometry {
            left,
            bottom,
            width,
            height,
            turn,
        })
    }
    // Removing page objects does not change the file streams unless the caller
    // explicitly generates new content. Preview handles are always closed first.
    fn erase(&self, indexes: &[u32]) -> Result<()> {
        if indexes.is_empty() {
            return Ok(());
        }
        let a = &self.doc.api;
        let mut items = indexes.to_vec();
        items.sort_unstable();
        items.dedup();
        unsafe {
            for i in items.into_iter().rev() {
                let obj = (a.FPDFPage_GetObject)(self.raw, i.try_into()?);
                ensure!(
                    !obj.is_null()
                        && (a.FPDFPageObj_GetType)(obj) == 1
                        && (a.FPDFPage_RemoveObject)(self.raw, obj) != 0,
                    "原文字对象已变化，已停止本次操作以保护文档。"
                );
                (a.FPDFPageObj_Destroy)(obj);
            }
        }
        Ok(())
    }
    fn pixels(&self, turn: u16, w: usize, h: usize, printing: bool) -> Result<Vec<u8>> {
        ensure!(
            valid_turn(turn) && w > 0 && h > 0 && w <= 12000 && h <= 12000 && w * h <= 24_000_000,
            "所选比例过大，请调低缩放比例。"
        );
        let a = &self.doc.api;
        let rot = i32::from(((turn + 360 - self.turn()) % 360) / 90);
        let mut pixels = vec![255u8; w * h * 4];
        let (w, h) = (w as i32, h as i32);
        // PDFium renders straight RGBA onto an opaque background. Bitmaps borrow
        // this buffer only during these calls. Windows printers expect BGRA.
        let flags = if printing { 0x801 } else { 0x11 };
        unsafe {
            let bmp = (a.FPDFBitmap_CreateEx)(w, h, 4, pixels.as_mut_ptr().cast(), w * 4);
            ensure!(!bmp.is_null(), "预览内存分配失败。");
            (a.FPDF_RenderPageBitmap)(bmp, self.raw, 0, 0, w, h, rot, flags);
            if !self.doc.form.is_null() {
                (a.FPDF_FFLDraw)(self.doc.form, bmp, self.raw, 0, 0, w, h, rot, flags);
            }
            (a.FPDFBitmap_Destroy)(bmp);
        }
        Ok(pixels)
    }
}
