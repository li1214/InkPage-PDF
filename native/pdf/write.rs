//! Export and printing use one native writer, with subsetted Unicode type 0 fonts.
use super::*;
use crate::pictures::Picture;
use std::{collections::BTreeMap, ffi::CString, fmt::Write as _, ptr::null_mut};
use subsetter::GlyphRemapper;

#[repr(C)]
struct Sink {
    header: WriteCallback,
    bytes: Vec<u8>,
    overflow: bool,
}
// The header is the first field of Sink and lives through FPDF_SaveAsCopy.
unsafe extern "C" fn write_block(header: *mut WriteCallback, data: *const u8, n: ULong) -> i32 {
    let dest = unsafe { &mut *header.cast::<Sink>() };
    let n = n as usize;
    if n == 0 {
        return 1;
    }
    if data.is_null() || n > MAX_PROJECT - dest.bytes.len() || dest.bytes.try_reserve(n).is_err() {
        dest.overflow = true;
        return 0;
    }
    dest.bytes
        .extend_from_slice(unsafe { std::slice::from_raw_parts(data, n) });
    1
}
impl Document {
    pub(super) fn save(&self) -> Result<Vec<u8>> {
        let mut sink = Sink {
            header: WriteCallback {
                version: 1,
                write: write_block,
            },
            bytes: vec![],
            overflow: false,
        };
        let ok = unsafe { (self.api.FPDF_SaveAsCopy)(self.raw, &mut sink.header, 2) };
        ensure!(!sink.overflow, "生成的 PDF 超过 256 MiB 或内存不足。");
        ensure!(
            ok != 0 && sink.bytes.starts_with(b"%PDF-"),
            "PDF 写入失败，已保留原件。"
        );
        Ok(sink.bytes)
    }
    fn empty(api: &Rc<Api>) -> Result<Self> {
        let raw = unsafe { (api.FPDF_CreateNewDocument)() };
        ensure!(!raw.is_null(), "无法新建 PDF。");
        Ok(Self {
            api: api.clone(),
            raw,
            _backing: None,
            form: null_mut(),
            _callbacks: None,
        })
    }
}
struct Font<'a> {
    api: &'a Api,
    raw: Ptr,
    codes: BTreeMap<char, u32>,
}
impl Drop for Font<'_> {
    fn drop(&mut self) {
        unsafe { (self.api.FPDFFont_Close)(self.raw) }
    }
}
impl<'a> Font<'a> {
    fn for_book(doc: &'a Document, book: &Book) -> Result<Option<Self>> {
        let mut codes = BTreeMap::new();
        for mark in book
            .pages
            .iter()
            .flat_map(|p| &p.marks)
            .filter(|m| m.kind == Kind::Text)
        {
            for c in mark.text.chars().filter(|&c| c != '\n') {
                let next = codes.len() as u32 + 1;
                codes.entry(c).or_insert(next);
            }
        }
        if codes.is_empty() {
            return Ok(None);
        }
        ensure!(codes.len() < 65535, "单份文档使用的不同字形太多。");
        let bytes = crate::font()?;
        let face = ttf_parser::Face::parse(bytes, 0)
            .map_err(|_| anyhow::anyhow!("无法读取内置中文字体。"))?;
        let mut remap = GlyphRemapper::new();
        let mut mapping = vec![0u8; (codes.len() + 1) * 2];
        let mut cmap = String::from(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /InkPage-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
        );
        let entries: Vec<_> = codes.iter().collect();
        for chunk in entries.chunks(100) {
            writeln!(cmap, "{} beginbfchar", chunk.len())?;
            for &(&ch, &cid) in chunk {
                let glyph = face
                    .glyph_index(ch)
                    .with_context(|| format!("字库中没有“{ch}”，请更换字符后重试。"))?;
                let new = remap.remap(glyph.0);
                let off = cid as usize * 2;
                mapping[off..off + 2].copy_from_slice(&new.to_be_bytes());
                write!(cmap, "<{cid:04X}> <")?;
                for u in ch.encode_utf16(&mut [0; 2]) {
                    write!(cmap, "{u:04X}")?
                }
                cmap.push_str(">\n");
            }
            cmap.push_str("endbfchar\n");
        }
        cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        let subset = subsetter::subset(bytes, 0, &remap)
            .map_err(|e| anyhow::anyhow!("无法嵌入字体 {e:?}"))?;
        let cmap = CString::new(cmap)?;
        let raw = unsafe {
            (doc.api.FPDFText_LoadCidType2Font)(
                doc.raw,
                subset.as_ptr(),
                subset.len().try_into()?,
                cmap.as_ptr(),
                mapping.as_ptr(),
                mapping.len().try_into()?,
            )
        };
        ensure!(!raw.is_null(), "无法嵌入中文字体。");
        Ok(Some(Self {
            api: &doc.api,
            raw,
            codes,
        }))
    }
}
fn matrix(g: Geometry, turn: u16, origin: Point, w: f32, h: f32) -> Matrix {
    let p = g.to_pdf(origin, turn);
    let (a, b, c, d) = match turn {
        90 => (0., w, -h, 0.),
        180 => (-w, 0., 0., -h),
        270 => (0., -w, h, 0.),
        _ => (w, 0., 0., h),
    };
    Matrix {
        a,
        b,
        c,
        d,
        e: p.x,
        f: p.y,
    }
}
// Inline JPEG loading finishes before the access table or its bytes go away.
unsafe extern "C" fn read_block(data: Ptr, offset: ULong, out: *mut u8, n: ULong) -> i32 {
    let bytes = unsafe { &*data.cast::<Vec<u8>>() };
    let start = offset as usize;
    let Some(region) = bytes.get(start..start.saturating_add(n as usize)) else {
        return 0;
    };
    if out.is_null() {
        return 0;
    }
    unsafe { std::ptr::copy_nonoverlapping(region.as_ptr(), out, region.len()) };
    1
}
fn ok(value: i32) -> Result<()> {
    ensure!(value != 0, "无法写入 PDF 对象，原件保持不变。");
    Ok(())
}
struct Object<'a> {
    api: &'a Api,
    raw: Ptr,
}
impl<'a> Object<'a> {
    fn new(api: &'a Api, raw: Ptr) -> Result<Self> {
        ensure!(!raw.is_null(), "无法创建 PDF 对象。");
        Ok(Self { api, raw })
    }
    fn insert(mut self, page: Ptr) -> Result<()> {
        // InsertObject takes ownership, including on failure.
        let object = std::mem::replace(&mut self.raw, null_mut());
        ok(unsafe { (self.api.FPDFPage_InsertObject)(page, object) })
    }
    fn stroke(&self, c: Color, weight: f32) -> Result<()> {
        unsafe {
            ok((self.api.FPDFPageObj_SetStrokeColor)(
                self.raw,
                c[0].into(),
                c[1].into(),
                c[2].into(),
                255,
            ))?;
            ok((self.api.FPDFPageObj_SetStrokeWidth)(self.raw, weight))
        }
    }
    fn fill(&self, c: Color, alpha: u32) -> Result<()> {
        ok(unsafe {
            (self.api.FPDFPageObj_SetFillColor)(
                self.raw,
                c[0].into(),
                c[1].into(),
                c[2].into(),
                alpha,
            )
        })
    }
    fn transform(&self, m: Matrix) -> Result<()> {
        ok(unsafe { (self.api.FPDFPageObj_SetMatrix)(self.raw, &m) })
    }
}
impl Drop for Object<'_> {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            unsafe { (self.api.FPDFPageObj_Destroy)(self.raw) }
        }
    }
}
impl LoadedPage<'_> {
    fn add_picture(&self, obj: &Object<'_>, image: &Picture) -> Result<()> {
        let a = obj.api;
        if image.jpeg {
            let mut source = ReadCallback {
                len: image.bytes.len().try_into()?,
                read: read_block,
                data: std::ptr::from_ref(&image.bytes).cast_mut().cast(),
            };
            return ok(unsafe {
                (a.FPDFImageObj_LoadJpegFileInline)(null_mut(), 0, obj.raw, &mut source)
            });
        }
        let mut rgba = image.decode()?.into_rgba8();
        let (w, h) = (rgba.width() as i32, rgba.height() as i32);
        for p in rgba.as_chunks_mut::<4>().0 {
            p.swap(0, 2)
        }
        unsafe {
            let bitmap = (a.FPDFBitmap_CreateEx)(w, h, 4, rgba.as_mut_ptr().cast(), 4 * w);
            ensure!(!bitmap.is_null(), "无法处理透明图片。");
            let result = (a.FPDFImageObj_SetBitmap)(null_mut(), 0, obj.raw, bitmap);
            (a.FPDFBitmap_Destroy)(bitmap);
            ok(result)
        }
    }
    fn draw(&self, g: Geometry, m: &Mark, font: Option<&Font<'_>>) -> Result<()> {
        let a = &self.doc.api;
        let r = m.rect;
        ensure!(m.valid(), "标注内容无效，请检查后重试。");
        match m.kind {
            Kind::Text => {
                let font = font.context("文字内容为空。")?;
                for (i, line) in m.text.split('\n').enumerate() {
                    if line.is_empty() {
                        continue;
                    }
                    let obj = Object::new(a, unsafe {
                        (a.FPDFPageObj_CreateTextObj)(self.doc.raw, font.raw, m.size)
                    })?;
                    let codes = line
                        .chars()
                        .map(|ch| font.codes.get(&ch).copied().context("字形缺失。"))
                        .collect::<Result<Vec<_>>>()?;
                    ok(unsafe { (a.FPDFText_SetCharcodes)(obj.raw, codes.as_ptr(), codes.len()) })?;
                    obj.fill(m.color, 255)?;
                    if m.bold {
                        obj.stroke(m.color, m.size * 0.032)?;
                        ok(unsafe { (a.FPDFTextObj_SetTextRenderMode)(obj.raw, 2) })?;
                    }
                    obj.transform(matrix(
                        g,
                        m.turn,
                        pt(r.x, r.y + m.size * (1. + i as f32 * 1.35)),
                        1.,
                        1.,
                    ))?;
                    obj.insert(self.raw)?
                }
            }
            Kind::Image => {
                let obj = Object::new(a, unsafe { (a.FPDFPageObj_NewImageObj)(self.doc.raw) })?;
                self.add_picture(&obj, m.image.as_ref().context("图片资源缺失。")?)?;
                obj.transform(matrix(
                    g,
                    m.turn,
                    pt(r.x, r.y + r.height),
                    r.width,
                    r.height,
                ))?;
                obj.insert(self.raw)?
            }
            _ => {
                let rect = [vec![
                    pt(0., 0.),
                    pt(r.width, 0.),
                    pt(r.width, r.height),
                    pt(0., r.height),
                ]];
                let closed = matches!(m.kind, Kind::Rectangle | Kind::Highlight);
                let lines = if closed {
                    rect.as_slice()
                } else {
                    m.strokes.as_slice()
                };
                let to_pdf = |p: Point| g.to_pdf(pt(r.x + p.x, r.y + p.y), m.turn);
                let first = to_pdf(lines[0][0]);
                let obj = Object::new(a, unsafe {
                    (a.FPDFPageObj_CreateNewPath)(first.x, first.y)
                })?;
                unsafe {
                    for (i, line) in lines.iter().enumerate() {
                        let origin = to_pdf(line[0]);
                        if i > 0 {
                            ok((a.FPDFPath_MoveTo)(obj.raw, origin.x, origin.y))?
                        }
                        if line.len() == 1 {
                            ok((a.FPDFPath_LineTo)(obj.raw, origin.x + 0.01, origin.y))?
                        }
                        for &v in line.iter().skip(1) {
                            let v = to_pdf(v);
                            ok((a.FPDFPath_LineTo)(obj.raw, v.x, v.y))?
                        }
                        if closed {
                            ok((a.FPDFPath_Close)(obj.raw))?
                        }
                    }
                    if m.kind == Kind::Highlight {
                        obj.fill(m.color, 122)?;
                        (a.FPDFPageObj_SetBlendMode)(obj.raw, c"Multiply".as_ptr());
                        ok((a.FPDFPath_SetDrawMode)(obj.raw, 2, 0))?
                    } else {
                        obj.stroke(m.color, m.weight)?;
                        ok((a.FPDFPageObj_SetLineJoin)(obj.raw, 1))?;
                        ok((a.FPDFPageObj_SetLineCap)(obj.raw, 1))?;
                        ok((a.FPDFPath_SetDrawMode)(obj.raw, 0, 1))?;
                    }
                }
                obj.insert(self.raw)?
            }
        }
        Ok(())
    }
}
impl Engine {
    // The print dialog owns a snapshot. It never changes a project or an input.
    pub fn export(&mut self, book: &Book, print: bool) -> Result<Arc<[u8]>> {
        book.size_check()?;
        ensure!(
            !book.signed() || (print && book.unchanged()),
            "数字签名文档只支持打印未修改的原件。"
        );
        if book.unchanged() {
            return Ok(book.sources[0].data.clone());
        }
        let api = self.api.clone();
        let dst = if book.pristine_order() {
            Document::load(&api, book.sources[0].data.clone())?
        } else {
            ensure!(!book.restricted(), "交互式表单不支持整理或提取页面。");
            let dst = Document::empty(&api)?;
            for (i, p) in book.pages.iter().enumerate() {
                if let Some(src) = book.source(p) {
                    // Import separately so duplicate pages have independent resource trees.
                    let doc = self.doc(src)?;
                    let index = i32::try_from(p.index)?;
                    ok(unsafe {
                        (api.FPDF_ImportPagesByIndex)(dst.raw, doc.raw, &index, 1, i as i32)
                    })?;
                } else {
                    ensure!(p.src == -1, "原始 PDF 缺失。");
                    let pg = unsafe {
                        (api.FPDFPage_New)(
                            dst.raw,
                            i as i32,
                            p.geom.width.into(),
                            p.geom.height.into(),
                        )
                    };
                    ensure!(!pg.is_null(), "新建页面失败。");
                    unsafe { (api.FPDF_ClosePage)(pg) }
                }
            }
            dst
        };
        let font = Font::for_book(&dst, book)?;
        for (i, p) in book.pages.iter().enumerate() {
            if p.turn == p.geom.turn && p.removed.is_empty() && p.marks.is_empty() {
                continue;
            }
            let page = dst.page(i)?;
            page.erase(&p.removed)?;
            if p.turn != p.geom.turn {
                unsafe { (api.FPDFPage_SetRotation)(page.raw, (p.turn / 90).into()) }
            }
            for m in &p.marks {
                page.draw(p.geom, m, font.as_ref())?
            }
            if !p.marks.is_empty() || !p.removed.is_empty() {
                ok(unsafe { (api.FPDFPage_GenerateContent)(page.raw) })?
            }
        }
        drop(font);
        let bytes: Arc<[u8]> = dst.save()?.into();
        drop(dst);
        let test = Document::load(&api, bytes.clone())?;
        ensure!(
            test.count() == book.pages.len(),
            "文件页数校验失败，未写入磁盘。"
        );
        Ok(bytes)
    }
}
