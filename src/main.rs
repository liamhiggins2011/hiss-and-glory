mod audio;
mod demo;
mod dsp;
mod listen;
mod presets;
mod ui;

use audio::Engine;
use dsp::{Params, Rng};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontData, FontDefinitions, FontFamily, Rect, Sense, Shape, Stroke, StrokeKind};
use presets::PRESETS;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use ui::*;

struct App {
    engine: Engine,
    params: Params,
    preset: usize,
    edited: bool,
    angle_l: f32,
    angle_r: f32,
    vu: [f32; 2],
    peak_hold: [f32; 2],
    scope: Vec<f32>,
    gr_db: f32,
    source_name: String,
    status: String,
    export_result: Arc<Mutex<Option<String>>>,
    exporting: bool,
    jobs: Arc<Mutex<Vec<Job>>>,
    busy: Option<&'static str>,
    screenshot: Option<PathBuf>,
    frame: u32,
    shot_sent: bool,
    rng: Rng,
    page: u8,
    t: f32,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<PathBuf>) -> Self {
        install_fonts(&cc.egui_ctx);
        let engine = Engine::new(screenshot.is_none());
        let mut status = engine.status.clone();
        if screenshot.is_some() {
            let mut s = engine.shared.lock().unwrap();
            s.playing = true;
            s.seek = Some((s.buffer.len() / 2) * 38 / 100);
        }
        if status.is_empty() {
            status = "READY".into();
        }
        App {
            engine,
            params: PRESETS[0].params,
            preset: 0,
            edited: false,
            angle_l: 0.0,
            angle_r: 0.7,
            vu: [-20.0; 2],
            peak_hold: [0.0; 2],
            scope: vec![0.0; audio::SCOPE_LEN],
            gr_db: 0.0,
            source_name: "demo: \"garage loop #7\"".into(),
            status,
            export_result: Arc::new(Mutex::new(None)),
            exporting: false,
            jobs: Arc::new(Mutex::new(Vec::new())),
            busy: None,
            screenshot,
            frame: 0,
            shot_sent: false,
            rng: Rng::new(777),
            page: if std::env::args().any(|a| a == "--side-b") { 1 } else { 0 },
            t: 0.0,
        }
    }

    /// Load a dropped/picked file in the background so the window never freezes.
    fn load(&mut self, path: PathBuf) {
        self.start_job("LOADING TAPE…", None, move |sr| {
            let buf = audio::load_wav(&path, sr).map_err(|e| format!("COULDN'T LOAD: {e} (WAV files only)"))?;
            Ok(Job::Loaded { name: stem(&path), path, buf })
        });
    }

    /// Run a file dialog + work on a background thread. A panic inside becomes a status
    /// message instead of taking the whole app down.
    fn start_job(&mut self, label: &'static str, pick: Option<(&'static str, bool)>, work: impl FnOnce(f32) -> Result<Job, String> + Send + 'static) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(label);
        self.status = label.to_string();
        let jobs = self.jobs.clone();
        let sr = self.engine.sr;
        std::thread::spawn(move || {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                let _ = pick;
                work(sr)
            }));
            let job = match res {
                Ok(Ok(j)) => j,
                Ok(Err(msg)) => Job::Failed(msg),
                Err(_) => Job::Failed("That file tripped the machine up (it may be damaged or an unusual WAV). Nothing was changed.".into()),
            };
            jobs.lock().unwrap().push(job);
        });
    }

    fn pick_and_load(&mut self) {
        self.start_job("PICK A WAV TO LOAD…", None, move |sr| {
            let Some(path) = rfd::FileDialog::new().set_title("Load a track (WAV)").add_filter("WAV audio", &["wav", "WAV"]).set_directory(dirs_music()).pick_file() else {
                return Err("LOAD CANCELLED".into());
            };
            let buf = audio::load_wav(&path, sr).map_err(|e| format!("COULDN'T LOAD: {e} (WAV files only)"))?;
            Ok(Job::Loaded { name: stem(&path), path, buf })
        });
    }

    fn pick_and_match(&mut self) {
        self.start_job("PICK A RECORD TO MATCH…", None, move |sr| {
            let Some(path) = rfd::FileDialog::new().set_title("Match a record you own (WAV)").add_filter("WAV audio", &["wav", "WAV"]).set_directory(dirs_music()).pick_file() else {
                return Err("MATCH CANCELLED".into());
            };
            let buf = audio::load_wav(&path, sr).map_err(|e| format!("COULDN'T MATCH: {e} (WAV files only)"))?;
            let analysis = listen::analyze(&buf, sr);
            Ok(Job::Matched { name: stem(&path), analysis })
        });
    }

    fn finish_jobs(&mut self) {
        let done: Vec<Job> = std::mem::take(&mut *self.jobs.lock().unwrap());
        for job in done {
            self.busy = None;
            match job {
                Job::Loaded { name, path, buf } => {
                    let mut s = self.engine.shared.lock().unwrap();
                    s.buffer = Arc::new(buf);
                    s.seek = Some(0);
                    s.pos = 0;
                    s.playing = true;
                    self.source_name = name;
                    self.status = format!("LOADED {}", path.display());
                }
                Job::Matched { name, analysis } => {
                    analysis.apply(&mut self.params);
                    self.edited = true;
                    self.status = format!("MATCHED \"{name}\": {}", analysis.summary());
                }
                Job::Failed(msg) => self.status = msg,
            }
        }
    }

    fn export(&mut self) {
        if self.exporting {
            return;
        }
        let default_name = format!("{} [hiss and glory].wav", self.source_name.replace(['"', ':', '#', '/'], "").trim());
        let dir = dirs_music();
        let buf = self.engine.shared.lock().unwrap().buffer.clone();
        let (sr, params, out) = (self.engine.sr, self.params, self.export_result.clone());
        self.exporting = true;
        self.status = "CHOOSE WHERE TO SAVE…".into();
        std::thread::spawn(move || {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                let Some(path) = rfd::FileDialog::new().set_directory(&dir).set_file_name(&default_name).add_filter("WAV audio", &["wav"]).save_file() else {
                    return "EXPORT CANCELLED".to_string();
                };
                match audio::export(&buf, sr, params, &path) {
                    Ok(()) => format!("DUBBED → {}", path.display()),
                    Err(e) => format!("EXPORT FAILED: {e}"),
                }
            }));
            *out.lock().unwrap() = Some(res.unwrap_or_else(|_| "EXPORT FAILED: something went wrong writing the file".into()));
        });
    }

    fn shuffle(&mut self) {
        let mut r = || (self.rng.next_f() + 1.0) * 0.5;
        let p = &mut self.params;
        p.fuzz_on = r() > 0.3;
        p.drive = r();
        p.tone = 0.3 + r() * 0.6;
        p.fuzz_blend = 0.4 + r() * 0.6;
        p.saturation = r();
        p.wow = r() * 0.7;
        p.flutter = r() * 0.6;
        p.hiss = r() * 0.7;
        p.dub_on = r() > 0.4;
        p.generations = r();
        p.dropouts = r() * 0.5;
        p.bits = r() * 0.6;
        p.downsample = r() * 0.4;
        p.box_on = r() > 0.4;
        p.bandwidth = r() * 0.8;
        p.crunch = r();
        p.mono = r();
        p.honk = r();
        p.space_on = r() > 0.3;
        p.slap = r();
        p.feedback = r() * 0.6;
        p.spring = r();
        p.space_mix = r() * 0.6;
        p.squash = r();
        p.pump = r();
        let pick = |v: f32, n: u8| ((v * n as f32) as u8).min(n - 1);
        p.fuzz_type = pick(r(), 4);
        p.tape_type = pick(r(), 4);
        p.box_type = pick(r(), 4);
        p.space_type = pick(r(), 4);
        p.quack_on = r() > 0.75;
        p.quack_type = pick(r(), 2);
        p.q_sens = r();
        p.q_reso = r() * 0.8;
        p.q_range = r();
        p.warble_on = r() > 0.6;
        p.warble_type = pick(r(), 3);
        p.w_rate = r() * 0.6;
        p.w_depth = r();
        p.w_mix = 0.3 + r() * 0.5;
        p.trem_on = r() > 0.75;
        p.t_rate = r();
        p.t_depth = r() * 0.8;
        p.t_shape = r();
        self.edited = true;
        self.status = "SHUFFLED — every tape is somebody's favourite".into();
    }
}

