//! The lo-fi signal chain.
//!
//! SIDE A · PEDALBOARD:  fuzz (4 circuits) -> quack (envelope filter) -> warble (chorus/vibrato) -> tremolo
//! SIDE B · TAPE & ROOM: 4-track (4 tape stocks) -> dub -> speaker (4 boxes) -> space (4 rooms) -> squash
//! MASTER: input, varispeed (handled by the player), mix, output.

use std::f32::consts::PI;

pub const FUZZ_TYPES: [&str; 4] = ["GERM", "SAW", "AMP", "SPIT"];
pub const QUACK_TYPES: [&str; 2] = ["LOWPASS", "BANDPASS"];
pub const WARBLE_TYPES: [&str; 3] = ["CHORUS", "VIBRATO", "SEASICK"];
pub const TAPE_TYPES: [&str; 4] = ["TYPE I", "CrO2", "MICRO", "VHS"];
pub const BOX_TYPES: [&str; 4] = ["BOOMBOX", "AM", "PHONE", "WALKMAN"];
pub const SPACE_TYPES: [&str; 4] = ["SLAP", "SPRING", "STAIRS", "TILE"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub input: f32,
    // FUZZ
    pub fuzz_on: bool,
    pub fuzz_type: u8,
    pub drive: f32,
    pub tone: f32,
    pub fuzz_blend: f32,
    pub gate: f32,
    // QUACK (envelope filter)
    pub quack_on: bool,
    pub quack_type: u8,
    pub q_sens: f32,
    pub q_reso: f32,
    pub q_range: f32,
    pub q_mix: f32,
    // WARBLE
    pub warble_on: bool,
    pub warble_type: u8,
    pub w_rate: f32,
    pub w_depth: f32,
    pub w_mix: f32,
    // TREMOLO
    pub trem_on: bool,
    pub t_rate: f32,
    pub t_depth: f32,
    pub t_shape: f32,
    // 4-TRACK TAPE
    pub tape_on: bool,
    pub tape_type: u8,
    pub saturation: f32,
    pub wow: f32,
    pub flutter: f32,
    pub hiss: f32,
    // DUB
    pub dub_on: bool,
    pub generations: f32,
    pub dropouts: f32,
    pub bits: f32,
    pub downsample: f32,
    // SPEAKER
    pub box_on: bool,
    pub box_type: u8,
    pub bandwidth: f32,
    pub crunch: f32,
    pub mono: f32,
    pub honk: f32,
    // SPACE
    pub space_on: bool,
    pub space_type: u8,
    pub slap: f32,
    pub feedback: f32,
    pub spring: f32,
    pub space_mix: f32,
    // SQUASH
    pub squash_on: bool,
    pub squash: f32,
    pub pump: f32,
    // MASTER
    pub speed: f32,
    pub mix: f32,
    pub output: f32,
}


impl Default for Params {
    fn default() -> Self {
        crate::presets::PRESETS[0].params
    }
}

// ============================================================================
//  Building blocks
// ============================================================================

#[inline]
fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Kills denormals / tiny values that would otherwise eat CPU in feedback paths.
#[inline]
fn flush(x: f32) -> f32 {
    if x.abs() < 1e-20 {
        0.0
    } else {
        x
    }
}

#[derive(Clone, Copy, Default)]
struct OnePole {
    z: f32,
}
impl OnePole {
    #[inline]
    fn lp(&mut self, x: f32, cutoff: f32, sr: f32) -> f32 {
        let a = 1.0 - (-2.0 * PI * cutoff.clamp(5.0, sr * 0.45) / sr).exp();
        self.z = flush(self.z + a * (x - self.z));
        self.z
    }
    #[inline]
    fn hp(&mut self, x: f32, cutoff: f32, sr: f32) -> f32 {
        x - self.lp(x, cutoff, sr)
    }
}

