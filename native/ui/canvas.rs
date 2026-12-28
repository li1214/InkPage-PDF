//! The PDF backing store never includes in-progress edits. Vector overlays
//! share exactly the same crop-relative transform as the file writer.
use super::*;
use crate::pdf;
use egui::{
    CursorIcon, FontId, Shape, Stroke,
    emath::{Rot2, TSTransform},
    epaint::{Mesh, TextShape},
};

pub fn texture(p: &Painter, id: egui::TextureId, r: Area, angle: f32) {
    let mut mesh = Mesh::with_texture(id);
    mesh.add_rect_with_uv(r, area(0., 0., 1., 1.), WHITE);
    if angle != 0. {
        let rot = Rot2::from_angle(angle);
        let c = r.center();
        for v in &mut mesh.vertices {
            v.pos = c + rot * (v.pos - c)
        }
    }
    p.add(Shape::mesh(mesh));
}
fn radius(p: &Painter, pos: Pos2, color: C, r: f32) {
    p.circle_filled(pos, r, color);
}
pub fn path(p: &Painter, points: Vec<Pos2>, weight: f32, c: C) {
    if points.is_empty() {
        return;
    }
    if points.len() == 1 {
        radius(p, points[0], c, (weight / 2.).max(0.4));
        return;
    }
    let stroke = Stroke::new(weight.max(0.4), c);
    radius(p, points[0], c, stroke.width / 2.);
    radius(p, *points.last().unwrap(), c, stroke.width / 2.);
    p.add(Shape::line(points, stroke));
}
fn draw_text(p: &Painter, g: FrameMap, m: &Mark, pg: &Page, angle: f32) {
    let size = m.size * g.scale;
    let raster = size.clamp(8., 64.);
    let ratio = size / raster;
    let rot = Rot2::from_angle(angle);
    let color = rgb(m.color);
    for (row, line) in m.text.split('\n').enumerate() {
        if line.is_empty() {
            continue;
        }
        let pos = pt(m.rect.x, m.rect.y + m.size * (1. + row as f32 * 1.35));
        let origin = g.map(pg.geom.transform(pos, m.turn, pg.turn));
        let bounds = Area::from_two_pos(
            origin - rot * vec2(0., size * 1.3),
            origin + rot * vec2(m.rect.width * g.scale, size * 0.6),
        );
        if !p.clip_rect().intersects(bounds) {
            continue;
        }
        let galley = p.layout_no_wrap(line.to_string(), FontId::new(raster, font_family()), color);
        let baseline = galley
            .rows
            .first()
            .and_then(|r| r.glyphs.first().map(|x| x.pos.y + r.pos.y))
            .unwrap_or(raster);
        let mut shape = TextShape::new(pos2(0., 0.), galley, color).with_angle(angle);
        shape.transform(TSTransform::new(
            origin.to_vec2() - rot * vec2(0., baseline * ratio),
            ratio,
        ));
        if m.bold {
            let mut second = shape.clone();
            second.pos += rot * vec2((size * 0.033).max(0.34), 0.);
            p.add(Shape::Text(second));
        }
        p.add(Shape::Text(shape));
    }
}
fn bounds(g: FrameMap, pg: &Page, m: &Mark) -> Area {
    g.area(pg.geom.transform_rect(m.rect, m.turn, pg.turn))
}
fn handle(g: FrameMap, pg: &Page, m: &Mark) -> Pos2 {
    g.map(pg.geom.transform(m.rect.end(), m.turn, pg.turn))
}
fn draw(p: &Painter, worker: &mut Worker, g: FrameMap, m: &Mark, pg: &Page, small: bool) {
    let r = bounds(g, pg, m);
    if !r.expand(m.weight * g.scale + 2.).intersects(p.clip_rect()) {
        return;
    }
    let color = rgb(m.color);
    let weight = m.weight * g.scale;
    let angle = f32::from((pg.turn + 360 - m.turn) % 360).to_radians();
    match m.kind {
        Kind::Text => draw_text(p, g, m, pg, angle),
        Kind::Image => {
            if let Some(pic) = &m.image
                && let Some(id) = worker.picture(
                    pic,
                    if small { 4 } else { 1 },
                    r.width().max(r.height()) * p.pixels_per_point(),
                    if small { 3000 } else { g.pic_limit },
                )
            {
                texture(
                    p,
                    id,
                    box_at(r.center(), m.rect.width * g.scale, m.rect.height * g.scale),
                    angle,
                )
            } else {
                fill(p, r, 0, FAINT);
                icon(p, Icon::Image, r.center(), 16., MUTED)
            }
        }
        Kind::Highlight => fill(
            p,
            r,
            0,
            C::from_rgba_unmultiplied(m.color[0], m.color[1], m.color[2], 102),
        ),
        Kind::Rectangle => {
            p.rect_stroke(
                r,
                0,
                Stroke::new(weight.max(0.4), color),
                egui::StrokeKind::Middle,
            );
        }
        _ => {
            for line in &m.strokes {
                let points = line
                    .iter()
                    .map(|point| {
                        g.map(pg.geom.transform(
                            pt(point.x + m.rect.x, point.y + m.rect.y),
                            m.turn,
                            pg.turn,
                        ))
                    })
                    .collect();
                path(p, points, weight, color)
            }
        }
    }
}
pub fn thumb(p: &Painter, worker: &mut Worker, book: &Book, page: &Arc<Page>, r: Area) {
    let scale = r.width() / page.size().0;
    let g = FrameMap {
        origin: r.min,
        scale,
        pic_limit: 256,
        viewport: r,
    };
    let p = &p.with_clip_rect(r);
    fill(p, r, 0, WHITE);
    if let Some(s) = worker.page(book, page, scale * p.pixels_per_point(), 3, false) {
        texture(p, s.id, r, 0.)
    }
    for mark in &page.marks {
        draw(p, worker, g, mark, page, true)
    }
}
pub(super) fn zoom_scale(pg: &Page, v: Area, z: Zoom) -> f32 {
    let (w, h) = pg.size();
    let fit_w = (v.width() - 52.) / w;
    match z {
        Zoom::Fit => fit_w.min((v.height() - 50.) / h),
        Zoom::Width => fit_w,
        Zoom::Scale(s) => s,
    }
    .clamp(0.0001, 5.)
}

