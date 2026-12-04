//! Hand-painted widgets: photocopied paper, knobs, footswitches, VU meters,
//! the cassette with spinning reels, masking-tape labels.

use eframe::egui::{
    epaint::TextShape, pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect,
    Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};
use std::f32::consts::PI;

pub const PAPER: Color32 = Color32::from_rgb(238, 230, 210);
pub const PAPER_DK: Color32 = Color32::from_rgb(222, 211, 184);
pub const INK: Color32 = Color32::from_rgb(28, 26, 23);
pub const INK_SOFT: Color32 = Color32::from_rgb(88, 80, 70);
pub const RED: Color32 = Color32::from_rgb(217, 69, 43);
pub const TEAL: Color32 = Color32::from_rgb(43, 122, 120);
pub const MUSTARD: Color32 = Color32::from_rgb(226, 166, 38);
pub const PINK: Color32 = Color32::from_rgb(226, 118, 143);
pub const BLUE: Color32 = Color32::from_rgb(60, 110, 180);
pub const PLUM: Color32 = Color32::from_rgb(122, 70, 128);
pub const PLASTIC: Color32 = Color32::from_rgb(36, 33, 30);
pub const PLASTIC_HI: Color32 = Color32::from_rgb(60, 55, 50);
pub const FACE: Color32 = Color32::from_rgb(246, 236, 206);
pub const TAPE: Color32 = Color32::from_rgb(232, 218, 170);

pub fn head(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("head".into()))
}
pub fn cond(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("cond".into()))
}
pub fn typew(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("type".into()))
}

pub fn with_alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E3779B1) ^ 0x85EBCA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B3C6D);
    x ^= x >> 12;
    (x & 0xFFFFFF) as f32 / 0xFFFFFF as f32
}

/// Photocopied paper: base colour, toner speckle and xerox streaks.
pub fn paper(p: &Painter, r: Rect) {
    p.rect_filled(r, 0.0, PAPER);
    for i in 0..1800u32 {
        let x = r.left() + hash(i * 3) * r.width();
        let y = r.top() + hash(i * 3 + 1) * r.height();
        let s = 0.4 + hash(i * 3 + 2) * 1.1;
        let a = 0.05 + hash(i * 7) * 0.22;
        p.circle_filled(pos2(x, y), s, with_alpha(INK, a));
    }
    for i in 0..14u32 {
        let y = r.top() + hash(i * 11 + 5) * r.height();
        let h = 1.0 + hash(i * 13) * 3.0;
        p.rect_filled(
            Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), h)),
            0.0,
            with_alpha(INK, 0.018 + hash(i * 17) * 0.03),
        );
    }
    // darkened photocopy edges
    for k in 0..10 {
        let a = 0.035 * (1.0 - k as f32 / 10.0);
        let inset = k as f32 * 3.0;
        p.rect_stroke(r.shrink(inset), 0.0, Stroke::new(3.0_f32, with_alpha(INK, a)), StrokeKind::Inside);
    }
}

/// Text with a two-colour misregistered print, like a cheap screenprint.
pub fn misprint(p: &Painter, pos: Pos2, anchor: Align2, text: &str, font: FontId, under: Color32, top: Color32) {
    p.text(pos + vec2(3.5, 2.5), anchor, text, font.clone(), under);
    p.text(pos, anchor, text, font, top);
}

pub fn rotated_text(p: &Painter, center: Pos2, text: &str, font: FontId, color: Color32, angle: f32) {
    let galley = p.layout_no_wrap(text.to_owned(), font, color);
    let size = galley.size();
    // rotate around center
    let half = vec2(size.x / 2.0, size.y / 2.0);
    let (s, c) = angle.sin_cos();
    let off = vec2(half.x * c - half.y * s, half.x * s + half.y * c);
    let pos = center - off;
    p.add(Shape::Text(TextShape::new(pos, galley, color).with_angle(angle)));
}

