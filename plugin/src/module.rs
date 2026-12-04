//! The pedal/tape "module" card, copied from the app's main.rs.
use crate::ui::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Stroke, StrokeKind};

pub struct ModuleSpec<'a> {
    pub title: &'a str,
    pub sub: &'a str,
    pub color: Color32,
}

pub fn module(ui: &mut egui::Ui, r: Rect, spec: ModuleSpec, on: &mut bool, knobs: &mut [(&str, &mut f32)], kind: Option<(&mut u8, &[&str])>) {
    let p = ui.painter().clone();
    // card shadow + card
    p.rect_filled(r.translate(vec2(4.0, 6.0)), 6.0, with_alpha(INK, 0.28));
    p.rect_filled(r, 6.0, Color32::from_rgb(244, 238, 222));
    p.rect_stroke(r, 6.0, Stroke::new(2.5_f32, INK), StrokeKind::Inside);
    // header band
    let hb = Rect::from_min_size(r.min, vec2(r.width(), 56.0));
    p.rect_filled(hb, egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, spec.color);
    // halftone dots on the band
    for iy in 0..6 {
        for ix in 0..((r.width() / 9.0) as i32) {
            let c = pos2(hb.left() + 5.0 + ix as f32 * 9.0 + (iy % 2) as f32 * 4.5, hb.top() + 6.0 + iy as f32 * 9.0);
            let rad = 0.6 + (ix as f32 / (r.width() / 9.0)) * 1.8;
            p.circle_filled(c, rad, with_alpha(INK, 0.12));
        }
    }
    p.line_segment([hb.left_bottom(), hb.right_bottom()], Stroke::new(2.5_f32, INK));
    misprint(&p, pos2(hb.left() + 12.0, hb.top() + 4.0), Align2::LEFT_TOP, spec.title, head(30.0), with_alpha(INK, 0.35), FACE);
    p.text(pos2(hb.left() + 13.0, hb.bottom() - 9.0), Align2::LEFT_CENTER, spec.sub, typew(10.5), INK);

    // circuit / stock / room selector
    if let Some((v, labels)) = kind {
        let sr = Rect::from_min_size(pos2(r.left() + 8.0, hb.bottom() + 9.0), vec2(r.width() - 16.0, 22.0));
        type_selector(ui, sr, v, labels, spec.color, spec.title);
    }
    // knobs (2 per row)
    let rad = (r.width() * 0.12).clamp(17.0, 23.0);
    let n = knobs.len();
    let rows = n.div_ceil(2);
    let top = hb.bottom() + 44.0 + rad + 12.0;
    let avail = r.bottom() - 34.0 - rad - top;
    let row_h = if rows > 1 { (avail / (rows as f32 - 1.0)).clamp(2.0 * rad + 40.0, 2.0 * rad + 70.0) } else { 0.0 };
    let enabled = *on;
    for (i, (label, val)) in knobs.iter_mut().enumerate() {
        let row = i / 2;
        let col = i % 2;
        let in_row = if row == rows - 1 && n % 2 == 1 { 1 } else { 2 };
        let x = if in_row == 1 { r.center().x } else { r.left() + r.width() * (0.27 + col as f32 * 0.46) };
        let y = top + row as f32 * row_h;
        knob(ui, pos2(x, y), rad, val, label, spec.color, enabled);
    }
    // footswitch lives in the header, top-right
    let fs = pos2(r.right() - 24.0, hb.top() + 22.0);
    if spec.title != "MASTER" {
        p.circle_filled(fs, 17.0, with_alpha(INK, 0.25));
        if footswitch(ui, fs, *on, spec.color, spec.title) {
            *on = !*on;
        }
    }
    if !*on {
        // bypassed: fade the body and slap a rubber stamp on it
        let body = Rect::from_min_max(pos2(r.left() + 2.5, hb.bottom() + 1.5), r.max - vec2(2.5, 2.5));
        p.rect_filled(body, 4.0, with_alpha(PAPER, 0.35));
        let c = pos2(body.center().x, body.top() + body.height() * 0.55);
        let g = p.layout_no_wrap("BYPASSED".into(), head(26.0), RED);
        let sz = g.size() + vec2(18.0, 6.0);
        rotated_rect(&p, c, sz, -0.18, Color32::TRANSPARENT, Stroke::new(2.5_f32, with_alpha(RED, 0.75)));
        rotated_text(&p, c, "BYPASSED", head(26.0), with_alpha(RED, 0.75), -0.18);
    }
}

