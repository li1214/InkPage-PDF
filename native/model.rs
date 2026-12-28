//! Immutable source files, copy-on-write pages and top-left crop-relative coordinates.
use crate::pictures::Picture;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
pub const MIB: usize = 1024 * 1024;
pub const MAX_DOC: usize = 128 * MIB;
pub const MAX_PROJECT: usize = 256 * MIB;
pub const MAX_PAGES: usize = 2000;
pub type Color = [u8; 3];
pub const PALETTE: [Color; 6] = [
    [27, 40, 56],
    [20, 124, 116],
    [32, 94, 207],
    [117, 97, 188],
    [210, 59, 72],
    [220, 119, 32],
];
pub const HIGHLIGHT: [Color; 6] = [
    [255, 219, 54],
    [123, 230, 151],
    [89, 220, 225],
    [124, 171, 255],
    [187, 149, 241],
    [255, 147, 171],
];
pub fn uid() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}
pub fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}
impl Point {
    pub fn dist(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
    pub fn valid(self) -> bool {
        self.x.abs() <= 100000. && self.y.abs() <= 100000.
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    pub fn from(a: Point, b: Point) -> Self {
        Self::new(
            a.x.min(b.x),
            a.y.min(b.y),
            (a.x - b.x).abs(),
            (a.y - b.y).abs(),
        )
    }
    pub fn start(self) -> Point {
        pt(self.x, self.y)
    }
    pub fn end(self) -> Point {
        pt(self.x + self.width, self.y + self.height)
    }
    pub fn center(self) -> Point {
        pt(self.x + self.width / 2., self.y + self.height / 2.)
    }
    pub fn union(self, b: Self) -> Self {
        let a = self.end();
        let c = b.end();
        Self::from(
            pt(self.x.min(b.x), self.y.min(b.y)),
            pt(a.x.max(c.x), a.y.max(c.y)),
        )
    }
    pub fn valid(self) -> bool {
        self.start().valid()
            && (0.0001..=100000.).contains(&self.width)
            && (0.0001..=100000.).contains(&self.height)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub left: f32,
    pub bottom: f32,
    pub width: f32,
    pub height: f32,
    pub turn: u16,
}
impl Default for Geometry {
    fn default() -> Self {
        Self {
            left: 0.,
            bottom: 0.,
            width: 595.28,
            height: 841.89,
            turn: 0,
        }
    }
}
pub fn valid_turn(t: u16) -> bool {
    matches!(t, 0 | 90 | 180 | 270)
}
impl Geometry {
    pub fn size(self, t: u16) -> (f32, f32) {
        if t % 180 == 0 {
            (self.width, self.height)
        } else {
            (self.height, self.width)
        }
    }
    pub fn transform(self, p: Point, from: u16, to: u16) -> Point {
        let (w, h) = self.size(from);
        match (to + 360 - from) % 360 {
            90 => pt(h - p.y, p.x),
            180 => pt(w - p.x, h - p.y),
            270 => pt(p.y, w - p.x),
            _ => p,
        }
    }
    pub fn transform_rect(self, r: Rect, from: u16, to: u16) -> Rect {
        Rect::from(
            self.transform(r.start(), from, to),
            self.transform(r.end(), from, to),
        )
    }
    pub fn to_pdf(self, p: Point, from: u16) -> Point {
        let v = self.transform(p, from, 0);
        pt(self.left + v.x, self.bottom + self.height - v.y)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Text,
    Image,
    Pen,
    Signature,
    Highlight,
    Rectangle,
    Arrow,
}
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "文字",
            Self::Image => "图片",
            Self::Pen => "画笔",
            Self::Signature => "签名",
            Self::Highlight => "高亮",
            Self::Rectangle => "矩形",
            Self::Arrow => "箭头",
        }
    }
    pub fn free(self) -> bool {
        matches!(self, Self::Pen | Self::Signature | Self::Arrow)
    }
}
mod hex {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    pub fn serialize<S: Serializer>(c: &[u8; 3], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 3], D::Error> {
        let s = String::deserialize(d)?;
        if s.len() != 7 || !s.starts_with('#') || !s[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(D::Error::custom("颜色格式不正确"));
        }
        let n = u32::from_str_radix(&s[1..], 16).map_err(D::Error::custom)?;
        Ok([(n >> 16) as u8, (n >> 8) as u8, n as u8])
    }
}
fn zero(v: &f32) -> bool {
    *v == 0.
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mark {
    #[serde(skip, default = "uid")]
    pub id: u64,
    pub kind: Kind,
    #[serde(flatten)]
    pub rect: Rect,
    pub turn: u16,
    #[serde(with = "hex")]
    pub color: Color,
    pub weight: f32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "zero")]
    pub size: f32,
    #[serde(default)]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strokes: Vec<Vec<Point>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<Arc<Picture>>,
}
impl Mark {
    pub fn new(kind: Kind, turn: u16, rect: Rect, color: Color) -> Self {
        Self {
            id: uid(),
            kind,
            turn,
            rect,
            color,
            weight: 2.,
            text: String::new(),
            size: 0.,
            bold: false,
            replaces: None,
            strokes: vec![],
            image: None,
        }
    }
    pub fn label(&self) -> &str {
        if self.kind == Kind::Text {
            &self.text
        } else {
            self.kind.label()
        }
    }
    pub fn constrain(&mut self, g: Geometry) {
        let (w, h) = g.size(self.turn);
        self.rect.x = self.rect.x.clamp(0., (w - self.rect.width).max(0.));
        self.rect.y = self.rect.y.clamp(0., (h - self.rect.height).max(0.));
    }
    pub fn resize(&mut self, g: Geometry, ratio: f32) {
        let (w, h) = g.size(self.turn);
        let mut r = ratio
            .clamp(0.02, 50.)
            .min((w - self.rect.x) / self.rect.width)
            .min((h - self.rect.y) / self.rect.height);
        if self.kind == Kind::Text {
            r = r.clamp(1. / self.size, 300. / self.size)
        }
        if !r.is_finite() || r <= 0. || self.rect.width * r < 0.1 || self.rect.height * r < 0.1 {
            return;
        }
        self.size *= r;
        self.rect.width *= r;
        self.rect.height *= r;
        for p in self.strokes.iter_mut().flatten() {
            p.x *= r;
            p.y *= r;
        }
        self.constrain(g)
    }
    pub fn move_by(&mut self, g: Geometry, x: f32, y: f32) {
        self.rect.x += x;
        self.rect.y += y;
        self.constrain(g)
    }
    pub fn center_at(&mut self, g: Geometry, p: Point) {
        self.rect.x = p.x - self.rect.width / 2.;
        self.rect.y = p.y - self.rect.height / 2.;
        self.constrain(g)
    }
    pub fn from_image(image: Arc<Picture>, page: &Page, center: Point) -> Self {
        let (w, h) = page.size();
        let (iw, ih) = (image.width as f32, image.height as f32);
        let r = 1f32.min(w * 0.45 / iw).min(h * 0.45 / ih);
        let mut m = Self::new(
            Kind::Image,
            page.turn,
            Rect::new(0., 0., iw * r, ih * r),
            PALETTE[0],
        );
        m.image = Some(image);
        m.center_at(page.geom, center);
        m
    }
    pub fn valid(&self) -> bool {
        if !self.rect.valid() || !valid_turn(self.turn) || !(0.01..=100.).contains(&self.weight) {
            return false;
        }
        if (self.kind == Kind::Image) != self.image.is_some() {
            return false;
        }
        match self.kind {
            Kind::Text => {
                !self.text.is_empty()
                    && self.text.chars().count() <= 32000
                    && (1.0..=300.).contains(&self.size)
            }
            kind if kind.free() => {
                !self.strokes.is_empty()
                    && self.strokes.len() <= 20000
                    && self.strokes.iter().all(|line| {
                        !line.is_empty() && line.len() <= 100000 && line.iter().all(|p| p.valid())
                    })
            }
            _ => true,
        }
    }
    // Preserve the local coordinate system used by the original vector ink implementation.
    pub fn ink(
        kind: Kind,
        turn: u16,
        color: Color,
        weight: f32,
        mut lines: Vec<Vec<Point>>,
    ) -> Option<Self> {
        lines.retain(|line| !line.is_empty());
        let initial = *lines.first()?.first()?;
        let mut area = Rect::new(initial.x, initial.y, 0., 0.);
        for p in lines.iter().flatten() {
            area = area.union(Rect::new(p.x, p.y, 0., 0.))
        }
        let pad = 1. + weight / 2.;
        area.x -= pad;
        area.y -= pad;
        area.width += 2. * pad;
        area.height += 2. * pad;
        for p in lines.iter_mut().flatten() {
            p.x -= area.x;
            p.y -= area.y;
        }
        let mut mark = Self::new(kind, turn, area, color);
        mark.strokes = lines;
        mark.weight = weight;
        Some(mark)
    }
}
pub fn arrow(start: Point, end: Point, weight: f32) -> Vec<Vec<Point>> {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let len = (start.dist(end) * 0.45).min(8. + weight * 2.);
    let angle = dy.atan2(dx);
    let tip = |a: f32| {
        pt(
            end.x - len * (angle + a).cos(),
            end.y - len * (angle + a).sin(),
        )
    };
    vec![vec![start, end], vec![tip(-0.48), end, tip(0.48)]]
}