pub fn rotated_rect(p: &Painter, center: Pos2, size: Vec2, angle: f32, fill: Color32, stroke: Stroke) {
    let (s, c) = angle.sin_cos();
    let h = size / 2.0;
    let pts = [vec2(-h.x, -h.y), vec2(h.x, -h.y), vec2(h.x, h.y), vec2(-h.x, h.y)]
        .iter()
        .map(|v| center + vec2(v.x * c - v.y * s, v.x * s + v.y * c))
        .collect();
    p.add(Shape::convex_polygon(pts, fill, stroke));
}

/// A strip of masking tape with typewritten text.
pub fn tape_label(p: &Painter, center: Pos2, text: &str, size: f32, angle: f32) {
    let g = p.layout_no_wrap(text.to_owned(), typew(size), INK);
    let w = g.size().x + 22.0;
    let h = g.size().y + 8.0;
    rotated_rect(p, center + vec2(1.5, 2.0), vec2(w, h), angle, with_alpha(INK, 0.12), Stroke::NONE);
    rotated_rect(p, center, vec2(w, h), angle, with_alpha(TAPE, 0.93), Stroke::NONE);
    rotated_text(p, center, text, typew(size), INK, angle);
}

pub fn screw(p: &Painter, c: Pos2, r: f32, angle: f32) {
    p.circle_filled(c, r, Color32::from_gray(150));
    p.circle_stroke(c, r, Stroke::new(1.0_f32, Color32::from_gray(70)));
    let d = vec2(angle.cos(), angle.sin()) * r * 0.75;
    p.line_segment([c - d, c + d], Stroke::new(1.5_f32, Color32::from_gray(60)));
}

pub fn arc_points(c: Pos2, r: f32, a0: f32, a1: f32, n: usize) -> Vec<Pos2> {
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

/// Chunky pedal knob. Returns the response; value is 0..1.
pub fn knob(ui: &mut Ui, center: Pos2, radius: f32, value: &mut f32, label: &str, accent: Color32, enabled: bool) -> Response {
    let rect = Rect::from_center_size(center + vec2(0.0, 8.0), vec2(radius * 2.6, radius * 2.0 + 34.0));
    let id = ui.id().with(label).with((center.x as i32, center.y as i32));
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let d = resp.drag_delta();
        *value = (*value - d.y * if fine { 0.0012 } else { 0.006 } + d.x * 0.002).clamp(0.0, 1.0);
    }
    if resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            *value = (*value + scroll * 0.002).clamp(0.0, 1.0);
        }
    }
    if resp.double_clicked() {
        *value = 0.5;
    }
    let p = ui.painter();
    let a0 = PI * 0.75;
    let sweep = PI * 1.5;
    let ang = a0 + sweep * *value;
    let dim = if enabled { 1.0 } else { 0.6 };

    // scale dots 0..10
    for i in 0..=10 {
        let a = a0 + sweep * i as f32 / 10.0;
        let pt = center + vec2(a.cos(), a.sin()) * (radius + 9.0);
        p.circle_filled(pt, if i % 5 == 0 { 2.0 } else { 1.2 }, with_alpha(INK, 0.8 * dim));
    }
    // value arc
    p.add(Shape::line(arc_points(center, radius + 4.5, a0, ang, 40), Stroke::new(3.0_f32, with_alpha(accent, dim))));
    // shadow
    p.circle_filled(center + vec2(2.5, 3.5), radius, with_alpha(INK, 0.28));
    // knurled skirt
    p.circle_filled(center, radius, INK);
    for i in 0..28 {
        let a = ang + i as f32 * 2.0 * PI / 28.0;
        let o = center + vec2(a.cos(), a.sin()) * radius;
        let inn = center + vec2(a.cos(), a.sin()) * (radius - 3.5);
        p.line_segment([inn, o], Stroke::new(1.2_f32, Color32::from_gray(80)));
    }
    // cap
    let cap = radius * 0.68;
    p.circle_filled(center, cap, if resp.hovered() || resp.dragged() { Color32::from_gray(48) } else { Color32::from_gray(34) });
    p.circle_stroke(center, cap, Stroke::new(1.0_f32, Color32::from_gray(90)));
    p.circle_filled(center + vec2(-cap * 0.3, -cap * 0.35), cap * 0.35, with_alpha(Color32::WHITE, 0.05));
    // pointer
    let dir = vec2(ang.cos(), ang.sin());
    p.line_segment([center + dir * cap * 0.15, center + dir * (radius - 1.0)], Stroke::new(3.0_f32, with_alpha(FACE, dim)));
    // label
    p.text(center + vec2(0.0, radius + 15.0), Align2::CENTER_CENTER, label, cond(13.0), with_alpha(INK, dim));
    if resp.hovered() || resp.dragged() {
        let txt = format!("{:.1}", *value * 10.0);
        let r = Rect::from_center_size(center + vec2(0.0, -radius - 15.0), vec2(34.0, 18.0));
        p.rect_filled(r, 3.0, INK);
        p.text(r.center(), Align2::CENTER_CENTER, txt, typew(13.0), FACE);
    }
    resp
}