pub fn canvas(
    ui: &mut Ui,
    e: &mut Editor,
    worker: &mut Worker,
    v: Area,
    out: &mut Actions,
    enabled: bool,
) {
    let p = ui.painter().with_clip_rect(v);
    fill(&p, v, 0, DESK);
    let book = e.book().clone();
    let pg = e.page().clone();
    let (w, h) = pg.size();
    let response = ui.interact(
        v,
        ui.scope_id().with("canvas"),
        egui::Sense::click_and_drag(),
    );
    let ctx = ui.ctx();
    let (cursor, pressed, down, released, space, zoom, scroll) = ctx.input(|i| {
        (
            i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()),
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.key_down(egui::Key::Space),
            i.zoom_delta(),
            i.smooth_scroll_delta,
        )
    });
    let inside =
        enabled && cursor.is_some_and(|pos| v.contains(pos)) && ui.rect_contains_pointer(v);
    if inside && e.drag.is_none() {
        if (zoom - 1.).abs() > 0.00001 {
            e.zoom_at(e.scale * zoom, cursor)
        } else {
            e.pan -= scroll;
        }
    }
    e.scale = zoom_scale(&pg, v, e.zoom);
    let scale = e.scale;
    let extent = vec2(w, h) * scale;
    let bound = ((extent + vec2(52., 50.) - v.size()) / 2.).max(Vec2::ZERO);
    if let Some(hit) = e.target.take() {
        let center = pg.geom.transform(hit.rect.center(), hit.turn, pg.turn);
        e.pan = vec2(center.x - w / 2., center.y - h / 2.) * scale;
    }
    e.pan = e.pan.clamp(-bound, bound);
    let ppp = p.pixels_per_point();
    let origin = ((v.center() - e.pan - extent / 2.).to_vec2() * ppp).round() / ppp;
    let paper = Area::from_min_size(origin.to_pos2(), extent);
    let images = pg.marks.iter().filter(|m| m.image.is_some()).count().max(1);
    let pic_limit = ((19_000_000. / images as f32).sqrt() as u32).clamp(128, 3000);
    let g = FrameMap {
        origin: paper.min,
        scale,
        pic_limit,
        viewport: v,
    };
    e.geo = Some(g);
    record("paper", paper);
    let defer = e
        .zoomed
        .is_some_and(|t| t.elapsed() < Duration::from_millis(68));
    if defer {
        ctx.request_repaint_after(Duration::from_millis(20))
    } else {
        e.zoomed = None
    }
    shadow(&p, paper, 0);
    fill(&p, paper, 0, WHITE);
    if let Some(s) = worker.page(&book, &pg, scale * ppp, 0, defer) {
        texture(&p, s.id, paper, 0.);
        if s.exact {
            record("rendered", paper)
        }
    } else if pg.src >= 0 {
        center(&p, paper.intersect(v), "正在渲染…", 13., SUB)
    } else {
        record("rendered", paper)
    }
    let draw_area = &p.with_clip_rect(paper);
    if !defer {
        for pos in [e.index().checked_add(1), e.index().checked_sub(1)]
            .into_iter()
            .flatten()
        {
            if let Some(neighbor) = book.pages.get(pos) {
                let s = zoom_scale(neighbor, v, e.zoom) * ppp;
                let (nw, nh) = neighbor.size();
                if s * s * nw * nh <= 5_000_000. {
                    worker.page(&book, neighbor, s, 6, false);
                }
            }
        }
    }
    let text = if matches!(e.tool, Tool::Select | Tool::Edit) {
        worker.text(&book, &pg)
    } else {
        None
    };
    if let Some(text) = text.as_deref() {
        e.text_count = Some(text.glyphs.len());
        record("text-ready", paper)
    }
    if let Some(find) = &e.find {
        for (index, hit) in find
            .hits
            .iter()
            .enumerate()
            .filter(|(_, hit)| hit.index == e.index())
        {
            let rect = g
                .area(pg.geom.transform_rect(hit.rect, hit.turn, pg.turn))
                .expand(1.8);
            fill(
                draw_area,
                rect,
                2,
                if index == find.at {
                    C::from_rgba_unmultiplied(255, 159, 31, 119)
                } else {
                    C::from_rgba_unmultiplied(255, 218, 62, 90)
                },
            );
            if index == find.at {
                outline(draw_area, rect, 2, AMBER, 1.)
            }
        }
    }
    let pos = cursor.unwrap_or(Pos2::ZERO);
    let mouse = g.local(pos);
    let local = pt(mouse.x.clamp(0., w), mouse.y.clamp(0., h));
    let in_page = inside && paper.contains(pos);
    let mut hovered = None;
    if e.tool == Tool::Edit
        && let Some(text) = &text
    {
        if e.groups
            .as_ref()
            .is_none_or(|(last, combine, _)| !Arc::ptr_eq(last, text) || e.combine != *combine)
        {
            e.groups = Some((
                text.clone(),
                e.combine,
                pdf::group_runs(&text.runs, &pg.removed, e.combine),
            ))
        }
        if let Some((_, _, groups)) = &e.groups {
            e.text_count = Some(groups.len());
            for run in groups {
                let r = g
                    .area(pg.geom.transform_rect(run.rect, run.turn, pg.turn))
                    .expand(1.);
                if !r.intersects(v) {
                    continue;
                }
                #[cfg(feature = "qa")]
                record(&format!("run-{}", run.text), r);
                let hot = in_page && r.contains(pos);
                if hot {
                    hovered = Some(run);
                    fill(draw_area, r, 2, C::from_rgba_unmultiplied(0, 160, 139, 40));
                    ctx.set_cursor_icon(CursorIcon::PointingHand)
                }
                outline(
                    draw_area,
                    r,
                    2,
                    if hot {
                        GREEN
                    } else {
                        C::from_rgba_unmultiplied(9, 136, 126, 110)
                    },
                    if hot { 1.5 } else { 0.8 },
                );
            }
        }
    }
    // egui can classify a double-click just after pressing Apply as a triple:
    // its third-click test compares the last two intervals, not both positions.
    // In both cases the last pair hit the same text object.
    let reopen_text = response.double_clicked() || response.triple_clicked();
    let can_start = enabled && inside && (pressed || response.clicked()) && e.drag.is_none();
    if can_start && space {
        e.drag = Some(Drag::Pan {
            start: pos,
            offset: e.pan,
        });
    } else if can_start && e.tool == Tool::Edit && in_page {
        if response.clicked()
            && let Some(run) = hovered
        {
            out.push(Action::Edit(TextDraft::from_run(run)))
        }
    } else if can_start && e.tool == Tool::Select {
        if let Some(mark) = e.mark().cloned()
            && handle(g, &pg, &mark).distance(pos) < 10.
        {
            e.drag = Some(Drag::Transform {
                start: mouse,
                initial: mark.clone(),
                preview: mark,
                resize: true,
            })
        } else if in_page {
            let hit = pg
                .marks
                .iter()
                .rev()
                .find(|m| bounds(g, &pg, m).expand(3.).contains(pos));
            e.selection = None;
            e.selected = hit.map(|m| m.id);
            if let Some(mark) = hit {
                if reopen_text && mark.kind == Kind::Text {
                    out.push(Action::Edit(TextDraft::new(mark.clone(), vec![])))
                } else if pressed {
                    e.drag = Some(Drag::Transform {
                        start: mouse,
                        initial: mark.clone(),
                        preview: mark.clone(),
                        resize: false,
                    })
                }
            } else if let Some(text) = &text
                && let Some(anchor) = text.nearest(pg.geom.transform(mouse, pg.turn, 0), 4. / scale)
            {
                e.drag = Some(Drag::Text { anchor })
            } else if bound != Vec2::ZERO && pressed {
                e.drag = Some(Drag::Pan {
                    start: pos,
                    offset: e.pan,
                })
            }
        } else {
            e.clear()
        }
    } else if can_start
        && in_page
        && let Tool::Draw(kind) = e.tool
    {
        if kind == Kind::Text {
            if response.clicked() {
                let mut m = Mark::new(kind, pg.turn, Rect::new(local.x, local.y, 12., 20.), e.ink);
                m.size = e.font_size;
                m.bold = e.bold;
                out.push(Action::Edit(TextDraft::new(m, vec![])))
            }
        } else {
            e.drag = Some(Drag::Ink {
                kind,
                path: vec![local],
            })
        }
    }
    let finish = released || !down;
    let mut interim = None;
    if let Some(drag) = &mut e.drag {
        match drag {
            Drag::Pan { start, offset } => {
                e.pan = *offset - (pos - *start);
                ctx.set_cursor_icon(CursorIcon::Grabbing);
                ctx.request_repaint()
            }
            Drag::Transform {
                start,
                initial,
                preview,
                resize,
            } => {
                let a = pg.geom.transform(*start, pg.turn, initial.turn);
                let b = pg.geom.transform(mouse, pg.turn, initial.turn);
                *preview = initial.clone();
                if *resize {
                    let (dx, dy) = (initial.rect.width, initial.rect.height);
                    preview.resize(
                        pg.geom,
                        1. + ((b.x - a.x) * dx + (b.y - a.y) * dy) / (dx * dx + dy * dy),
                    );
                    ctx.set_cursor_icon(CursorIcon::ResizeNwSe)
                } else {
                    preview.move_by(pg.geom, b.x - a.x, b.y - a.y);
                    ctx.set_cursor_icon(CursorIcon::Grabbing)
                }
                if finish && a.dist(b) * scale > 0.7 {
                    out.push(Action::Change(preview.clone()))
                } else if reopen_text && !*resize && initial.kind == Kind::Text {
                    out.push(Action::Edit(TextDraft::new(initial.clone(), vec![])))
                }
            }
            Drag::Text { anchor } => {
                if let Some(text) = &text
                    && let Some(to) =
                        text.nearest(pg.geom.transform(local, pg.turn, 0), f32::INFINITY)
                {
                    let (text, boxes) = text.select(*anchor, to);
                    e.selection = (!text.trim().is_empty()).then_some(Selection { text, boxes });
                }
            }
            Drag::Ink { kind, path } => {
                let a = path[0];
                interim = match kind {
                    Kind::Pen => {
                        if path.len() < 100000 && path.last().unwrap().dist(local) * scale > 0.8 {
                            path.push(local)
                        }
                        Mark::ink(*kind, pg.turn, e.ink, e.weight, vec![path.clone()])
                    }
                    Kind::Arrow if local.dist(a) * scale > 3. => {
                        Mark::ink(*kind, pg.turn, e.ink, e.weight, arrow(a, local, e.weight))
                    }
                    Kind::Rectangle | Kind::Highlight => {
                        let rect = Rect::from(a, local);
                        let mut m = Mark::new(
                            *kind,
                            pg.turn,
                            rect,
                            if *kind == Kind::Highlight {
                                e.high
                            } else {
                                e.ink
                            },
                        );
                        m.weight = e.weight;
                        (rect.width * scale > 2. && rect.height * scale > 2.).then_some(m)
                    }
                    _ => None,
                };
                if finish && let Some(m) = &interim {
                    out.push(Action::Add(vec![m.clone()], true))
                }
            }
        }
    }
    if let Some(s) = &e.selection {
        for r in &s.boxes {
            fill(
                draw_area,
                g.area(pg.geom.transform_rect(*r, 0, pg.turn)).expand(0.6),
                1,
                C::from_rgba_unmultiplied(51, 145, 229, 83),
            )
        }
    }
    let mut selected = None;
    for m in &pg.marks {
        let mark = match &e.drag {
            Some(Drag::Transform { preview, .. }) if preview.id == m.id => preview,
            _ => m,
        };
        draw(draw_area, worker, g, mark, &pg, false);
        if !book.signed() && e.selected == Some(mark.id) {
            selected = Some(mark)
        }
    }
    if let Some(mark) = selected {
        let a = bounds(g, &pg, mark);
        let grip = handle(g, &pg, mark);
        outline(&p, a.expand(2.), 1, GREEN, 1.45);
        let corner = box_at(grip, 10., 10.);
        fill(&p, corner, 2, WHITE);
        outline(&p, corner, 2, GREEN, 1.7);
        record("selected", a);
        record("resize", corner);
        if inside && grip.distance(pos) < 10. {
            ctx.set_cursor_icon(CursorIcon::ResizeNwSe)
        }
    }
    if let Some(m) = interim {
        draw(draw_area, worker, g, &m, &pg, false)
    }
    if finish {
        e.drag = None
    }
    if e.drag.is_none() && inside {
        if space {
            ctx.set_cursor_icon(CursorIcon::Grab)
        } else if in_page {
            match e.tool {
                Tool::Draw(Kind::Text) => ctx.set_cursor_icon(CursorIcon::Text),
                Tool::Draw(_) => ctx.set_cursor_icon(CursorIcon::Crosshair),
                Tool::Select => {
                    if e.mark()
                        .is_some_and(|m| handle(g, &pg, m).distance(pos) < 10.)
                    {
                        ctx.set_cursor_icon(CursorIcon::ResizeNwSe)
                    } else if pg
                        .marks
                        .iter()
                        .any(|m| bounds(g, &pg, m).expand(3.).contains(pos))
                    {
                        ctx.set_cursor_icon(CursorIcon::Grab)
                    } else if text.as_ref().is_some_and(|t| {
                        t.nearest(pg.geom.transform(local, pg.turn, 0), 3. / scale)
                            .is_some()
                    }) {
                        ctx.set_cursor_icon(CursorIcon::Text)
                    }
                }
                _ => {}
            }
        }
    }
    if bound.y > 0.5 {
        let height = (v.height().powi(2) / (v.height() + bound.y * 2.)).max(30.);
        let y = v.top() + (v.height() - height) * (e.pan.y / bound.y + 1.) * 0.5;
        fill(&p, area(v.right() - 7., y, 5., height), 3, MUTED)
    }
    if bound.x > 0.5 {
        let width = (v.width().powi(2) / (v.width() + bound.x * 2.)).max(30.);
        let x = v.left() + (v.width() - width) * (e.pan.x / bound.x + 1.) * 0.5;
        fill(&p, area(x, v.bottom() - 7., width, 5.), 3, MUTED)
    }
}
