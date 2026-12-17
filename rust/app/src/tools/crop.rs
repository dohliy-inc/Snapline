use eframe::egui::{Align2, Color32, CornerRadius, CursorIcon, Id, Pos2, Rect, Stroke, StrokeKind, Ui, vec2};
use engine::compose;
use engine::edit::Join;
use engine::py::round_to;
use engine::store::Shot;

use crate::feed::{Drag, Feed};
use crate::painter::Geo;
use crate::theme::{self, FIELD_DEFAULT, WHITE};
use crate::widgets;

const EDGE: f32 = 7.0;
const TRIM_MIN: u32 = 120;

fn untrimmed(shot: &Shot) -> [f64; 4] {
    let (w, h) = shot.bg.dimensions();
    let ratio = engine::config::ratio_of(&shot.edit.format).unwrap_or(Some(1.0));
    let (x0, y0, x1, y1) = engine::chat::frame_rect(w as i64, h as i64, ratio, shot.edit.zoom, shot.edit.center);
    [x0 as f64, y0 as f64, x1 as f64, y1 as f64]
}

pub fn frame_box(geo: &Geo) -> Rect {
    let p = &geo.plan;
    Rect::from_min_size(geo.img.min + vec2(p.at.0 as f32 * geo.d, p.at.1 as f32 * geo.d),
                        vec2(p.base.0 as f32 * geo.d, p.base.1 as f32 * geo.d))
}

pub fn frame_edge(pos: Pos2, geo: &Geo) -> Option<(i8, i8)> {
    let f = frame_box(geo);
    if !f.expand(EDGE).contains(pos) {
        return None;
    }
    let side = |v: f32, a: f32, b: f32| if (v - a).abs() <= EDGE { -1 } else if (v - b).abs() <= EDGE { 1 } else { 0 };
    let e = (side(pos.x, f.left(), f.right()), side(pos.y, f.top(), f.bottom()));
    (e != (0, 0)).then_some(e)
}

pub fn edge_cursor(e: (i8, i8)) -> CursorIcon {
    match e {
        (0, _) => CursorIcon::ResizeVertical,
        (_, 0) => CursorIcon::ResizeHorizontal,
        (a, b) if a == b => CursorIcon::ResizeNwSe,
        _ => CursorIcon::ResizeNeSw,
    }
}

impl Feed {
    pub fn frame_croppable(&self) -> bool {
        self.tool == Some("crop") && self.scene_names().is_empty()
    }

    pub fn frame_press(&mut self, pos: Pos2, geo: &Geo) -> bool {
        if !self.frame_croppable() {
            return false;
        }
        let Some(edge) = frame_edge(pos, geo) else { return false };
        let Some(shot) = self.target() else { return false };
        let (x0, y0, x1, y1) = geo.plan.rect;
        let start = [x0 as f64, y0 as f64, x1 as f64, y1 as f64];
        let s = (start[2] - start[0]) / (geo.plan.base.0 as f64 * geo.d as f64);
        let f = geo.plan.base.0 as f64 / (start[2] - start[0]);
        let bounds = untrimmed(shot);
        self.drag = Some(Drag::Frame { edge, x: pos.x, y: pos.y, start, now: start, bounds, s, f });
        true
    }

    pub fn frame_motion(&mut self, pos: Pos2) {
        let Some(Drag::Frame { edge, x, y, start, bounds, s, f, .. }) = self.drag.clone() else { return };
        let lo = (TRIM_MIN as f64 / f).min(bounds[2] - bounds[0]).min(bounds[3] - bounds[1]);
        let [mut x0, mut y0, mut x1, mut y1] = start;
        let (dx, dy) = ((pos.x - x) as f64 * s, (pos.y - y) as f64 * s);
        match edge.0 {
            -1 => x0 = (x0 + dx).min(x1 - lo).max(bounds[0]),
            1 => x1 = (x1 + dx).max(x0 + lo).min(bounds[2]),
            _ => {}
        }
        match edge.1 {
            -1 => y0 = (y0 + dy).min(y1 - lo).max(bounds[1]),
            1 => y1 = (y1 + dy).max(y0 + lo).min(bounds[3]),
            _ => {}
        }
        if let Some(Drag::Frame { now, .. }) = self.drag.as_mut() {
            *now = [x0, y0, x1, y1].map(f64::round);
        }
    }

