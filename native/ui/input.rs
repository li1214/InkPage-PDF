use super::*;
use egui::{Event as E, Key, Modifiers, RawInput};
use platform::NativeEvent;

fn key_events(raw: &mut RawInput, k: Key, shift: bool) {
    let modifiers = Modifiers {
        command: true,
        mac_cmd: MAC,
        ctrl: !MAC,
        shift,
        ..Default::default()
    };
    if raw.events.iter().any(|ev|matches!(ev,E::Key{key,pressed:true,modifiers:m,..} if *key==k&&m.command&&m.shift==shift)){return}
    for pressed in [true, false] {
        raw.events.push(E::Key {
            key: k,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        })
    }
}
impl App {
    pub(super) fn native_events(&mut self, _: &egui::Context, raw: &mut RawInput) {
        for event in platform::events() {
            match event {
                NativeEvent::Files(paths) => self.pending_files.extend(paths),
                NativeEvent::Paste(text) => raw.events.push(E::Paste(text)),
                NativeEvent::Menu(n) => match n {
                    10 => self.actions.push(Action::Extract),
                    14 => raw.events.push(E::Copy),
                    15 => raw.events.push(E::Cut),
                    18 => self.actions.push(Action::Help),
                    23 => self.actions.push(Action::Zoom(Zoom::Width)),
                    _ => {
                        let key = match n {
                            1 | 3 => Key::O,
                            2 => Key::N,
                            4 | 5 => Key::S,
                            6 => Key::P,
                            7 => Key::H,
                            9 => Key::Q,
                            11 | 12 => Key::Z,
                            13 => Key::F,
                            17 => Key::A,
                            20 => Key::Equals,
                            21 => Key::Minus,
                            22 => Key::Num0,
                            _ => continue,
                        };
                        key_events(raw, key, matches!(n, 3 | 5 | 7 | 12))
                    }
                },
            }
        }
    }
    pub(super) fn input(&mut self, ctx: &egui::Context) {
        if !self.pending_files.is_empty() {
            let paths = std::mem::take(&mut self.pending_files);
            self.actions.push(Action::Next(Next::Load(paths)));
            return;
        }
        let files = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_owned())
                .collect::<Vec<_>>()
        });
        if !files.is_empty() {
            #[cfg(not(feature = "qa"))]
            let point = platform::drop_point().or_else(|| ctx.input(|i| i.pointer.latest_pos()));
            #[cfg(feature = "qa")]
            let point = ctx.input(|i| i.pointer.latest_pos());
            self.actions.push(Action::Drop(files, point));
            return;
        }
        let focus = ctx.egui_wants_keyboard_input();
        let editor = self.editor.as_ref();
        ctx.input(|i| {
            for event in &i.events {
                if matches!(event, E::Copy | E::Cut) && !focus {
                    self.actions.push(Action::Copy(matches!(event, E::Cut)));
                    continue;
                }
                if matches!(event, E::Paste(_) | E::PasteImage(_)) && !focus {
                    self.actions.push(Action::Paste);
                    continue;
                }
                let E::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers: m,
                    ..
                } = *event
                else {
                    continue;
                };
                if repeat
                    && !matches!(
                        key,
                        Key::PageUp
                            | Key::PageDown
                            | Key::ArrowDown
                            | Key::ArrowUp
                            | Key::ArrowLeft
                            | Key::ArrowRight
                            | Key::Equals
                            | Key::Plus
                            | Key::Minus
                    )
                {
                    continue;
                }
                let scale = editor.map_or(1., |e| e.scale);
                if m.command && !m.alt {
                    let action = match key {
                        Key::O if m.shift => Action::Append,
                        Key::O => Action::Open,
                        Key::N => Action::Next(Next::Blank),
                        Key::H if m.shift => Action::Next(Next::Home),
                        Key::Q | Key::W => Action::Next(Next::Quit),
                        Key::S if m.shift => Action::Export,
                        Key::S => Action::Project,
                        Key::P if !m.shift => Action::Print,
                        Key::F => Action::Find,
                        Key::Z if !focus && m.shift => Action::Redo,
                        Key::Z if !focus => Action::Undo,
                        Key::Y if !focus => Action::Redo,
                        Key::D if !focus => Action::Duplicate,
                        Key::Equals | Key::Plus => Action::Zoom(Zoom::Scale(scale * 1.2)),
                        Key::Minus => Action::Zoom(Zoom::Scale(scale / 1.2)),
                        Key::Num0 => Action::Zoom(Zoom::Fit),
                        _ => continue,
                    };
                    self.actions.push(action);
                    continue;
                }
                if key == Key::F1 {
                    self.actions.push(Action::Help);
                    continue;
                }
                let Some(e) = editor else { continue };
                if key == Key::Escape {
                    self.actions.push(if e.find.is_some() {
                        Action::CloseFind
                    } else {
                        Action::Reset
                    });
                    continue;
                }
                if focus || m.alt || m.ctrl || m.mac_cmd {
                    continue;
                }
                let d = if m.shift { 10. } else { 1. };
                let picked = e.mark().is_some();
                let action = match key {
                    Key::PageUp => Action::Step(-1),
                    Key::PageDown => Action::Step(1),
                    Key::Home => Action::Goto(0),
                    Key::End => Action::Goto(e.book().pages.len() - 1),
                    Key::ArrowUp if picked => Action::Move(0., -d),
                    Key::ArrowDown if picked => Action::Move(0., d),
                    Key::ArrowLeft if picked => Action::Move(-d, 0.),
                    Key::ArrowRight if picked => Action::Move(d, 0.),
                    Key::ArrowLeft => Action::Step(-1),
                    Key::ArrowRight => Action::Step(1),
                    Key::Delete | Key::Backspace => Action::Delete,
                    Key::Enter if picked => {
                        let Some(m) = e.mark().filter(|m| m.kind == Kind::Text) else {
                            continue;
                        };
                        Action::Edit(TextDraft::new(m.clone(), vec![]))
                    }
                    Key::V => Action::Tool(Tool::Select),
                    Key::E => Action::Tool(Tool::Edit),
                    Key::T => Action::Tool(Tool::Draw(Kind::Text)),
                    Key::P => Action::Tool(Tool::Draw(Kind::Pen)),
                    Key::H if e.selection.is_some() => Action::Highlight,
                    Key::H => Action::Tool(Tool::Draw(Kind::Highlight)),
                    Key::R => Action::Tool(Tool::Draw(Kind::Rectangle)),
                    Key::A => Action::Tool(Tool::Draw(Kind::Arrow)),
                    _ => continue,
                };
                self.actions.push(action);
            }
        })
    }
}