/// Stomp switch with LED. Returns true when clicked.
pub fn footswitch(ui: &mut Ui, center: Pos2, on: bool, accent: Color32, id_salt: &str) -> bool {
    let rect = Rect::from_center_size(center, vec2(34.0, 34.0));
    let resp = ui.interact(rect, ui.id().with(id_salt).with("fs"), Sense::click());
    let p = ui.painter();
    p.circle_filled(center + vec2(2.0, 3.0), 13.0, with_alpha(INK, 0.3));
    p.circle_filled(center, 13.0, Color32::from_gray(if resp.is_pointer_button_down_on() { 120 } else { 175 }));
    p.circle_stroke(center, 13.0, Stroke::new(1.5_f32, Color32::from_gray(70)));
    p.circle_filled(center, 8.5, Color32::from_gray(205));
    p.circle_stroke(center, 8.5, Stroke::new(1.0_f32, Color32::from_gray(110)));
    // LED
    let led = center + vec2(-24.0, 0.0);
    if on {
        p.circle_filled(led, 9.0, with_alpha(accent, 0.25));
        p.circle_filled(led, 5.0, accent);
        p.circle_filled(led + vec2(-1.5, -1.5), 1.6, with_alpha(Color32::WHITE, 0.7));
    } else {
        p.circle_filled(led, 5.0, Color32::from_gray(70));
    }
    p.circle_stroke(led, 5.0, Stroke::new(1.0_f32, INK));
    resp.clicked()
}

/// A typewritten sticker button.
pub fn sticker_button(ui: &mut Ui, rect: Rect, text: &str, fill: Color32, fg: Color32, active: bool) -> Response {
    let resp = ui.interact(rect, ui.id().with(text).with("stk"), Sense::click());
    let p = ui.painter();
    let lift = if resp.is_pointer_button_down_on() { 1.0 } else if resp.hovered() { -1.5 } else { 0.0 };
    let r = rect.translate(vec2(0.0, lift));
    p.rect_filled(rect.translate(vec2(3.0, 4.0)), 3.0, with_alpha(INK, 0.35));
    let (f, t) = if active { (INK, FACE) } else { (fill, fg) };
    p.rect_filled(r, 3.0, f);
    p.rect_stroke(r, 3.0, Stroke::new(2.0_f32, INK), StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, text, cond(15.0), t);
    resp
}

