use super::*;
use std::ptr::null_mut;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Debug)]
pub struct Run {
    pub text: String,
    pub rect: Rect,
    pub turn: u16,
    pub size: f32,
    pub color: Color,
    pub bold: bool,
    pub indexes: Vec<u32>,
}
#[derive(Debug, Clone)]
pub struct Glyph {
    pub ch: char,
    pub rect: Rect,
    pub turn: u16,
}
#[derive(Debug, Default)]
pub struct Text {
    pub runs: Vec<Run>,
    pub glyphs: Vec<Glyph>,
}

pub fn fold(v: &str) -> String {
    v.nfkc()
        .map(|c| if c == '⻚' { '页' } else { c })
        .flat_map(char::to_lowercase)
        .collect()
}
pub fn group_runs(runs: &[Run], removed: &[u32], combine: bool) -> Vec<Run> {
    let omitted: std::collections::HashSet<_> = removed.iter().copied().collect();
    let mut groups: Vec<Run> = vec![];
    for r in runs {
        if omitted.contains(&r.indexes[0]) {
            continue;
        }
        if combine && let Some(last) = groups.last_mut() {
            let delta = r.rect.x - last.rect.end().x;
            let size = last.size;
            let latin_gap = delta > size * 0.18
                && last.text.ends_with(|c: char| c.is_ascii_alphanumeric())
                && r.text.starts_with(|c: char| c.is_ascii_alphanumeric());
            if last.turn == r.turn
                && last.bold == r.bold
                && last.color == r.color
                && last.indexes.last().unwrap() + 1 == r.indexes[0]
                && (last.size - r.size).abs() < 0.031
                && (last.rect.y - r.rect.y).abs() < size * 0.045
                && r.rect.x > last.rect.x
                && delta >= -0.18 * size
                && delta <= 0.38 * size
                && !latin_gap
                && last.text.len() + r.text.len() <= 32000
            {
                last.rect.width = last.rect.width.max(r.rect.end().x - last.rect.x);
                last.text.push_str(&r.text);
                last.indexes.extend_from_slice(&r.indexes);
                continue;
            }
        }
        groups.push(r.clone());
    }
    for r in &mut groups {
        r.text.truncate(r.text.trim_end().len())
    }
    groups
}
impl Text {
    pub fn nearest(&self, pos: Point, limit: f32) -> Option<usize> {
        let mut best = None;
        let mut dist = limit;
        for (i, g) in self.glyphs.iter().enumerate() {
            if g.ch.is_control() || !g.rect.valid() {
                continue;
            }
            let r = g.rect;
            let d = pos.dist(pt(pos.x.clamp(r.x, r.end().x), pos.y.clamp(r.y, r.end().y)));
            if d < dist {
                best = Some(i);
                dist = d;
            }
        }
        best
    }
    pub fn select(&self, first: usize, last: usize) -> (String, Vec<Rect>) {
        let mut text = String::new();
        let mut rects: Vec<Rect> = vec![];
        let mut prev_turn = None;
        let Some(items) = self.glyphs.get(first.min(last)..=first.max(last)) else {
            return (text, rects);
        };
        for g in items {
            if g.ch != '\r' {
                text.push(g.ch)
            }
            if g.ch.is_control() {
                prev_turn = None;
                continue;
            }
            if !g.rect.valid() {
                continue;
            }
            if let Some(rect) = rects.last_mut()
                && prev_turn == Some(g.turn)
            {
                let (a, b) = if g.turn % 180 == 0 {
                    (rect.height, g.rect.height)
                } else {
                    (rect.width, g.rect.width)
                };
                let line = rect.union(g.rect);
                let side = if g.turn % 180 == 0 {
                    line.height
                } else {
                    line.width
                };
                let gap = if g.turn % 180 == 0 {
                    line.width - rect.width - g.rect.width
                } else {
                    line.height - rect.height - g.rect.height
                };
                if side < a.max(b) * 1.65 && gap < a.max(b) * 1.2 {
                    *rect = line;
                    continue;
                }
            }
            rects.push(g.rect);
            prev_turn = Some(g.turn);
        }
        (text, rects)
    }
    pub fn search(&self, needle: &str) -> Vec<Rect> {
        if needle.is_empty() {
            return vec![];
        }
        let mut buf = String::new();
        let mut offsets = vec![];
        for (i, g) in self.glyphs.iter().enumerate() {
            if g.ch.is_ascii() {
                buf.push(g.ch.to_ascii_lowercase());
            } else {
                let mut tmp = [0; 4];
                buf.push_str(&fold(g.ch.encode_utf8(&mut tmp)))
            }
            offsets.resize(buf.len(), i)
        }
        buf.match_indices(needle)
            .take(2000)
            .filter_map(|(i, term)| {
                let a = offsets[i];
                let b = offsets[i + term.len() - 1];
                self.glyphs[a..=b]
                    .iter()
                    .map(|g| g.rect)
                    .filter(|r| r.valid())
                    .reduce(Rect::union)
            })
            .collect()
    }
}
struct TextHandle<'a> {
    api: &'a Api,
    raw: Ptr,
}
impl Drop for TextHandle<'_> {
    fn drop(&mut self) {
        unsafe { (self.api.FPDFText_ClosePage)(self.raw) }
    }
}
impl LoadedPage<'_> {
    fn texts(&self) -> Option<TextHandle<'_>> {
        let a = &self.doc.api;
        let raw = unsafe { (a.FPDFText_LoadPage)(self.raw) };
        (!raw.is_null()).then(|| TextHandle { api: a, raw })
    }
    pub(super) fn glyphs(&self, g: Geometry) -> Result<Vec<Glyph>> {
        let Some(text) = self.texts() else {
            return Ok(vec![]);
        };
        let a = text.api;
        unsafe {
            let n = (a.FPDFText_CountChars)(text.raw);
            ensure!(n <= 500_000, "本页文字过多，无法选择或查找。");
            let mut out = Vec::with_capacity(n.max(0) as usize);
            for i in 0..n {
                let ch = char::from_u32((a.FPDFText_GetUnicode)(text.raw, i)).unwrap_or('�');
                if ch == '\0' {
                    continue;
                }
                let (mut l, mut r, mut b, mut t) = (0., 0., 0., 0.);
                let ok = (a.FPDFText_GetCharBox)(text.raw, i, &mut l, &mut r, &mut b, &mut t) != 0;
                let angle = (a.FPDFText_GetCharAngle)(text.raw, i).to_degrees();
                let turn = (((angle / 90.).round() as i32).rem_euclid(4) * 90) as u16;
                let rect = if ok {
                    let mut rect = Rect::new(
                        l as f32 - g.left,
                        g.height + g.bottom - t as f32,
                        (r - l) as f32,
                        (t - b) as f32,
                    );
                    if rect.valid() {
                        let size = (a.FPDFText_GetFontSize)(text.raw, i) as f32;
                        let s = if turn % 180 == 0 {
                            &mut rect.height
                        } else {
                            &mut rect.width
                        };
                        let inset = (size - *s).clamp(0., *s * 0.6) * 0.5;
                        *s += inset * 2.;
                        if turn % 180 == 0 {
                            rect.y -= inset
                        } else {
                            rect.x -= inset
                        }
                    }
                    rect
                } else {
                    Rect::default()
                };
                out.push(Glyph { ch, rect, turn });
            }
            Ok(out)
        }
    }
    pub(super) fn runs(&self, g: Geometry) -> Result<Vec<Run>> {
        let Some(text) = self.texts() else {
            return Ok(vec![]);
        };
        let a = text.api;
        let mut runs = Vec::new();
        unsafe {
            let count = (a.FPDFPage_CountObjects)(self.raw);
            ensure!(count <= 250_000, "本页对象过多，无法编辑原文。");
            for index in 0..count {
                let obj = (a.FPDFPage_GetObject)(self.raw, index);
                if obj.is_null() || (a.FPDFPageObj_GetType)(obj) != 1 {
                    continue;
                }
                let mode = (a.FPDFTextObj_GetTextRenderMode)(obj);
                if !(0..=2).contains(&mode) {
                    continue;
                }
                let (mut l, mut b, mut r, mut t) = (0., 0., 0., 0.);
                let mut mat = Matrix::default();
                let mut em = 0.;
                if (a.FPDFPageObj_GetBounds)(obj, &mut l, &mut b, &mut r, &mut t) == 0
                    || (a.FPDFPageObj_GetMatrix)(obj, &mut mat) == 0
                    || (a.FPDFTextObj_GetFontSize)(obj, &mut em) == 0
                {
                    continue;
                }
                let angle = mat.b.atan2(mat.a).to_degrees();
                let snapped = (angle / 90.).round() * 90.;
                let sx = mat.a.hypot(mat.b);
                let sy = mat.c.hypot(mat.d);
                let size = em * sy;
                if (angle - snapped).abs() > 0.1
                    || mat.a * mat.d - mat.b * mat.c <= 0.
                    || (mat.a * mat.c + mat.b * mat.d).abs() > sx * sy * 0.005
                    || !(1.0..=300.).contains(&size)
                {
                    continue;
                }
                let turn = (snapped as i32).rem_euclid(360) as u16;
                let anchor = g.transform(pt(mat.e - g.left, g.height + g.bottom - mat.f), 0, turn);
                let width = (if turn % 180 == 0 { r - l } else { t - b }).max(size * 0.4);
                let rect = Rect::new(anchor.x, anchor.y - size, width, size * 1.26);
                if !rect.valid() {
                    continue;
                }
                let (mut red, mut green, mut blue, mut alpha) = (27, 40, 56, 255);
                (a.FPDFPageObj_GetFillColor)(obj, &mut red, &mut green, &mut blue, &mut alpha);
                if alpha == 0 {
                    continue;
                }
                let len = (a.FPDFTextObj_GetText)(obj, text.raw, null_mut(), 0);
                if !(4..=64000).contains(&len) || len % 2 != 0 {
                    continue;
                }
                let mut utf16 = vec![0u16; len as usize / 2];
                if (a.FPDFTextObj_GetText)(obj, text.raw, utf16.as_mut_ptr(), len) != len {
                    continue;
                }
                utf16.pop();
                let Ok(value) = String::from_utf16(&utf16) else {
                    continue;
                };
                if value.trim().is_empty() || value.chars().any(|c| c.is_control() || c == '�') {
                    continue;
                }
                let font = (a.FPDFTextObj_GetFont)(obj);
                let bold = mode == 2 || (!font.is_null() && (a.FPDFFont_GetWeight)(font) >= 600);
                runs.push(Run {
                    text: value,
                    rect,
                    turn,
                    size,
                    color: [red as u8, green as u8, blue as u8],
                    bold,
                    indexes: vec![index as u32],
                })
            }
        }
        Ok(runs)
    }
}