enum Job {
    Loaded { name: String, path: PathBuf, buf: Vec<f32> },
    Matched { name: String, analysis: listen::Analysis },
    Failed(String),
}

fn stem(p: &std::path::Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

fn dirs_music() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let m = home.join("Music");
    if m.is_dir() {
        m
    } else {
        home
    }
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("head".into(), Arc::new(FontData::from_static(include_bytes!("../assets/NotoSans-ExtraCondensedBlack.ttf"))));
    fonts.font_data.insert("cond".into(), Arc::new(FontData::from_static(include_bytes!("../assets/NotoSans-CondensedBold.ttf"))));
    fonts.font_data.insert("type".into(), Arc::new(FontData::from_static(include_bytes!("../assets/NimbusMonoPS-Bold.otf"))));
    let fallback: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (fam, first) in [("head", "head"), ("cond", "cond"), ("type", "type")] {
        let mut v = vec![first.to_string()];
        v.extend(fallback.iter().cloned());
        fonts.families.insert(FontFamily::Name(fam.into()), v);
    }
    fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "cond".into());
    fonts.families.get_mut(&FontFamily::Monospace).unwrap().insert(0, "type".into());
    ctx.set_fonts(fonts);
}

struct ModuleSpec<'a> {
    title: &'a str,
    sub: &'a str,
    color: Color32,
}

