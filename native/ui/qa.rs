//! This module is compiled only into the QA executable. Actions enter through
//! egui's real platform input hook. There is no command interpreter in releases.
use super::*;
use egui::{Event as E, Key, Modifiers, PointerButton, RawInput};
use serde_json::{Value as V, json};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    fs,
    path::{Component, Path},
    sync::OnceLock,
};

static START: OnceLock<Instant> = OnceLock::new();
pub fn start_test_clock() {
    let _ = START.set(Instant::now());
}
thread_local! {static BOXES:RefCell<HashMap<String,Area>>=RefCell::new(HashMap::new());}
pub fn start_frame() {
    BOXES.with_borrow_mut(|map| map.clear());
}
pub fn record(id: &str, r: Area) {
    BOXES.with_borrow_mut(|map| {
        map.insert(id.into(), r);
    });
}
fn fetch(name: &str) -> Option<Area> {
    BOXES.with_borrow(|map| map.get(name).copied())
}

#[derive(Debug)]
struct TestFile(PathBuf);
impl egui::DroppedFile for TestFile {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> std::result::Result<Vec<u8>, String> {
        fs::read(&self.0).map_err(|e| e.to_string())
    }
}
#[derive(Default)]
struct Input {
    events: Vec<E>,
    files: Vec<PathBuf>,
    mods: Modifiers,
    double_click: bool,
}
fn num(v: &V) -> f32 {
    v.as_f64().unwrap() as f32
}
fn txt(v: &V) -> &str {
    v.as_str().unwrap()
}
fn resolve(base: &Path, name: &str) -> PathBuf {
    assert!(
        Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
    );
    base.join(name)
}
fn locate(v: &V, g: Option<FrameMap>) -> Option<Pos2> {
    if let Some(name) = v.as_str() {
        return fetch(name).map(|r| r.center());
    }
    let vals = v.as_array()?;
    let origin = txt(&vals[0]);
    let x = num(&vals[1]);
    let y = num(&vals[2]);
    if origin == "pdf" {
        return g.map(|g| g.map(pt(x, y)));
    }
    if origin == "window" {
        return Some(pos2(x, y));
    }
    let r = fetch(origin)?;
    Some(r.min + vec2(x, y) * r.size())
}
fn mouse(pt: Pos2, down: Option<bool>) -> Input {
    let mut events = vec![E::PointerMoved(pt)];
    if let Some(pressed) = down {
        events.push(E::PointerButton {
            pos: pt,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        })
    }
    Input {
        events,
        ..Default::default()
    }
}
fn key(code: &str) -> Input {
    let command = code.contains("Mod+");
    let shift = code.contains("Shift+");
    let key = Key::from_name(code.split('+').next_back().unwrap())
        .unwrap_or_else(|| panic!("Unknown key: {code}"));
    let mods = Modifiers {
        command,
        shift,
        mac_cmd: MAC && command,
        ctrl: !MAC && command,
        ..Default::default()
    };
    let events = [true, false]
        .into_iter()
        .map(|pressed| E::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers: mods,
        })
        .collect();
    Input {
        events,
        mods,
        ..Default::default()
    }
}
fn screenshot(ctx: &egui::Context, path: PathBuf) {
    ctx.request_screenshot(move |image| {
        let bytes = image
            .pixels()
            .iter()
            .flat_map(|p| p.to_array())
            .collect::<Vec<_>>();
        let [w, h] = image.resolution();
        image::save_buffer(path, &bytes, w as u32, h as u32, image::ColorType::Rgba8).unwrap()
    })
}
pub struct Plan {
    stamp: Option<Instant>,
    last_input_time: Option<f64>,
    ready_logged: bool,
    finished: bool,
    root: PathBuf,
    script: Vec<V>,
    step: usize,
    inputs: VecDeque<Input>,
    idle: usize,
    pick: Option<Vec<PathBuf>>,
    save: Option<String>,
    tick: Instant,
    clock: Instant,
    log: Vec<V>,
    failed: bool,
    first: bool,
    frame: usize,
}
impl Plan {
    pub fn start(_ctx: &egui::Context) -> Result<(PathBuf, Self)> {
        let root = PathBuf::from(
            std::env::var_os("INKPAGE_QA_DIR").context("Set INKPAGE_QA_DIR for a test build")?,
        )
        .canonicalize()?;
        let script: Vec<V> = serde_json::from_slice(&fs::read(root.join("plan.json"))?)?;
        let start = *START.get().unwrap_or(&Instant::now());
        Ok((
            root.join("profile"),
            Self {
                stamp: None,
                last_input_time: None,
                ready_logged: false,
                finished: false,
                root,
                script,
                step: 0,
                inputs: VecDeque::new(),
                idle: 1,
                pick: None,
                save: None,
                tick: start,
                clock: start,
                log: vec![],
                failed: false,
                first: true,
                frame: 0,
            },
        ))
    }
    pub fn input(&mut self, _ctx: &egui::Context, raw: &mut RawInput) {
        let input = self.inputs.pop_front().unwrap_or_default();
        // Keep real events, coordinates and hit testing. During double-click
        // playback, timestamp the two presses independently of GPU latency.
        // Wall-clock time is still used for all benchmark and timeout metrics.
        if input.double_click
            && let (Some(t), Some(previous)) = (raw.time, self.last_input_time)
        {
            raw.time = Some(t.min(previous + 0.035));
        }
        self.last_input_time = raw.time;
        if input.events.iter().any(|ev| {
            matches!(
                ev,
                E::Key { pressed: true, .. } | E::PointerButton { pressed: false, .. }
            )
        }) || !input.files.is_empty()
        {
            self.stamp = Some(Instant::now())
        }
        raw.focused = true;
        raw.events.retain(|ev| {
            !matches!(
                ev,
                E::PointerButton { .. } | E::PointerMoved(_) | E::PointerGone | E::WindowFocused(_)
            )
        });
        raw.events.push(E::ModifiersChanged(input.mods));
        raw.events.extend(input.events);
        raw.dropped_files
            .retain(|item| item.path().starts_with(&self.root));
        raw.dropped_files.extend(
            input
                .files
                .into_iter()
                .map(|path| Arc::new(TestFile(path)) as egui::DroppedFileHandle),
        );
    }
    pub fn save_path(&mut self, default: &str) -> Option<PathBuf> {
        let file = self.save.take().unwrap_or(default.into());
        (!file.is_empty()).then(|| resolve(&self.root, &file))
    }
    pub fn pick(&mut self) -> Option<Vec<PathBuf>> {
        self.pick.take()
    }
    pub fn print_proof(&mut self, pdf: &[u8]) -> Result<()> {
        fs::write(self.root.join("print.pdf"), pdf)?;
        Ok(())
    }
    fn paths(&self, v: &V) -> Vec<PathBuf> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|n| resolve(&self.root, txt(n)))
            .collect()
    }
    fn log(&mut self, name: &str) {
        let ms = self.clock.elapsed().as_secs_f64() * 1000.;
        let total = START.get().unwrap().elapsed().as_secs_f64() * 1000.;
        self.log
            .push(json!({"name":name,"ms":ms,"since_main":total,"frame":self.frame}));
        self.clock = Instant::now()
    }
    fn status(&self, e: Option<&Editor>, d: Option<&Dialog>, busy: bool) -> V {
        let mut status = json!({
         "busy":busy,"editor":e.is_some(),"dialog":d.is_some(),"ready":fetch("rendered").is_some(),
         "text_ready":fetch("text-ready").is_some(),"sample_ready":fetch("sample-rendered").is_some(),
         "error":if let Some(Dialog::Error(msg))=d{msg.clone()}else{String::new()},
         "draft":if let Some(Dialog::Text(t))=d{t.mark.text.clone()}else{String::new()},
         "signature":if let Some(Dialog::Sign(t))=d{t.paths.len()}else{0},
        });
        if let Some(e) = e {
            let p = e.page();
            for (k,v) in json!({"index":e.index()+1,"pages":e.book().pages.len(),"marks":p.marks.len(),"dirty":e.history.dirty(),
    "name":e.book().name,"original":p.index+1,"turn":p.turn,"selection":e.selection.as_ref().map(|v|v.text.as_str()),
    "picked":e.mark().map(|m|m.label()),"removed":p.removed.len(),"tool":e.tool.label(),"scale":e.scale,"zoom_percent":(e.scale*100.).round() as i32,
    "find":e.find.as_ref().map(|f|&f.query),"hits":e.find.as_ref().map(|f|f.hits.len()),"done":e.find.as_ref().is_some_and(|f|f.done),
    "signed":e.book().signed(),"restricted":e.book().restricted(),"undo":e.history.can_undo(),"redo":e.history.can_redo(),
    "last":p.marks.last().map(|m|m.rect),"selected":e.selected.is_some(),
   }).as_object().unwrap(){status[k]=v.clone()}
        }
        status
    }
    fn run(
        &mut self,
        ctx: &egui::Context,
        e: Option<&Editor>,
        d: Option<&Dialog>,
        busy: bool,
        notice: Option<&Toast>,
    ) -> bool {
        if self.finished {
            return true;
        }
        self.frame += 1;
        ctx.request_repaint();
        if self.first {
            self.log("ui_ready");
            self.first = false
        }
        if !self.ready_logged && fetch("sample-rendered").is_some() {
            self.log("home");
            self.ready_logged = true;
        }
        if !self.inputs.is_empty() {
            return false;
        }
        if self.idle > 0 {
            self.idle -= 1;
            return false;
        }
        if self.failed {
            std::process::exit(2)
        }
        let Some(task) = self.script.get(self.step).cloned() else {
            fs::write(
                self.root.join("pass.json"),
                serde_json::to_vec_pretty(&self.log).unwrap(),
            )
            .unwrap();
            self.finished = true;
            eprintln!("INKPAGE_QA_PASS {} steps, {} frames", self.step, self.frame);
            return true;
        };
        let g = e.and_then(|e| e.geo);
        if self.tick.elapsed() > Duration::from_secs(if cfg!(windows) { 45 } else { 15 }) {
            let message = json!({"step":self.step,"task":task,"status":self.status(e,d,busy),"notice":notice.map(|t|&t.message),
    "widgets":BOXES.with_borrow(|m|m.keys().cloned().collect::<Vec<_>>())});
            fs::write(
                self.root.join("fail.json"),
                serde_json::to_vec_pretty(&message).unwrap(),
            )
            .unwrap();
            eprintln!("QA_FAILED {message}");
            screenshot(ctx, self.root.join("failure.png"));
            self.failed = true;
            self.idle = 6;
            return false;
        }
        let a = task.as_array().expect("array");
        match txt(&a[0]) {
            "expect" => {
                let status = self.status(e, d, busy);
                if !a[1]
                    .as_object()
                    .unwrap()
                    .iter()
                    .all(|(k, v)| status[k] == *v)
                {
                    return false;
                }
            }
            "has" => {
                if fetch(txt(&a[1])).is_none() {
                    return false;
                }
            }
            "notice" => {
                if notice.is_none_or(|t| !t.message.contains(txt(&a[1]))) {
                    return false;
                }
            }
            "wait" => self.idle = a[1].as_u64().unwrap() as usize,
            "delay" => {
                if self.tick.elapsed() < Duration::from_millis(a[1].as_u64().unwrap()) {
                    return false;
                }
            }
            "timed" => {
                if busy {
                    return false;
                }
                let name = txt(&a[1]);
                if name == "export" {
                    if notice.is_none_or(|n| !n.message.starts_with("已导出")) {
                        return false;
                    }
                } else if fetch("rendered").is_none()
                    || e.is_none_or(|e| e.index() + 1 != a[2].as_u64().unwrap() as usize)
                {
                    return false;
                }
                self.clock = self.stamp.take().unwrap();
                self.log(name);
            }
            "series" => {
                for k in a[1].as_array().unwrap() {
                    self.inputs.push_back(key(txt(k)))
                }
            }
            "menu" => {
                #[cfg(target_os = "macos")]
                {
                    platform::test_menu(a[1].as_i64().unwrap() as i32)
                }
                self.idle = 2;
            }
            "shot" => {
                screenshot(ctx, resolve(&self.root, txt(&a[1])));
                self.idle = 4
            }
            "pick" => self.pick = Some(self.paths(&a[1])),
            "save" => self.save = Some(txt(&a[1]).into()),
            #[cfg(target_os = "macos")]
            "file-url" => {
                let Some(p) = locate(&a[2], g) else {
                    return false;
                };
                self.inputs.push_back(mouse(p, None));
                assert!(
                    platform::test_drop(&resolve(&self.root, txt(&a[1]))),
                    "AppKit rejected a file URL"
                );
                self.idle = 2;
            }
            "drop" => {
                let Some(p) = locate(&a[2], g) else {
                    return false;
                };
                let mut entry = mouse(p, None);
                entry.files = self.paths(&a[1]);
                self.inputs.push_back(entry);
                self.idle = 0;
            }
            "click" => {
                let Some(p) = locate(&a[1], g) else {
                    return false;
                };
                let count = a.get(2).and_then(|v| v.as_u64()).unwrap_or(1);
                self.inputs.push_back(mouse(p, None));
                for _ in 0..count {
                    for down in [true, false] {
                        let mut event = mouse(p, Some(down));
                        event.double_click = count > 1;
                        self.inputs.push_back(event);
                    }
                }
                self.idle = 2;
            }
            "drag" => {
                let Some(line) = a[1]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| locate(v, g))
                    .collect::<Option<Vec<_>>>()
                else {
                    return false;
                };
                self.inputs.push_back(mouse(line[0], None));
                self.inputs.push_back(mouse(line[0], Some(true)));
                for w in line.windows(2) {
                    for n in 1..=6 {
                        self.inputs
                            .push_back(mouse(w[0].lerp(w[1], n as f32 / 6.), None))
                    }
                }
                self.inputs
                    .push_back(mouse(*line.last().unwrap(), Some(false)));
                self.idle = 2;
            }
            "move" => {
                let Some(pt) = locate(&a[1], g) else {
                    return false;
                };
                self.inputs.push_back(mouse(pt, None));
            }
            "key" => {
                self.inputs.push_back(key(txt(&a[1])));
                self.idle = 1
            }
            "replace" => {
                self.inputs.push_back(key("Mod+A"));
                self.inputs.push_back(Input {
                    events: vec![E::Text(txt(&a[1]).into())],
                    ..Default::default()
                });
                self.idle = 2;
            }
            "size" => {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(
                    num(&a[1]),
                    num(&a[2]),
                )));
                self.idle = 8
            }
            "measure" => self.log(txt(&a[1])),
            "timer" => self.clock = Instant::now(),
            "state" => {
                let status = self.status(e, d, busy);
                fs::write(
                    resolve(&self.root, txt(&a[1])),
                    serde_json::to_vec_pretty(&status).unwrap(),
                )
                .unwrap();
            }
            _ => panic!("unknown action {task}"),
        }
        self.step += 1;
        self.tick = Instant::now();
        false
    }
}
impl App {
    pub(super) fn qa_frame(&mut self, ctx: &egui::Context) {
        if self.qa.run(
            ctx,
            self.editor.as_ref(),
            self.dialog.as_ref(),
            self.busy.is_some(),
            self.notice.as_ref(),
        ) {
            self.closing = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close)
        }
    }
}