/// Analog VU meter. `db` is the reading in VU dB.
pub fn vu_meter(p: &Painter, r: Rect, db: f32, peak: bool, label: &str) {
    p.rect_filled(r.translate(vec2(3.0, 4.0)), 6.0, with_alpha(INK, 0.4));
    p.rect_filled(r, 6.0, PLASTIC);
    let face = r.shrink(7.0);
    p.rect_filled(face, 3.0, FACE);
    // warm backlight gradient
    for k in 0..12 {
        let t = k as f32 / 12.0;
        p.rect_filled(
            Rect::from_min_size(pos2(face.left(), face.top() + face.height() * t), vec2(face.width(), face.height() / 12.0 + 1.0)),
            0.0,
            with_alpha(MUSTARD, 0.10 * (1.0 - t)),
        );
    }
    let pivot = pos2(face.center().x, face.bottom() + face.height() * 0.32);
    let rad = face.height() * 1.05;
    let map = |d: f32| -> f32 {
        let t = ((d + 20.0) / 23.0).clamp(0.0, 1.0);
        let t = t.powf(1.6);
        -PI / 2.0 - 0.75 + t * 1.5
    };
    // scale arc
    p.add(Shape::line(arc_points(pivot, rad * 0.78, map(-20.0), map(0.0), 30), Stroke::new(2.0_f32, INK)));
    p.add(Shape::line(arc_points(pivot, rad * 0.78, map(0.0), map(3.0), 10), Stroke::new(5.0_f32, RED)));
    for d in [-20.0f32, -10.0, -7.0, -5.0, -3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0] {
        let a = map(d);
        let dir = vec2(a.cos(), a.sin());
        let col = if d > 0.0 { RED } else { INK };
        p.line_segment([pivot + dir * rad * 0.78, pivot + dir * rad * 0.86], Stroke::new(1.5_f32, col));
        if [-20.0, -10.0, -5.0, -3.0, 0.0, 3.0].contains(&d) {
            let txt = if d > 0.0 { format!("+{}", d as i32) } else { format!("{}", d.abs() as i32) };
            p.text(pivot + dir * rad * 0.95, Align2::CENTER_CENTER, txt, typew(11.0), col);
        }
    }
    p.text(pos2(face.center().x, face.bottom() - 22.0), Align2::CENTER_CENTER, "VU", head(24.0), INK);
    p.text(pos2(face.left() + 8.0, face.bottom() - 10.0), Align2::LEFT_CENTER, label, typew(10.0), INK_SOFT);
    // needle (clipped to the face)
    let a = map(db);
    let dir = vec2(a.cos(), a.sin());
    let tip = pivot + dir * rad * 0.9;
    let clip = p.with_clip_rect(face);
    clip.line_segment([pivot + vec2(2.0, 2.0), tip + vec2(2.0, 2.0)], Stroke::new(1.5_f32, with_alpha(INK, 0.25)));
    clip.line_segment([pivot, tip], Stroke::new(1.8_f32, INK));
    // peak LED
    let led = pos2(face.right() - 12.0, face.top() + 12.0);
    p.circle_filled(led, 5.0, if peak { RED } else { Color32::from_gray(140) });
    if peak {
        p.circle_filled(led, 10.0, with_alpha(RED, 0.3));
    }
    p.text(led + vec2(-10.0, 0.0), Align2::RIGHT_CENTER, "PEAK", typew(9.0), INK_SOFT);
    // glass
    p.rect_filled(Rect::from_min_size(face.min, vec2(face.width(), face.height() * 0.4)), 3.0, with_alpha(Color32::WHITE, 0.06));
}