fn module(ui: &mut egui::Ui, r: Rect, spec: ModuleSpec, on: &mut bool, knobs: &mut [(&str, &mut f32)], kind: Option<(&mut u8, &[&str])>) {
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

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dt = if self.screenshot.is_some() { 1.0 / 60.0 } else { ctx.input(|i| i.stable_dt).min(0.1) };
        self.t += dt;
        self.frame += 1;

        // ---- screenshot plumbing ----
        if let Some(path) = self.screenshot.clone() {
            if self.frame >= 120 && !self.shot_sent {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                self.shot_sent = true;
            }
            let shot = ctx.input(|i| {
                i.raw.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })
            });
            if let Some(img) = shot {
                if let Err(e) = save_png(&path, &img) {
                    eprintln!("screenshot failed: {e}");
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        // ---- engine sync ----
        self.engine.tick_silent(dt);
        self.finish_jobs();
        if let Some(msg) = self.export_result.lock().unwrap().take() {
            self.status = msg;
            self.exporting = false;
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if let Some(p) = dropped.into_iter().next() {
            self.load(p);
        }
        let hovering_file = ctx.input(|i| !i.raw.hovered_files.is_empty());

        let m = self.engine.take_meters();
        let (playing, looping, live, bypass, pos, nframes, braking, brake_env) = {
            let s = self.engine.shared.lock().unwrap();
            (s.playing, s.looping, s.live, s.bypass, s.pos, s.buffer.len() / 2, s.brake, s.brake_env)
        };
        let progress = if nframes > 0 { pos as f32 / nframes as f32 } else { 0.0 };
        let k = 1.0 - (-dt / 0.11).exp();
        for i in 0..2 {
            let db = 20.0 * m.rms[i].max(1e-5).log10() + 6.0;
            let target = if m.rms[i] > 0.0 { db } else { -25.0 };
            self.vu[i] += (target - self.vu[i]) * k;
            if m.peak[i] > 0.97 {
                self.peak_hold[i] = 0.35;
            }
            self.peak_hold[i] = (self.peak_hold[i] - dt).max(0.0);
        }
        if m.scope.iter().any(|v| *v != 0.0) || !playing {
            self.scope = m.scope.clone();
        }
        self.gr_db += (m.gr_db - self.gr_db) * k;
        if playing || live {
            let wob = 1.0 + self.params.wow * 0.25 * (self.t * 2.6).sin();
            let wob = wob * (0.5 + self.params.speed) * if braking { brake_env * brake_env } else { 1.0 };
            self.angle_l += dt * wob * 2.4 / (0.35 + 0.65 * (1.0 - progress).sqrt());
            self.angle_r += dt * wob * 2.4 / (0.35 + 0.65 * progress.sqrt());
        }

        let before = self.params;
        let mut set_playing: Option<bool> = None;
        let mut set_loop: Option<bool> = None;
        let mut set_live: Option<bool> = None;
        let mut set_bypass: Option<bool> = None;
        let mut seek: Option<usize> = None;
        let mut want_load = false;
        let mut want_match = false;
        let mut want_export = false;
        let mut want_shuffle = false;
        let mut want_brake = false;
        let mut pick_preset: Option<usize> = None;

        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let full = ui.max_rect();
            let p = ui.painter().clone();
            paper(&p, full);
            let mg = 22.0;
            let w = full.width();
            let h = full.height();

            // ================= HEADER =================
            misprint(&p, pos2(mg, 6.0), Align2::LEFT_TOP, "HISS & GLORY", head(72.0), RED, INK);
            p.text(
                pos2(mg + 2.0, 104.0),
                Align2::LEFT_CENTER,
                "FOUR-TRACK FUZZ TAPE MACHINE  ·  for basement records, bedroom anthems & beach-party blowouts",
                typew(13.5),
                INK_SOFT,
            );
            // stamp
            let stamp_c = pos2(mg + 470.0, 44.0);
            p.circle_stroke(stamp_c, 30.0, Stroke::new(2.5_f32, with_alpha(TEAL, 0.85)));
            p.circle_stroke(stamp_c, 24.0, Stroke::new(1.0_f32, with_alpha(TEAL, 0.85)));
            rotated_text(&p, stamp_c + vec2(0.0, -6.0), "VOL. 1", cond(13.0), with_alpha(TEAL, 0.9), -0.3);
            rotated_text(&p, stamp_c + vec2(2.0, 8.0), "LO-FI", head(16.0), with_alpha(TEAL, 0.9), -0.3);

            let bw = 150.0;
            let r_export = Rect::from_min_size(pos2(w - mg - bw, 26.0), vec2(bw, 40.0));
            let r_load = r_export.translate(vec2(-bw - 14.0, 0.0));
            if sticker_button(ui, r_load, "LOAD TRACK", FACE, INK, false).clicked() {
                want_load = true;
            }
            let ex_label = if self.exporting { "DUBBING…" } else { "EXPORT TAPE" };
            let label_busy = self.busy;
            if sticker_button(ui, r_export, ex_label, RED, FACE, false).clicked() {
                want_export = true;
            }
            let r_shuf = r_load.translate(vec2(-124.0, 0.0));
            let r_shuf = Rect::from_min_size(r_shuf.min + vec2(14.0, 0.0), vec2(110.0, 40.0));
            if sticker_button(ui, r_shuf, "SHUFFLE", MUSTARD, INK, false).clicked() {
                want_shuffle = true;
            }
            let r_match = Rect::from_min_size(r_shuf.min - vec2(164.0, 0.0), vec2(150.0, 40.0));
            if sticker_button(ui, r_match, if label_busy.is_some() { "LISTENING…" } else { "MATCH A RECORD" }, TEAL, FACE, false).on_hover_text("Pick a WAV of a record you own: the machine measures its tone, hiss, width and squash and sets the knobs toward it").clicked() {
                want_match = true;
            }
            tape_label(&p, pos2(mg + 600.0, 40.0), "NO PRESETS ARE SACRED", 11.0, -0.06);

            // ================= PRESET STRIP =================
            let py = 142.0;
            p.text(pos2(mg, py), Align2::LEFT_CENTER, "TAPES:", head(22.0), INK);
            let mut x = mg + 82.0;
            let mut row_y = py;
            for (i, pr) in PRESETS.iter().enumerate() {
                let g = p.layout_no_wrap(pr.name.to_string(), cond(13.0), INK);
                let cw = g.size().x + 18.0;
                if x + cw > w - mg {
                    x = mg + 82.0;
                    row_y += 32.0;
                }
                let r = Rect::from_min_size(pos2(x, row_y - 13.0), vec2(cw, 26.0));
                let resp = ui.interact(r, ui.id().with(("preset", i)), Sense::click());
                let tilt = if i % 2 == 0 { -0.025 } else { 0.02 };
                let sel = i == self.preset;
                let fill = if sel { INK } else if resp.hovered() { Color32::from_rgb(240, 226, 178) } else { TAPE };
                rotated_rect(&p, r.center() + vec2(2.0, 3.0), r.size(), tilt, with_alpha(INK, 0.18), Stroke::NONE);
                rotated_rect(&p, r.center(), r.size(), tilt, fill, Stroke::NONE);
                let txt = if sel && self.edited { format!("{}*", pr.name) } else { pr.name.to_string() };
                rotated_text(&p, r.center(), &txt, cond(13.0), if sel { MUSTARD } else { INK }, tilt);
                if resp.clicked() {
                    pick_preset = Some(i);
                }
                x += cw + 8.0;
            }

            // ================= DECK =================
            let mid_top = 212.0;
            let mid_h = 312.0;
            let deck = Rect::from_min_size(pos2(mg, mid_top), vec2((w - 2.0 * mg) * 0.565, mid_h));
            p.rect_filled(deck.translate(vec2(5.0, 7.0)), 12.0, with_alpha(INK, 0.4));
            p.rect_filled(deck, 12.0, PLASTIC);
            p.rect_filled(Rect::from_min_size(deck.min, vec2(deck.width(), 4.0)), 12.0, PLASTIC_HI);
            for c in [deck.left_top() + vec2(12.0, 12.0), deck.right_top() + vec2(-12.0, 12.0), deck.left_bottom() + vec2(12.0, -12.0), deck.right_bottom() + vec2(-12.0, -12.0)] {
                screw(&p, c, 5.0, 0.4);
            }
            // brand plate
            p.text(pos2(deck.left() + 30.0, deck.top() + 22.0), Align2::LEFT_CENTER, "PORTA-GLORY 4", head(20.0), FACE);
            p.text(pos2(deck.left() + 168.0, deck.top() + 23.0), Align2::LEFT_CENTER, "MULTITRACK CASSETTE RECORDER", typew(10.0), with_alpha(FACE, 0.6));
            {
                let badge = Rect::from_min_size(pos2(deck.right() - 196.0, deck.top() + 13.0), vec2(170.0, 19.0));
                p.rect_stroke(badge, 3.0, Stroke::new(1.2_f32, with_alpha(MUSTARD, 0.8)), StrokeKind::Inside);
                p.text(badge.center(), Align2::CENTER_CENTER, "4x OVERSAMPLED · CLICK-FREE", typew(9.5), MUSTARD);
            }
            // cassette bay
            let cw = (deck.width() * 0.56).min(410.0);
            let bay = Rect::from_min_size(deck.left_top() + vec2(22.0, 40.0), vec2(cw + 20.0, cw * 0.62 + 20.0));
            p.rect_filled(bay, 8.0, Color32::from_rgb(18, 17, 16));
            let cas = bay.shrink(10.0);
            let sub = if live { "LIVE INPUT · rolling to tape".to_string() } else { "side A · 4 trk · no dolby, no regrets".to_string() };
            cassette(&p, cas, progress, self.angle_l, self.angle_r, &self.source_name, &sub, 0.0);
            // smoked glass door
            p.rect_filled(bay, 8.0, with_alpha(Color32::from_rgb(120, 90, 60), 0.10));
            p.line_segment([bay.left_top() + vec2(30.0, 0.0), bay.left_bottom() + vec2(90.0, 0.0)], Stroke::new(14.0_f32, with_alpha(Color32::WHITE, 0.025)));

            // counter + transport
            let rx = bay.right() + 18.0;
            let rw = deck.right() - 20.0 - rx;
            let counter = Rect::from_min_size(pos2(rx, deck.top() + 40.0), vec2(rw, 58.0));
            p.rect_filled(counter, 6.0, Color32::from_rgb(16, 15, 14));
            let count = ((pos as f32 / self.engine.sr) * 1.7) as u32 % 1000;
            let digits = format!("{:03}", count);
            for (i, ch) in digits.chars().enumerate() {
                let dr = Rect::from_min_size(pos2(counter.left() + 10.0 + i as f32 * 30.0, counter.top() + 9.0), vec2(26.0, 40.0));
                p.rect_filled(dr, 3.0, FACE);
                p.text(dr.center(), Align2::CENTER_CENTER, ch.to_string(), typew(28.0), INK);
                p.line_segment([pos2(dr.left(), dr.center().y), pos2(dr.right(), dr.center().y)], Stroke::new(0.7_f32, with_alpha(INK, 0.3)));
            }
            let secs = pos as f32 / self.engine.sr;
            let tot = nframes as f32 / self.engine.sr;
            p.text(
                pos2(counter.right() - 10.0, counter.top() + 18.0),
                Align2::RIGHT_CENTER,
                format!("{}:{:02}", secs as u32 / 60, secs as u32 % 60),
                typew(18.0),
                MUSTARD,
            );
            p.text(
                pos2(counter.right() - 10.0, counter.top() + 40.0),
                Align2::RIGHT_CENTER,
                format!("of {}:{:02}", tot as u32 / 60, tot as u32 % 60),
                typew(11.0),
                with_alpha(FACE, 0.6),
            );
            // record lamp
            let lamp = pos2(counter.left() + 108.0, counter.bottom() - 12.0);
            let lit = playing && (self.t * 2.0).fract() < 0.6;
            p.circle_filled(lamp, 4.0, if lit { RED } else { Color32::from_gray(60) });
            p.text(lamp + vec2(8.0, 0.0), Align2::LEFT_CENTER, "REC", typew(9.0), with_alpha(FACE, 0.7));

            let kw = (rw - 3.0 * 7.0) / 4.0;
            let kh = 58.0;
            let ky = counter.bottom() + 16.0;
            let keys = [
                ("rew", "REW", false, TEAL),
                (if playing { "pause" } else { "play" }, if playing { "PAUSE" } else { "PLAY" }, playing, RED),
                ("stop", "STOP", false, INK),
                ("ff", "FF", false, TEAL),
                ("brake", "BRAKE", braking, RED),
                ("loop", "LOOP", looping, MUSTARD),
                ("mic", "LIVE IN", live, RED),
                ("bypass", "A/B", bypass, BLUE),
            ];
            for (i, (icon, label, lit, acc)) in keys.iter().enumerate() {
                let r = Rect::from_min_size(pos2(rx + (i % 4) as f32 * (kw + 7.0), ky + (i / 4) as f32 * (kh + 12.0)), vec2(kw, kh));
                if transport_key(ui, r, icon, label, *lit, *acc).clicked() {
                    match i {
                        0 => seek = Some(0),
                        1 => set_playing = Some(!playing),
                        2 => {
                            set_playing = Some(false);
                            seek = Some(0);
                        }
                        3 => seek = Some((pos + (self.engine.sr * 5.0) as usize).min(nframes.saturating_sub(1))),
                        4 => {
                            if playing {
                                want_brake = true;
                            }
                        }
                        5 => set_loop = Some(!looping),
                        6 => set_live = Some(!live),
                        _ => set_bypass = Some(!bypass),
                    }
                }
            }
            // seek strip
            let seek_r = Rect::from_min_size(pos2(deck.left() + 22.0, deck.bottom() - 30.0), vec2(deck.width() - 44.0, 12.0));
            let sresp = ui.interact(seek_r.expand(6.0), ui.id().with("seek"), Sense::click_and_drag());
            p.rect_filled(seek_r, 6.0, Color32::from_rgb(16, 15, 14));
            let filled = Rect::from_min_size(seek_r.min, vec2(seek_r.width() * progress, seek_r.height()));
            p.rect_filled(filled, 6.0, Color32::from_rgb(110, 75, 50));
            p.circle_filled(pos2(seek_r.left() + seek_r.width() * progress, seek_r.center().y), 8.0, FACE);
            if sresp.dragged() || sresp.clicked() {
                if let Some(pp) = sresp.interact_pointer_pos() {
                    let f = ((pp.x - seek_r.left()) / seek_r.width()).clamp(0.0, 1.0);
                    seek = Some((f * nframes as f32) as usize);
                }
            }

            // ================= METER BRIDGE =================
            let mb = Rect::from_min_max(pos2(deck.right() + 18.0, mid_top), pos2(w - mg, mid_top + mid_h));
            let vw = (mb.width() - 14.0) / 2.0;
            let vh = 150.0;
            for i in 0..2 {
                let r = Rect::from_min_size(pos2(mb.left() + i as f32 * (vw + 14.0), mb.top()), vec2(vw, vh));
                vu_meter(&p, r, self.vu[i], self.peak_hold[i] > 0.0, if i == 0 { "LEFT · TRK 1+3" } else { "RIGHT · TRK 2+4" });
            }
            // scope
            let sc = Rect::from_min_size(pos2(mb.left(), mb.top() + vh + 12.0), vec2(mb.width(), 82.0));
            p.rect_filled(sc.translate(vec2(3.0, 4.0)), 6.0, with_alpha(INK, 0.4));
            p.rect_filled(sc, 6.0, Color32::from_rgb(20, 18, 16));
            for gx in 1..8 {
                let x = sc.left() + sc.width() * gx as f32 / 8.0;
                p.line_segment([pos2(x, sc.top()), pos2(x, sc.bottom())], Stroke::new(0.5_f32, with_alpha(MUSTARD, 0.12)));
            }
            p.line_segment([pos2(sc.left(), sc.center().y), pos2(sc.right(), sc.center().y)], Stroke::new(0.6_f32, with_alpha(MUSTARD, 0.25)));
            let n = self.scope.len().max(2);
            let pts: Vec<_> = self
                .scope
                .iter()
                .enumerate()
                .map(|(i, v)| pos2(sc.left() + 4.0 + (sc.width() - 8.0) * i as f32 / (n - 1) as f32, sc.center().y - v.clamp(-1.0, 1.0) * sc.height() * 0.44))
                .collect();
            p.add(Shape::line(pts.clone(), Stroke::new(4.0_f32, with_alpha(MUSTARD, 0.15))));
            p.add(Shape::line(pts, Stroke::new(1.4_f32, MUSTARD)));
            p.text(sc.left_top() + vec2(10.0, 12.0), Align2::LEFT_CENTER, "SIGNAL", typew(10.0), with_alpha(MUSTARD, 0.7));
            // squash meter
            let gr = (-self.gr_db).clamp(0.0, 24.0);
            p.text(sc.right_top() + vec2(-10.0, 12.0), Align2::RIGHT_CENTER, format!("SQUASH −{:.1} dB", gr), typew(10.0), with_alpha(MUSTARD, 0.8));
            for k in 0..12 {
                let lit = gr > k as f32 * 2.0;
                let lr = Rect::from_min_size(pos2(sc.right() - 12.0 - (12 - k) as f32 * 9.0, sc.top() + 22.0), vec2(6.0, 5.0));
                p.rect_filled(lr, 1.0, if lit { if k > 8 { RED } else { MUSTARD } } else { Color32::from_gray(50) });
            }

            // liner note
            let ln = Rect::from_min_max(pos2(mb.left(), sc.bottom() + 14.0), pos2(mb.right(), mb.bottom()));
            p.rect_filled(ln.translate(vec2(3.0, 4.0)), 2.0, with_alpha(INK, 0.2));
            p.rect_filled(ln, 2.0, Color32::from_rgb(250, 246, 234));
            // torn edge
            let mut tear = vec![];
            let steps = 40;
            for i in 0..=steps {
                let x = ln.left() + ln.width() * i as f32 / steps as f32;
                let y = ln.bottom() - 2.0 + (((i * 7919) % 13) as f32 / 13.0) * 4.0;
                tear.push(pos2(x, y));
            }
            p.add(Shape::line(tear, Stroke::new(1.5_f32, with_alpha(INK, 0.35))));
            for k in 0..3 {
                let y = ln.top() + 14.0 + k as f32 * 13.0;
                p.line_segment([pos2(ln.left() + 6.0, y + 7.0), pos2(ln.right() - 6.0, y + 7.0)], Stroke::new(0.6_f32, with_alpha(BLUE, 0.25)));
            }
            let pr = &PRESETS[self.preset];
            let note_title = if self.edited { format!("{}  (your mix)", pr.name) } else { pr.name.to_string() };
            p.text(pos2(ln.left() + 12.0, ln.top() + 14.0), Align2::LEFT_CENTER, note_title, head(18.0), RED);
            let galley = p.layout(pr.note.to_string(), typew(11.5), INK, ln.width() - 24.0);
            p.galley(pos2(ln.left() + 12.0, ln.top() + 26.0), galley, INK);
            tape_label(&p, pos2(ln.right() - 40.0, ln.top() - 2.0), "LINER", 10.0, 0.12);

            // ================= MODULES =================
            let ttop = mid_top + mid_h + 20.0;
            // side tabs
            let tabs = [("SIDE A", "PEDALBOARD"), ("SIDE B", "TAPE & ROOM")];
            for (i, (a, b)) in tabs.iter().enumerate() {
                let r = Rect::from_min_size(pos2(mg + i as f32 * 238.0, ttop), vec2(228.0, 34.0));
                let resp = ui.interact(r, ui.id().with(("side", i)), Sense::click());
                let sel = self.page as usize == i;
                let rr = egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 };
                if !sel {
                    p.rect_filled(r.translate(vec2(0.0, 4.0)), rr, if resp.hovered() { TAPE } else { PAPER_DK });
                    p.rect_stroke(r.translate(vec2(0.0, 4.0)), rr, Stroke::new(1.5_f32, with_alpha(INK, 0.5)), StrokeKind::Inside);
                } else {
                    p.rect_filled(r, rr, INK);
                }
                let (fa, fb) = if sel { (MUSTARD, FACE) } else { (RED, INK) };
                let off = if sel { 0.0 } else { 4.0 };
                p.text(pos2(r.left() + 14.0, r.center().y + off), Align2::LEFT_CENTER, *a, head(20.0), fa);
                p.text(pos2(r.left() + 84.0, r.center().y + off + 1.0), Align2::LEFT_CENTER, *b, cond(15.0), fb);
                if resp.clicked() {
                    self.page = i as u8;
                }
            }
            // signal-flow map with on/off lamps; click to jump to that side
            {
                let pr = &self.params;
                let chain = [
                    ("FUZZ", pr.fuzz_on, RED, 0u8),
                    ("QUACK", pr.quack_on, MUSTARD, 0),
                    ("WARBLE", pr.warble_on, TEAL, 0),
                    ("TREM", pr.trem_on, PINK, 0),
                    ("TAPE", pr.tape_on, TEAL, 1),
                    ("DUB", pr.dub_on, MUSTARD, 1),
                    ("SPEAKER", pr.box_on, PINK, 1),
                    ("SPACE", pr.space_on, BLUE, 1),
                    ("SQUASH", pr.squash_on, PLUM, 1),
                ];
                let mut cx = w - mg;
                let cy = ttop + 18.0;
                let mut items = vec![];
                for (name, on, c, pg) in chain.iter().rev() {
                    let g = p.layout_no_wrap(name.to_string(), typew(10.0), INK);
                    let iw = g.size().x + 16.0;
                    cx -= iw;
                    items.push((Rect::from_min_size(pos2(cx, cy - 10.0), vec2(iw, 20.0)), *name, *on, *c, *pg));
                    cx -= 12.0;
                }
                p.text(pos2(cx - 4.0, cy), Align2::RIGHT_CENTER, "SIGNAL PATH", head(16.0), INK);
                for (k, (r, name, on, c, pg)) in items.iter().enumerate() {
                    let resp = ui.interact(*r, ui.id().with(("map", k)), Sense::click());
                    if resp.clicked() {
                        self.page = *pg;
                    }
                    let lamp = pos2(r.left() + 5.0, r.center().y);
                    p.circle_filled(lamp, 3.5, if *on { *c } else { Color32::from_gray(160) });
                    p.text(pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, *name, typew(10.0), if self.page == *pg { INK } else { INK_SOFT });
                    if k > 0 {
                        let ax = r.right() + 6.0;
                        p.add(Shape::convex_polygon(vec![pos2(ax - 3.0, cy - 4.0), pos2(ax + 3.0, cy), pos2(ax - 3.0, cy + 4.0)], INK_SOFT, Stroke::NONE));
                    }
                }
            }
            let mtop = ttop + 34.0;
            p.line_segment([pos2(mg, mtop), pos2(w - mg, mtop)], Stroke::new(2.5_f32, INK));
            let mtop = mtop + 12.0;
            let mbot = h - 34.0;
            let gap = 12.0;
            let ncol: f32 = if self.page == 0 { 5.0 } else { 6.0 };
            let mw = (w - 2.0 * mg - gap * (ncol - 1.0)) / ncol;
            let col = |i: usize| Rect::from_min_size(pos2(mg + i as f32 * (mw + gap), mtop), vec2(mw, mbot - mtop));
            let pr = &mut self.params;
            if self.page == 0 {
                module(ui, col(0), ModuleSpec { title: "FUZZ", sub: "four broken circuits", color: RED }, &mut pr.fuzz_on, &mut [("DRIVE", &mut pr.drive), ("TONE", &mut pr.tone), ("BLEND", &mut pr.fuzz_blend), ("GATE", &mut pr.gate)], Some((&mut pr.fuzz_type, &dsp::FUZZ_TYPES)));
                module(ui, col(1), ModuleSpec { title: "QUACK", sub: "envelope filter", color: MUSTARD }, &mut pr.quack_on, &mut [("SENSE", &mut pr.q_sens), ("PEAK", &mut pr.q_reso), ("RANGE", &mut pr.q_range), ("MIX", &mut pr.q_mix)], Some((&mut pr.quack_type, &dsp::QUACK_TYPES)));
                module(ui, col(2), ModuleSpec { title: "WARBLE", sub: "thrift-store chorus", color: TEAL }, &mut pr.warble_on, &mut [("RATE", &mut pr.w_rate), ("DEPTH", &mut pr.w_depth), ("MIX", &mut pr.w_mix)], Some((&mut pr.warble_type, &dsp::WARBLE_TYPES)));
                module(ui, col(3), ModuleSpec { title: "TREMOLO", sub: "surf amp throb", color: PINK }, &mut pr.trem_on, &mut [("SPEED", &mut pr.t_rate), ("DEPTH", &mut pr.t_depth), ("CHOP", &mut pr.t_shape)], None);
            } else {
                module(ui, col(0), ModuleSpec { title: "4-TRACK", sub: "pick your tape stock", color: TEAL }, &mut pr.tape_on, &mut [("SATURATE", &mut pr.saturation), ("WOW", &mut pr.wow), ("FLUTTER", &mut pr.flutter), ("HISS", &mut pr.hiss)], Some((&mut pr.tape_type, &dsp::TAPE_TYPES)));
                module(ui, col(1), ModuleSpec { title: "DUB", sub: "copy of a copy", color: MUSTARD }, &mut pr.dub_on, &mut [("GENERATIONS", &mut pr.generations), ("DROPOUTS", &mut pr.dropouts), ("BITROT", &mut pr.bits), ("CRUMBLE", &mut pr.downsample)], None);
                module(ui, col(2), ModuleSpec { title: "SPEAKER", sub: "what's it playing on?", color: PINK }, &mut pr.box_on, &mut [("SQUEEZE", &mut pr.bandwidth), ("CRUNCH", &mut pr.crunch), ("MONO", &mut pr.mono), ("HONK", &mut pr.honk)], Some((&mut pr.box_type, &dsp::BOX_TYPES)));
                module(ui, col(3), ModuleSpec { title: "SPACE", sub: "where'd you record it?", color: BLUE }, &mut pr.space_on, &mut [("TIME", &mut pr.slap), ("REPEATS", &mut pr.feedback), ("ROOM", &mut pr.spring), ("WET", &mut pr.space_mix)], Some((&mut pr.space_type, &dsp::SPACE_TYPES)));
                module(ui, col(4), ModuleSpec { title: "SQUASH", sub: "breathing comp", color: PLUM }, &mut pr.squash_on, &mut [("SQUASH", &mut pr.squash), ("PUMP", &mut pr.pump)], None);
            }
            let mut always = true;
            let last = ncol as usize - 1;
            module(ui, col(last), ModuleSpec { title: "MASTER", sub: "into the red", color: INK_SOFT }, &mut always, &mut [("INPUT", &mut pr.input), ("VARISPEED", &mut pr.speed), ("MIX", &mut pr.mix), ("OUTPUT", &mut pr.output)], None);
            // signal-flow arrows between modules
            for i in 0..last {
                let a = col(i).right() + gap / 2.0;
                let y = mtop + 29.0;
                p.add(Shape::convex_polygon(vec![pos2(a - 4.0, y - 6.0), pos2(a + 5.0, y), pos2(a - 4.0, y + 6.0)], INK, Stroke::NONE));
            }

            // ================= FOOTER =================
            p.line_segment([pos2(mg, h - 24.0), pos2(w - mg, h - 24.0)], Stroke::new(1.0_f32, with_alpha(INK, 0.4)));
            p.text(pos2(mg, h - 12.0), Align2::LEFT_CENTER, format!("> {}", self.status), typew(11.5), INK);
            p.text(
                pos2(w - mg, h - 12.0),
                Align2::RIGHT_CENTER,
                "drop a .wav on the machine · drag knobs (shift = fine) · double-click = noon",
                typew(11.0),
                INK_SOFT,
            );

            if hovering_file {
                p.rect_filled(full, 0.0, with_alpha(INK, 0.75));
                misprint(&p, full.center(), Align2::CENTER_CENTER, "LET GO TO LOAD THE TAPE", head(64.0), RED, FACE);
            }
        });

        // ---- apply actions ----
        if let Some(i) = pick_preset {
            self.preset = i;
            self.params = PRESETS[i].params;
            self.edited = false;
            self.status = format!("TAPE: {}", PRESETS[i].name);
        }
        if want_shuffle {
            self.shuffle();
        }
        if self.params != before && pick_preset.is_none() && !want_shuffle {
            self.edited = true;
        }
        if want_match {
            self.pick_and_match();
        }
        if want_load {
            self.pick_and_load();
        }
        if want_export {
            self.export();
        }
        if let Some(true) = set_live {
            match self.engine.start_input() {
                Ok(()) => self.status = "LIVE IN — plug in and play, you're rolling through the machine".into(),
                Err(e) => {
                    self.status = format!("LIVE IN unavailable: {e}");
                    set_live = None;
                }
            }
        } else if let Some(false) = set_live {
            self.engine.stop_input();
            self.status = "LIVE IN off".into();
        }
        {
            let mut s = self.engine.shared.lock().unwrap();
            s.params = self.params;
            if let Some(v) = set_playing {
                s.playing = v;
            }
            if let Some(v) = set_loop {
                s.looping = v;
            }
            if let Some(v) = set_live {
                s.live = v;
            }
            if let Some(v) = set_bypass {
                s.bypass = v;
                self.status = if v { "A/B: dry signal (machine bypassed)".into() } else { "A/B: through the machine".into() };
            }
            if want_brake {
                s.brake = true;
                s.brake_env = 1.0;
                self.status = "BRAKE — thumb on the capstan".into();
            }
            if let Some(sk) = seek {
                s.seek = Some(sk);
                s.pos = sk;
            }
        }
        ctx.request_repaint();
    }
}

