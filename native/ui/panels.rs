use super::*;
use Style::*;
use egui::{Align2, CursorIcon, Sense};
fn link(ui: &Ui, r: Area, id: &str) -> egui::Response {
    record(id, r);
    ui.interact(r, ui.scope_id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
fn backdrop(p: &Painter, r: Area) {
    let base = C::from_rgb(221, 237, 233);
    fill(p, r, 16, base);
    for x in 0..(r.width() / 15.) as i32 {
        for y in 0..(r.height() / 15.) as i32 {
            p.circle_filled(
                r.min + vec2(10. + x as f32 * 15., 10. + y as f32 * 15.),
                1.,
                C::from_rgb(179, 209, 199),
            );
        }
    }
}
pub fn home(ui: &mut Ui, app: &mut App) {
    let r = ui.max_rect();
    let p = ui.painter();
    let out = &mut app.actions;
    fill(p, r, 0, C::from_rgb(247, 249, 250));
    if btn("使用说明", Icon::Help).show(
        ui,
        "help",
        area(r.right() - 119., r.top() + 12., 105., 33.),
    ) {
        out.push(Action::Help)
    }
    let mid = r.center().y - 5.;
    let space = (r.width() * 0.114).min(122.);
    let x = r.center().x - (744. + space) / 2.;
    let recent = !app.recents.entries.is_empty();
    let y = mid - if recent { 221. } else { 172. };
    canvas::texture(p, app.icon.id(), area(x - 7., y - 7., 88., 88.), 0.);
    heading(p, x, y + 117., "InkPage PDF", 38., INK);
    left(p, x, y + 160., "直接修改原文，批注和签署 PDF。", 15., SUB);
    for (i, (id, label, ico, key, next)) in [
        ("open", "打开文件", Icon::Open, "O", Action::Open),
        (
            "new",
            "新建空白文档",
            Icon::Blank,
            "N",
            Action::Next(Next::Blank),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let button = area(x, y + 201. + i as f32 * 56., 311., 45.);
        let resp = link(ui, button, id);
        let hot = resp.hovered() || resp.has_focus();
        let main = i == 0;
        let bg = match (main, hot) {
            (true, true) => DEEP,
            (true, false) => GREEN,
            (false, true) => MINT,
            (false, false) => WHITE,
        };
        let fg = if main { WHITE } else { INK };
        fill(p, button, 8, bg);
        if !main {
            outline(p, button, 8, BORDER, 1.)
        }
        icon(p, ico, button.left_center() + vec2(25., 0.), 18., fg);
        heading(p, x + 46., button.center().y, label, 14., fg);
        right(
            p,
            button.right() - 17.,
            button.center().y,
            &shortcut(key),
            12.,
            if main { MINT } else { SUB },
        );
        if resp.clicked() {
            out.push(next)
        }
    }
    if recent {
        let y = y + 349.;
        heading(p, x, y, "最近使用", 13., INK);
        if word("清除记录")
            .small()
            .show(ui, "clear", area(x + 236., y - 13., 75., 26.))
        {
            out.push(Action::Clear)
        }
        let view = area(x - 8., y + 18., 328., 115.);
        scroll(
            ui,
            view,
            "recent-scroll",
            app.recents.entries.len() as f32 * 38.,
            &mut app.recent_scroll,
        );
        let p = &p.with_clip_rect(view);
        for (i, file) in app.recents.entries.iter().enumerate() {
            let row = area(
                view.left(),
                view.top() + 38. * i as f32 - app.recent_scroll,
                317.,
                36.,
            );
            if !row.intersects(view) {
                continue;
            }
            let res = link(ui, row.intersect(view), &format!("recent-{i}"))
                .on_hover_text(file.path.to_string_lossy());
            if res.hovered() {
                fill(p, row, 6, WHITE)
            }
            let project = pictures::ext(&file.path) == "inkpage";
            icon(
                p,
                if project { Icon::Save } else { Icon::File },
                row.left_center() + vec2(16., 0.),
                16.,
                if project { GREEN } else { SUB },
            );
            fit_text(
                p,
                area(row.left() + 34., row.top(), 277., 36.),
                &file.name,
                13.,
                INK,
            );
            if res.clicked() {
                out.push(Action::Next(Next::Load(vec![file.path.clone()])))
            }
        }
    } else {
        center(
            p,
            area(x, y + 313., 311., 30.),
            "或将 PDF、InkPage 工程拖到窗口",
            12.5,
            SUB,
        )
    }
    let card = area(x + 311. + space, mid - 234., 443., 468.);
    let res = link(ui, card, "sample");
    shadow(p, card, 16);
    backdrop(p, card);
    let stage = area(card.left(), card.top(), card.width(), card.height() - 75.);
    let view = &p.with_clip_rect(stage.shrink2(vec2(0., 0.)));
    let rect = box_at(stage.center() + vec2(0., 48.), 270., 382.);
    let angle = if res.hovered() { 0.058 } else { 0.088 };
    let mut vertices = vec![
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    for a in &mut vertices {
        *a = rect.center() + egui::emath::Rot2::from_angle(-0.15) * (*a - rect.center())
            - vec2(23., -6.);
    }
    view.add(egui::Shape::convex_polygon(
        vertices,
        C::from_rgb(248, 250, 249),
        egui::Stroke::new(1., BORDER),
    ));
    canvas::texture(view, app.preview.id(), rect, angle);
    record("sample-rendered", card);
    let strip = area(card.left(), stage.bottom(), card.width(), 75.);
    fill(p, strip, 16, WHITE);
    fill(
        p,
        area(strip.left(), strip.top(), strip.width(), 38.),
        0,
        WHITE,
    );
    heading(
        p,
        strip.left() + 23.,
        strip.top() + 27.,
        "设计服务报价单",
        14.,
        INK,
    );
    left(
        p,
        strip.left() + 23.,
        strip.top() + 51.,
        "内置示例 · 3 页",
        12.,
        SUB,
    );
    right(
        p,
        strip.right() - 48.,
        strip.center().y,
        "打开试试",
        13.,
        GREEN,
    );
    icon(
        p,
        Icon::Next,
        strip.right_center() - vec2(30., 0.),
        17.,
        GREEN,
    );
    outline(p, card, 16, if res.hovered() { GREEN } else { BORDER }, 1.);
    if res.clicked() {
        out.push(Action::Next(Next::Sample))
    }
    let y = r.bottom() - 23.;
    icon(p, Icon::Lock, pos2(r.center().x - 90., y), 14., SUB);
    left(
        p,
        r.center().x - 76.,
        y,
        concat!("文档仅在本机处理  ·  v", env!("CARGO_PKG_VERSION")),
        12.,
        SUB,
    );
}
fn widths(r: Area) -> (f32, f32) {
    if r.width() < 1100. {
        (146., 217.)
    } else {
        (180., 239.)
    }
}
pub fn first_view(ctx: &egui::Context) -> crate::worker::Fit {
    let r = ctx.content_rect();
    let (l, rhs) = widths(r);
    crate::worker::Fit {
        logical: r.size() - vec2(l + rhs + 52., 50. + 51. + 40. + 50.),
        density: ctx.pixels_per_point(),
        max_side: ctx.input(|i| i.max_texture_side).min(8192),
    }
}
pub fn editor(ui: &mut Ui, e: &mut Editor, worker: &mut Worker, out: &mut Actions, enabled: bool) {
    let r = ui.max_rect();
    let (left_width, right_width) = widths(r);
    let top = area(r.left(), r.top(), r.width(), 50.);
    let tools = area(r.left(), top.bottom(), r.width(), 51.);
    header(ui, e, top, tools, out);
    let side_y = tools.bottom();
    let space = r.bottom() - side_y;
    let lhs = if e.left { left_width } else { 0. };
    let rhs = if e.right { right_width } else { 0. };
    let central = area(r.left() + lhs, side_y, r.width() - lhs - rhs, space);
    let h = if e.find.is_some() { 46. } else { 0. };
    let viewport = area(central.left(), side_y + h, central.width(), space - h - 40.);
    canvas::canvas(ui, e, worker, viewport, out, enabled);
    if e.left {
        pages(ui, e, worker, area(r.left(), side_y, lhs, space), out)
    }
    if e.right {
        inspector(ui, e, area(central.right(), side_y, rhs, space), out)
    }
    if e.find.is_some() {
        find_bar(ui, e, area(central.left(), side_y, central.width(), h), out)
    }
    footer(
        ui,
        e,
        area(central.left(), viewport.bottom(), central.width(), 40.),
        out,
    );
}
fn header(ui: &Ui, e: &mut Editor, r: Area, tools: Area, out: &mut Actions) {
    let p = ui.painter();
    let mid = r.center().y;
    let t = mid - 16.;
    let x = r.left() + 14.;
    let locked = e.book().signed();
    fill(p, r, 0, WHITE);
    fill(p, tools, 0, WHITE);
    line(p, r.left_bottom(), r.right_bottom(), BORDER);
    line(p, tools.left_bottom(), tools.right_bottom(), BORDER);
    if btn("", Icon::Home)
        .tip("返回首页")
        .show(ui, "home", area(x, t, 32., 32.))
    {
        out.push(Action::Next(Next::Home))
    }
    if btn("", Icon::Open)
        .tip(&format!("打开文件  {}", shortcut("O")))
        .show(ui, "open", area(x + 35., t, 32., 32.))
    {
        out.push(Action::Open)
    }
    let begin = if MAC {
        x + 80.
    } else {
        if btn("", Icon::Menu)
            .tip("文件菜单")
            .show(ui, "file-menu", area(x + 70., t, 32., 32.))
        {
            out.push(Action::Menu)
        }
        x + 114.
    };
    separator(p, begin, mid - 10., 20.);
    let xr = r.right() - 15.;
    let export = xr - 130.;
    let left_actions = export - 342.;
    let title = &e.book().name;
    let max = (left_actions - begin - 57.).max(80.);
    let width = p
        .layout_no_wrap(title.clone(), egui::FontId::proportional(14.), INK)
        .size()
        .x
        .min(max);
    let title_rect = area(begin + 15., r.top(), width + 1., r.height());
    fit_text(p, title_rect, title, 14., INK);
    if e.history.dirty() {
        p.circle_filled(title_rect.right_center() + vec2(11., 0.), 3.5, AMBER);
    }
    if locked {
        icon(
            p,
            Icon::Lock,
            title_rect.right_center() + vec2(15., 0.),
            15.,
            SUB,
        )
    }
    let x = left_actions;
    for (i, (id, ico, hint, on, active, action)) in [
        (
            "undo",
            Icon::Undo,
            "撤销",
            e.history.can_undo(),
            false,
            Action::Undo,
        ),
        (
            "redo",
            Icon::Redo,
            "重做",
            e.history.can_redo(),
            false,
            Action::Redo,
        ),
        (
            "find",
            Icon::Search,
            "查找文字",
            true,
            e.find.is_some(),
            Action::Find,
        ),
        (
            "help",
            Icon::Help,
            "快捷键与使用说明",
            true,
            false,
            Action::Help,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        if btn("", ico).tip(hint).enabled(on).active(active).show(
            ui,
            id,
            area(
                x + i as f32 * 34. + if i > 1 { 15. } else { 0. },
                t,
                32.,
                32.,
            ),
        ) {
            out.push(action)
        }
    }
    separator(p, x + 74., mid - 10., 20.);
    separator(p, x + 156., mid - 10., 20.);
    if btn("打印", Icon::Print)
        .tip(&format!("直接打印当前内容  {}", shortcut("P")))
        .show(ui, "print", area(x + 163., t, 68., 32.))
    {
        out.push(Action::Print)
    }
    if btn("保存工程", Icon::Save)
        .tip(&format!("保留所有可编辑对象  {}", shortcut("S")))
        .enabled(!locked)
        .show(ui, "project", area(x + 234., t, 98., 32.))
    {
        out.push(Action::Project)
    }
    fill(
        p,
        area(export, t, 130., 32.),
        7,
        if locked { BORDER } else { GREEN },
    );
    if btn("导出 PDF", Icon::Export)
        .style(Primary)
        .enabled(!locked)
        .show(ui, "export", area(export, t, 100., 32.))
    {
        out.push(Action::Export)
    }
    if btn("", Icon::Down)
        .style(Primary)
        .enabled(!e.book().restricted())
        .tip("按页码提取 PDF")
        .show(ui, "export-more", area(export + 100., t, 30., 32.))
    {
        out.push(Action::Extract)
    }
    separator(p, export + 100., t + 5., 22.);
    let t = tools.center().y - 17.;
    if btn("", Icon::SideLeft)
        .active(e.left)
        .tip("页面缩略图")
        .show(ui, "left", area(r.left() + 14., t, 33., 34.))
    {
        e.left = !e.left
    }
    if btn("", Icon::SideRight)
        .active(e.right)
        .tip("属性与图层")
        .show(ui, "right", area(xr - 33., t, 33., 34.))
    {
        e.right = !e.right
    }
    use Tool::*;
    let choices = [
        ("select", Select, "选择  V", 75.),
        ("edit", Edit, "编辑原文  E", 101.),
        ("text", Draw(Kind::Text), "添加文字  T", 101.),
        ("image", Draw(Kind::Image), "插入图片或拖入页面", 75.),
        ("signature", Draw(Kind::Signature), "插入手写签名", 75.),
        ("highlight", Draw(Kind::Highlight), "高亮  H", 75.),
        ("pen", Draw(Kind::Pen), "画笔  P", 75.),
        ("rectangle", Draw(Kind::Rectangle), "矩形  R", 75.),
        ("arrow", Draw(Kind::Arrow), "箭头  A", 75.),
    ];
    let mut x = tools.center().x - (choices.iter().map(|t| t.3).sum::<f32>() + 38.) / 2.;
    for (i, (id, k, tip, width)) in choices.into_iter().enumerate() {
        if matches!(i, 1 | 5) {
            separator(p, x + 8., t + 7., 20.);
            x += 17.
        }
        if btn(k.label(), k.into())
            .active(e.tool == k)
            .enabled(!locked || k == Select)
            .tip(tip)
            .show(ui, id, area(x, t, width - 1., 34.))
        {
            out.push(match k {
                Draw(Kind::Image) => Action::Image,
                Draw(Kind::Signature) => Action::Signature,
                Draw(Kind::Highlight) if e.selection.is_some() => Action::Highlight,
                _ => Action::Tool(k),
            })
        }
        x += width;
    }
}
fn footer(ui: &mut Ui, e: &mut Editor, r: Area, out: &mut Actions) {
    let x = r.left() + 8.;
    let y = r.top() + 6.;
    let mid = r.center().y;
    let p = ui.painter().clone();
    fill(&p, r, 0, WHITE);
    line(&p, r.left_top(), r.right_top(), BORDER);
    let n = e.book().pages.len();
    if btn("", Icon::Left)
        .enabled(e.index() > 0)
        .tip("上一页")
        .show(ui, "prev", area(x, y, 26., 28.))
    {
        out.push(Action::Step(-1))
    }
    let field = field(
        ui,
        area(x + 28., y - 1., 46., 30.),
        "jump",
        &mut e.jump,
        "",
        false,
    );
    if field.lost_focus() {
        let next = e
            .jump
            .trim()
            .parse::<usize>()
            .unwrap_or(e.index() + 1)
            .clamp(1, n);
        e.jump = next.to_string();
        out.push(Action::Goto(next - 1));
    }
    left(&p, x + 80., mid, &format!("/ {n}"), 12., SUB);
    if btn("", Icon::Right)
        .enabled(e.index() + 1 < n)
        .tip("下一页")
        .show(ui, "next", area(x + 122., y, 26., 28.))
    {
        out.push(Action::Step(1))
    }
    let a = r.right() - 183.;
    if btn("", Icon::Minus)
        .tip("缩小")
        .enabled(e.scale > 0.1001)
        .show(ui, "zoom-out", area(a, y, 26., 28.))
    {
        out.push(Action::Zoom(Zoom::Scale(e.scale / 1.2)))
    }
    if word(&format!("{}%", (e.scale * 100.).round() as i32))
        .small()
        .tip("还原为 100%")
        .show(ui, "zoom-value", area(a + 27., y, 48., 28.))
    {
        out.push(Action::Zoom(Zoom::Scale(1.)))
    }
    if btn("", Icon::Add)
        .tip("放大")
        .enabled(e.scale < 4.999)
        .show(ui, "zoom-in", area(a + 75., y, 26., 28.))
    {
        out.push(Action::Zoom(Zoom::Scale(e.scale * 1.2)))
    }
    separator(&p, a + 109., y + 6., 16.);
    if btn("", Icon::Width)
        .active(e.zoom == Zoom::Width)
        .tip("适合宽度")
        .show(ui, "width", area(a + 118., y, 26., 28.))
    {
        out.push(Action::Zoom(Zoom::Width))
    }
    if btn("", Icon::Fit)
        .active(e.zoom == Zoom::Fit)
        .tip("适合页面")
        .show(ui, "fit", area(a + 149., y, 26., 28.))
    {
        out.push(Action::Zoom(Zoom::Fit))
    }
    let middle = area(x + 150., y, a - x - 156., 28.);
    if e.selection.is_some() {
        if btn("复制", Icon::Copy).small().style(Soft).show(
            ui,
            "copy-text",
            box_at(middle.center() - vec2(36., 0.), 66., 28.),
        ) {
            out.push(Action::Copy(false))
        }
        if btn("高亮", Icon::Highlight)
            .small()
            .style(Active)
            .enabled(!e.book().signed())
            .show(
                ui,
                "highlight-text",
                box_at(middle.center() + vec2(36., 0.), 66., 28.),
            )
        {
            out.push(Action::Highlight)
        }
    } else if middle.width() > 205. {
        let tip = if e.book().signed() {
            "只读 · 数字签名文档"
        } else if e.selected.is_some() {
            "拖动调整位置，拖动角标等比缩放"
        } else {
            e.tool.hint()
        };
        if tip.chars().count() as f32 * 11.7 < middle.width() {
            center(&p, middle, tip, 11.6, SUB)
        }
    }
}
fn find_bar(ui: &mut Ui, e: &mut Editor, r: Area, out: &mut Actions) {
    let p = ui.painter().clone();
    let y = r.top() + 7.;
    let x = r.left() + 12.;
    fill(&p, r, 0, WHITE);
    line(&p, r.left_bottom(), r.right_bottom(), BORDER);
    let f = e.find.as_mut().unwrap();
    let resp = field(
        ui,
        area(x, y, r.width() - 230., 32.),
        "find-query",
        &mut f.query,
        "在文档中查找",
        std::mem::take(&mut f.focus),
    );
    if resp.changed() {
        f.changed()
    }
    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        out.push(Action::StepHit(if ui.input(|i| i.modifiers.shift) {
            -1
        } else {
            1
        }));
        resp.request_focus()
    }
    let status = if f.query.trim().is_empty() {
        String::new()
    } else if f.hits.is_empty() {
        if f.done {
            "无结果".into()
        } else {
            "查找中…".into()
        }
    } else {
        format!(
            "{} / {}{}",
            f.at + 1,
            f.hits.len(),
            if !f.done || f.hits.len() == 5000 {
                "+"
            } else {
                ""
            }
        )
    };
    right(&p, r.right() - 126., r.center().y, &status, 12., SUB);
    let a = r.right() - 112.;
    if btn("", Icon::Up)
        .enabled(!f.hits.is_empty())
        .tip("上一处")
        .show(ui, "hit-prev", area(a, y, 30., 31.))
    {
        out.push(Action::StepHit(-1))
    }
    if btn("", Icon::Down)
        .enabled(!f.hits.is_empty())
        .tip("下一处")
        .show(ui, "hit-next", area(a + 34., y, 30., 31.))
    {
        out.push(Action::StepHit(1))
    }
    if btn("", Icon::Close)
        .tip("关闭查找")
        .show(ui, "hit-close", area(a + 72., y, 30., 31.))
    {
        out.push(Action::CloseFind)
    }
}

fn pages(ui: &Ui, e: &mut Editor, worker: &mut Worker, r: Area, out: &mut Actions) {
    let book = e.book().clone();
    let count = book.pages.len();
    let locked = book.restricted();
    let p = ui.painter();
    let y = r.top() + 24.;
    fill(p, r, 0, WHITE);
    line(p, r.right_top(), r.right_bottom(), BORDER);
    heading(p, r.left() + 17., y, "页面", 13., INK);
    chip(p, r.left() + 64., y, count);
    if btn("", Icon::Add).enabled(!locked).tip("插入空白页").show(
        ui,
        "insert-page",
        box_at(pos2(r.right() - 26., y), 30., 30.),
    ) {
        out.push(Action::Organize(Organize::Blank))
    }
    let view = area(r.left(), r.top() + 49., r.width() - 1., r.height() - 108.);
    line(p, view.left_top(), view.right_top(), BORDER);
    line(p, view.left_bottom(), view.right_bottom(), BORDER);
    let width = (r.width() - 51.).min(108.);
    let step = width * 1.41 + 45.;
    if e.scroll_to_page {
        let y = e.index() as f32 * step;
        e.list_offset = e
            .list_offset
            .clamp((y + step + 10. - view.height()).max(0.), y);
        e.scroll_to_page = false
    }
    let mouse = ui.input(|i| i.pointer.interact_pos());
    if e.drag_page.is_some()
        && let Some(pos) = mouse
        && view.contains(pos)
    {
        if pos.y < view.top() + 24. {
            e.list_offset -= 10.;
            ui.ctx().request_repaint()
        }
        if pos.y > view.bottom() - 24. {
            e.list_offset += 10.;
            ui.ctx().request_repaint()
        }
    }
    scroll(
        ui,
        view,
        "page-scroll",
        step * count as f32 + 10.,
        &mut e.list_offset,
    );
    let c = &p.with_clip_rect(view);
    let start = (e.list_offset / step).floor() as usize;
    let end = (start + 2 + (view.height() / step) as usize).min(count);
    for i in start..end {
        let page = &book.pages[i];
        let row = area(
            view.left() + 7.,
            view.top() + step * i as f32 - e.list_offset,
            view.width() - 17.,
            step,
        );
        if !view.intersects(row) {
            continue;
        }
        let res = ui
            .interact(
                row.intersect(view),
                ui.scope_id().with(("page", page.id)),
                if locked {
                    Sense::click()
                } else {
                    Sense::click_and_drag()
                },
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        record(&format!("page-{}", i + 1), row.intersect(view));
        if res.clicked() {
            out.push(Action::Goto(i))
        }
        if res.drag_started() && !locked {
            e.drag_page = Some(i)
        }
        if let Some(from) = e.drag_page
            && from != i
            && mouse.is_some_and(|m| row.contains(m) && view.contains(m))
        {
            let y = if i > from {
                row.bottom() - 1.
            } else {
                row.top() + 2.
            };
            fill(
                c,
                area(row.left() + 5., y, row.width() - 10., 2.5),
                1,
                GREEN,
            );
            if ui.input(|i| i.pointer.primary_released()) {
                out.push(Action::Organize(Organize::Move(from, i)))
            }
        }
        let (w, h) = page.size();
        let ratio = (width / w).min(width * 1.41 / h);
        let bounds = box_at(row.center() - vec2(0., 7.), w * ratio, h * ratio);
        let current = i == e.index();
        fill(
            c,
            bounds.translate(vec2(0., 2.)).expand(2.),
            3,
            C::from_black_alpha(10),
        );
        canvas::thumb(c, worker, &book, page, bounds);
        outline(
            c,
            bounds.expand(1.8),
            3,
            if current || res.hovered() {
                GREEN
            } else {
                BORDER
            },
            if current { 1.8 } else { 1. },
        );
        let num = box_at(
            pos2(row.center().x, bounds.bottom() + 18.),
            if i < 99 { 26. } else { 37. },
            19.,
        );
        if current {
            fill(c, num, 5, MINT)
        }
        center(
            c,
            num,
            &(i + 1).to_string(),
            11.5,
            if current { GREEN } else { SUB },
        );
    }
    if ui.input(|i| !i.pointer.primary_down()) {
        e.drag_page = None
    }
    if btn("追加 PDF", Icon::Append)
        .style(Border)
        .enabled(!locked)
        .show(
            ui,
            "append",
            area(r.left() + 14., r.bottom() - 46., r.width() - 28., 33.),
        )
    {
        out.push(Action::Append)
    }
}

fn inspector(ui: &mut Ui, e: &mut Editor, r: Area, out: &mut Actions) {
    let p = ui.painter().clone();
    let book = e.book().clone();
    let pg = e.page().clone();
    let i = e.index();
    let n = book.pages.len();
    let lock = book.restricted();
    let signed = book.signed();
    let m = e.mark().cloned();
    let kind = m.as_ref().map(|m| m.kind).or_else(|| e.tool.kind());
    let x = r.left() + 16.;
    let width = r.width() - 32.;
    let half = (width - 7.) / 2.;
    let top = r.top() + 24.;
    let mut y = r.top() + 64.;
    fill(&p, r, 0, WHITE);
    line(&p, r.left_top(), r.left_bottom(), BORDER);
    let label = if let Some(k) = kind {
        k.label()
    } else if e.tool == Tool::Edit {
        "编辑原文"
    } else {
        "页面管理"
    };
    heading(&p, x, top, label, 13.5, INK);
    right(&p, x + width, top, &format!("{} / {n}", i + 1), 12., SUB);
    line(
        &p,
        pos2(r.left(), top + 24.),
        pos2(r.right(), top + 24.),
        BORDER,
    );
    if let Some(k) = kind {
        let is_text = k == Kind::Text;
        if is_text && let Some(mark) = &m {
            let row = area(x, y, width, 32.);
            if btn("修改文字", Icon::Edit)
                .style(Border)
                .show(ui, "edit-text", row)
            {
                out.push(Action::Edit(TextDraft::new(mark.clone(), vec![])))
            }
            y += 41.;
        }
        if k != Kind::Image {
            left(&p, x, y + 9., "颜色", 12., SUB);
            let highlight = k == Kind::Highlight;
            let c = m
                .as_ref()
                .map_or(if highlight { e.high } else { e.ink }, |m| m.color);
            if let Some(col) = palette(
                ui,
                area(x, y + 25., width, 24.),
                if highlight { &HIGHLIGHT } else { &PALETTE },
                c,
            ) {
                if let Some(mut changed) = m.clone() {
                    changed.color = col;
                    out.push(Action::Change(changed))
                } else if highlight {
                    e.high = col
                } else {
                    e.ink = col
                }
            }
            y += 62.;
        }
        if matches!(
            k,
            Kind::Arrow | Kind::Signature | Kind::Pen | Kind::Rectangle
        ) {
            left(&p, x, y + 8., "线宽", 12., SUB);
            let weight = m.as_ref().map_or(e.weight, |m| m.weight);
            for (j, w) in [1., 2., 4., 7.].into_iter().enumerate() {
                let b = area(x + width * j as f32 / 4., y + 25., width / 4. - 4., 30.);
                if word("")
                    .style(Soft)
                    .active(weight == w)
                    .show(ui, &format!("weight-{j}"), b)
                {
                    if let Some(mut changed) = m.clone() {
                        changed.weight = w;
                        out.push(Action::Change(changed))
                    } else {
                        e.weight = w
                    }
                }
                p.line_segment(
                    [b.center() - vec2(10., 0.), b.center() + vec2(10., 0.)],
                    egui::Stroke::new(w, if weight == w { GREEN } else { INK }),
                );
            }
            y += 69.;
        }
        if let Some(mark) = &m {
            left(
                &p,
                x,
                y + 15.,
                if is_text { "字号  pt" } else { "宽度  pt" },
                12.,
                SUB,
            );
            let original = if is_text { mark.size } else { mark.rect.width };
            let mut value = original;
            let field = area(x + width - 94., y, 94., 30.);
            record("object-size", field);
            let max = if is_text {
                300.
            } else {
                pg.geom.size(mark.turn).0
            };
            if ui
                .place(
                    field,
                    egui::DragValue::new(&mut value)
                        .range(1.0..=max)
                        .speed(0.25)
                        .max_decimals(1),
                )
                .changed()
            {
                let mut changed = mark.clone();
                changed.resize(pg.geom, value / original);
                out.push(Action::Change(changed))
            }
            y += 43.;
            let pos = pg.marks.iter().position(|m| m.id == mark.id).unwrap_or(0);
            for (j, (id, ico, tip, enabled, action)) in [
                (
                    "layer-up",
                    Icon::LayerUp,
                    "上移一层",
                    pos + 1 < pg.marks.len(),
                    Action::Stack(1),
                ),
                (
                    "layer-down",
                    Icon::LayerDown,
                    "下移一层",
                    pos > 0,
                    Action::Stack(-1),
                ),
                ("duplicate", Icon::Copy, "复制对象", true, Action::Duplicate),
                ("delete", Icon::Trash, "删除对象", true, Action::Delete),
            ]
            .into_iter()
            .enumerate()
            {
                if btn("", ico)
                    .tip(tip)
                    .enabled(enabled)
                    .style(if j == 3 { Danger } else { Soft })
                    .show(
                        ui,
                        id,
                        area(x + j as f32 * (width + 6.) / 4., y, (width - 18.) / 4., 32.),
                    )
                {
                    out.push(action)
                }
            }
            y += 49.;
        } else if is_text {
            left(&p, x, y + 16., "字号  pt", 12., SUB);
            ui.place(
                area(x + width - 90., y, 90., 31.),
                egui::DragValue::new(&mut e.font_size)
                    .range(1.0..=300.)
                    .speed(0.25),
            );
            y += 46.;
        }
    } else if e.tool == Tool::Edit {
        let row = area(x, y, width, 30.);
        if link(ui, row, "combine").clicked() {
            e.combine = !e.combine
        }
        let box_ = box_at(row.left_center() + vec2(9., 0.), 16., 16.);
        fill(&p, box_, 4, if e.combine { GREEN } else { FAINT });
        if e.combine {
            icon(&p, Icon::Check, box_.center(), 14., WHITE)
        } else {
            outline(&p, box_, 4, BORDER, 1.)
        }
        left(&p, x + 27., y + 15., "合并相邻文字", 13., INK);
        y += 44.;
        let label = match e.text_count {
            None if pg.src >= 0 => "正在识别可编辑文字…".into(),
            Some(n) if n > 0 => format!("本页可编辑 {n} 处文字"),
            _ => "未找到可编辑文字".into(),
        };
        heading(&p, x, y + 10., &label, 12.5, GREEN);
        wrap(
            &p,
            area(x, y + 29., width, 99.),
            if e.text_count.is_none_or(|n| n == 0) {
                "扫描件和转曲文字无法直接修改。可使用「添加文字」补充内容。"
            } else {
                "点击页面上带框的文字修改内容。替换时使用内置字体，字距可能变化，请复核排版。"
            },
            12.5,
            SUB,
        );
        y += 124.;
    } else {
        let (w, h) = pg.size();
        let mm = 25.4 / 72.;
        left(
            &p,
            x,
            y + 10.,
            &format!("{:.0} × {:.0} mm", w * mm, h * mm),
            12.,
            SUB,
        );
        right(&p, x + width, y + 10., &format!("{}°", pg.turn), 12., SUB);
        y += 31.;
        for (j, (id, title, ico, on, op)) in [
            (
                "rotate-l",
                "左旋",
                Icon::RotateL,
                !signed,
                Organize::Rotate(-90),
            ),
            (
                "rotate-r",
                "右旋",
                Icon::RotateR,
                !signed,
                Organize::Rotate(90),
            ),
            (
                "move-up",
                "上移",
                Icon::Up,
                !lock && i > 0,
                Organize::Move(i, i.saturating_sub(1)),
            ),
            (
                "move-down",
                "下移",
                Icon::Down,
                !lock && i + 1 < n,
                Organize::Move(i, i + 1),
            ),
            (
                "duplicate-page",
                "复制",
                Icon::Copy,
                !lock,
                Organize::Duplicate,
            ),
            (
                "delete-page",
                "删除",
                Icon::Trash,
                !lock && n > 1,
                Organize::Delete,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if btn(title, ico).style(Soft).enabled(on).show(
                ui,
                id,
                area(
                    x + (j % 2) as f32 * (half + 7.),
                    y + (j / 2) as f32 * 42.,
                    half,
                    35.,
                ),
            ) {
                out.push(Action::Organize(op))
            }
        }
        y += 128.;
        if btn("提取页面", Icon::Extract)
            .style(Border)
            .enabled(!lock)
            .show(ui, "extract", area(x, y, width, 34.))
        {
            out.push(Action::Extract)
        }
        y += 51.;
        if lock {
            wrap(
                &p,
                area(x, y, width, 57.),
                if signed {
                    "数字签名文档仅支持阅读和打印原件。"
                } else {
                    "文档包含交互表单，无法合并、重排或提取页面。"
                },
                12.,
                SUB,
            );
            y += 56.;
        }
    }
    if !pg.removed.is_empty() {
        if btn("恢复本页原文", Icon::Undo).style(Active).small().show(
            ui,
            "restore",
            area(x, y, width, 30.),
        ) {
            out.push(Action::Restore)
        }
        y += 42.;
    }
    line(&p, pos2(r.left(), y), pos2(r.right(), y), BORDER);
    heading(&p, x, y + 24., "本页对象", 13., INK);
    chip(&p, x + 72., y + 24., pg.marks.len());
    y += 47.;
    let view = area(r.left() + 5., y, r.width() - 6., r.bottom() - y - 5.);
    if pg.marks.is_empty() {
        wrap(
            &p,
            area(x, y + 6., width, view.height() - 8.),
            if signed {
                "暂无新增对象"
            } else {
                "新增的文字、图片与批注会显示在这里。"
            },
            12.,
            SUB,
        );
        return;
    }
    scroll(
        ui,
        view,
        "layers-scroll",
        pg.marks.len() as f32 * 36.,
        &mut e.layer_offset,
    );
    let p = &p.with_clip_rect(view);
    for (j, m) in pg.marks.iter().rev().enumerate() {
        let row = area(
            x - 7.,
            y + j as f32 * 36. - e.layer_offset,
            width + 14.,
            32.,
        );
        if row.top() > view.bottom() {
            break;
        }
        if row.bottom() < view.top() {
            continue;
        }
        let res = link(ui, row.intersect(view), &format!("layer-{j}"));
        let picked = e.selected == Some(m.id);
        if res.hovered() || picked {
            fill(p, row, 6, if picked { MINT } else { FAINT })
        }
        icon(
            p,
            m.kind.into(),
            row.left_center() + vec2(17., 0.),
            15.,
            if matches!(m.kind, Kind::Image | Kind::Text) {
                INK
            } else {
                rgb(m.color)
            },
        );
        fit_text(
            p,
            area(row.left() + 34., row.top(), row.width() - 43., row.height()),
            m.label(),
            12.5,
            if picked { GREEN } else { INK },
        );
        if (res.double_clicked() || res.triple_clicked()) && m.kind == Kind::Text {
            out.push(Action::Edit(TextDraft::new(m.clone(), vec![])))
        } else if res.clicked() {
            out.push(Action::Select(if picked { None } else { Some(m.id) }))
        }
    }
}
impl App {
    pub(super) fn overlay(&mut self, ui: &Ui) {
        let r = ui.max_rect();
        let p = ui.painter();
        let ctx = ui.ctx();
        if let Some(busy) = &self.busy {
            if busy.since.elapsed() < Duration::from_millis(130) {
                ctx.request_repaint_after(Duration::from_millis(128));
                return;
            }
            let a = box_at(r.center(), 210., 60.);
            shadow(p, a, 12);
            fill(p, a, 12, WHITE);
            let t = busy.since.elapsed().as_secs_f32() * 6.;
            for i in 0..10 {
                let angle = t + (i as f32) * 0.628;
                p.circle_filled(
                    a.left_center() + vec2(36., 0.) + vec2(angle.cos(), angle.sin()) * 10.,
                    2.,
                    GREEN.gamma_multiply(0.1 * (1 + i) as f32),
                );
            }
            left(p, a.left() + 61., a.center().y, busy.label, 14., INK);
            ctx.request_repaint_after(Duration::from_millis(33));
            return;
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            fill(p, r, 0, C::from_rgba_unmultiplied(222, 247, 241, 170));
            outline(p, r.shrink(9.), 10, GREEN, 2.);
            let a = box_at(r.center(), 380., 60.);
            shadow(p, a, 10);
            fill(p, a, 10, WHITE);
            center(
                p,
                a,
                if self.editor.is_some() {
                    "松开以插入图片或打开文档"
                } else {
                    "松开以打开 PDF 或 InkPage 工程"
                },
                16.,
                GREEN,
            );
            return;
        }
        if let Some(toast) = &self.notice {
            if toast.until < Instant::now() {
                self.notice = None;
                return;
            }
            let width =
                (toast.message.chars().count() as f32 * 13. + 44.).clamp(168., r.width() - 80.);
            let a = box_at(pos2(r.center().x, r.bottom() - 76.), width, 37.);
            fill(p, a, 9, C::from_rgba_unmultiplied(27, 44, 59, 238));
            text(
                p,
                a.center(),
                Align2::CENTER_CENTER,
                &toast.message,
                13.,
                WHITE,
            );
            ctx.request_repaint_after(toast.until.saturating_duration_since(Instant::now()));
        }
    }
}
