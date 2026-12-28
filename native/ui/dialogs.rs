use super::*;
use Style::*;
use egui::{FontId, Key};
pub fn show(ctx: &egui::Context, d: &mut Dialog, editor: Option<&Editor>, out: &mut Actions) {
    let (title, w, h, id) = match d {
        Dialog::Text(t) => (
            if !t.indexes.is_empty() {
                "编辑原文"
            } else if editor.is_some_and(|e| e.page().marks.iter().any(|m| m.id == t.mark.id)) {
                "修改文字"
            } else {
                "添加文字"
            },
            490.,
            332.,
            "dialog-text",
        ),
        Dialog::Sign(_) => ("手写签名", 532., 326., "dialog-sign"),
        Dialog::Help => ("快捷键与使用说明", 630., 474., "dialog-help"),
        Dialog::Extract { .. } => ("提取页面", 434., 208., "dialog-extract"),
        Dialog::Error(_) => ("无法完成操作", 440., 214., "dialog-error"),
        Dialog::Discard(_) => ("保留当前修改？", 460., 180., "dialog-guard"),
        Dialog::Menu => ("文件", 340., 336., "dialog-menu"),
    };
    let frame = egui::Frame::new()
        .inner_margin(0)
        .corner_radius(14)
        .fill(WHITE)
        .stroke(egui::Stroke::new(1., BORDER));
    egui::Modal::new(egui::Id::unique(id))
        .area(egui::Modal::default_area(egui::Id::unique(id)).fade_in(false))
        .frame(frame)
        .backdrop_color(C::from_rgba_unmultiplied(19, 32, 46, 105))
        .show(ctx, |ui| {
            let (_, r) = ui.allocate_space(vec2(w, h));
            record(id, r);
            let p = ui.painter().clone();
            heading(&p, r.left() + 23., r.top() + 30., title, 17., INK);
            if btn("", Icon::Close).tip("关闭").show(
                ui,
                "cancel-x",
                area(r.right() - 49., r.top() + 14., 31., 31.),
            ) {
                out.push(Action::Dismiss);
                return;
            }
            line(
                &p,
                r.min + vec2(0., 58.),
                r.right_top() + vec2(0., 58.),
                BORDER,
            );
            let x = r.left() + 23.;
            let y = r.top() + 75.;
            let bottom = r.bottom() - 56.;
            match d {
                Dialog::Text(draft) => edit_text(ui, draft, r, editor.unwrap(), out),
                Dialog::Sign(sign) => signature(ui, sign, r, editor.unwrap(), out),
                Dialog::Help => help(ui, r, out),
                Dialog::Error(msg) => {
                    wrap(&p, area(x, y, w - 46., 87.), msg, 14., INK);
                    if word("知道了").style(Primary).show(
                        ui,
                        "error-ok",
                        area(r.right() - 115., bottom, 92., 35.),
                    ) || ctx.input(|i| i.key_pressed(Key::Enter))
                    {
                        out.push(Action::Dismiss)
                    }
                }
                Dialog::Discard(next) => {
                    left(
                        &p,
                        x,
                        y + 12.,
                        "还有未保存的修改。离开前可以另存为可编辑工程。",
                        14.,
                        INK,
                    );
                    if word("放弃修改")
                        .style(Danger)
                        .show(ui, "discard", area(x, bottom, 91., 35.))
                    {
                        out.push(Action::Proceed(std::mem::replace(next, Next::Home)))
                    }
                    if word("取消").style(Border).show(
                        ui,
                        "cancel",
                        area(r.right() - 216., bottom, 82., 35.),
                    ) {
                        out.push(Action::Dismiss)
                    }
                    if word("保存工程").style(Primary).show(
                        ui,
                        "save-first",
                        area(r.right() - 124., bottom, 101., 35.),
                    ) {
                        out.push(Action::SaveFirst(std::mem::replace(next, Next::Home)))
                    }
                }
                Dialog::Extract {
                    value,
                    error,
                    focus,
                } => {
                    let count = editor.unwrap().book().pages.len();
                    let resp = field(
                        ui,
                        area(x, y, w - 46., 36.),
                        "range",
                        value,
                        "例：1, 3-5",
                        std::mem::take(focus),
                    );
                    if resp.changed() {
                        error.clear()
                    }
                    if error.is_empty() {
                        left(
                            &p,
                            x,
                            y + 49.,
                            &format!("共 {count} 页，支持单页或连续范围，例如 1, 3-5"),
                            12.,
                            SUB,
                        )
                    } else {
                        left(&p, x, y + 49., error, 12., RED)
                    }
                    if word("取消").style(Border).show(
                        ui,
                        "cancel",
                        area(r.right() - 220., bottom, 81., 35.),
                    ) {
                        out.push(Action::Dismiss)
                    }
                    if word("导出所选页").style(Primary).show(
                        ui,
                        "extract-ok",
                        area(r.right() - 129., bottom, 106., 35.),
                    ) || ctx.input(|i| i.key_pressed(Key::Enter))
                    {
                        match range(value, count) {
                            Ok(idx) => out.push(Action::SavePages(idx)),
                            Err(e) => *error = e.to_string(),
                        }
                    }
                }
                Dialog::Menu => {
                    for (i, (ico, s, key, cmd)) in [
                        (Icon::Open, "打开文件", "Ctrl+O", Action::Open),
                        (
                            Icon::Blank,
                            "新建空白文档",
                            "Ctrl+N",
                            Action::Next(Next::Blank),
                        ),
                        (Icon::Append, "追加 PDF", "Ctrl+Shift+O", Action::Append),
                        (Icon::Save, "保存工程", "Ctrl+S", Action::Project),
                        (Icon::Export, "导出 PDF", "Ctrl+Shift+S", Action::Export),
                        (Icon::Print, "打印…", "Ctrl+P", Action::Print),
                        (
                            Icon::Home,
                            "返回首页",
                            "Ctrl+Shift+H",
                            Action::Next(Next::Home),
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let row = area(x - 7., y - 6. + i as f32 * 36., w - 32., 34.);
                        let res = ui.interact(row, ui.scope_id().with(i), egui::Sense::click());
                        if res.hovered() {
                            fill(&p, row, 6, FAINT)
                        }
                        icon(&p, ico, row.left_center() + vec2(17., 0.), 17., INK);
                        left(&p, x + 28., row.center().y, s, 13.5, INK);
                        right(&p, r.right() - 24., row.center().y, key, 12., SUB);
                        if res.clicked() {
                            out.push(Action::Dismiss);
                            out.push(cmd)
                        }
                    }
                }
            }
        });
    if ctx.input(|i| i.key_pressed(Key::Escape)) && out.is_empty() {
        out.push(Action::Dismiss)
    }
}
fn edit_text(ui: &mut Ui, t: &mut TextDraft, r: Area, e: &Editor, out: &mut Actions) {
    let p = ui.painter().clone();
    let x = r.left() + 23.;
    let y = r.top() + 76.;
    let w = r.width() - 46.;
    let b = r.bottom() - 56.;
    let field = area(x, y, w, 95.);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("draft", t.mark.id))
            .max_rect(field.shrink(6.)),
    );
    child.set_clip_rect(field.shrink(3.));
    let response = egui::ScrollArea::vertical()
        .max_height(83.)
        .show(&mut child, |ui| {
            egui::TextEdit::multiline(&mut t.mark.text)
                .char_limit(32000)
                .hint_text("输入文字，可分行")
                .font(FontId::proportional(16.))
                .frame(egui::Frame::NONE)
                .desired_rows(3)
                .desired_width(w - 14.)
                .min_size(vec2(w - 19., 79.))
                .show(ui)
                .response
        })
        .inner;
    record("text-input", field);
    if t.focus {
        response.request_focus();
        t.focus = false
    }
    outline(
        &p,
        field,
        7,
        if response.has_focus() { GREEN } else { BORDER },
        1.3,
    );
    let y = y + 109.;
    left(&p, x, y + 16., "字号", 13., SUB);
    if ui
        .place(
            area(x + 35., y, 68., 32.),
            egui::DragValue::new(&mut t.mark.size)
                .range(1.0..=300.)
                .speed(0.2)
                .max_decimals(2),
        )
        .changed()
    {
        t.error.clear()
    }
    if word("加粗")
        .style(Soft)
        .active(t.mark.bold)
        .show(ui, "bold", area(x + 113., y, 58., 32.))
    {
        t.mark.bold = !t.mark.bold
    }
    separator(&p, x + 190., y + 5., 22.);
    if let Some(color) = palette(
        ui,
        area(x + 211., y + 4., w - 213., 24.),
        &PALETTE,
        t.mark.color,
    ) {
        t.mark.color = color
    }
    let original = !t.indexes.is_empty();
    let note = if original {
        "替换文字使用内置字体，请核对行宽。此操作不适用于脱敏。"
    } else if MAC {
        "按 ⌘ Enter 应用，按 Esc 取消。"
    } else {
        "按 Ctrl + Enter 应用，按 Esc 取消。"
    };
    if t.error.is_empty() {
        left(&p, x, y + 59., note, 12., SUB)
    } else {
        fit_text(&p, area(x, y + 40., w, 36.), &t.error, 12., RED)
    }
    if original
        && btn("删除原文", Icon::Trash).style(Danger).show(
            ui,
            "remove-original",
            area(x, b, 104., 35.),
        )
    {
        out.push(Action::Apply(t.mark.clone(), t.indexes.clone(), true))
    }
    if word("取消")
        .style(Border)
        .show(ui, "cancel", area(r.right() - 204., b, 80., 35.))
    {
        out.push(Action::Dismiss)
    }
    let submit=ui.input(|i|i.events.iter().any(|ev|matches!(ev,egui::Event::Key{key:Key::Enter,pressed:true,modifiers,..} if modifiers.command)));
    if word("应用")
        .style(Primary)
        .show(ui, "apply", area(r.right() - 114., b, 91., 35.))
        || submit
    {
        match t.normalize() {
            Ok(()) => {
                if !original {
                    t.mark.constrain(e.page().geom)
                }
                out.push(Action::Apply(t.mark.clone(), t.indexes.clone(), false))
            }
            Err(err) => t.error = err.to_string(),
        }
    }
}
fn signature(ui: &mut Ui, s: &mut Signature, r: Area, e: &Editor, out: &mut Actions) {
    let p = ui.painter();
    let x = r.left() + 23.;
    let y = r.top() + 74.;
    let b = r.bottom() - 56.;
    let pad = area(x, y, r.width() - 46., 144.);
    fill(p, pad, 8, C::from_rgb(250, 252, 253));
    outline(p, pad, 8, BORDER, 1.);
    for n in 0..43 {
        let pos = pos2(x + 10. + n as f32 * 11., y + 110.);
        line(p, pos, pos + vec2(5., 0.), BORDER)
    }
    record("signature-pad", pad);
    let res = ui
        .interact(
            pad,
            ui.scope_id().with("pad"),
            egui::Sense::click_and_drag(),
        )
        .on_hover_cursor(egui::CursorIcon::Crosshair);
    if res.hovered() && ui.input(|i| i.pointer.primary_pressed()) {
        s.drawing = true;
        s.paths.push(vec![])
    }
    if s.drawing
        && let Some(line) = s.paths.last_mut()
        && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
    {
        let v = pad.shrink(2.).clamp(pos) - pad.min;
        let point = pt(v.x, v.y);
        if line.last().is_none_or(|p| p.dist(point) > 0.7) {
            line.push(point)
        }
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        s.drawing = false
    }
    if s.paths.is_empty() {
        center(p, pad, "在这里手写签名", 15., MUTED)
    }
    for line in &s.paths {
        canvas::path(
            p,
            line.iter().map(|v| pad.min + vec2(v.x, v.y)).collect(),
            s.weight,
            rgb(s.color),
        )
    }
    if let Some(color) = palette(ui, area(x, y + 155., 188., 24.), &PALETTE, s.color) {
        s.color = color
    }
    if btn("撤销", Icon::Undo)
        .enabled(!s.paths.is_empty())
        .small()
        .show(ui, "sig-undo", area(r.right() - 170., y + 151., 70., 32.))
    {
        s.paths.pop();
    }
    if btn("清空", Icon::Trash)
        .enabled(!s.paths.is_empty())
        .small()
        .show(ui, "sig-clear", area(r.right() - 94., y + 151., 70., 32.))
    {
        s.paths.clear()
    }
    left(p, x, b + 18., "插入后可移动和缩放", 12., SUB);
    if word("取消")
        .style(Border)
        .show(ui, "cancel", area(r.right() - 224., b, 87., 35.))
    {
        out.push(Action::Dismiss)
    }
    if word("插入签名")
        .style(Primary)
        .enabled(!s.paths.is_empty())
        .show(ui, "sign-ok", area(r.right() - 126., b, 103., 35.))
    {
        let pg = e.page();
        let (w, h) = pg.size();
        if let Some(mut m) = Mark::ink(Kind::Signature, pg.turn, s.color, s.weight, s.paths.clone())
        {
            m.rect.x = 0.;
            m.rect.y = 0.;
            m.resize(
                pg.geom,
                (w * 0.28 / m.rect.width).min(h * 0.16 / m.rect.height),
            );
            m.center_at(pg.geom, pt(w / 2., h / 2.));
            out.push(Action::Add(vec![m], false))
        }
    }
}
fn help(ui: &Ui, r: Area, out: &mut Actions) {
    let p = ui.painter();
    let x = r.left() + 23.;
    let y = r.top() + 83.;
    for (i, (label, key)) in [
        ("打开文件", shortcut("O")),
        ("新建 A4 文档", shortcut("N")),
        ("保存工程", shortcut("S")),
        ("导出 PDF", shortcut(if MAC { "⇧S" } else { "Shift+S" })),
        ("直接打印", shortcut("P")),
        ("查找文字", shortcut("F")),
        ("撤销", shortcut("Z")),
        ("重做", if MAC { shortcut("⇧Z") } else { shortcut("Y") }),
        ("选择、改字、加字", "V / E / T".into()),
        ("高亮、画笔、矩形、箭头", "H / P / R / A".into()),
        ("翻页", "PgUp / PgDn".into()),
        ("移动对象", "方向键，Shift 加速".into()),
        ("复制对象", shortcut("D")),
        ("缩放、适合页面", shortcut("+ / − / 0")),
    ]
    .into_iter()
    .enumerate()
    {
        let x = x + 302. * (i % 2) as f32;
        let y = y + 30. * (i / 2) as f32;
        left(p, x, y, label, 13., INK);
        right(p, x + 281., y, &key, 12., SUB)
    }
    let note = area(x, y + 210., r.width() - 46., 103.);
    fill(p, note, 8, FAINT);
    for (i, s) in [
        "拖入图片即可插入，拖动角标缩放。按住空格拖动画布，双击新增文字可修改。",
        "工程保留原件和可编辑对象。导出 PDF 会把修改写入页面，不能用于机密脱敏。",
        "扫描页和转曲文字无法直接改字。打印会包含已应用的修改，不会自动保存工程。",
    ]
    .into_iter()
    .enumerate()
    {
        left(p, x + 14., note.top() + 23. + 28. * i as f32, s, 12.5, SUB)
    }
    if word("知道了").style(Primary).show(
        ui,
        "help-ok",
        area(r.right() - 118., r.bottom() - 57., 95., 35.),
    ) {
        out.push(Action::Dismiss)
    }
}