fn save_png(path: &std::path::Path, img: &egui::ColorImage) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
    }
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), img.size[0] as u32, img.size[1] as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    let data: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
    w.write_image_data(&data).map_err(|e| e.to_string())
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let screenshot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let mut vp = egui::ViewportBuilder::default()
        .with_title("Hiss & Glory — 4-Track Fuzz Tape Machine")
        .with_inner_size([1320.0, 920.0])
        .with_min_inner_size([1180.0, 880.0]);
    if screenshot.is_some() {
        vp = vp.with_active(false);
        #[cfg(target_os = "windows")]
        {
            vp = vp.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport: vp, ..Default::default() };
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    eframe::run_native("Hiss & Glory", options, Box::new(move |cc| Ok(Box::new(App::new(cc, screenshot)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_preset_makes_sane_audio() {
        let sr = 44100.0;
        let buf = demo::render(sr);
        for pr in PRESETS.iter() {
            let mut c = dsp::Chain::new(sr);
            c.set_params(pr.params);
            c.snap();
            let mut peak = 0.0f32;
            let mut energy = 0.0f64;
            for fr in buf.chunks(2).take(sr as usize * 4) {
                let (l, r) = c.process(fr[0], fr[1]);
                assert!(l.is_finite() && r.is_finite(), "{} produced NaN", pr.name);
                peak = peak.max(l.abs()).max(r.abs());
                energy += (l * l) as f64;
            }
            assert!(peak <= 1.0, "{} clipped past full scale", pr.name);
            assert!(energy > 100.0, "{} is near-silent", pr.name);
        }
    }
    #[test]
    fn export_writes_a_wav() {
        let sr = 22050.0;
        let buf: Vec<f32> = demo::render(sr).into_iter().take(22050 * 2).collect();
        let path = std::env::temp_dir().join("hiss_glory_test.wav");
        audio::export(&buf, sr, PRESETS[2].params, &path).unwrap();
        let back = audio::load_wav(&path, sr).unwrap();
        assert!(back.len() > buf.len());
        let _ = std::fs::remove_file(path);
    }

    fn goertzel(x: &[f32], f: f32, sr: f32) -> f32 {
        let w = 2.0 * std::f32::consts::PI * f / sr;
        let c = 2.0 * w.cos();
        let (mut s1, mut s2) = (0.0f64, 0.0f64);
        for (n, v) in x.iter().enumerate() {
            // hann window
            let win = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * n as f32 / x.len() as f32).cos();
            let s0 = (*v * win) as f64 + c as f64 * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        ((s1 * s1 + s2 * s2 - c as f64 * s1 * s2).max(0.0).sqrt()) as f32
    }

    fn only_fuzz(ft: u8) -> Params {
        Params { fuzz_on: true, fuzz_type: ft, drive: 1.0, tone: 1.0, fuzz_blend: 1.0, tape_on: false, squash_on: false, ..PRESETS[13].params }
    }

    #[test]
    fn full_fuzz_does_not_alias() {
        // a 3 kHz tone (above any guitar note) through every fuzz at full drive: mirrored "aliases" land on
        // non-harmonic frequencies (2.1k, 9.1k, 16.1k). Cheap plugins light these up.
        let sr = 44100.0;
        for ft in 0..4u8 {
            let mut c = dsp::Chain::new(sr);
            c.set_params(only_fuzz(ft));
            c.snap();
            let n = 16384;
            let mut out = Vec::with_capacity(n);
            for k in 0..(n + 4000) {
                let x = 0.3 * (2.0 * std::f32::consts::PI * 3000.0 * k as f32 / sr).sin();
                let (l, _) = c.process(x, x);
                if k >= 4000 {
                    out.push(l);
                }
            }
            let fund = goertzel(&out, 3000.0, sr).max(goertzel(&out, 6000.0, sr)).max(1e-9);
            for alias in [2100.0, 5100.0, 8100.0] {
                let a = goertzel(&out, alias, sr);
                let db = 20.0 * (a / fund).log10();
                println!("fuzz {} alias @{alias}: {db:.1} dB", dsp::FUZZ_TYPES[ft as usize]);
                assert!(db < -45.0, "fuzz type {ft} aliases at {alias} Hz: {db:.1} dB");
            }
        }
    }

    #[test]
    fn switching_pedals_does_not_click() {
        let sr = 44100.0;
        let mut c = dsp::Chain::new(sr);
        let mut p = PRESETS[13].params;
        c.set_params(p);
        c.snap();
        let mut prev = 0.0f32;
        let mut jumps = Vec::new();
        // stomp one pedal at a time, like a player would
        let events = [22050usize, 44100, 66150, 88200, 110250, 132300];
        for k in 0..(sr as usize * 4) {
            if let Some(e) = events.iter().position(|&e| e == k) {
                match e {
                    0 => p.fuzz_on = true,
                    1 => p.box_on = true,
                    2 => p.trem_on = false,
                    3 => p.box_on = false,
                    4 => p.fuzz_on = false,
                    _ => p.space_on = true,
                }
                c.set_params(p);
            }
            let x = 0.4 * (2.0 * std::f32::consts::PI * 110.0 * k as f32 / sr).sin();
            let (l, _) = c.process(x, x);
            jumps.push((l - prev).abs());
            prev = l;
        }
        let maxin = |a: usize, b: usize| jumps[a..b].iter().cloned().fold(0.0f32, f32::max);
        for sw in events {
            let during = maxin(sw, sw + 2000);
            // settled sound with the old settings, and with the new ones
            let settled = maxin(sw - 12000, sw - 10).max(maxin(sw + 6000, sw + 20000));
            println!("switch @{sw}: largest jump {during:.4} vs settled {settled:.4}");
            assert!(during < settled * 1.3 + 0.005, "audible click on switch at {sw}: {during} vs {settled}");
        }
    }

    #[test]
    fn everything_on_runs_in_real_time() {
        let sr = 48000.0;
        let mut p = PRESETS[2].params;
        p.quack_on = true;
        p.warble_on = true;
        p.trem_on = true;
        let mut c = dsp::Chain::new(sr);
        c.set_params(p);
        c.snap();
        let buf = demo::render(sr);
        let secs = 4.0;
        let t0 = std::time::Instant::now();
        let mut acc = 0.0f32;
        for fr in buf.chunks(2).cycle().take((sr * secs) as usize) {
            let (l, r) = c.process(fr[0], fr[1]);
            acc += l + r;
        }
        let took = t0.elapsed().as_secs_f32();
        println!("{secs}s of audio, every module on, rendered in {took:.3}s ({:.0}x real time) {acc}", secs / took);
        assert!(took < secs * 0.5, "too slow for real time: {took}s");
    }

    #[test]
    fn matching_hears_a_lofi_record() {
        // make a "lo-fi record": the demo through a dull, mono, hissy, squashed chain
        let sr = 44100.0;
        let clean = demo::render(sr);
        let lofi_p = Params { box_on: true, box_type: 0, bandwidth: 0.9, mono: 1.0, hiss: 0.9, squash: 0.9, ..PRESETS[13].params };
        let mut c = dsp::Chain::new(sr);
        c.set_params(lofi_p);
        c.snap();
        let mut lofi = Vec::with_capacity(clean.len());
        for fr in clean.chunks(2) {
            let (l, r) = c.process(fr[0], fr[1]);
            lofi.push(l);
            lofi.push(r);
        }
        let a_clean = listen::analyze(&clean, sr);
        let a_lofi = listen::analyze(&lofi, sr);
        println!("clean: {}\nlofi:  {}", a_clean.summary(), a_lofi.summary());
        let mut pc = PRESETS[13].params;
        a_clean.apply(&mut pc);
        let mut pl = PRESETS[13].params;
        a_lofi.apply(&mut pl);
        assert!(pl.bandwidth > pc.bandwidth + 0.2, "should hear the narrow band");
        assert!(pl.mono >= pc.mono, "should hear the mono");
        assert!(a_lofi.highs_db < a_clean.highs_db - 6.0);
    }
}