/// The cassette shell with reels. `progress` 0..1, `angle` reel rotation.
pub fn cassette(p: &Painter, r: Rect, progress: f32, angle_l: f32, angle_r: f32, title: &str, sub: &str, wobble: f32) {
    let rr = CornerRadius::same(10);
    // shadow
    p.rect_filled(r.translate(vec2(5.0, 7.0)), rr, with_alpha(Color32::BLACK, 0.45));
    // shell (smoke plastic)
    p.rect_filled(r, rr, Color32::from_rgb(52, 48, 46));
    p.rect_stroke(r, rr, Stroke::new(1.5_f32, Color32::from_rgb(90, 84, 78)), StrokeKind::Inside);
    for c in [r.left_top() + vec2(12.0, 12.0), r.right_top() + vec2(-12.0, 12.0), r.left_bottom() + vec2(12.0, -12.0), r.right_bottom() + vec2(-12.0, -12.0)] {
        screw(p, c, 4.5, 0.6);
    }
    // label
    let label = Rect::from_min_max(r.left_top() + vec2(24.0, 14.0), r.right_bottom() - vec2(24.0, r.height() * 0.26));
    p.rect_filled(label, 4.0, FACE);
    let band = Rect::from_min_size(pos2(label.left(), label.top() + label.height() * 0.30), vec2(label.width(), label.height() * 0.42));
    p.rect_filled(Rect::from_min_size(band.min, vec2(band.width(), band.height() / 3.0)), 0.0, RED);
    p.rect_filled(Rect::from_min_size(band.min + vec2(0.0, band.height() / 3.0), vec2(band.width(), band.height() / 3.0)), 0.0, MUSTARD);
    p.rect_filled(Rect::from_min_size(band.min + vec2(0.0, band.height() * 2.0 / 3.0), vec2(band.width(), band.height() / 3.0)), 0.0, TEAL);
    // handwritten-ish title on the ruled lines
    for k in 0..2 {
        let y = label.top() + 12.0 + k as f32 * 15.0;
        p.line_segment([pos2(label.left() + 40.0, y + 9.0), pos2(label.right() - 12.0, y + 9.0)], Stroke::new(0.8_f32, with_alpha(BLUE, 0.5)));
    }
    p.text(pos2(label.left() + 12.0, label.top() + 13.0), Align2::LEFT_CENTER, "A", head(24.0), RED);
    rotated_text(p, pos2(label.left() + 44.0 + (title.len().min(30) as f32) * 4.2, label.top() + 14.0), title, typew(15.0), BLUE, -0.015);
    p.text(pos2(label.left() + 44.0, label.top() + 31.0), Align2::LEFT_CENTER, sub, typew(11.0), INK_SOFT);
    p.text(pos2(label.right() - 10.0, label.bottom() - 10.0), Align2::RIGHT_CENTER, "C-60  ·  TYPE I  ·  NORMAL BIAS", typew(9.5), INK_SOFT);

    // window
    let win = Rect::from_center_size(pos2(r.center().x, band.center().y), vec2(r.width() * 0.56, band.height() * 1.05));
    p.rect_filled(win, 14.0, Color32::from_rgb(24, 22, 21));
    let hub_l = pos2(win.left() + win.height() * 0.62, win.center().y);
    let hub_r = pos2(win.right() - win.height() * 0.62, win.center().y);
    let rmin = win.height() * 0.24;
    let rmax = win.height() * 0.62;
    let pack_l = rmin + (rmax - rmin) * (1.0 - progress).sqrt();
    let pack_r = rmin + (rmax - rmin) * progress.sqrt();
    let clip = p.with_clip_rect(win.shrink(2.0));
    for (c, rad) in [(hub_l, pack_l), (hub_r, pack_r)] {
        clip.circle_filled(c, rad, Color32::from_rgb(70, 46, 30));
        for k in 1..5 {
            clip.circle_stroke(c, rad * (k as f32 / 5.0).sqrt(), Stroke::new(0.6_f32, with_alpha(Color32::BLACK, 0.3)));
        }
        clip.circle_stroke(c, rad, Stroke::new(1.0_f32, Color32::from_rgb(110, 75, 50)));
    }
    // tape path across bottom
    clip.line_segment([hub_l + vec2(0.0, pack_l), hub_r + vec2(0.0, pack_r)], Stroke::new(2.0_f32, Color32::from_rgb(70, 46, 30)));
    p.rect_stroke(win, 14.0, Stroke::new(2.0_f32, Color32::from_rgb(110, 104, 96)), StrokeKind::Inside);
    // hubs
    for (c, a) in [(hub_l, angle_l), (hub_r, angle_r)] {
        let hr = rmin * 0.92;
        p.circle_filled(c, hr, FACE);
        p.circle_stroke(c, hr, Stroke::new(1.0_f32, INK_SOFT));
        for k in 0..6 {
            let aa = a + k as f32 * PI / 3.0;
            let d = vec2(aa.cos(), aa.sin());
            p.line_segment([c + d * hr * 0.42, c + d * hr * 0.98], Stroke::new(3.0_f32, Color32::from_gray(120)));
        }
        p.circle_filled(c, hr * 0.42, Color32::from_rgb(24, 22, 21));
        for k in 0..6 {
            let aa = a + PI / 6.0 + k as f32 * PI / 3.0;
            let d = vec2(aa.cos(), aa.sin());
            p.line_segment([c + d * hr * 0.2, c + d * hr * 0.42], Stroke::new(2.5_f32, FACE));
        }
    }
    // trapezoid bottom (head area)
    let bt = r.bottom() - 4.0;
    let tp = r.bottom() - r.height() * 0.21;
    let pts = vec![pos2(r.left() + r.width() * 0.2, bt), pos2(r.left() + r.width() * 0.25, tp), pos2(r.right() - r.width() * 0.25, tp), pos2(r.right() - r.width() * 0.2, bt)];
    p.add(Shape::convex_polygon(pts, Color32::from_rgb(44, 40, 38), Stroke::new(1.0_f32, Color32::from_rgb(90, 84, 78))));
    for k in 0..4 {
        let x = r.left() + r.width() * (0.32 + k as f32 * 0.12);
        p.circle_filled(pos2(x, (bt + tp) / 2.0 + 2.0), 4.0, Color32::from_rgb(20, 19, 18));
    }
    let _ = wobble;
}