#[derive(Debug)]
pub struct Source {
    pub id: u64,
    pub name: String,
    pub data: Arc<[u8]>,
    pub geometry: Vec<Geometry>,
    pub form: bool,
    pub signed: bool,
    pub original: Option<PathBuf>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Page {
    #[serde(skip, default = "uid")]
    pub id: u64,
    pub src: i32,
    pub index: usize,
    pub turn: u16,
    #[serde(skip)]
    pub geom: Geometry,
    pub removed: Vec<u32>,
    pub marks: Vec<Mark>,
}
impl Page {
    pub fn new(src: i32, index: usize, geom: Geometry) -> Self {
        Self {
            id: uid(),
            src,
            index,
            turn: geom.turn,
            geom,
            removed: Vec::new(),
            marks: Vec::new(),
        }
    }
    pub fn blank() -> Self {
        Self::new(-1, 0, Geometry::default())
    }
    pub fn size(&self) -> (f32, f32) {
        self.geom.size(self.turn)
    }
    pub fn duplicate(&self) -> Self {
        let mut page = self.clone();
        page.id = uid();
        for m in &mut page.marks {
            m.id = uid()
        }
        page
    }
}
#[derive(Debug, Clone)]
pub struct Book {
    pub name: String,
    pub pages: Vec<Arc<Page>>,
    pub sources: Vec<Arc<Source>>,
}
impl Book {
    pub fn blank() -> Self {
        Self {
            name: "未命名文档.pdf".into(),
            pages: vec![Arc::new(Page::blank())],
            sources: vec![],
        }
    }
    pub fn single(src: Arc<Source>) -> Self {
        Self {
            name: src.name.clone(),
            pages: src
                .geometry
                .iter()
                .enumerate()
                .map(|(i, &g)| Arc::new(Page::new(0, i, g)))
                .collect(),
            sources: vec![src],
        }
    }
    pub fn source(&self, p: &Page) -> Option<&Arc<Source>> {
        self.sources.get(usize::try_from(p.src).ok()?)
    }
    pub fn signed(&self) -> bool {
        self.sources.iter().any(|s| s.signed)
    }
    pub fn restricted(&self) -> bool {
        self.sources.iter().any(|s| s.form || s.signed)
    }
    pub fn pristine_order(&self) -> bool {
        self.sources.len() == 1
            && self.pages.len() == self.sources[0].geometry.len()
            && self
                .pages
                .iter()
                .enumerate()
                .all(|(i, p)| p.src == 0 && p.index == i)
    }
    pub fn unchanged(&self) -> bool {
        self.pristine_order()
            && self
                .pages
                .iter()
                .all(|p| p.turn == p.geom.turn && p.removed.is_empty() && p.marks.is_empty())
    }
    pub fn size_check(&self) -> Result<()> {
        ensure!(
            !self.pages.is_empty()
                && self.pages.len() <= MAX_PAGES
                && self.sources.len() <= MAX_PAGES,
            "文档需要包含 1 到 {MAX_PAGES} 页。"
        );
        ensure!(
            self.sources.iter().map(|s| s.data.len()).sum::<usize>() <= MAX_DOC,
            "PDF 合计不能超过 128 MiB，请分批处理。"
        );
        Ok(())
    }
    pub fn append(&mut self, other: &Book) -> Result<()> {
        ensure!(
            !self.restricted() && !other.restricted(),
            "含交互表单或数字签名的文档请单独打开。"
        );
        let mut next = self.clone();
        let n = self.sources.len() as i32;
        next.sources.extend_from_slice(&other.sources);
        for p in &other.pages {
            let mut pg = p.duplicate();
            if pg.src >= 0 {
                pg.src += n
            }
            next.pages.push(Arc::new(pg))
        }
        next.size_check()?;
        *self = next;
        Ok(())
    }
    pub fn extract(&self, indexes: &[usize]) -> Result<Self> {
        ensure!(
            !self.restricted(),
            "含交互式表单或数字签名的文档无法提取页面。"
        );
        let mut out = self.clone();
        out.pages = indexes
            .iter()
            .map(|&n| {
                self.pages
                    .get(n)
                    .cloned()
                    .ok_or_else(|| anyhow::anyhow!("无效页码。"))
            })
            .collect::<Result<_>>()?;
        out.size_check()?;
        Ok(out)
    }
}
#[derive(Clone)]
pub struct State {
    pub book: Arc<Book>,
    pub page: usize,
}
pub struct History {
    pub now: State,
    past: VecDeque<State>,
    future: Vec<State>,
    saved: Option<std::sync::Weak<Book>>,
}
impl History {
    pub fn new(book: Book, dirty: bool) -> Self {
        let now = State {
            book: Arc::new(book),
            page: 0,
        };
        Self {
            saved: (!dirty).then(|| Arc::downgrade(&now.book)),
            now,
            past: VecDeque::new(),
            future: vec![],
        }
    }
    pub fn dirty(&self) -> bool {
        self.saved
            .as_ref()
            .and_then(|s| s.upgrade())
            .is_none_or(|s| !Arc::ptr_eq(&s, &self.now.book))
    }
    pub fn saved(&mut self) {
        self.saved = Some(Arc::downgrade(&self.now.book))
    }
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
    pub fn change(&mut self, f: impl FnOnce(&mut Book, &mut usize)) {
        if self.now.book.signed() {
            return;
        }
        self.future.clear();
        self.past.push_back(self.now.clone());
        if self.past.len() > 80 {
            self.past.pop_front();
        }
        f(Arc::make_mut(&mut self.now.book), &mut self.now.page);
        self.now.page = self.now.page.min(self.now.book.pages.len() - 1);
    }
    pub fn mutate(&mut self, f: impl FnOnce(&mut Page)) {
        self.change(|book, i| f(Arc::make_mut(&mut book.pages[*i])))
    }
    pub fn undo(&mut self) {
        if let Some(s) = self.past.pop_back() {
            self.future.push(std::mem::replace(&mut self.now, s));
        }
    }
    pub fn redo(&mut self) {
        if let Some(s) = self.future.pop() {
            self.past.push_back(std::mem::replace(&mut self.now, s));
        }
    }
}
pub fn range(input: &str, count: usize) -> Result<Vec<usize>> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for s in input.split([',', '，']) {
        let mut parts = s.split(['-', '–', '—']).map(|part| {
            part.trim()
                .parse::<usize>()
                .map_err(|_| anyhow::anyhow!("请按 1, 3-5 的格式填写页码。"))
        });
        let first = parts.next().unwrap()?;
        let last = parts.next().transpose()?.unwrap_or(first);
        ensure!(
            parts.next().is_none() && first >= 1 && first <= last && last <= count,
            "页码应在 1 到 {count} 之间，范围请从小到大填写。"
        );
        for v in first..=last {
            if seen.insert(v) {
                out.push(v - 1)
            }
        }
    }
    Ok(out)
}
