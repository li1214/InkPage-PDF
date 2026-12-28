use super::*;
use crate::pdf::{self, Run};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Edit,
    Draw(Kind),
}
impl Tool {
    pub fn kind(self) -> Option<Kind> {
        match self {
            Self::Draw(k) => Some(k),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Select => "选择",
            Self::Edit => "编辑原文",
            Self::Draw(Kind::Text) => "添加文字",
            Self::Draw(k) => k.label(),
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Select => "拖选原文可复制或高亮，双击新增文字可修改",
            Self::Edit => "点击带边框的文字进行修改或删除",
            Self::Draw(Kind::Text) => "在页面上点击要添加文字的位置",
            Self::Draw(Kind::Pen) => "按住鼠标书写，按 Esc 返回选择工具",
            Self::Draw(Kind::Highlight) => "拖出要高亮的区域，选取文字可逐行高亮",
            Self::Draw(Kind::Rectangle) => "拖出矩形边框",
            Self::Draw(Kind::Arrow) => "从起点拖到箭头指向的位置",
            _ => "",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Zoom {
    #[default]
    Fit,
    Width,
    Scale(f32),
}
#[derive(Clone, Copy, Debug)]
pub enum Organize {
    Rotate(i32),
    Move(usize, usize),
    Duplicate,
    Delete,
    Blank,
}
pub struct TextDraft {
    pub mark: Mark,
    pub indexes: Vec<u32>,
    pub focus: bool,
    pub error: String,
}
impl TextDraft {
    pub fn new(mark: Mark, indexes: Vec<u32>) -> Self {
        Self {
            mark,
            indexes,
            focus: true,
            error: String::new(),
        }
    }
    pub fn from_run(r: &Run) -> Self {
        let mut m = Mark::new(Kind::Text, r.turn, r.rect, r.color);
        m.text = r.text.clone();
        m.bold = r.bold;
        m.size = r.size;
        m.replaces = Some(r.indexes[0]);
        Self::new(m, r.indexes.clone())
    }
    pub fn normalize(&mut self) -> Result<()> {
        let mark = &mut self.mark;
        ensure!(!mark.text.trim().is_empty(), "请输入文字后再应用。");
        mark.text = mark
            .text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\t', "    ");
        let (width, height) = measure_text(&mark.text, mark.size)?;
        mark.rect.width = width;
        mark.rect.height = height;
        ensure!(mark.valid(), "文字范围过大，请缩小字号或分段添加。");
        Ok(())
    }
}
pub fn measure_text(text: &str, size: f32) -> Result<(f32, f32)> {
    static FACE: std::sync::OnceLock<ttf_parser::Face<'static>> = std::sync::OnceLock::new();
    if FACE.get().is_none() {
        let parsed = ttf_parser::Face::parse(crate::font()?, 0)
            .map_err(|_| anyhow::anyhow!("无法读取内置字体。"))?;
        let _ = FACE.set(parsed);
    }
    ensure!(
        text.encode_utf16().count() <= 32000,
        "文字最多可输入 32000 个字符。"
    );
    let font = FACE.get().unwrap();
    let mut widest = 0u64;
    let mut lines = 0;
    for line in text.split('\n') {
        lines += 1;
        let mut line_width = 0;
        for ch in line.chars() {
            let id = font
                .glyph_index(ch)
                .with_context(|| format!("内置字体不包含“{ch}”，请更换字符。"))?;
            line_width += font.glyph_hor_advance(id).unwrap_or_default() as u64
        }
        widest = widest.max(line_width);
    }
    Ok((
        (size * widest as f32 / f32::from(font.units_per_em())).max(0.35 * size),
        size * (1.26 + 1.35 * (lines - 1) as f32),
    ))
}
pub struct Signature {
    pub paths: Vec<Vec<Point>>,
    pub color: Color,
    pub weight: f32,
    pub drawing: bool,
}
pub struct Selection {
    pub text: String,
    pub boxes: Vec<Rect>,
}
pub enum Drag {
    Transform {
        start: Point,
        initial: Mark,
        preview: Mark,
        resize: bool,
    },
    Ink {
        kind: Kind,
        path: Vec<Point>,
    },
    Text {
        anchor: usize,
    },
    Pan {
        start: Pos2,
        offset: Vec2,
    },
}
#[derive(Default)]
pub struct Find {
    pub query: String,
    pub id: u64,
    pub hits: Vec<Hit>,
    pub at: usize,
    pub done: bool,
    pub focus: bool,
    pub pending: Option<Instant>,
    pub auto_select: bool,
}
impl Find {
    pub fn changed(&mut self) {
        self.id = uid();
        self.hits.clear();
        self.at = 0;
        self.done = false;
        self.pending = Some(Instant::now() + Duration::from_millis(115));
        self.auto_select = true;
    }
}
#[derive(Clone, Copy)]
pub struct FrameMap {
    pub origin: Pos2,
    pub scale: f32,
    pub pic_limit: u32,
    pub viewport: Area,
}
impl FrameMap {
    pub fn local(self, p: Pos2) -> Point {
        let v = (p - self.origin) / self.scale;
        pt(v.x, v.y)
    }
    pub fn map(self, p: Point) -> Pos2 {
        self.origin + vec2(p.x, p.y) * self.scale
    }
    pub fn area(self, r: Rect) -> Area {
        Area::from_min_max(self.map(r.start()), self.map(r.end()))
    }
}
pub struct Editor {
    pub history: History,
    pub selected: Option<u64>,
    pub selection: Option<Selection>,
    pub tool: Tool,
    pub combine: bool,
    pub left: bool,
    pub right: bool,
    pub zoom: Zoom,
    pub scale: f32,
    pub pan: Vec2,
    pub zoomed: Option<Instant>,
    pub jump: String,
    pub find: Option<Find>,
    pub target: Option<Hit>,
    pub geo: Option<FrameMap>,
    pub drag: Option<Drag>,
    pub list_offset: f32,
    pub layer_offset: f32,
    pub scroll_to_page: bool,
    pub drag_page: Option<usize>,
    pub ink: Color,
    pub high: Color,
    pub weight: f32,
    pub font_size: f32,
    pub bold: bool,
    pub clipboard: Option<Mark>,
    pub groups: Option<(Arc<pdf::Text>, bool, Vec<Run>)>,
    pub text_count: Option<usize>,
}
impl Editor {
    pub fn new(book: Book, dirty: bool) -> Self {
        Self {
            history: History::new(book, dirty),
            selected: None,
            selection: None,
            tool: Tool::Select,
            combine: true,
            left: true,
            right: true,
            zoom: Zoom::Fit,
            scale: 1.,
            pan: Vec2::ZERO,
            zoomed: None,
            jump: "1".into(),
            find: None,
            target: None,
            geo: None,
            drag: None,
            list_offset: 0.,
            layer_offset: 0.,
            scroll_to_page: true,
            drag_page: None,
            ink: PALETTE[0],
            high: HIGHLIGHT[0],
            weight: 2.,
            font_size: 16.,
            bold: false,
            clipboard: None,
            groups: None,
            text_count: None,
        }
    }
    pub fn book(&self) -> &Arc<Book> {
        &self.history.now.book
    }
    pub fn index(&self) -> usize {
        self.history.now.page
    }
    pub fn page(&self) -> &Arc<Page> {
        &self.book().pages[self.index()]
    }
    pub fn mark(&self) -> Option<&Mark> {
        self.page()
            .marks
            .iter()
            .find(|m| Some(m.id) == self.selected)
    }
    pub fn clear(&mut self) {
        self.selected = None;
        self.selection = None;
        self.drag = None;
        self.drag_page = None;
    }
    pub fn select(&mut self, id: Option<u64>) {
        self.clear();
        self.tool = Tool::Select;
        self.selected = id;
    }
    pub fn goto(&mut self, page: usize) {
        let n = page.min(self.book().pages.len() - 1);
        self.jump = (n + 1).to_string();
        if n != self.index() {
            self.history.now.page = n;
            self.clear();
            self.pan = Vec2::ZERO;
            self.groups = None;
            self.geo = None;
            self.layer_offset = 0.;
            self.scroll_to_page = true;
            self.text_count = None
        }
    }
    pub fn step(&mut self, by: isize) {
        self.goto(self.index().saturating_add_signed(by))
    }
    pub fn step_hit(&mut self, by: isize) {
        if let Some(f) = &mut self.find
            && !f.hits.is_empty()
        {
            f.at = (f.at as isize + by).rem_euclid(f.hits.len() as isize) as usize;
            let hit = f.hits[f.at];
            self.goto(hit.index);
            self.target = Some(hit);
        }
    }
    // Resolve relative commands in dispatch order. Multiple key presses can
    // arrive before the next frame, while the last canvas still has its old scale.
    pub fn zoom_step(&mut self, grow: bool) {
        let scale = if grow {
            self.scale * 1.2
        } else {
            self.scale / 1.2
        };
        self.change_zoom(Zoom::Scale(scale));
    }
    pub fn change_zoom(&mut self, zoom: Zoom) {
        if let Zoom::Scale(scale) = zoom {
            self.zoom_at(scale, self.geo.map(|g| g.viewport.center()));
        } else {
            self.pan = Vec2::ZERO;
            self.zoom = zoom;
            if let Some(g) = self.geo {
                self.scale = super::canvas::zoom_scale(self.page(), g.viewport, zoom);
            }
            self.zoomed = None
        }
    }
    pub fn zoom_at(&mut self, scale: f32, anchor: Option<Pos2>) {
        let s = scale.clamp(0.10, 5.);
        if let (Some(g), Some(a)) = (self.geo, anchor) {
            let delta = a - g.viewport.center();
            self.pan = (self.pan + delta) * (s / self.scale) - delta;
        }
        self.scale = s;
        self.zoom = Zoom::Scale(s);
        self.zoomed = Some(Instant::now())
    }
    pub fn refresh(&mut self) {
        if let Some(find) = self.find.as_mut() {
            find.changed();
            find.auto_select = false;
        }
        self.target = None;
        self.selection = None;
    }
    fn reset_view(&mut self) {
        self.clear();
        self.refresh();
        self.pan = Vec2::ZERO;
        self.groups = None;
        self.geo = None;
        self.jump = (self.index() + 1).to_string();
        self.scroll_to_page = true;
        self.layer_offset = 0.;
        self.text_count = None;
    }
    pub fn travel(&mut self, redo: bool) {
        let page = self.page().id;
        let turn = self.page().turn;
        if redo {
            self.history.redo()
        } else {
            self.history.undo()
        }
        if self.page().id != page || turn != self.page().turn {
            self.reset_view()
        } else {
            self.clear();
            self.refresh();
        }
    }
    pub fn append(&mut self, other: Book) -> Result<()> {
        let mut next = self.book().as_ref().clone();
        let index = next.pages.len();
        next.append(&other)?;
        self.history.change(|b, i| {
            *b = next;
            *i = index
        });
        self.reset_view();
        Ok(())
    }
    pub fn organize(&mut self, what: Organize) -> Result<()> {
        ensure!(
            !self.book().restricted()
                || (!self.book().signed() && matches!(what, Organize::Rotate(_))),
            "含表单或数字签名的文档不支持页面整理。"
        );
        let count = self.book().pages.len();
        if matches!(what, Organize::Duplicate | Organize::Blank) {
            ensure!(count < MAX_PAGES, "页面数量已达上限。")
        }
        if matches!(what, Organize::Delete) {
            ensure!(count > 1, "请至少保留一页。")
        }
        if let Organize::Move(a, b) = what
            && (a == b || a >= count || b >= count)
        {
            return Ok(());
        }
        self.history.change(|book, i| match what {
            Organize::Rotate(degrees) => {
                let p = Arc::make_mut(&mut book.pages[*i]);
                p.turn = (i32::from(p.turn) + degrees).rem_euclid(360) as u16
            }
            Organize::Move(a, b) => {
                let p = book.pages.remove(a);
                book.pages.insert(b, p);
                *i = b
            }
            Organize::Duplicate | Organize::Blank => {
                let page = if matches!(what, Organize::Blank) {
                    Page::blank()
                } else {
                    book.pages[*i].duplicate()
                };
                *i += 1;
                book.pages.insert(*i, Arc::new(page));
            }
            Organize::Delete => {
                book.pages.remove(*i);
            }
        });
        self.reset_view();
        Ok(())
    }
    pub fn add(&mut self, items: Vec<Mark>, stay: bool) -> Result<()> {
        ensure!(!self.book().signed(), "签名文件仅支持阅读和打印。");
        ensure!(
            items.iter().all(Mark::valid) && items.len() + self.page().marks.len() <= 20000,
            "标注无效或本页对象过多。"
        );
        if items.is_empty() {
            return Ok(());
        }
        let selected = items.last().map(|m| m.id);
        self.history.mutate(|p| p.marks.extend(items));
        self.refresh();
        self.layer_offset = 0.;
        if !stay {
            self.select(selected)
        }
        Ok(())
    }
    pub fn replace(&mut self, mark: Mark) {
        if !mark.valid() || self.book().signed() {
            return;
        }
        if let Some(i) = self.page().marks.iter().position(|m| m.id == mark.id) {
            self.history.mutate(|p| p.marks[i] = mark);
            self.refresh()
        }
    }
    pub fn commit_text(&mut self, mark: Mark, indexes: Vec<u32>, delete: bool) -> Result<()> {
        ensure!(!self.book().signed(), "签名文件仅支持阅读和打印。");
        let id = mark.id;
        let existing = self.page().marks.iter().position(|m| m.id == id);
        ensure!(
            delete || existing.is_some() || self.page().marks.len() < 20000,
            "本页对象过多。"
        );
        self.history.mutate(|p| {
            p.removed.extend(indexes);
            p.removed.sort_unstable();
            p.removed.dedup();
            match existing {
                Some(i) if delete => {
                    p.marks.remove(i);
                }
                Some(i) => p.marks[i] = mark,
                None if !delete => p.marks.push(mark),
                _ => {}
            }
        });
        self.refresh();
        self.select((!delete).then_some(id));
        Ok(())
    }
    pub fn restore(&mut self) {
        if self.page().removed.is_empty() {
            return;
        }
        self.history.mutate(|p| {
            p.removed.clear();
            p.marks.retain(|m| m.replaces.is_none())
        });
        self.clear();
        self.refresh()
    }
    pub fn delete(&mut self) {
        if let Some(id) = self.selected {
            self.history.mutate(|p| p.marks.retain(|m| m.id != id));
            self.select(None);
            self.refresh()
        }
    }
    pub fn duplicate(&mut self, from_clipboard: bool) -> Result<()> {
        let source = if from_clipboard {
            self.clipboard.as_ref()
        } else {
            self.mark()
        };
        if let Some(mut m) = source.cloned() {
            m.id = uid();
            m.replaces = None;
            m.move_by(self.page().geom, 14., 14.);
            self.add(vec![m], false)?
        }
        Ok(())
    }
    pub fn stack(&mut self, delta: isize) {
        if let Some(i) = self
            .page()
            .marks
            .iter()
            .position(|m| Some(m.id) == self.selected)
        {
            let j = i
                .saturating_add_signed(delta)
                .min(self.page().marks.len() - 1);
            if i != j {
                self.history.mutate(|p| p.marks.swap(i, j))
            }
        }
    }
    pub fn nudge(&mut self, x: f32, y: f32) {
        if let Some(mut mark) = self.mark().cloned() {
            let p = self.page();
            let b = p.geom.transform(pt(x, y), p.turn, mark.turn);
            let a = p.geom.transform(pt(0., 0.), p.turn, mark.turn);
            mark.move_by(p.geom, b.x - a.x, b.y - a.y);
            self.replace(mark)
        }
    }
    pub fn add_images(
        &mut self,
        images: Vec<Arc<crate::pictures::Picture>>,
        pos: Option<Point>,
    ) -> Result<()> {
        let page = self.page();
        let (w, h) = page.size();
        let c = pos.unwrap_or(pt(w / 2., h / 2.));
        // Fit to the page first. Otherwise successive corner drops clamp to
        // the same location and cover one another.
        let step = 14f32.min(w.min(h) * 0.25 / images.len().saturating_sub(1).max(1) as f32);
        let items = images
            .into_iter()
            .enumerate()
            .map(|(i, pic)| {
                let mut mark = Mark::from_image(pic, page, c);
                let offset = step * i as f32;
                mark.move_by(
                    page.geom,
                    if c.x > w / 2. { -offset } else { offset },
                    if c.y > h / 2. { -offset } else { offset },
                );
                mark
            })
            .collect();
        self.add(items, false)
    }
    pub fn highlight(&mut self) -> Result<()> {
        if let Some(sel) = &self.selection {
            let marks = sel
                .boxes
                .iter()
                .map(|&r| Mark::new(Kind::Highlight, 0, r, self.high))
                .collect();
            self.add(marks, false)?
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapid_zoom_preserves_scale_and_anchor_between_frames() {
        let mut e = Editor::new(Book::blank(), false);
        let g = FrameMap {
            origin: Pos2::ZERO,
            scale: 1.,
            pic_limit: 3000,
            viewport: Area::from_min_size(Pos2::ZERO, vec2(720., 760.)),
        };
        e.geo = Some(g);
        let start = vec2(21., -18.);
        e.pan = start;
        for _ in 0..10 {
            e.zoom_step(true);
            e.zoom_step(true);
            assert!((e.scale - 1.44).abs() < 1e-5);
            e.zoom_step(false);
            e.zoom_step(false);
        }
        assert!((e.scale - 1.).abs() < 1e-5);
        assert!((e.pan - start).length() < 1e-4);
        let pt = Some(g.viewport.center() + vec2(24., -31.));
        e.zoom_at(2., pt);
        e.zoom_at(1., pt);
        assert!((e.pan - start).length() < 1e-4);
        e.change_zoom(Zoom::Fit);
        let fit = super::super::canvas::zoom_scale(e.page(), g.viewport, Zoom::Fit);
        e.zoom_step(true);
        assert!((e.scale - fit * 1.2).abs() < 1e-5);
        assert!(!e.history.dirty());
    }
}