/// Transport key, Portastudio style.
pub fn transport_key(ui: &mut Ui, rect: Rect, icon: &str, label: &str, lit: bool, accent: Color32) -> Response {
    let resp = ui.interact(rect, ui.id().with(label).with("tk"), Sense::click());
    let p = ui.painter();
    let down = resp.is_pointer_button_down_on() || lit;
    let r = if down { rect.translate(vec2(0.0, 2.0)) } else { rect };
    p.rect_filled(rect.translate(vec2(0.0, 5.0)), 4.0, Color32::from_rgb(12, 11, 10));
    p.rect_filled(r, 4.0, if resp.hovered() { Color32::from_gray(222) } else { Color32::from_gray(205) });
    p.rect_filled(Rect::from_min_size(r.min, vec2(r.width(), 5.0)), 4.0, Color32::from_gray(240));
    p.rect_stroke(r, 4.0, Stroke::new(1.0_f32, Color32::from_gray(90)), StrokeKind::Inside);
    let ic = pos2(r.center().x, r.top() + r.height() * 0.42);
    let col = if lit { accent } else { INK };
    draw_icon(p, ic, icon, col);
    p.text(pos2(r.center().x, r.bottom() - 10.0), Align2::CENTER_CENTER, label, typew(10.0), INK_SOFT);
    if lit {
        p.rect_filled(Rect::from_min_size(pos2(r.left() + 6.0, r.top() + 8.0), vec2(6.0, 6.0)), 1.0, accent);
    }
    resp
}

