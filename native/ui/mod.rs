//! Native immediate-mode shell and event routing. All durable editor
//! mutations go through History. Dialogs and gestures own temporary drafts.
mod canvas;
mod dialogs;
mod editor;
mod input;
mod panels;
#[cfg(feature = "qa")]
mod qa;
mod theme;
use crate::{
    files::{self, Recents},
    model::*,
    pictures, platform,
    worker::{Event, Hit, Job, Outcome, Save, Search, Worker},
};
use anyhow::{Context as _, Result, bail, ensure};
use editor::*;
use eframe::egui::{self, Color32 as C, Painter, Pos2, Rect as Area, Ui, Vec2, pos2, vec2};
#[cfg(feature = "qa")]
use qa::record;
#[cfg(feature = "qa")]
pub use qa::start_test_clock;
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use theme::*;
#[cfg(not(feature = "qa"))]
#[inline(always)]
fn record(_: &str, _: Area) {}

const MAC: bool = cfg!(target_os = "macos");
fn shortcut(key: &str) -> String {
    format!("{}{key}", if MAC { "⌘" } else { "Ctrl+" })
}
pub enum Next {
    Home,
    Blank,
    Load(Vec<PathBuf>),
    Sample,
    Quit,
}
pub enum Dialog {
    Text(TextDraft),
    Sign(Signature),
    Extract {
        value: String,
        error: String,
        focus: bool,
    },
    Help,
    Discard(Next),
    Menu,
    Error(String),
}
enum Action {
    Next(Next),
    Open,
    Append,
    Image,
    Print,
    Project,
    Export,
    Extract,
    SavePages(Vec<usize>),
    Clear,
    Help,
    Menu,
    Tool(Tool),
    Edit(TextDraft),
    Signature,
    Find,
    CloseFind,
    StepHit(isize),
    Undo,
    Redo,
    Organize(Organize),
    Zoom(Zoom),
    ZoomIn,
    ZoomOut,
    Step(isize),
    Goto(usize),
    Select(Option<u64>),
    Copy(bool),
    Paste,
    Duplicate,
    Delete,
    Stack(isize),
    Restore,
    Move(f32, f32),
    Highlight,
    Apply(Mark, Vec<u32>, bool),
    Change(Mark),
    Add(Vec<Mark>, bool),
    Dismiss,
    Proceed(Next),
    SaveFirst(Next),
    Drop(Vec<PathBuf>, Option<Pos2>),
    Reset,
}
type Actions = Vec<Action>;
struct Busy {
    label: &'static str,
    since: Instant,
}
struct Toast {
    message: String,
    until: Instant,
}
pub struct App {
    worker: Worker,
    editor: Option<Editor>,
    sample: Option<Book>,
    open_sample: bool,
    preview: egui::TextureHandle,
    icon: egui::TextureHandle,
    recents: Recents,
    recent_scroll: f32,
    dialog: Option<Dialog>,
    busy: Option<Busy>,
    notice: Option<Toast>,
    after_save: Option<Next>,
    pending_files: Vec<PathBuf>,
    actions: Actions,
    closing: bool,
    title: String,
    #[cfg(feature = "qa")]
    qa: qa::Plan,
}
#[cfg(not(feature = "qa"))]
fn profile_dir() -> Result<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        Ok(std::env::home_dir()
            .context("无法访问用户目录")?
            .join("Library/Application Support"))
    }
    #[cfg(windows)]
    {
        Ok(PathBuf::from(
            std::env::var_os("APPDATA").context("无法访问用户配置目录")?,
        ))
    }
}
impl App {
    pub fn new(ctx: &egui::Context, icon: egui::IconData, paths: Vec<PathBuf>) -> Result<Self> {
        setup(ctx)?;
        platform::connect(ctx.clone());
        let worker = Worker::start(ctx.clone())?;
        #[cfg(not(feature = "qa"))]
        let profile = profile_dir()?.join("InkPage PDF");
        #[cfg(feature = "qa")]
        let (profile, qa) = qa::Plan::start(ctx)?;
        let icon = ctx.load_texture(
            "InkPage",
            egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            ),
            egui::TextureOptions::LINEAR,
        );
        let thumb = image::load_from_memory_with_format(
            &std::fs::read(crate::resources()?.join("sample-preview.png"))?,
            image::ImageFormat::Png,
        )?
        .into_rgba8();
        let preview = ctx.load_texture(
            "sample",
            egui::ColorImage::from_rgba_unmultiplied(
                [thumb.width() as usize, thumb.height() as usize],
                &thumb,
            ),
            egui::TextureOptions::LINEAR,
        );
        let app = Self {
            preview,
            worker,
            editor: None,
            sample: None,
            open_sample: false,
            icon,
            recents: Recents::load(profile),
            recent_scroll: 0.,
            dialog: None,
            busy: None,
            notice: None,
            after_save: None,
            pending_files: paths,
            actions: vec![],
            closing: false,
            title: "InkPage PDF".into(),
            #[cfg(feature = "qa")]
            qa,
        };
        app.worker.job(Job::Sample);
        Ok(app)
    }
    fn toast(&mut self, message: impl Into<String>) {
        self.notice = Some(Toast {
            message: message.into(),
            until: Instant::now() + Duration::from_millis(2700),
        })
    }
    fn error(&mut self, err: anyhow::Error) {
        self.busy = None;
        self.after_save = None;
        self.open_sample = false;
        self.dialog = Some(Dialog::Error(format!("{err:#}")))
    }
    fn run(&mut self, job: Job, label: &'static str) {
        self.busy = Some(Busy {
            label,
            since: Instant::now(),
        });
        self.worker.job(job)
    }
    fn open(&mut self, book: Book, dirty: bool) {
        let signed = book.signed();
        let restricted = book.restricted();
        self.editor = Some(Editor::new(book, dirty));
        self.worker.forget_document();
        self.notice = None;
        if signed {
            self.toast("文档受数字签名保护，仅可阅读与打印。")
        } else if restricted {
            self.toast("此文档包含交互表单，已限制页面整理。")
        }
    }
    fn next(&mut self, ctx: &egui::Context, next: Next, guard: bool) {
        if guard && self.editor.as_ref().is_some_and(|e| e.history.dirty()) {
            self.dialog = Some(Dialog::Discard(next));
            return;
        }
        self.dialog = None;
        self.notice = None;
        match next {
            Next::Home => {
                self.editor = None;
                self.worker.forget_document()
            }
            Next::Quit => {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close)
            }
            Next::Blank => self.open(Book::blank(), false),
            Next::Sample => {
                if let Some(b) = &self.sample {
                    self.open(b.clone(), false)
                } else {
                    self.open_sample = true;
                    self.busy = Some(Busy {
                        label: "正在打开示例",
                        since: Instant::now(),
                    })
                }
            }
            Next::Load(paths) => self.run(
                Job::Open {
                    paths,
                    append: false,
                    fit: Some(panels::first_view(ctx)),
                },
                "正在打开文档",
            ),
        }
    }
    fn output(&mut self, kind: Save, selection: Option<Vec<usize>>) -> Result<()> {
        let Some(e) = &self.editor else { return Ok(()) };
        let book = match selection {
            Some(indices) => Arc::new(e.book().extract(&indices)?),
            None => e.book().clone(),
        };
        ensure!(
            !book.signed() || kind == Save::Print,
            "数字签名文档仅可阅读与打印。"
        );
        if kind == Save::Print {
            self.run(
                Job::Output {
                    book,
                    kind,
                    path: None,
                },
                "正在准备打印",
            );
            return Ok(());
        }
        let stem = files::display_name(&book.name);
        let (suffix, ext, label) = match kind {
            Save::Project => ("", "inkpage", "保存工程"),
            Save::Extract => ("-提取页", "pdf", "提取页面"),
            _ => ("-已编辑", "pdf", "导出 PDF"),
        };
        let filename = format!("{stem}{suffix}.{ext}");
        #[cfg(not(feature = "qa"))]
        let path = rfd::FileDialog::new()
            .set_title(label)
            .add_filter(
                if kind == Save::Project {
                    "InkPage 工程"
                } else {
                    "PDF 文档"
                },
                &[ext],
            )
            .set_file_name(filename)
            .save_file();
        #[cfg(feature = "qa")]
        let path = self.qa.save_path(&filename);
        if let Some(mut path) = path {
            if path.extension().is_none() {
                path.set_extension(ext);
            }
            self.run(
                Job::Output {
                    book,
                    kind,
                    path: Some(path),
                },
                label,
            )
        } else {
            self.after_save = None
        }
        Ok(())
    }
    fn dispatch(&mut self, ctx: &egui::Context, action: Action) -> Result<()> {
        use Action::*;
        match action {
            Dismiss => self.dialog = None,
            Next(next) => self.next(ctx, next, true),
            Proceed(next) => self.next(ctx, next, false),
            SaveFirst(next) => {
                self.dialog = None;
                self.after_save = Some(next);
                self.output(Save::Project, None)?
            }
            Help => self.dialog = Some(Dialog::Help),
            Menu => self.dialog = Some(Dialog::Menu),
            Clear => {
                self.recents.clear()?;
                self.toast("已清除最近记录，文件仍保留在原处。")
            }
            Open | Image | Append => {
                let img = matches!(action, Image);
                let append = matches!(action, Append);
                if append && (self.editor.as_ref().is_none_or(|e| e.book().restricted())) {
                    return Ok(());
                }
                if img && self.editor.as_ref().is_none_or(|e| e.book().signed()) {
                    return Ok(());
                }
                #[cfg(not(feature = "qa"))]
                let paths = if img {
                    rfd::FileDialog::new().set_title("插入图片").add_filter(
                        "图片",
                        &[
                            "png", "jpg", "jpeg", "jpe", "jfif", "bmp", "gif", "webp", "avif",
                        ],
                    )
                } else if append {
                    rfd::FileDialog::new()
                        .set_title("追加 PDF")
                        .add_filter("PDF 文档", &["pdf"])
                } else {
                    rfd::FileDialog::new()
                        .set_title("打开 PDF 或工程")
                        .add_filter("文档", &["pdf", "inkpage"])
                }
                .pick_files();
                #[cfg(feature = "qa")]
                let paths = self.qa.pick();
                if let Some(paths) = paths {
                    if append {
                        self.run(
                            Job::Open {
                                paths,
                                append: true,
                                fit: None,
                            },
                            "正在追加 PDF",
                        )
                    } else if img {
                        self.run(
                            Job::Images {
                                paths,
                                center: None,
                            },
                            "正在插入图片",
                        )
                    } else {
                        self.next(ctx, self::Next::Load(paths), true)
                    }
                }
            }
            Drop(paths, point) => {
                if paths.iter().any(|v| pictures::supported(v)) {
                    let Some(e) = &self.editor else {
                        bail!("请先打开 PDF 或新建空白文档，再将图片拖到页面。")
                    };
                    ensure!(!e.book().signed(), "数字签名文档仅可阅读与打印。");
                    ensure!(
                        paths.iter().all(|p| pictures::supported(p)),
                        "请把文档和图片分开拖入。"
                    );
                    let center = e.geo.and_then(|g| {
                        point
                            .filter(|pt| g.viewport.contains(*pt))
                            .map(|pt| g.local(pt))
                    });
                    self.run(Job::Images { paths, center }, "正在插入图片")
                } else {
                    ensure!(
                        paths
                            .iter()
                            .all(|p| matches!(pictures::ext(p).as_str(), "inkpage" | "pdf")),
                        "仅支持 PDF、InkPage 工程和 PNG、JPEG、WebP、GIF、BMP、AVIF 图片。"
                    );
                    self.next(ctx, self::Next::Load(paths), true)
                }
            }
            Print => self.output(Save::Print, None)?,
            Project => self.output(Save::Project, None)?,
            Export => self.output(Save::Export, None)?,
            SavePages(idx) => {
                self.dialog = None;
                self.output(Save::Extract, Some(idx))?
            }
            _ => {
                let Some(e) = self.editor.as_mut() else {
                    return Ok(());
                };
                let signed = e.book().signed();
                match action {
                    Tool(tool) => {
                        if !signed || tool == editor::Tool::Select {
                            e.clear();
                            e.tool = tool;
                        }
                    }
                    Edit(draft) if !signed => self.dialog = Some(Dialog::Text(draft)),
                    Signature if !signed => {
                        self.dialog = Some(Dialog::Sign(editor::Signature {
                            paths: vec![],
                            color: e.ink,
                            weight: e.weight,
                            drawing: false,
                        }))
                    }
                    Find => {
                        let f = e.find.get_or_insert_with(editor::Find::default);
                        f.focus = true;
                    }
                    CloseFind => {
                        e.find = None;
                        e.target = None;
                        self.worker.search(None)
                    }
                    StepHit(by) => e.step_hit(by),
                    Undo | Redo => e.travel(matches!(action, Redo)),
                    Step(by) => e.step(by),
                    Goto(page) => e.goto(page),
                    Zoom(zoom) => e.change_zoom(zoom),
                    ZoomIn => e.zoom_step(true),
                    ZoomOut => e.zoom_step(false),
                    Organize(op) => e.organize(op)?,
                    Extract if !e.book().restricted() => {
                        self.dialog = Some(Dialog::Extract {
                            value: (e.index() + 1).to_string(),
                            focus: true,
                            error: String::new(),
                        })
                    }
                    Select(id) => e.select(id),
                    Copy(cut) => {
                        if let Some(s) = &e.selection {
                            ctx.copy_text(s.text.clone());
                            e.clipboard = None;
                            self.toast("已复制所选文字")
                        } else if let Some(m) = e.mark().cloned() {
                            ctx.copy_text(if m.kind == Kind::Text {
                                m.text.clone()
                            } else {
                                format!("InkPage · {}", m.kind.label())
                            });
                            e.clipboard = Some(m);
                            if cut {
                                e.delete()
                            }
                            self.toast("已复制对象")
                        }
                    }
                    Paste if !signed => e.duplicate(true)?,
                    Delete if !signed => e.delete(),
                    Duplicate if !signed => e.duplicate(false)?,
                    Move(x, y) if !signed => e.nudge(x, y),
                    Stack(n) if !signed => e.stack(n),
                    Restore if !signed => e.restore(),
                    Highlight if !signed => e.highlight()?,
                    Apply(m, idx, del) if !signed => {
                        e.commit_text(m, idx, del)?;
                        self.dialog = None
                    }
                    Change(mark) if !signed => e.replace(mark),
                    Add(marks, stay) if !signed => {
                        e.add(marks, stay)?;
                        self.dialog = None
                    }
                    Reset => e.select(None),
                    _ => {}
                }
            }
        }
        Ok(())
    }
    fn complete(&mut self, ctx: &egui::Context, event: Event) -> Result<()> {
        match event {
            Event::Warning(err) => self.toast(err),
            Event::Hits(result) => {
                let found = result?;
                if let Some(e) = &mut self.editor
                    && let Some(f) = &mut e.find
                    && f.id == found.id
                {
                    let first = f.auto_select && f.hits.is_empty() && !found.hits.is_empty();
                    f.hits.extend(found.hits);
                    f.done = found.done;
                    if first {
                        e.step_hit(0)
                    }
                }
            }
            Event::Job(data) => {
                let result = data?;
                if let Outcome::Sample(b) = result {
                    self.sample = Some(b);
                    if self.open_sample {
                        self.open_sample = false;
                        self.busy = None;
                        self.next(ctx, Next::Sample, false)
                    }
                    return Ok(());
                }
                self.busy = None;
                match result {
                    Outcome::Book {
                        book,
                        paths,
                        append,
                        initial,
                    } => {
                        if append {
                            let count = book.pages.len();
                            self.editor
                                .as_mut()
                                .context("请先打开文档。")?
                                .append(book)?;
                            self.toast(format!("已追加 {count} 页"))
                        } else {
                            self.open(book, paths.len() > 1);
                            if let Some(initial) = initial {
                                self.worker.install(ctx, initial)
                            }
                        }
                        self.recents.remember(&paths)
                    }
                    Outcome::Images(batch, center) => {
                        let count = batch.len();
                        self.editor
                            .as_mut()
                            .context("请先打开文档。")?
                            .add_images(batch, center)?;
                        self.toast(format!("已插入 {count} 张图片"))
                    }
                    Outcome::Written(kind, path) => {
                        if let Some(editor) = self.editor.as_mut()
                            && kind != Save::Extract
                        {
                            editor.history.saved()
                        }
                        self.recents.remember(std::slice::from_ref(&path));
                        self.toast(format!(
                            "{} · {}",
                            if kind == Save::Project {
                                "已保存工程"
                            } else {
                                "已导出"
                            },
                            files::name(&path)
                        ));
                        if let Some(next) = self.after_save.take() {
                            self.next(ctx, next, false)
                        }
                    }
                    Outcome::Print(pdf, title) => {
                        #[cfg(feature = "qa")]
                        self.qa.print_proof(&pdf)?;
                        #[cfg(target_os = "macos")]
                        self.print_result(platform::print(pdf, &title)?);
                        #[cfg(windows)]
                        self.run(Job::SystemPrint(pdf, title), "正在处理打印任务…");
                    }
                    #[cfg(windows)]
                    Outcome::Printed(submitted) => self.print_result(submitted),
                    Outcome::Sample(_) => unreachable!(),
                }
            }
        }
        Ok(())
    }
    fn print_result(&mut self, submitted: bool) {
        self.toast(if submitted {
            "已提交打印任务"
        } else {
            "已取消打印"
        })
    }
    fn launch_search(&mut self, ctx: &egui::Context) {
        let Some(e) = &mut self.editor else { return };
        let Some(f) = &mut e.find else { return };
        if let Some(due) = f.pending {
            if due > Instant::now() {
                ctx.request_repaint_after(due.saturating_duration_since(Instant::now()));
                return;
            }
            f.pending = None;
            let needle = crate::pdf::fold(f.query.trim());
            if needle.is_empty() {
                self.worker.search(None);
                f.done = true
            } else {
                self.worker.search(Some(Search {
                    id: f.id,
                    book: e.history.now.book.clone(),
                    needle,
                    page: 0,
                    count: 0,
                }))
            }
        }
    }
    fn update_title(&mut self, ctx: &egui::Context) {
        let title = if let Some(e) = &self.editor {
            format!(
                "{}{}  —  InkPage PDF",
                files::display_name(&e.book().name),
                if e.history.dirty() { "  •" } else { "" }
            )
        } else {
            "InkPage PDF".into()
        };
        if self.title != title {
            self.title = title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title))
        }
    }
}
impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.native_events(ctx, raw);
        #[cfg(feature = "qa")]
        self.qa.input(ctx, raw);
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(feature = "qa")]
        qa::start_frame();
        for event in self.worker.begin(&ctx) {
            if let Err(err) = self.complete(&ctx, event) {
                self.error(err)
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing {
            if self.dialog.is_some()
                || self.busy.is_some()
                || self.editor.as_ref().is_some_and(|e| e.history.dirty())
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if self.dialog.is_none() && self.busy.is_none() {
                    self.next(&ctx, Next::Quit, true)
                }
            } else {
                self.closing = true
            }
        }
        let blocked = self.dialog.is_some() || self.busy.is_some();
        if !blocked {
            self.input(&ctx)
        } else {
            self.actions.clear();
            ui.disable()
        }
        if let Some(e) = &mut self.editor {
            panels::editor(ui, e, &mut self.worker, &mut self.actions, !blocked);
        } else {
            panels::home(ui, self);
        }
        if blocked {
            self.actions.clear()
        }
        if let Some(d) = &mut self.dialog {
            dialogs::show(&ctx, d, self.editor.as_ref(), &mut self.actions)
        } else {
            self.overlay(ui)
        }
        for action in std::mem::take(&mut self.actions) {
            if self.closing || self.busy.is_some() {
                break;
            }
            if let Err(e) = self.dispatch(&ctx, action) {
                self.error(e);
                break;
            }
            ctx.request_repaint()
        }
        self.launch_search(&ctx);
        self.update_title(&ctx);
        self.worker.finish();
        #[cfg(feature = "qa")]
        self.qa_frame(&ctx);
    }
}
