use super::*;
use egui::{Align2, CursorIcon, FontFamily, FontId, Response, Sense, Shape, Stroke, StrokeKind};

pub const INK: C = C::from_rgb(30, 45, 65);
pub const SUB: C = C::from_rgb(96, 113, 136);
pub const MUTED: C = C::from_rgb(146, 158, 176);
pub const BORDER: C = C::from_rgb(220, 227, 234);
pub const FAINT: C = C::from_rgb(244, 247, 249);
pub const MINT: C = C::from_rgb(224, 243, 238);
pub const GREEN: C = C::from_rgb(6, 121, 110);
pub const DEEP: C = C::from_rgb(4, 99, 91);
pub const WHITE: C = C::WHITE;
pub const RED: C = C::from_rgb(194, 56, 66);
pub const DESK: C = C::from_rgb(232, 236, 241);
pub const AMBER: C = C::from_rgb(229, 132, 40);
pub fn rgb(c: Color) -> C {
    C::from_rgb(c[0], c[1], c[2])
}
pub fn font_family() -> FontFamily {
    FontFamily::Name("page".into())
}
pub fn setup(ctx: &egui::Context) -> Result<()> {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert(
        "noto".into(),
        Arc::new(egui::FontData::from_static(crate::font()?)),
    );
    f.families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(1, "noto".into());
    f.families
        .get_mut(&FontFamily::Monospace)
        .unwrap()
        .push("noto".into());
    f.families.insert(font_family(), vec!["noto".into()]);
    ctx.set_fonts(f);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.set_theme(egui::Theme::Light);
    ctx.global_style_mut(|style| {
        style.visuals.override_text_color = Some(INK);
        style.visuals.selection.bg_fill = C::from_rgb(178, 227, 217);
        style.visuals.selection.stroke = Stroke::new(1., GREEN);
        style.visuals.extreme_bg_color = WHITE;
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1., BORDER);
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1., GREEN);
        style.visuals.widgets.active.bg_stroke = Stroke::new(1., GREEN);
        style.visuals.window_fill = WHITE;
        style.visuals.window_stroke = Stroke::new(1., BORDER);
        style.visuals.panel_fill = FAINT;
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(6);
        style.spacing.item_spacing = vec2(8., 6.);
        style.spacing.interact_size = vec2(36., 30.);
        style.animation_time = 0.09;
    });
    Ok(())
}
pub fn area(x: f32, y: f32, w: f32, h: f32) -> Area {
    Area::from_min_size(pos2(x, y), vec2(w.max(0.), h.max(0.)))
}
pub fn box_at(p: Pos2, w: f32, h: f32) -> Area {
    Area::from_center_size(p, vec2(w, h))
}
pub fn fill(p: &Painter, r: Area, radius: u8, c: C) {
    p.rect_filled(r, radius, c);
}
pub fn outline(p: &Painter, r: Area, radius: u8, color: C, width: f32) {
    p.rect_stroke(r, radius, Stroke::new(width, color), StrokeKind::Inside);
}
pub fn line(p: &Painter, a: Pos2, b: Pos2, c: C) {
    p.line_segment([a, b], Stroke::new(1., c));
}
pub fn separator(p: &Painter, x: f32, y: f32, h: f32) {
    line(p, pos2(x, y), pos2(x, y + h), BORDER)
}
pub fn text(p: &Painter, at: Pos2, align: Align2, s: &str, size: f32, c: C) {
    p.text(at, align, s, FontId::proportional(size), c);
}
pub fn left(p: &Painter, x: f32, y: f32, s: &str, size: f32, c: C) {
    text(p, pos2(x, y), Align2::LEFT_CENTER, s, size, c)
}
pub fn right(p: &Painter, x: f32, y: f32, s: &str, size: f32, c: C) {
    text(p, pos2(x, y), Align2::RIGHT_CENTER, s, size, c)
}
pub fn center(p: &Painter, r: Area, s: &str, size: f32, c: C) {
    text(p, r.center(), Align2::CENTER_CENTER, s, size, c)
}
pub fn heading(p: &Painter, x: f32, y: f32, s: &str, size: f32, c: C) {
    let g = p.layout_no_wrap(s.to_owned(), FontId::proportional(size), c);
    let pos = pos2(x, y - g.size().y / 2.);
    p.galley(pos, g.clone(), c);
    p.galley(pos + vec2((size * 0.036).max(0.4), 0.), g, c);
}
pub fn fit_text(p: &Painter, r: Area, s: &str, size: f32, c: C) {
    let mut job = egui::text::LayoutJob::simple_singleline(
        s.lines().next().unwrap_or("").into(),
        FontId::proportional(size),
        c,
    );
    job.wrap.max_rows = 1;
    job.wrap.max_width = r.width();
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let g = p.layout_job(job);
    p.with_clip_rect(r)
        .galley(pos2(r.left(), r.center().y - g.size().y / 2.), g, c);
}
pub fn wrap(p: &Painter, r: Area, s: &str, size: f32, c: C) {
    let g = p.layout(s.into(), FontId::proportional(size), c, r.width());
    p.with_clip_rect(r).galley(r.min, g, c)
}
pub fn shadow(p: &Painter, r: Area, radius: u8) {
    for (i, a) in [(10, 3), (6, 5), (3, 7), (1, 10)] {
        fill(
            p,
            r.translate(vec2(0., (i as f32) * 0.42 + 1.))
                .expand(i as f32),
            radius + i,
            C::from_rgba_unmultiplied(15, 40, 52, a),
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Open,
    Blank,
    Undo,
    Redo,
    Search,
    Help,
    Print,
    Save,
    Export,
    Down,
    Up,
    Left,
    Right,
    SideLeft,
    SideRight,
    Select,
    Edit,
    Text,
    Image,
    Sign,
    Highlight,
    Pen,
    Rectangle,
    Arrow,
    Add,
    Minus,
    Copy,
    Trash,
    RotateL,
    RotateR,
    Extract,
    Append,
    Width,
    Fit,
    Close,
    Check,
    Lock,
    File,
    LayerUp,
    LayerDown,
    Next,
    Menu,
}
impl From<Kind> for Icon {
    fn from(k: Kind) -> Self {
        match k {
            Kind::Pen => Self::Pen,
            Kind::Text => Self::Text,
            Kind::Arrow => Self::Arrow,
            Kind::Image => Self::Image,
            Kind::Rectangle => Self::Rectangle,
            Kind::Signature => Self::Sign,
            Kind::Highlight => Self::Highlight,
        }
    }
}
impl From<Tool> for Icon {
    fn from(k: Tool) -> Self {
        match k {
            Tool::Select => Self::Select,
            Tool::Edit => Self::Edit,
            Tool::Draw(k) => k.into(),
        }
    }
}
pub fn icon(p: &Painter, kind: Icon, at: Pos2, size: f32, c: C) {
    use Icon::*;
    let scale = size / 24.;
    let start = at - Vec2::splat(size / 2.);
    let stroke = Stroke::new((1.72 * scale).max(1.), c);
    let xy = |x: f32, y: f32| start + vec2(x, y) * scale;
    let path = |points: &[(u8, u8)]| {
        let pts: Vec<_> = points
            .iter()
            .map(|&(x, y)| xy(x as f32, y as f32))
            .collect();
        p.add(Shape::line(pts, stroke));
    };
    let rect = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        p.rect_stroke(
            Area::from_min_size(xy(x, y), vec2(w, h) * scale),
            (r * scale).round() as u8,
            stroke,
            StrokeKind::Middle,
        );
    };
    let circle = |x, y, r| {
        p.circle_stroke(xy(x, y), r * scale, stroke);
    };
    match kind {
        Home => path(&[
            (3, 21),
            (3, 10),
            (12, 2),
            (21, 10),
            (21, 21),
            (15, 21),
            (15, 14),
            (9, 14),
            (9, 21),
            (3, 21),
        ]),
        Open => {
            path(&[(3, 20), (2, 5), (8, 5), (10, 7), (19, 7), (19, 10)]);
            path(&[(3, 20), (6, 10), (22, 10), (19, 20), (3, 20)])
        }
        Blank | File | Extract => {
            path(&[(16, 21), (5, 21), (5, 3), (14, 3), (19, 8), (19, 12)]);
            path(&[(14, 3), (14, 8), (19, 8)]);
            if kind == Blank {
                path(&[(18, 13), (18, 22)]);
                path(&[(14, 17), (22, 17)])
            } else if kind == Extract {
                path(&[(11, 13), (8, 16), (11, 19)]);
                path(&[(8, 16), (21, 16)])
            } else {
                path(&[(19, 12), (19, 21), (16, 21)]);
                path(&[(8, 12), (15, 12)]);
                path(&[(8, 16), (15, 16)])
            }
        }
        Undo | Redo => {
            let mirror = kind == Redo;
            let flip = |x| if mirror { 24 - x } else { x };
            path(&[(flip(9), 4), (flip(3), 10), (flip(9), 16)]);
            path(&[
                (flip(3), 10),
                (flip(16), 10),
                (flip(19), 11),
                (flip(21), 14),
                (flip(21), 17),
                (flip(19), 20),
                (flip(16), 21),
                (flip(11), 21),
            ])
        }
        Search => {
            circle(10., 10., 7.2);
            path(&[(15, 15), (22, 22)])
        }
        Help => {
            rect(2., 5., 20., 14., 2.);
            for row in [9, 12] {
                for col in [6, 10, 14, 18] {
                    p.circle_filled(xy(col as f32, row as f32), scale, c);
                }
            }
            path(&[(8, 16), (16, 16)])
        }
        Print => {
            path(&[(6, 8), (6, 3), (18, 3), (18, 8)]);
            path(&[(6, 17), (2, 17), (2, 8), (22, 8), (22, 17), (18, 17)]);
            rect(6., 14., 12., 7., 1.);
            p.circle_filled(xy(18., 11.), scale, c);
        }
        Save => {
            path(&[
                (4, 21),
                (3, 20),
                (3, 4),
                (4, 3),
                (17, 3),
                (21, 7),
                (21, 20),
                (20, 21),
                (4, 21),
            ]);
            path(&[(7, 21), (7, 13), (17, 13), (17, 21)]);
            path(&[(7, 3), (7, 9), (15, 9), (15, 3)])
        }
        Export => {
            path(&[(12, 2), (12, 15)]);
            path(&[(7, 10), (12, 15), (17, 10)]);
            path(&[(3, 14), (3, 20), (21, 20), (21, 14)])
        }
        Down => path(&[(6, 9), (12, 15), (18, 9)]),
        Up => path(&[(6, 15), (12, 9), (18, 15)]),
        Left => path(&[(15, 6), (9, 12), (15, 18)]),
        Right => path(&[(9, 6), (15, 12), (9, 18)]),
        Next => {
            path(&[(14, 5), (21, 12), (14, 19)]);
            path(&[(3, 12), (21, 12)])
        }
        SideLeft | SideRight => {
            rect(3., 3., 18., 18., 3.);
            let x = if kind == SideLeft { 9 } else { 15 };
            path(&[(x, 3), (x, 21)])
        }
        Select => path(&[
            (3, 3),
            (21, 10),
            (21, 11),
            (13, 14),
            (10, 21),
            (9, 21),
            (3, 3),
        ]),
        Edit => {
            for [a, b, c] in [
                [(8, 3), (3, 3), (3, 8)],
                [(16, 3), (21, 3), (21, 8)],
                [(3, 16), (3, 21), (8, 21)],
                [(16, 21), (21, 21), (21, 16)],
            ] {
                path(&[a, b, c])
            }
            path(&[(7, 8), (17, 8)]);
            path(&[(7, 12), (17, 12)]);
            path(&[(7, 16), (13, 16)])
        }
        Text => {
            path(&[(4, 7), (4, 4), (20, 4), (20, 7)]);
            path(&[(12, 4), (12, 20)]);
            path(&[(8, 20), (16, 20)])
        }
        Image => {
            rect(3., 3., 18., 18., 3.);
            circle(8.5, 8.5, 1.9);
            path(&[(4, 19), (10, 13), (13, 16), (17, 11), (21, 15)])
        }
        Sign => {
            path(&[(2, 20), (22, 20)]);
            path(&[
                (3, 16),
                (7, 15),
                (12, 8),
                (12, 4),
                (10, 3),
                (8, 5),
                (7, 10),
                (8, 14),
                (11, 16),
                (15, 12),
                (16, 16),
                (20, 14),
                (22, 16),
            ])
        }
        Highlight => {
            path(&[(7, 10), (14, 17), (11, 20), (3, 20), (3, 17), (7, 13)]);
            path(&[(8, 11), (17, 2)]);
            path(&[(13, 16), (22, 7)]);
            path(&[(15, 20), (22, 20)])
        }
        Pen => {
            path(&[
                (3, 21),
                (4, 16),
                (17, 3),
                (19, 3),
                (21, 5),
                (21, 7),
                (8, 20),
                (3, 21),
            ]);
            path(&[(14, 6), (18, 10)]);
            path(&[(12, 21), (22, 21)])
        }
        Rectangle => rect(3., 3., 18., 18., 2.),
        Arrow => {
            path(&[(5, 19), (19, 5)]);
            path(&[(6, 5), (19, 5), (19, 18)])
        }
        Add | Minus => {
            path(&[(4, 12), (20, 12)]);
            if kind == Add {
                path(&[(12, 4), (12, 20)])
            }
        }
        Copy | Append => {
            rect(8., 7., 13., 15., 2.);
            path(&[(5, 17), (3, 17), (3, 2), (15, 2), (15, 4)]);
            if kind == Append {
                path(&[(11, 14), (18, 14)]);
                path(&[(14, 11), (14, 17)])
            }
        }
        Trash => {
            path(&[(3, 6), (21, 6)]);
            path(&[(5, 6), (6, 21), (18, 21), (19, 6)]);
            path(&[(9, 6), (9, 3), (15, 3), (15, 6)]);
            path(&[(10, 9), (10, 18)]);
            path(&[(14, 9), (14, 18)])
        }
        RotateL | RotateR => {
            let right = kind == RotateR;
            let points = (0..=21)
                .map(|i| {
                    let a = -2.72 + (i as f32) * 5.65 / 21.;
                    xy(
                        12. + a.cos() * if right { -8.5 } else { 8.5 },
                        12. + a.sin() * 8.5,
                    )
                })
                .collect();
            p.add(Shape::line(points, stroke));
            if right {
                path(&[(21, 2), (21, 9), (14, 9)])
            } else {
                path(&[(3, 2), (3, 9), (10, 9)])
            }
        }
        Width => {
            path(&[(3, 12), (21, 12)]);
            path(&[(8, 7), (3, 12), (8, 17)]);
            path(&[(16, 7), (21, 12), (16, 17)])
        }
        Fit => {
            path(&[(3, 9), (3, 3), (9, 3)]);
            path(&[(15, 3), (21, 3), (21, 9)]);
            path(&[(21, 15), (21, 21), (15, 21)]);
            path(&[(3, 15), (3, 21), (9, 21)])
        }
        Close => {
            path(&[(5, 5), (19, 19)]);
            path(&[(5, 19), (19, 5)])
        }
        Check => path(&[(3, 12), (9, 18), (21, 5)]),
        Lock => {
            rect(5., 10., 14., 11., 2.);
            path(&[(8, 10), (8, 6), (10, 3), (14, 3), (16, 6), (16, 10)]);
            path(&[(12, 14), (12, 17)])
        }
        LayerUp | LayerDown => {
            path(&[(3, 10), (12, 5), (21, 10), (12, 15), (3, 10)]);
            path(&[(3, 14), (12, 19), (21, 14)]);
            let y = if kind == LayerUp { 2 } else { 22 };
            path(&[(5, y), (19, y)])
        }
        Menu => {
            for y in [6, 12, 18] {
                path(&[(3, y), (21, y)])
            }
        }
    }
}

#[derive(PartialEq, Clone, Copy, Default)]
pub enum Style {
    #[default]
    Plain,
    Soft,
    Primary,
    Border,
    Danger,
    Active,
}
pub struct Button<'a> {
    label: &'a str,
    icon: Option<Icon>,
    style: Style,
    enabled: bool,
    hint: &'a str,
    size: f32,
}
pub fn btn(label: &str, kind: Icon) -> Button<'_> {
    Button {
        label,
        icon: Some(kind),
        style: Style::Plain,
        enabled: true,
        hint: "",
        size: 13.,
    }
}
pub fn word(label: &str) -> Button<'_> {
    Button {
        icon: None,
        ..btn(label, Icon::Check)
    }
}
impl<'a> Button<'a> {
    pub fn style(mut self, s: Style) -> Self {
        self.style = s;
        self
    }
    pub fn active(self, on: bool) -> Self {
        if on { self.style(Style::Active) } else { self }
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    pub fn tip(mut self, s: &'a str) -> Self {
        self.hint = s;
        self
    }
    pub fn small(mut self) -> Self {
        self.size = 12.;
        self
    }
    pub fn show(&self, ui: &Ui, id: &str, r: Area) -> bool {
        record(id, r);
        let response = ui.interact(
            r,
            ui.scope_id().with(id),
            if self.enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let hot = response.hovered() && self.enabled;
        let pressed = response.is_pointer_button_down_on() && self.enabled;
        let p = ui.painter();
        let mut fg = if self.enabled { INK } else { MUTED };
        let bg = if !self.enabled && self.style == Style::Primary {
            C::from_rgb(220, 231, 230)
        } else {
            match self.style {
                Style::Primary => {
                    fg = WHITE;
                    if hot || pressed { DEEP } else { GREEN }
                }
                Style::Active => {
                    fg = GREEN;
                    if hot {
                        C::from_rgb(202, 232, 225)
                    } else {
                        MINT
                    }
                }
                Style::Danger => {
                    fg = RED;
                    if hot {
                        C::from_rgb(253, 230, 233)
                    } else {
                        C::from_rgb(255, 245, 245)
                    }
                }
                _ if pressed => C::from_rgb(224, 231, 238),
                _ if hot => C::from_rgb(235, 240, 244),
                Style::Border => WHITE,
                Style::Soft => FAINT,
                _ => C::TRANSPARENT,
            }
        };
        fill(p, r, 6, bg);
        if self.style == Style::Border {
            outline(p, r, 6, BORDER, 1.)
        }
        if response.has_focus() {
            outline(p, r, 6, GREEN, 1.5)
        }
        if self.label.is_empty() {
            if let Some(kind) = self.icon {
                icon(p, kind, r.center(), 17., fg)
            }
        } else {
            let g = p.layout_no_wrap(self.label.to_string(), FontId::proportional(self.size), fg);
            let gap = if self.icon.is_some() { 22. } else { 0. };
            let mut base = r.center() - vec2(g.size().x + gap, g.size().y) / 2.;
            if let Some(kind) = self.icon {
                icon(p, kind, pos2(base.x + 8., r.center().y), 16., fg);
                base.x += gap
            }
            p.galley(base, g, fg);
        }
        let clicked = response.clicked() && self.enabled;
        if hot {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand)
        }
        if !self.hint.is_empty() {
            response.on_hover_text(self.hint);
        }
        clicked
    }
}
pub fn field(
    ui: &mut Ui,
    r: Area,
    id: &str,
    value: &mut String,
    hint: &str,
    focus: bool,
) -> Response {
    record(id, r);
    let response = ui.place(
        r,
        egui::TextEdit::singleline(value)
            .id_salt(id)
            .hint_text(hint)
            .font(FontId::proportional(14.))
            .desired_width(r.width() - 14.)
            .margin(egui::Margin::symmetric(7, 5))
            .clip_text(true),
    );
    if focus {
        response.request_focus()
    }
    response
}
pub fn palette(ui: &Ui, r: Area, colors: &[Color], active: Color) -> Option<Color> {
    let mut picked = None;
    let gap = (r.width() - 22.) / (colors.len() - 1) as f32;
    for (i, &col) in colors.iter().enumerate() {
        let pos = pos2(r.left() + 11. + gap * i as f32, r.center().y);
        let a = box_at(pos, 24., 24.);
        record(&format!("color-{i}"), a);
        let res = ui
            .interact(
                a,
                ui.scope_id().with(("color", i, r.top() as i32)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter();
        if active == col || res.hovered() {
            p.circle_stroke(
                pos,
                11.,
                Stroke::new(1.6, if active == col { GREEN } else { MUTED }),
            );
        }
        p.circle_filled(pos, 8., rgb(col));
        if res.clicked() {
            picked = Some(col)
        }
    }
    picked
}
pub fn chip(p: &Painter, x: f32, y: f32, n: usize) {
    let r = box_at(pos2(x, y), if n >= 100 { 36. } else { 24. }, 19.);
    fill(p, r, 5, FAINT);
    center(p, r, &n.to_string(), 11., SUB)
}
pub fn scroll(ui: &Ui, r: Area, id: &str, height: f32, offset: &mut f32) {
    let overflow = (height - r.height()).max(0.);
    if ui.rect_contains_pointer(r) {
        *offset -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    *offset = offset.clamp(0., overflow);
    if overflow < 1. {
        return;
    }
    let bar = (r.height().powi(2) / height).max(24.);
    let track = r.height() - bar;
    let rail = area(r.right() - 8., r.top(), 8., r.height());
    let response = ui.interact(rail, ui.scope_id().with(id), Sense::click_and_drag());
    if (response.dragged() || response.clicked())
        && let Some(pt) = response.interact_pointer_pos()
    {
        *offset = (((pt.y - r.top() - bar / 2.) / track) * overflow).clamp(0., overflow)
    }
    let thumb = area(
        rail.left() + 2.,
        r.top() + *offset / overflow * track,
        4.,
        bar,
    );
    fill(
        ui.painter(),
        thumb,
        3,
        if response.hovered() || response.dragged() {
            MUTED
        } else {
            BORDER
        },
    );
}