fn draw_icon(p: &Painter, c: Pos2, icon: &str, col: Color32) {
    let s = 7.0;
    match icon {
        "play" => {
            p.add(Shape::convex_polygon(vec![c + vec2(-s * 0.7, -s), c + vec2(s, 0.0), c + vec2(-s * 0.7, s)], col, Stroke::NONE));
        }
        "pause" => {
            p.rect_filled(Rect::from_center_size(c + vec2(-4.0, 0.0), vec2(4.0, 2.0 * s)), 0.0, col);
            p.rect_filled(Rect::from_center_size(c + vec2(4.0, 0.0), vec2(4.0, 2.0 * s)), 0.0, col);
        }
        "stop" => {
            p.rect_filled(Rect::from_center_size(c, vec2(2.0 * s * 0.85, 2.0 * s * 0.85)), 1.0, col);
        }
        "rew" => {
            for dx in [-s * 0.9, s * 0.4] {
                let o = c + vec2(dx, 0.0);
                p.add(Shape::convex_polygon(vec![o + vec2(s * 0.6, -s * 0.8), o + vec2(s * 0.6, s * 0.8), o + vec2(-s * 0.6, 0.0)], col, Stroke::NONE));
            }
        }
        "loop" => {
            p.add(Shape::line(arc_points(c, s, 0.3, 2.0 * PI - 0.3, 24), Stroke::new(2.5_f32, col)));
            p.add(Shape::convex_polygon(vec![c + vec2(s + 4.0, -2.0), c + vec2(s - 4.0, -2.0), c + vec2(s, 4.0)], col, Stroke::NONE));
        }
        "mic" => {
            p.rect_filled(Rect::from_center_size(c + vec2(0.0, -2.0), vec2(8.0, 12.0)), 4.0, col);
            p.add(Shape::line(arc_points(c + vec2(0.0, -1.0), 7.0, 0.0, PI, 14), Stroke::new(2.0_f32, col)));
            p.line_segment([c + vec2(0.0, 6.0), c + vec2(0.0, 9.0)], Stroke::new(2.0_f32, col));
        }
        "ff" => {
            for dx in [-s * 0.4, s * 0.9] {
                let o = c + vec2(dx, 0.0);
                p.add(Shape::convex_polygon(vec![o + vec2(-s * 0.6, -s * 0.8), o + vec2(s * 0.6, 0.0), o + vec2(-s * 0.6, s * 0.8)], col, Stroke::NONE));
            }
        }
        "brake" => {
            // a reel slowing down: arc with a stop bar
            p.add(Shape::line(arc_points(c + vec2(-2.0, 0.0), s * 0.9, -2.4, 1.6, 18), Stroke::new(2.5_f32, col)));
            p.rect_filled(Rect::from_center_size(c + vec2(s * 0.9, 0.0), vec2(3.0, s * 1.6)), 0.0, col);
        }
        "bypass" => {
            p.circle_stroke(c, s, Stroke::new(2.0_f32, col));
            p.line_segment([c + vec2(-s, s), c + vec2(s, -s)], Stroke::new(2.0_f32, col));
        }
        _ => {}
    }
}

/// Little row of typewritten tabs to pick a circuit / tape stock / room. Returns true when changed.
pub fn type_selector(ui: &mut Ui, r: Rect, value: &mut u8, labels: &[&str], accent: Color32, id_salt: &str) -> bool {
    let n = labels.len().max(1);
    let seg = r.width() / n as f32;
    let p = ui.painter().clone();
    p.rect_filled(r.translate(vec2(1.5, 2.0)), 3.0, with_alpha(INK, 0.25));
    p.rect_filled(r, 3.0, Color32::from_rgb(226, 216, 190));
    let mut changed = false;
    for (i, l) in labels.iter().enumerate() {
        let sr = Rect::from_min_size(pos2(r.left() + i as f32 * seg, r.top()), vec2(seg, r.height()));
        let resp = ui.interact(sr, ui.id().with(id_salt).with(("ty", i)), Sense::click());
        let sel = *value as usize == i;
        if sel {
            p.rect_filled(sr.shrink(1.5), 2.0, INK);
        } else if resp.hovered() {
            p.rect_filled(sr.shrink(1.5), 2.0, with_alpha(accent, 0.3));
        }
        let size = if l.len() > 6 { 8.5 } else { 10.0 };
        p.text(sr.center(), Align2::CENTER_CENTER, *l, typew(size), if sel { accent_on_ink(accent) } else { INK });
        if i > 0 {
            p.line_segment([pos2(sr.left(), sr.top() + 4.0), pos2(sr.left(), sr.bottom() - 4.0)], Stroke::new(1.0_f32, with_alpha(INK, 0.3)));
        }
        if resp.clicked() && !sel {
            *value = i as u8;
            changed = true;
        }
    }
    p.rect_stroke(r, 3.0, Stroke::new(1.5_f32, INK), StrokeKind::Inside);
    changed
}

fn accent_on_ink(c: Color32) -> Color32 {
    // dark accents vanish on ink; lift them
    let l = c.r() as u32 + c.g() as u32 + c.b() as u32;
    if l < 300 {
        FACE
    } else {
        c
    }
}