/// RBJ biquad, transposed direct form II.
#[derive(Clone, Copy)]
struct Bq {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}
impl Default for Bq {
    fn default() -> Self {
        Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 }
    }
}
impl Bq {
    fn set(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }
    fn lowpass(f: f32, q: f32, sr: f32) -> Self {
        let mut b = Self::default();
        b.set_lp(f, q, sr);
        b
    }
    fn set_lp(&mut self, f: f32, q: f32, sr: f32) {
        let w = 2.0 * PI * f.clamp(10.0, sr * 0.49) / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        self.set((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al);
    }
    fn set_hp(&mut self, f: f32, q: f32, sr: f32) {
        let w = 2.0 * PI * f.clamp(10.0, sr * 0.49) / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        self.set((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al);
    }
    fn set_peak(&mut self, f: f32, q: f32, gain_db: f32, sr: f32) {
        let a = 10f32.powf(gain_db / 40.0);
        let w = 2.0 * PI * f.clamp(10.0, sr * 0.49) / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        self.set(1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a);
    }
    fn set_high_shelf(&mut self, f: f32, gain_db: f32, sr: f32) {
        let a = 10f32.powf(gain_db / 40.0);
        let w = 2.0 * PI * f.clamp(10.0, sr * 0.49) / sr;
        let (s, c) = w.sin_cos();
        let al = s / 2.0 * std::f32::consts::SQRT_2;
        let sa = 2.0 * a.sqrt() * al;
        self.set(
            a * ((a + 1.0) + (a - 1.0) * c + sa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - sa),
            (a + 1.0) - (a - 1.0) * c + sa,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - sa,
        );
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = flush(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush(self.b2 * x - self.a2 * y);
        y
    }
}

/// 4x oversampler with 8th-order Butterworth anti-imaging / anti-aliasing filters.
/// Every distortion stage runs inside one of these, so high-gain settings stay
/// smooth instead of turning into digital fizz.
#[derive(Clone, Copy)]
struct Os4 {
    up: [Bq; 4],
    down: [Bq; 4],
}
impl Os4 {
    fn new(sr: f32) -> Self {
        let osr = sr * 4.0;
        let fc = (sr * 0.45).min(20000.0);
        let qs = [0.5098, 0.6013, 0.9000, 2.5629];
        let mk = || [Bq::lowpass(fc, qs[0], osr), Bq::lowpass(fc, qs[1], osr), Bq::lowpass(fc, qs[2], osr), Bq::lowpass(fc, qs[3], osr)];
        Self { up: mk(), down: mk() }
    }
    #[inline]
    fn run(&mut self, x: f32, mut shaper: impl FnMut(f32) -> f32) -> f32 {
        let mut out = 0.0;
        for k in 0..4 {
            let mut s = if k == 0 { x * 4.0 } else { 0.0 };
            for b in self.up.iter_mut() {
                s = b.run(s);
            }
            let mut d = shaper(s);
            for b in self.down.iter_mut() {
                d = b.run(d);
            }
            out = d;
        }
        out
    }
}

/// Zero-delay-feedback state-variable filter (stable under fast sweeps).
#[derive(Clone, Copy, Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
}
impl Svf {
    #[inline]
    fn run(&mut self, x: f32, cutoff: f32, q: f32, sr: f32) -> (f32, f32) {
        let g = (PI * cutoff.clamp(20.0, sr * 0.45) / sr).tan();
        let k = 1.0 / q.max(0.5);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = flush(2.0 * v1 - self.ic1);
        self.ic2 = flush(2.0 * v2 - self.ic2);
        (v2, v1)
    }
}

struct DelayLine {
    buf: Vec<f32>,
    w: usize,
}
impl DelayLine {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(8)], w: 0 }
    }
    #[inline]
    fn push(&mut self, x: f32) {
        self.buf[self.w] = flush(x);
        self.w = (self.w + 1) % self.buf.len();
    }
    #[inline]
    fn tap(&self, i: usize) -> f32 {
        let n = self.buf.len();
        self.buf[(self.w + n - (i % n)) % n]
    }
    /// Integer read (for fixed reverb taps).
    #[inline]
    fn read_int(&self, d: usize) -> f32 {
        self.tap(d.clamp(1, self.buf.len() - 1))
    }
    /// 4-point Hermite read for modulated delays: no dulling, no zipper.
    #[inline]
    fn read(&self, d: f32) -> f32 {
        let n = self.buf.len();
        let d = d.clamp(2.0, (n - 3) as f32);
        let i = d.floor() as usize;
        let f = d - i as f32;
        let xm1 = self.tap(i - 1);
        let x0 = self.tap(i);
        let x1 = self.tap(i + 1);
        let x2 = self.tap(i + 2);
        let c1 = 0.5 * (x1 - xm1);
        let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
        let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
        ((c3 * f + c2) * f + c1) * f + x0
    }
}

struct Comb {
    d: DelayLine,
    len: usize,
    lp: f32,
}
impl Comb {
    fn new(len: usize, max_scale: f32) -> Self {
        Self { d: DelayLine::new((len as f32 * max_scale) as usize + 4), len, lp: 0.0 }
    }
    #[inline]
    fn run(&mut self, x: f32, fb: f32, damp: f32, scale: f32) -> f32 {
        let y = self.d.read_int((self.len as f32 * scale) as usize);
        self.lp = flush(y * (1.0 - damp) + self.lp * damp);
        self.d.push(x + self.lp * fb);
        y
    }
}

struct Allpass {
    d: DelayLine,
    len: usize,
}
impl Allpass {
    fn new(len: usize) -> Self {
        Self { d: DelayLine::new(len + 4), len: len.max(1) }
    }
    #[inline]
    fn run(&mut self, x: f32, g: f32) -> f32 {
        let b = self.d.read_int(self.len);
        let v = x + b * g;
        self.d.push(v);
        b - v * g
    }
}

