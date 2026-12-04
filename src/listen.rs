//! "Match a record": the machine's own ears. Measures a reference recording you own
//! (frequency balance, hiss floor, stereo width, how squashed it is) and nudges the
//! knobs toward that sound. Pure measurement - nothing leaves the computer.

use crate::dsp::Params;

#[derive(Debug, Clone, Copy)]
pub struct Analysis {
    /// energy below ~120 Hz relative to the whole signal (dB)
    pub lows_db: f32,
    /// energy above ~7 kHz relative to the whole signal (dB)
    pub highs_db: f32,
    /// quietest-moment level vs typical level (dB, closer to 0 = more noise/hiss)
    pub floor_db: f32,
    /// left/right correlation, 1 = mono
    pub correlation: f32,
    /// average short-term peak-to-RMS (dB); small = squashed
    pub crest_db: f32,
}

#[derive(Default, Clone, Copy)]
struct Lp {
    z: f32,
}
impl Lp {
    fn run(&mut self, x: f32, f: f32, sr: f32) -> f32 {
        let a = 1.0 - (-2.0 * std::f32::consts::PI * f / sr).exp();
        self.z += a * (x - self.z);
        self.z
    }
}

pub fn analyze(buf: &[f32], sr: f32) -> Analysis {
    let n = buf.len() / 2;
    let (mut lo, mut mid, mut hi) = (0f64, 0f64, 0f64);
    let mut lo_f = [Lp::default(); 4];
    let mut hi_f = [Lp::default(); 4];
    let (mut sll, mut srr, mut slr) = (0f64, 0f64, 0f64);
    let win = ((sr * 0.05) as usize).max(1);
    let mut win_rms = Vec::new();
    let mut crest_sum = 0f64;
    let mut crest_n = 0usize;
    let (mut acc, mut peak, mut cnt) = (0f64, 0f32, 0usize);
    for i in 0..n {
        let l = buf[i * 2];
        let r = buf[i * 2 + 1];
        let m = (l + r) * 0.5;
        sll += (l * l) as f64;
        srr += (r * r) as f64;
        slr += (l * r) as f64;
        // steep (24 dB/oct) lows below 120 Hz and highs above 7 kHz, measured against the whole signal
        let mut b_lo = m;
        for f in lo_f.iter_mut() {
            b_lo = f.run(b_lo, 120.0, sr);
        }
        let mut b_hi = m;
        for f in hi_f.iter_mut() {
            b_hi -= f.run(b_hi, 7000.0, sr);
        }
        lo += (b_lo * b_lo) as f64;
        mid += (m * m) as f64;
        hi += (b_hi * b_hi) as f64;
        acc += (m * m) as f64;
        peak = peak.max(m.abs());
        cnt += 1;
        if cnt == win {
            let rms = (acc / cnt as f64).sqrt() as f32;
            win_rms.push(rms);
            if rms > 1e-4 {
                crest_sum += 20.0 * (peak / rms).log10() as f64;
                crest_n += 1;
            }
            acc = 0.0;
            peak = 0.0;
            cnt = 0;
        }
    }
    let db = |a: f64, b: f64| 10.0 * ((a + 1e-12) / (b + 1e-12)).log10() as f32;
    // skip digital silence (lead-in/out) when finding the noise floor
    let mut levels: Vec<f32> = win_rms.into_iter().filter(|v| *v > 1e-5).collect();
    levels.sort_by(|a, b| a.total_cmp(b));
    let floor_db = if levels.len() > 10 {
        let quiet = levels[levels.len() / 20];
        let typical = levels[levels.len() / 2];
        20.0 * (quiet / typical.max(1e-6)).log10()
    } else {
        -40.0
    };
    Analysis {
        lows_db: db(lo, mid),
        highs_db: db(hi, mid),
        floor_db,
        correlation: (slr / ((sll * srr).sqrt() + 1e-12)) as f32,
        crest_db: if crest_n > 0 { (crest_sum / crest_n as f64) as f32 } else { 12.0 },
    }
}

fn map(v: f32, from: (f32, f32)) -> f32 {
    ((v - from.0) / (from.1 - from.0)).clamp(0.0, 1.0)
}

impl Analysis {
    /// Move the machine toward the measured record. Pedals (fuzz, chorus...) are left alone:
    /// they're a playing choice, not something a finished mix can tell us reliably.
    pub fn apply(&self, p: &mut Params) {
        // narrow band (weak lows + weak highs) -> squeeze the speaker
        let thin_lows = map(-self.lows_db, (6.0, 22.0));
        let dull_highs = map(-self.highs_db, (18.0, 40.0));
        let squeeze = (thin_lows * 0.5 + dull_highs * 0.5).clamp(0.0, 1.0);
        p.box_on = squeeze > 0.15;
        p.bandwidth = squeeze;
        p.mono = map(self.correlation, (0.3, 0.98));
        // noise floor close to the music -> hiss and generations
        let noisy = map(self.floor_db, (-45.0, -15.0));
        p.tape_on = true;
        p.hiss = noisy * 0.8;
        p.dub_on = noisy > 0.3 || dull_highs > 0.5;
        p.generations = (noisy * 0.5 + dull_highs * 0.5).clamp(0.0, 1.0);
        // HF loss also tells us how hard the tape was hit
        p.saturation = (0.3 + dull_highs * 0.6).min(1.0);
        // low crest factor = squashed
        let squashed = map(-self.crest_db, (-14.0, -5.0));
        p.squash_on = true;
        p.squash = squashed;
        p.pump = (squashed * 0.8).min(1.0);
    }

    pub fn summary(&self) -> String {
        format!(
            "lows {:+.0} dB · highs {:+.0} dB · noise floor {:.0} dB · width {} · crest {:.1} dB",
            self.lows_db,
            self.highs_db,
            self.floor_db,
            if self.correlation > 0.9 { "mono-ish".to_string() } else { format!("{:.0}% mono", self.correlation.max(0.0) * 100.0) },
            self.crest_db
        )
    }
}
