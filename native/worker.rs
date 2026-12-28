//! One owner for PDFium. The UI replaces its list of desired renders on each
//! frame. Fast scrolling never queues hundreds of obsolete thumbnail requests.
use crate::{
    files,
    model::*,
    pdf::{self, Engine, Text},
    pictures::{self, Picture},
};
use anyhow::{Context as _, Result};
use eframe::egui::{self, ColorImage, TextureHandle, TextureId};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Save {
    Project,
    Export,
    Extract,
    Print,
}
#[derive(Clone, Copy)]
pub struct Fit {
    pub logical: egui::Vec2,
    pub density: f32,
    pub max_side: usize,
}
pub struct FirstFrame {
    key: Key,
    pixels: ColorImage,
}

fn dimensions((w, h): (f32, f32), scale: f32, limit: usize) -> [usize; 2] {
    let factor = scale
        .min(limit as f32 / w.max(h))
        .min((11_000_000. / (w * h)).sqrt());
    [
        (w * factor).round().max(1.) as usize,
        (h * factor).round().max(1.) as usize,
    ]
}
impl Fit {
    fn render(self, e: &mut Engine, b: &Book) -> Result<Option<FirstFrame>> {
        let p = &b.pages[0];
        let Some(source) = b.source(p) else {
            return Ok(None);
        };
        let (w, h) = p.size();
        let scale = (self.logical.x / w)
            .min(self.logical.y / h)
            .clamp(0.0001, 5.)
            * self.density;
        let dims = dimensions((w, h), scale, self.max_side);
        let bytes = e.render(source, p, dims[0], dims[1])?;
        let pixels = ColorImage::from_rgba_premultiplied(dims, &bytes);
        let key = Key::Page(Content::new(source, p), p.turn, dims);
        Ok(Some(FirstFrame { key, pixels }))
    }
}
#[derive(Clone)]
pub enum Job {
    Open {
        fit: Option<Fit>,
        paths: Vec<PathBuf>,
        append: bool,
    },
    Images {
        paths: Vec<PathBuf>,
        center: Option<Point>,
    },
    Output {
        book: Arc<Book>,
        kind: Save,
        path: Option<PathBuf>,
    },
    #[cfg(windows)]
    SystemPrint(Arc<[u8]>, String),
    Sample,
}
pub enum Outcome {
    Book {
        initial: Option<FirstFrame>,
        book: Book,
        paths: Vec<PathBuf>,
        append: bool,
    },
    Images(Vec<Arc<Picture>>, Option<Point>),
    Written(Save, PathBuf),
    Print(Arc<[u8]>, String),
    #[cfg(windows)]
    Printed(bool),
    Sample(Book),
}
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub index: usize,
    pub rect: Rect,
    pub turn: u16,
}
pub struct Search {
    pub id: u64,
    pub book: Arc<Book>,
    pub needle: String,
    pub page: usize,
    pub count: usize,
}
pub struct Found {
    pub id: u64,
    pub hits: Vec<Hit>,
    pub done: bool,
}
pub enum Event {
    Job(Result<Outcome>),
    Hits(Result<Found>),
    Warning(String),
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
struct Content {
    source: u64,
    index: usize,
    removed: Arc<[u32]>,
}
impl Content {
    fn new(s: &Source, p: &Page) -> Self {
        Self {
            source: s.id,
            index: p.index,
            removed: p.removed.as_slice().into(),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
enum Key {
    Page(Content, u16, [usize; 2]),
    Text(Content),
    Picture(u64, u32),
}
enum Asset {
    Page(Arc<Source>, Arc<Page>),
    Picture(Arc<Picture>),
}
struct Need {
    key: Key,
    asset: Asset,
    priority: u8,
}
enum Ready {
    Image(ColorImage),
    Text(Arc<Text>),
}
enum Answer {
    Event(Event),
    Asset(Key, Result<Ready>),
}
#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    desired: VecDeque<Need>,
    inflight: HashSet<Key>,
    search: Option<Search>,
    stopped: bool,
    purge: bool,
}
type Shared = Arc<(Mutex<Queue>, Condvar)>;
enum Next {
    Purge,
    User(Job),
    Render(Need),
    Find(u64, Arc<Book>, usize, String),
}
impl Queue {
    fn next(&mut self) -> Option<Next> {
        if let Some(job) = self.jobs.pop_front() {
            return Some(Next::User(job));
        }
        if std::mem::take(&mut self.purge) {
            return Some(Next::Purge);
        }
        if self.inflight.len() < 4
            && let Some(need) = self.desired.pop_front()
        {
            self.inflight.insert(need.key.clone());
            return Some(Next::Render(need));
        }
        let s = self.search.as_ref()?;
        Some(Next::Find(s.id, s.book.clone(), s.page, s.needle.clone()))
    }
}
fn perform(e: &mut Engine, job: Job) -> Result<Outcome> {
    match job {
        Job::Sample => {
            let source = e.inspect(
                "设计服务报价单（示例）.pdf".into(),
                files::read_bounded(&crate::resources()?.join("sample.pdf"), MAX_DOC)?.into(),
                None,
            )?;
            Ok(Outcome::Sample(Book::single(source)))
        }
        Job::Open { paths, append, fit } => {
            let book = e.open_paths(&paths)?;
            let initial = fit.and_then(|s| s.render(e, &book).ok().flatten());
            Ok(Outcome::Book {
                book,
                paths,
                append,
                initial,
            })
        }
        Job::Images { paths, center } => Ok(Outcome::Images(pictures::load_batch(&paths)?, center)),
        #[cfg(windows)]
        Job::SystemPrint(bytes, title) => {
            Ok(Outcome::Printed(crate::platform::print(e, bytes, &title)?))
        }
        Job::Output { book, kind, path } => {
            if kind == Save::Print {
                return Ok(Outcome::Print(e.export(&book, true)?, book.name.clone()));
            }
            let path = path.context("未选择保存位置。")?;
            let bytes = if kind == Save::Project {
                files::project(&book)?.into()
            } else {
                e.export(&book, false)?
            };
            let originals: Vec<_> = book
                .sources
                .iter()
                .filter_map(|s| s.original.clone())
                .collect();
            files::write_output(&path, &bytes, kind == Save::Project, &originals)?;
            Ok(Outcome::Written(kind, path))
        }
    }
}
fn render(e: &mut Engine, asset: Asset, key: &Key) -> Result<Ready> {
    match (asset, key) {
        (Asset::Page(s, p), Key::Page(_, _, [w, h])) => {
            let bytes = e.render(&s, &p, *w, *h)?;
            Ok(Ready::Image(ColorImage::from_rgba_premultiplied(
                [*w, *h],
                &bytes,
            )))
        }
        (Asset::Page(s, p), Key::Text(_)) => Ok(Ready::Text(Arc::new(e.text(&s, &p)?))),
        (Asset::Picture(pic), Key::Picture(_, side)) => {
            let source = pic.decode()?;
            let rgba = if *side < pic.width.max(pic.height) {
                source.thumbnail(*side, *side).into_rgba8()
            } else {
                source.into_rgba8()
            };
            Ok(Ready::Image(ColorImage::from_rgba_unmultiplied(
                [rgba.width() as usize, rgba.height() as usize],
                &rgba,
            )))
        }
        _ => unreachable!(),
    }
}
fn find(e: &mut Engine, book: &Book, index: usize, needle: &str) -> Result<Vec<Hit>> {
    let p = &book.pages[index];
    let mut hits = Vec::new();
    if let Some(s) = book.source(p) {
        hits.extend(e.search(s, p, needle)?.into_iter().map(|rect| Hit {
            index,
            rect,
            turn: 0,
        }))
    }
    for m in &p.marks {
        if m.kind == Kind::Text && pdf::fold(&m.text).contains(needle) {
            hits.push(Hit {
                index,
                turn: m.turn,
                rect: m.rect,
            })
        }
    }
    Ok(hits)
}
fn run(shared: &Shared, tx: &mpsc::Sender<Answer>, ctx: &egui::Context) -> Result<()> {
    let mut engine = Engine::new()?;
    loop {
        let next = {
            let mut q = shared.0.lock().unwrap();
            loop {
                if q.stopped {
                    return Ok(());
                }
                if let Some(next) = q.next() {
                    break next;
                }
                q = shared.1.wait(q).unwrap();
            }
        };
        let msg = match next {
            Next::Purge => {
                engine.release();
                continue;
            }
            Next::User(job) => {
                engine.release();
                Answer::Event(Event::Job(perform(&mut engine, job)))
            }
            Next::Render(need) => {
                let result = render(&mut engine, need.asset, &need.key);
                Answer::Asset(need.key, result)
            }
            Next::Find(id, book, index, needle) => {
                let result = find(&mut engine, &book, index, &needle);
                let mut q = shared.0.lock().unwrap();
                let Some(s) = q.search.as_mut().filter(|s| s.id == id) else {
                    continue;
                };
                s.page += 1;
                let found = result.map(|mut hits| {
                    hits.truncate(5000 - s.count);
                    s.count += hits.len();
                    Found {
                        id,
                        hits,
                        done: s.page >= book.pages.len() || s.count == 5000,
                    }
                });
                if found.as_ref().is_ok_and(|f| !f.done && f.hits.is_empty()) {
                    continue;
                }
                if !matches!(&found,Ok(f) if !f.done) {
                    q.search = None
                }
                Answer::Event(Event::Hits(found))
            }
        };
        if tx.send(msg).is_err() {
            return Ok(());
        }
        ctx.request_repaint()
    }
}
enum Value {
    Texture(TextureHandle),
    Text(Arc<Text>),
    Failed,
}
struct Item {
    value: Value,
    cost: usize,
    last: u64,
}
#[derive(Clone, Copy)]
pub struct Surface {
    pub id: TextureId,
    pub exact: bool,
}
pub struct Worker {
    shared: Shared,
    rx: mpsc::Receiver<Answer>,
    pending: Vec<Need>,
    cache: HashMap<Key, Item>,
    clock: u64,
    used: usize,
    max_side: usize,
}
impl Drop for Worker {
    fn drop(&mut self) {
        if let Ok(mut q) = self.shared.0.lock() {
            q.stopped = true;
            self.shared.1.notify_one()
        }
    }
}
impl Worker {
    pub fn start(ctx: egui::Context) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let shared = Shared::default();
        let q = shared.clone();
        thread::Builder::new()
            .name("inkpage-pdf".into())
            .spawn(move || {
                let result =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&q, &tx, &ctx)));
                if let Err(err) = result
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("渲染线程遇到错误，请重启应用。")))
                {
                    let _ = tx.send(Answer::Event(Event::Job(Err(err))));
                    ctx.request_repaint();
                }
            })?;
        Ok(Self {
            shared,
            rx,
            pending: vec![],
            cache: HashMap::new(),
            clock: 0,
            used: 0,
            max_side: 4096,
        })
    }
    pub fn job(&self, job: Job) {
        let mut q = self.shared.0.lock().unwrap();
        q.jobs.push_back(job);
        self.shared.1.notify_one()
    }
    pub fn search(&self, search: Option<Search>) {
        let mut q = self.shared.0.lock().unwrap();
        q.search = search;
        self.shared.1.notify_one()
    }
    pub fn begin(&mut self, ctx: &egui::Context) -> Vec<Event> {
        self.clock += 1;
        self.max_side = ctx.input(|i| i.max_texture_side).min(8192);
        let mut events = vec![];
        while let Ok(answer) = self.rx.try_recv() {
            match answer {
                Answer::Event(event) => events.push(event),
                Answer::Asset(key, result) => {
                    self.shared.0.lock().unwrap().inflight.remove(&key);
                    let (value, cost) = match result {
                        Ok(Ready::Image(data)) => {
                            let cost = data.pixels().len() * 4;
                            let texture =
                                ctx.load_texture("inkpage", data, egui::TextureOptions::LINEAR);
                            (Value::Texture(texture), cost)
                        }
                        Ok(Ready::Text(data)) => {
                            let cost = data.glyphs.len() * 32
                                + data.runs.iter().map(|r| 128 + r.text.len()).sum::<usize>();
                            (Value::Text(data), cost)
                        }
                        Err(err) => {
                            events.push(Event::Warning(format!("{err:#}")));
                            (Value::Failed, 0)
                        }
                    };
                    self.used += cost;
                    if let Some(old) = self.cache.insert(
                        key,
                        Item {
                            value,
                            cost,
                            last: self.clock,
                        },
                    ) {
                        self.used -= old.cost
                    }
                }
            }
        }
        events
    }
    fn request(&mut self, key: Key, priority: u8, asset: impl FnOnce() -> Asset) {
        if let Some(need) = self.pending.iter_mut().find(|n| n.key == key) {
            need.priority = need.priority.min(priority)
        } else {
            self.pending.push(Need {
                key,
                priority,
                asset: asset(),
            })
        }
    }
    fn get(&mut self, key: &Key) -> Option<&Value> {
        let item = self.cache.get_mut(key)?;
        item.last = self.clock;
        Some(&item.value)
    }
    pub fn text(&mut self, book: &Book, page: &Arc<Page>) -> Option<Arc<Text>> {
        let s = book.source(page)?;
        let key = Key::Text(Content::new(s, page));
        match self.get(&key) {
            Some(Value::Text(data)) => return Some(data.clone()),
            None => self.request(key, 2, || Asset::Page(s.clone(), page.clone())),
            _ => {}
        }
        None
    }
    pub fn install(&mut self, ctx: &egui::Context, frame: FirstFrame) {
        let cost = frame.pixels.pixels().len() * 4;
        let texture = ctx.load_texture("first", frame.pixels, egui::TextureOptions::LINEAR);
        let item = Item {
            value: Value::Texture(texture),
            cost,
            last: self.clock,
        };
        self.used += cost;
        if let Some(old) = self.cache.insert(frame.key, item) {
            self.used -= old.cost
        }
    }
    pub fn forget_document(&mut self) {
        self.pending.clear();
        self.cache.clear();
        self.used = 0;
        let mut q = self.shared.0.lock().unwrap();
        q.desired.clear();
        q.search = None;
        q.purge = true;
        self.shared.1.notify_one();
    }
    // Use quantized texture levels for pictures. Never upload a 3000-pixel
    // image just to draw its 40-pixel thumbnail. Keep the original for export.
    pub fn picture(
        &mut self,
        pic: &Arc<Picture>,
        priority: u8,
        display: f32,
        limit: u32,
    ) -> Option<TextureId> {
        let side = ((display.ceil() as u32).clamp(128, 3000))
            .next_power_of_two()
            .min(pic.width.max(pic.height))
            .min(self.max_side as u32)
            .min(limit);
        let key = Key::Picture(pic.id, side);
        match self.get(&key) {
            Some(Value::Texture(t)) => return Some(t.id()),
            Some(Value::Failed) => return None,
            _ => {}
        }
        let alt = self
            .cache
            .iter_mut()
            .filter_map(|(k, item)| {
                if let Key::Picture(id, size) = k
                    && *id == pic.id
                    && let Value::Texture(t) = &item.value
                {
                    Some((*size, t.id(), &mut item.last))
                } else {
                    None
                }
            })
            .max_by_key(|(size, _, _)| *size)
            .map(|(size, id, last)| {
                *last = self.clock;
                (size, id)
            });
        let requested = self
            .pending
            .iter()
            .any(|need| matches!(&need.key,Key::Picture(id,s) if *id==pic.id&&*s>=side));
        if !requested && alt.is_none_or(|(size, _)| size < side || size > limit) {
            self.request(key, priority, || Asset::Picture(pic.clone()))
        }
        alt.map(|(_, id)| id)
    }
    /// During a continuous zoom gesture, transform the previous backing store at
    /// display rate. Rasterize the new scale only after a short quiet interval.
    pub fn page(
        &mut self,
        book: &Book,
        page: &Arc<Page>,
        scale: f32,
        priority: u8,
        defer: bool,
    ) -> Option<Surface> {
        let source = book.source(page)?;
        let content = Content::new(source, page);
        let dims = dimensions(page.size(), scale, self.max_side);
        let key = Key::Page(content.clone(), page.turn, dims);
        if let Some(value) = self.get(&key) {
            return match value {
                Value::Texture(t) => Some(Surface {
                    id: t.id(),
                    exact: true,
                }),
                _ => None,
            };
        }
        let approx = self
            .cache
            .iter_mut()
            .filter_map(|(k, it)| {
                if let Key::Page(c, t, [width, _]) = k
                    && *t == page.turn
                    && *c == content
                    && let Value::Texture(texture) = &it.value
                {
                    Some((*width, texture.id(), &mut it.last))
                } else {
                    None
                }
            })
            .max_by_key(|(w, _, _)| *w)
            .map(|(_, id, last)| {
                *last = self.clock;
                Surface { id, exact: false }
            });
        if !defer || approx.is_none() {
            self.request(key, priority, || Asset::Page(source.clone(), page.clone()))
        }
        approx
    }
    pub fn finish(&mut self) {
        const CACHE: usize = 152 * MIB;
        while self.used > CACHE || self.cache.len() > 180 {
            let Some(key) = self
                .cache
                .iter()
                .filter(|(_, i)| i.last < self.clock)
                .min_by_key(|(_, i)| i.last)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            self.used -= self.cache.remove(&key).unwrap().cost;
        }
        self.pending.sort_by_key(|n| n.priority);
        let mut q = self.shared.0.lock().unwrap();
        q.desired = self
            .pending
            .drain(..)
            .filter(|n| !q.inflight.contains(&n.key))
            .collect();
        if !q.desired.is_empty() {
            self.shared.1.notify_one()
        }
    }
}