#[derive(Clone, Copy)]
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }
    #[inline]
    pub fn next_f(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Pink noise (Paul Kellet's filter) - tape hiss has this soft, airy spectrum,
/// not the harsh white noise of a cheap "vintage" plugin.
#[derive(Clone, Copy, Default)]
struct Pink {
    b: [f32; 7],
}
impl Pink {
    #[inline]
    fn run(&mut self, w: f32) -> f32 {
        let b = &mut self.b;
        b[0] = 0.99886 * b[0] + w * 0.0555179;
        b[1] = 0.99332 * b[1] + w * 0.0750759;
        b[2] = 0.96900 * b[2] + w * 0.1538520;
        b[3] = 0.86650 * b[3] + w * 0.3104856;
        b[4] = 0.55000 * b[4] + w * 0.5329522;
        b[5] = -0.7616 * b[5] - w * 0.0168980;
        let out = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362;
        b[6] = w * 0.115926;
        out * 0.11
    }
}

/// Reverb tank: Freeverb-style 8 parallel damped combs into 4 series allpasses,
/// with an optional dispersion chain in front for the spring "boing" and drip.
struct Room {
    disp: Vec<Allpass>,
    combs: Vec<Comb>,
    aps: Vec<Allpass>,
}
impl Room {
    fn new(sr: f32, spread: usize) -> Self {
        let s = sr / 44100.0;
        let disp = [11, 13, 17, 19, 23, 29, 31, 37, 41, 43].iter().map(|&l| Allpass::new(((l + spread / 4) as f32 * s) as usize)).collect();
        let combs = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617]
            .iter()
            .map(|&l| Comb::new(((l + spread) as f32 * s * 0.85) as usize, 2.3))
            .collect();
        let aps = [556, 441, 341, 225].iter().map(|&l| Allpass::new(((l + spread) as f32 * s) as usize)).collect();
        Self { disp, combs, aps }
    }
    #[inline]
    fn run(&mut self, x: f32, disperse: bool, fb: f32, damp: f32, scale: f32) -> f32 {
        let mut d = x;
        if disperse {
            for a in self.disp.iter_mut() {
                d = a.run(d, 0.68);
            }
        }
        let mut acc = 0.0;
        for c in self.combs.iter_mut() {
            acc += c.run(d, fb, damp, scale);
        }
        acc *= 0.125;
        for a in self.aps.iter_mut() {
            acc = a.run(acc, 0.5);
        }
        acc
    }
}

// ============================================================================
//  Per-channel state
// ============================================================================

struct Channel {
    // fuzz
    fuzz_os: Os4,
    fuzz_in_hp: OnePole,
    fuzz_tone_lp: OnePole,
    fuzz_tone_hp: OnePole,
    fuzz_tone_lp2: OnePole,
    fuzz_cab: Bq,
    fuzz_dc: OnePole,
    amp_sag: f32,
    // quack
    quack: Svf,
    // warble
    warble: DelayLine,
    // tape
    tape_os: Os4,
    tape_pre: Bq,
    tape_post: Bq,
    tape_delay: DelayLine,
    tape_lp: Bq,
    tape_lp2: Bq,
    tape_hp: Bq,
    tape_bump: Bq,
    hiss: Pink,
    hiss_hp: OnePole,
    // dub
    gen_lp: [OnePole; 6],
    hold: f32,
    hold_cnt: f32,
    // speaker
    box_os: Os4,
    box_hp: Bq,
    box_hp2: Bq,
    box_lp: Bq,
    box_lp2: Bq,
    honk: Bq,
    // space
    slap: DelayLine,
    slap_lp: OnePole,
    slap_hp: OnePole,
    room: Room,
    room_hp: OnePole,
    // master
    dc: OnePole,
}

impl Channel {
    fn new(sr: f32, ch: usize) -> Self {
        let mut tape_pre = Bq::default();
        tape_pre.set_high_shelf(3200.0, 6.0, sr);
        let mut tape_post = Bq::default();
        tape_post.set_high_shelf(3200.0, -6.0, sr);
        let mut fuzz_cab = Bq::default();
        fuzz_cab.set_lp(7500.0, 0.6, sr);
        Self {
            fuzz_os: Os4::new(sr),
            fuzz_in_hp: OnePole::default(),
            fuzz_tone_lp: OnePole::default(),
            fuzz_tone_hp: OnePole::default(),
            fuzz_tone_lp2: OnePole::default(),
            fuzz_cab,
            fuzz_dc: OnePole::default(),
            amp_sag: 0.0,
            quack: Svf::default(),
            warble: DelayLine::new((sr * 0.04) as usize),
            tape_os: Os4::new(sr),
            tape_pre,
            tape_post,
            tape_delay: DelayLine::new((sr * 0.06) as usize),
            tape_lp: Bq::default(),
            tape_lp2: Bq::default(),
            tape_hp: Bq::default(),
            tape_bump: Bq::default(),
            hiss: Pink::default(),
            hiss_hp: OnePole::default(),
            gen_lp: [OnePole::default(); 6],
            hold: 0.0,
            hold_cnt: 0.0,
            box_os: Os4::new(sr),
            box_hp: Bq::default(),
            box_hp2: Bq::default(),
            box_lp: Bq::default(),
            box_lp2: Bq::default(),
            honk: Bq::default(),
            slap: DelayLine::new((sr * 0.6) as usize),
            slap_lp: OnePole::default(),
            slap_hp: OnePole::default(),
            room: Room::new(sr, ch * 23),
            room_hp: OnePole::default(),
            dc: OnePole::default(),
        }
    }
}

// ============================================================================
//  The chain
// ============================================================================

const N_MODS: usize = 9; // fuzz quack warble trem tape dub box space squash

macro_rules! smooth_fields {
    ($s:expr, $t:expr, $a:expr; $($f:ident),* $(,)?) => { $( $s.$f += ($t.$f - $s.$f) * $a; )* };
}

pub struct Chain {
    sr: f32,
    ch: [Channel; 2],
    target: Params,
    p: Params, // smoothed copy actually used for processing
    smooth_a: f32,
    fade_a: f32,
    on_env: [f32; N_MODS],
    coef_count: u32,
    rng: Rng,
    wow_ph: f32,
    flut_ph: f32,
    wow_drift: f32,
    scrape: f32,
    drop_env: f32,
    drop_target: f32,
    drop_timer: f32,
    gate_env: f32,
    quack_env: f32,
    warble_ph: f32,
    warble_drift: f32,
    trem_ph: f32,
    crackle: f32,
    comp_det: f32,
    comp_gain_db: f32,
    pub gain_reduction_db: f32,
}

impl Chain {
    pub fn new(sr: f32) -> Self {
        let p = Params::default();
        let mut c = Self {
            sr,
            ch: [Channel::new(sr, 0), Channel::new(sr, 1)],
            target: p,
            p,
            smooth_a: 1.0 - (-1.0 / (0.025 * sr)).exp(),
            fade_a: 1.0 - (-1.0 / (0.012 * sr)).exp(),
            on_env: [0.0; N_MODS],
            coef_count: 0,
            rng: Rng::new(0x9e3779b9),
            wow_ph: 0.0,
            flut_ph: 0.0,
            wow_drift: 0.0,
            scrape: 0.0,
            drop_env: 1.0,
            drop_target: 1.0,
            drop_timer: 0.0,
            gate_env: 0.0,
            quack_env: 0.0,
            warble_ph: 0.0,
            warble_drift: 0.0,
            trem_ph: 0.0,
            crackle: 0.0,
            comp_det: 0.0,
            comp_gain_db: 0.0,
            gain_reduction_db: 0.0,
        };
        c.set_params(p);
        c.snap();
        c
    }

    /// Jump straight to the target (used for offline export so it starts settled).
    pub fn snap(&mut self) {
        self.p = self.target;
        let ons = self.ons();
        for (e, o) in self.on_env.iter_mut().zip(ons) {
            *e = if o { 1.0 } else { 0.0 };
        }
        self.update_coefs();
    }

    pub fn set_params(&mut self, p: Params) {
        self.target = p;
    }

    fn ons(&self) -> [bool; N_MODS] {
        let t = &self.target;
        [t.fuzz_on, t.quack_on, t.warble_on, t.trem_on, t.tape_on, t.dub_on, t.box_on, t.space_on, t.squash_on]
    }

    fn update_coefs(&mut self) {
        let p = self.p;
        let sr = self.sr;
        let (honk_f, honk_q, honk_g) = match p.box_type {
            1 => (1200.0, 0.9, 5.0 + p.honk * 7.0),
            2 => (1700.0, 1.4, 6.0 + p.honk * 7.0),
            3 => (3500.0, 0.7, 2.0 + p.honk * 4.0),
            _ => (900.0 + p.honk * 900.0, 1.1, p.honk * 9.0 + p.crunch * 2.5),
        };
        let bw = p.bandwidth;
        let (hp, lp) = match p.box_type {
            1 => (250.0 + bw * 300.0, 4500.0 - bw * 2200.0),
            2 => (380.0 + bw * 300.0, 3400.0 - bw * 1200.0),
            3 => (90.0 + bw * 200.0, 12000.0 - bw * 6000.0),
            _ => (60.0 + bw * bw * 450.0, 14000.0 - bw.sqrt() * 11500.0),
        };
        let (lpf, hpf) = match p.tape_type {
            1 => (19000.0, 22.0),
            2 => (4800.0, 280.0),
            3 => (10500.0, 40.0),
            _ => (17000.0, 28.0),
        };
        let age_cut = (lpf - p.saturation * 6000.0 - p.hiss * 2000.0).max(2500.0);
        for c in self.ch.iter_mut() {
            c.tape_bump.set_peak(95.0, 0.8, 1.0 + p.saturation * 3.0, sr);
            c.tape_lp.set_lp(age_cut, 0.707, sr);
            c.tape_lp2.set_lp(age_cut * 1.1, 0.6, sr);
            c.tape_hp.set_hp(hpf, 0.6, sr);
            c.honk.set_peak(honk_f, honk_q, honk_g, sr);
            c.box_hp.set_hp(hp, 0.707, sr);
            c.box_hp2.set_hp(hp, 0.9, sr);
            c.box_lp.set_lp(lp, 0.8, sr);
            c.box_lp2.set_lp(lp * 1.25, 0.6, sr);
        }
    }

    #[inline]
    fn unit(&mut self) -> f32 {
        (self.rng.next_f() + 1.0) * 0.5
    }

    #[inline]
    fn tick_smoothing(&mut self) {
        let a = self.smooth_a;
        let t = self.target;
        smooth_fields!(self.p, t, a;
            input, drive, tone, fuzz_blend, gate, q_sens, q_reso, q_range, q_mix,
            w_rate, w_depth, w_mix, t_rate, t_depth, t_shape, saturation, wow, flutter, hiss,
            generations, dropouts, bits, downsample, bandwidth, crunch, mono, honk,
            slap, feedback, spring, space_mix, squash, pump, mix, output);
        // discrete choices follow immediately
        self.p.fuzz_type = t.fuzz_type;
        self.p.quack_type = t.quack_type;
        self.p.warble_type = t.warble_type;
        self.p.tape_type = t.tape_type;
        self.p.box_type = t.box_type;
        self.p.space_type = t.space_type;
        self.p.speed = t.speed;
        let ons = self.ons();
        let fa = self.fade_a;
        for (e, o) in self.on_env.iter_mut().zip(ons) {
            let tgt = if o { 1.0 } else { 0.0 };
            *e += (tgt - *e) * fa;
            if (*e - tgt).abs() < 1e-4 {
                *e = tgt;
            }
        }
        self.coef_count += 1;
        if self.coef_count >= 32 {
            self.coef_count = 0;
            self.update_coefs();
        }
    }

    #[inline]
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        self.tick_smoothing();
        let p = self.p;
        let sr = self.sr;
        let env = self.on_env;
        let ig = db_to_lin((p.input - 0.5) * 24.0);
        let (dl, dr) = (l, r);
        let mut x = [l * ig, r * ig];

        // =============== SIDE A · PEDALBOARD ===============
        if env[0] > 0.0 {
            let lvl = (x[0].abs() + x[1].abs()) * 0.5;
            self.gate_env = if lvl > self.gate_env { lvl } else { self.gate_env * 0.9995 };
            let thr = p.gate * 0.06;
            let gate = if p.gate < 0.01 { 1.0 } else { (self.gate_env / thr.max(1e-5)).min(1.0).powi(2) };
            let pre = 1.0 + p.drive * p.drive * 180.0;
            let ft = p.fuzz_type;
            let gate_p = p.gate;
            for (i, c) in self.ch.iter_mut().enumerate() {
                let s = c.fuzz_in_hp.hp(x[i], 110.0, sr) * pre;
                // power-supply sag runs at base rate
                c.amp_sag += (s.abs().min(4.0) - c.amp_sag) * 0.0005;
                let headroom = 1.0 / (1.0 + c.amp_sag * 0.6);
                let y = c.fuzz_os.run(s, |s| match ft {
                    1 => {
                        // SAW: full-wave rectifier octave-up into hard silicon
                        // smooth rectifier (no sharp corner = no hidden aliasing)
                        let o = (s * 0.06).tanh();
                        let oct = (o * o + 0.004).sqrt() * 1.8 - 0.35;
                        ((oct * 0.7 + o * 0.3) * 2.2).tanh() * 0.6
                    }
                    2 => {
                        // AMP: two cascaded tube-ish stages, asymmetric
                        let a = (s * 0.5 * headroom + 0.15).tanh() - 0.15f32.tanh();
                        (a * 2.2).tanh() * 0.8
                    }
                    3 => {
                        // SPIT: starved transistor - signal sputters out between notes
                        let t = s.tanh();
                        let dead = 0.25 + (1.0 - gate_p) * 0.1;
                        let a = t.abs();
                        let y = if a < dead { 0.0 } else { (a - dead) / (1.0 - dead) };
                        t.signum() * y.powf(0.5) * 0.65
                    }
                    _ => {
                        // GERM: soft asymmetric germanium pair
                        let y = if s > 0.0 { s.tanh() } else { (s * 1.6).tanh() * 0.78 };
                        (y * 1.8).tanh() * 0.7
                    }
                });
                let y = if ft == 1 { c.fuzz_dc.hp(y, 40.0, sr) } else { y };
                // tone: big-muff style LP/HP blend for SAW & AMP, sweepable LP for the others
                let toned = if ft == 1 || ft == 2 {
                    let lo = c.fuzz_tone_lp.lp(y, 900.0, sr);
                    let hi = c.fuzz_tone_hp.hp(y, 1300.0, sr);
                    (lo * (1.0 - p.tone) + hi * p.tone) * 1.6
                } else {
                    c.fuzz_tone_lp2.lp(y, 900.0 + p.tone * p.tone * 9000.0, sr)
                };
                let y = c.fuzz_cab.run(toned) * gate;
                let level = if ft == 0 { 0.55 - p.drive * 0.15 } else { 0.55 };
                let wet = x[i] * (1.0 - p.fuzz_blend) + y * level * p.fuzz_blend * 1.6;
                x[i] += (wet - x[i]) * env[0];
            }
        }

        if env[1] > 0.0 {
            let lvl = (x[0].abs() + x[1].abs()) * 0.5;
            let att = 1.0 - (-1.0 / (0.004 * sr)).exp();
            let rel = 1.0 - (-1.0 / (0.12 * sr)).exp();
            self.quack_env += (lvl - self.quack_env) * if lvl > self.quack_env { att } else { rel };
            let e = (self.quack_env * (2.0 + p.q_sens * 30.0)).min(1.0);
            let lo = 180.0 + (1.0 - p.q_range) * 250.0;
            let hi = 900.0 + p.q_range * 4500.0;
            let cut = lo * (hi / lo).powf(e);
            let q = 0.8 + p.q_reso * 7.0;
            for (i, c) in self.ch.iter_mut().enumerate() {
                let (lp, bp) = c.quack.run(x[i], cut, q, sr);
                let y = if p.quack_type == 1 { bp * 1.6 } else { lp };
                let y = (y * 1.1).tanh() / 1.1f32.tanh();
                let wet = x[i] * (1.0 - p.q_mix) + y * p.q_mix;
                x[i] += (wet - x[i]) * env[1];
            }
        }

        if env[2] > 0.0 {
            let mut rate = 0.15 + p.w_rate * p.w_rate * 6.0;
            if p.warble_type == 2 {
                self.warble_drift += (self.rng.next_f() * 0.0006 - self.warble_drift * 0.0002).clamp(-0.002, 0.002);
                self.warble_drift = self.warble_drift.clamp(-1.0, 1.0);
                rate *= 1.0 + self.warble_drift * 2.0;
            }
            self.warble_ph = (self.warble_ph + rate / sr).fract();
            let depth = p.w_depth * sr * if p.warble_type == 1 { 0.004 } else { 0.006 };
            for (i, c) in self.ch.iter_mut().enumerate() {
                // triangle-ish LFO (bucket-brigade chorus feel), quadrature between channels
                let ph = (self.warble_ph + i as f32 * 0.25).fract();
                let tri = 1.0 - 4.0 * (ph - 0.5).abs();
                let lfo = 0.6 * tri + 0.4 * (ph * 2.0 * PI).sin();
                c.warble.push(x[i]);
                let base = sr * if p.warble_type == 1 { 0.005 } else { 0.012 };
                let wet = c.warble.read(base + depth * (0.5 + 0.5 * lfo));
                let y = if p.warble_type == 1 {
                    x[i] * (1.0 - p.w_mix) + wet * p.w_mix
                } else {
                    (x[i] + wet * p.w_mix * 0.8) / (1.0 + p.w_mix * 0.6)
                };
                x[i] += (y - x[i]) * env[2];
            }
        }

        if env[3] > 0.0 {
            let rate = 1.5 + p.t_rate * p.t_rate * 12.0;
            self.trem_ph = (self.trem_ph + rate / sr).fract();
            let sine = 0.5 + 0.5 * (self.trem_ph * 2.0 * PI).sin();
            let soft_sq = 0.5 + 0.5 * ((self.trem_ph * 2.0 * PI).sin() * 6.0).tanh();
            let hard_sq = 0.5 + 0.5 * ((self.trem_ph * 2.0 * PI).sin() * 30.0).tanh(); // band-limited-ish edge, no clicks
            let shape = if p.t_shape < 0.5 { sine + (soft_sq - sine) * p.t_shape * 2.0 } else { soft_sq + (hard_sq - soft_sq) * (p.t_shape - 0.5) * 2.0 };
            let g = 1.0 - p.t_depth * shape * env[3];
            x[0] *= g;
            x[1] *= g;
        }

        // =============== SIDE B · TAPE & ROOM ===============
        let mut hiss_amt = 0.0;
        if env[4] > 0.0 {
            let (wm, fm, hm, sm) = match p.tape_type {
                1 => (0.8, 0.8, 0.55, 0.8),
                2 => (1.7, 1.8, 1.6, 1.3),
                3 => (1.2, 2.2, 0.7, 0.7),
                _ => (1.0, 1.0, 1.0, 1.0),
            };
            self.wow_ph = (self.wow_ph + (0.45 + self.wow_drift * 0.2) / sr).fract();
            self.flut_ph = (self.flut_ph + if p.tape_type == 3 { 1.1 } else { 7.3 } / sr).fract();
            self.wow_drift += (self.rng.next_f() * 0.002 - self.wow_drift * 0.0005).clamp(-0.01, 0.01);
            self.wow_drift = self.wow_drift.clamp(-1.0, 1.0);
            // scrape flutter: low-passed noise riding on the capstan
            let n = self.rng.next_f();
            self.scrape += (n - self.scrape) * (2.0 * PI * 40.0 / sr);
            let wow = (self.wow_ph * 2.0 * PI).sin() + self.wow_drift * 0.6;
            let flut = (self.flut_ph * 2.0 * PI).sin() + self.scrape * 1.5;
            let base = sr * 0.02;
            let d = base + wow * (p.wow * p.wow * wm) * sr * 0.0045 + flut * p.flutter * fm * sr * 0.00035;
            let sat = (p.saturation * sm).min(1.3);
            let drive = 1.0 + sat * 3.5;
            let norm = 1.0 / drive.tanh().max(0.5);
            for (i, c) in self.ch.iter_mut().enumerate() {
                c.tape_delay.push(x[i]);
                let y = c.tape_delay.read(d);
                let y = c.tape_bump.run(y);
                // record pre-emphasis -> magnetic saturation (oversampled) -> playback de-emphasis:
                // highs compress first, just like real tape
                let y = c.tape_pre.run(y);
                let y = c.tape_os.run(y, |s| {
                    let s = s * drive;
                    (s + 0.06 * s * s / (1.0 + s * s)).tanh() * norm
                });
                let y = c.tape_post.run(y) * (1.0 - 0.1 * sat);
                let y = c.tape_lp.run(y);
                let y = if p.tape_type == 2 { c.tape_lp2.run(y) } else { y };
                let y = c.tape_hp.run(y);
                x[i] += (y - x[i]) * env[4];
            }
            hiss_amt = p.hiss * hm * env[4];
        }

        if env[5] > 0.0 {
            let gens = (1.0 + p.generations * 5.0) as usize;
            self.drop_timer -= 1.0 / sr;
            if self.drop_timer <= 0.0 {
                let r = self.unit();
                if r < p.dropouts * 0.6 {
                    self.drop_target = 0.15 + self.unit() * 0.5;
                    self.drop_timer = 0.04 + self.unit() * 0.16;
                } else {
                    self.drop_target = 1.0;
                    self.drop_timer = 0.25 + self.unit();
                }
            }
            self.drop_env += (self.drop_target - self.drop_env) * (1.0 - (-1.0 / (0.008 * sr)).exp());
            let levels = 2f32.powf(3.0 + (1.0 - p.bits) * 13.0);
            let ds = 1.0 + p.downsample * p.downsample * 14.0;
            let mut dither = [0.0; 2];
            for d in dither.iter_mut() {
                *d = (self.rng.next_f() + self.rng.next_f()) * 0.5 / levels; // TPDF dither: grainy, not buzzy
            }
            for (i, c) in self.ch.iter_mut().enumerate() {
                let mut y = x[i];
                for g in 0..gens {
                    let cut = 12000.0 - g as f32 * 1500.0;
                    y = c.gen_lp[g].lp((y * 1.1).tanh() / 1.1f32.tanh(), cut, sr);
                }
                y *= self.drop_env;
                if p.bits > 0.02 {
                    y = ((y + dither[i]) * levels).round() / levels;
                }
                c.hold_cnt += 1.0;
                if c.hold_cnt >= ds {
                    c.hold_cnt -= ds;
                    c.hold = y;
                }
                let y = if ds > 1.05 { c.hold } else { y };
                x[i] += (y - x[i]) * env[5];
            }
            hiss_amt += p.generations * 0.35 * env[5];
        }

        if hiss_amt > 0.0 {
            let lvl = db_to_lin(-64.0 + hiss_amt.min(1.6) * 30.0);
            for i in 0..2 {
                let w = self.rng.next_f();
                let c = &mut self.ch[i];
                let n = c.hiss_hp.hp(c.hiss.run(w), 250.0, sr);
                x[i] += n * lvl * 2.0;
            }
        }

        if env[6] > 0.0 {
            let mono = if p.box_type == 1 || p.box_type == 2 { 1.0 } else { p.mono };
            let m = (x[0] + x[1]) * 0.5;
            let inx = x;
            let mut y2 = [x[0] * (1.0 - mono) + m * mono, x[1] * (1.0 - mono) + m * mono];
            let crunch = 1.0 + p.crunch * if p.box_type == 2 { 12.0 } else { 6.0 };
            let cnorm = 1.0 / crunch.tanh();
            let mut static_n = 0.0;
            if p.box_type == 1 {
                if self.unit() < 0.0004 * (0.3 + p.crunch) {
                    self.crackle = 0.6 * self.unit() + 0.2;
                }
                self.crackle *= 0.995;
                static_n = self.rng.next_f() * (0.004 + self.crackle * 0.3);
            }
            for (i, c) in self.ch.iter_mut().enumerate() {
                let y = c.box_hp.run(y2[i] + static_n);
                let y = if p.box_type == 2 { c.box_hp2.run(y) } else { y };
                let y = c.honk.run(y);
                // speaker cone breakup, oversampled
                let y = c.box_os.run(y, |s| (s * crunch).tanh() * cnorm);
                let y = c.box_lp.run(y);
                y2[i] = c.box_lp2.run(y);
            }
            for i in 0..2 {
                x[i] = inx[i] + (y2[i] - inx[i]) * env[6];
            }
        }

        if env[7] > 0.0 {
            let (t0, t1, eg, disp, fb, damp, scale, rg) = match p.space_type {
                0 => (0.06, 0.30, 1.0, false, 0.6, 0.5, 0.6, 0.4),
                2 => (0.09, 0.40, 0.45, false, 0.86 + p.spring * 0.1, 0.25, 2.2, 1.4),
                3 => (0.008, 0.03, 0.8, false, 0.74, 0.12, 0.35, 1.2),
                _ => (0.045, 0.30, 0.7, true, 0.72 + p.spring * 0.2, 0.35, 1.0, 1.5),
            };
            let t = (t0 + p.slap * (t1 - t0)) * sr;
            let fb_echo = p.feedback * 0.75;
            for (i, c) in self.ch.iter_mut().enumerate() {
                let echo = c.slap.read(t + i as f32 * sr * 0.004);
                // tape-echo style repeats: darker and thinner each time, gently saturated
                let fbk = c.slap_hp.hp(c.slap_lp.lp(echo, 3200.0, sr), 120.0, sr);
                c.slap.push(x[i] + (fbk * fb_echo * 1.2).tanh() / 1.2);
                let rin = c.room_hp.hp(x[i], 220.0, sr);
                let rv = c.room.run(rin * 0.5, disp, fb.min(0.97), damp, scale);
                x[i] += (echo * 0.7 * eg + rv * p.spring * rg) * p.space_mix * env[7];
            }
        }

        if env[8] > 0.0 {
            // RMS-ish detector, soft-knee gain computer, gain smoothed in dB
            let lvl = x[0].abs().max(x[1].abs());
            let det_a = 1.0 - (-1.0 / (0.003 * sr)).exp();
            let det_r = 1.0 - (-1.0 / (0.05 * sr)).exp();
            let sq = lvl * lvl;
            self.comp_det += (sq - self.comp_det) * if sq > self.comp_det { det_a } else { det_r };
            let lvl_db = 10.0 * self.comp_det.max(1e-12).log10();
            let thr = -8.0 - p.squash * 22.0;
            let ratio = 2.0 + p.squash * 8.0;
            let knee = 8.0;
            let over = lvl_db - thr;
            let gr = if over <= -knee / 2.0 {
                0.0
            } else if over >= knee / 2.0 {
                over * (1.0 / ratio - 1.0)
            } else {
                let o = over + knee / 2.0;
                (1.0 / ratio - 1.0) * o * o / (2.0 * knee)
            };
            let att = 1.0 - (-1.0 / (0.004 * sr)).exp();
            let rel = 1.0 - (-1.0 / ((0.07 + p.pump * 0.5) * sr)).exp();
            self.comp_gain_db += (gr - self.comp_gain_db) * if gr < self.comp_gain_db { att } else { rel };
            self.gain_reduction_db = self.comp_gain_db * env[8];
            let g = db_to_lin((self.comp_gain_db + p.squash * 9.0) * env[8]);
            x[0] *= g;
            x[1] *= g;
        } else {
            self.gain_reduction_db = 0.0;
        }

        // ---------- MASTER ----------
        let og = db_to_lin((p.output - 0.5) * 24.0);
        let mut out = [0.0; 2];
        let dry = [dl, dr];
        for i in 0..2 {
            let w = x[i] * p.mix + dry[i] * (1.0 - p.mix);
            let w = self.ch[i].dc.hp(w, 15.0, sr) * og;
            // transparent below -2 dBFS, smooth knee above, never past full scale
            let a = w.abs();
            out[i] = if a < 0.8 { w } else { w.signum() * (0.8 + 0.2 * ((a - 0.8) * 5.0).tanh()) };
        }
        (out[0], out[1])
    }
}