    pub fn frame_release(&mut self, drag: &Drag) {
        let Drag::Frame { start, now, bounds: b, .. } = drag else { return };
        let Some(shot) = self.target() else { return };
        if now == start {
            return;
        }
        let (fw, fh) = (b[2] - b[0], b[3] - b[1]);
        let t = [(now[0] - b[0]) / fw, (now[1] - b[1]) / fh, (now[2] - b[0]) / fw, (now[3] - b[1]) / fh].map(|v| round_to(v.clamp(0.0, 1.0), 4));
        let mut edit = shot.edit.clone();
        edit.trim = (t != compose::NO_TRIM).then_some(t);
        let before = compose::plan(shot.bg.dimensions(), &shot.edit, None);
        let after = compose::plan(shot.bg.dimensions(), &edit, None);
        edit.blurs = shot.edit.blurs.as_ref().map(|b| compose::moved_blurs(b, &before, &after));
        self.change(|e| {
            e.trim = edit.trim;
            e.blurs = edit.blurs;
        });
    }

    pub fn draw_frame_drag(&self, ui: &Ui, geo: &Geo) {
        let Some(Drag::Frame { start, now, s, f, .. }) = &self.drag else { return };
        let fb = frame_box(geo);
        let at = |x: f64, y: f64| Pos2::new(fb.left() + ((x - start[0]) / s) as f32, fb.top() + ((y - start[1]) / s) as f32);
        let r = Rect::from_min_max(at(now[0], now[1]), at(now[2], now[3]));
        let p = ui.painter();
        let img = geo.img;
        for cut in [
            Rect::from_min_max(img.min, Pos2::new(img.right(), r.top())),
            Rect::from_min_max(Pos2::new(img.left(), r.bottom()), img.max),
            Rect::from_min_max(Pos2::new(img.left(), r.top()), Pos2::new(r.left(), r.bottom())),
            Rect::from_min_max(Pos2::new(r.right(), r.top()), Pos2::new(img.right(), r.bottom())),
        ] {
            let c = cut.intersect(img);
            if c.is_positive() {
                p.rect_filled(c, CornerRadius::ZERO, Color32::from_black_alpha(170));
            }
        }
        p.rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.5, WHITE), StrokeKind::Inside);
        let text = format!("{} × {}", ((now[2] - now[0]) * f).round(), ((now[3] - now[1]) * f).round());
        p.text(r.center() + vec2(1.0, 1.0), Align2::CENTER_CENTER, &text, theme::semi(13.0), Color32::BLACK);
        p.text(r.center(), Align2::CENTER_CENTER, &text, theme::semi(13.0), WHITE);
    }


    pub fn sheet_crop(&mut self, ui: &mut Ui, w: f32) {
        let Some(shot) = self.target() else { return };
        let names = self.scene_names();
        let edit = shot.edit.clone();
        let look = self.look(shot).0;
        let base = compose::plan(shot.bg.dimensions(), &look, None).base;
        let whole = if names.is_empty() { "" } else { " · вся сцена" };
        widgets::field(ui, &format!("Формат{whole}"), 0.0);
        let key = format!("crop:{}", self.target_name().unwrap_or_default());
        if self.frame_text_for != key {
            self.frame_text_for = key;
            self.frame_text = (String::new(), String::new());
        }
        let mut text = self.frame_text.clone();
        let picked = crate::tools::frame_pick(ui, Id::unique("crop-format"), theme::FORMATS, &look.format, &mut text, base, w,
                                              engine::config::FRAME_RANGE);
        self.frame_text = text;
        if let Some(v) = picked {
            self.set_frame(&v);
        }
        if names.is_empty() {
            widgets::label(ui, "Края кадра на картинке можно тянуть мышью: так кадр обрезается.", 6.0);
        }
        widgets::field(ui, &format!("Размер{whole}"), 14.0);
        if engine::config::exact_of(&look.format).is_some() {
            widgets::label(ui, "Задан шириной и высотой кадра", 0.0);
        } else {
            let mut options: Vec<(&str, &str)> = theme::SIZES.to_vec();
            let size = look.size.clone();
            if !theme::SIZES.iter().any(|(k, _)| *k == size) {
                options.push((size.as_str(), size.as_str()));
            }
            if let Some(v) = widgets::choice(ui, Id::unique("crop-size"), &options, &size, w) {
                self.set_size(&v);
            }
        }
        widgets::field(ui, "Приближение", 14.0);
        let zoom = widgets::slider(ui, Id::unique("zoom"), 1.0, 3.0, edit.zoom, 0.05, &|v| format!("{v:.2}×"), w);
        if zoom.moved {
            self.change(|e| e.zoom = zoom.value);
        }
        widgets::field(ui, "Наклон", 14.0);
        let tilt = widgets::slider(ui, Id::unique("tilt"), -compose::TILT_MAX, compose::TILT_MAX, edit.tilt(), 1.0, &|v| format!("{v:.0}°"), w);
        if tilt.moved {
            self.change(|e| e.tilt = Some(tilt.value.round()));
        }
        let labels: &[&str] = if edit.trim.is_some() { &["По центру", "Отразить", "Без обрезки"] } else { &["По центру", "Отразить"] };
        match widgets::buttons(ui, Id::unique("crop-buttons"), labels, 12.0) {
            Some(0) => self.change(|e| e.center = [0.5, 0.5]),
            Some(1) => self.mirror_frame(),
            Some(2) => self.change(|e| e.trim = None),
            _ => {}
        }
        if !names.is_empty() {
            widgets::label(ui, "Тёмные полосы сверху и снизу — переходы между СС, чат на них не заходит.", 12.0);
            return;
        }
        let side = edit.join.as_ref().map(|j| j.side.clone()).filter(|s| compose::JOIN_SIDES.contains(&s.as_str())).unwrap_or("none".into());
        widgets::field(ui, "Расширить поле кадра", 18.0);
        if let Some(v) = widgets::choice(ui, Id::unique("field-side"), theme::SIDES, &side, w) {
            self.set_field_side(&v);
        }
        if side == "none" {
            widgets::label(ui, "Место сбоку для второго ракурса или чата, СС остаётся своего размера.", 4.0);
            return;
        }
        let join = edit.join.clone().unwrap();
        widgets::field(ui, "Насколько", 14.0);
        let size = widgets::slider(ui, Id::unique("field-size"), 10.0, 100.0, (join.size * 100.0).round(), 1.0, &|v| format!("{v:.0}%"), w);
        if size.moved {
            self.change(|e| if let Some(j) = e.join.as_mut() { j.size = size.value / 100.0 });
        }
        widgets::field(ui, "Мягкий край СС", 14.0);
        let fade = widgets::slider(ui, Id::unique("field-fade"), 0.0, 100.0, (join.fade * 100.0).round(), 1.0, &|v| format!("{v:.0}%"), w);
        if fade.moved {
            self.change(|e| if let Some(j) = e.join.as_mut() { j.fade = fade.value / 100.0 });
        }
        widgets::label(ui, "Новое место заполнено размытым продолжением СС.", 10.0);
    }

    pub fn mirror_frame(&mut self) {
        let Some(shot) = self.target() else { return };
        let look = self.look(shot).0;
        let p = compose::plan(shot.bg.dimensions(), &look, None);
        let blurs = compose::mirror_blurs(shot.edit.blurs.as_deref().unwrap_or(&[]), &p);
        self.change(|e| {
            e.mirror = !e.mirror;
            e.trim = e.trim.map(|t| [round_to(1.0 - t[2], 4), t[1], round_to(1.0 - t[0], 4), t[3]]);
            e.center = [engine::py::round_to(1.0 - e.center[0], 5), e.center[1]];
            e.tilt = Some(-e.tilt());
            if !blurs.is_empty() {
                e.blurs = Some(blurs);
            }
        });
    }

    pub fn set_field_side(&mut self, side: &str) {
        let side = side.to_string();
        self.change(|e| {
            let (size, fade) = e.join.as_ref().map(|j| (j.size, j.fade)).unwrap_or(FIELD_DEFAULT);
            e.join = Some(Join { side, size, fade, extra: Default::default() });
        });
        self.painter.forget();
    }

    pub fn set_frame(&mut self, value: &str) {
        let value = value.to_string();
        if self.scene_names().is_empty() {
            self.change(|e| {
                e.format = value;
                e.center = [0.5, 0.5];
                e.trim = None;
            });
            return;
        }
        let Some(name) = self.name() else { return };
        if let Some(shot) = self.shot.as_mut() {
            shot.edit.format = value;
        }
        self.schedule_save(&name);
        if self.previewing() {
            self.want_preview();
        }
    }

    pub fn set_size(&mut self, value: &str) {
        let value = value.to_string();
        if self.scene_names().is_empty() {
            self.change(|e| e.size = value);
            return;
        }
        let Some(name) = self.name() else { return };
        if let Some(shot) = self.shot.as_mut() {
            shot.edit.size = value;
        }
        self.schedule_save(&name);
    }
}
