//! A built-in 8-bar garage-rock demo loop (guitars, bass, drums, a little lead)
//! so the machine has something to chew on before you load your own tracks.

use crate::dsp::Rng;
use std::f32::consts::PI;

/// Band-limited (polyBLEP) sawtooth: no aliasing whistles in the demo guitars.
fn saw(ph: f32, dt: f32) -> f32 {
    let t = ph - ph.floor();
    let mut v = 2.0 * t - 1.0;
    let dt = dt.clamp(1e-6, 0.5);
    if t < dt {
        let u = t / dt;
        v -= u + u - u * u - 1.0;
    } else if t > 1.0 - dt {
        let u = (t - 1.0) / dt;
        v -= u * u + u + u + 1.0;
    }
    v
}

pub fn render(sr: f32) -> Vec<f32> {
    let bpm = 138.0;
    let eighth = 60.0 / bpm / 2.0;
    let bars = 8;
    let total = (eighth * 8.0 * bars as f32 * sr) as usize;
    let mut out = vec![0.0f32; total * 2];
    let mut rng = Rng::new(1234);

    // progression (root Hz) per bar
    let chords = [73.42, 110.0, 123.47, 98.0, 73.42, 110.0, 98.0, 110.0];
    // lead melody (quarter notes) for bars 4..7
    let lead: [[f32; 4]; 4] = [
        [369.99, 440.0, 493.88, 440.0],
        [369.99, 329.63, 293.66, 329.63],
        [293.66, 329.63, 369.99, 440.0],
        [493.88, 440.0, 369.99, 329.63],
    ];

    let add = |out: &mut Vec<f32>, idx: usize, l: f32, r: f32| {
        if idx < total {
            out[idx * 2] += l;
            out[idx * 2 + 1] += r;
        }
    };

    for bar in 0..bars {
        let root = chords[bar];
        for e in 0..8 {
            let start = ((bar * 8 + e) as f32 * eighth * sr) as usize;
            let muted = e % 2 == 1 && bar % 2 == 0;
            let tau = if muted { 0.07 } else { 0.32 };
            let len = (eighth * sr * if muted { 1.0 } else { 1.1 }) as usize;

            // two guitars, double-tracked & panned
            for (gi, (pan_l, pan_r, det, lag)) in [(0.9f32, 0.25f32, 1.003f32, 0usize), (0.25, 0.9, 0.997, 220)].iter().enumerate() {
                let mut lpz = 0.0f32;
                for n in 0..len {
                    let t = n as f32 / sr;
                    let mut s = 0.0;
                    for (k, mult) in [1.0f32, 1.5, 2.0].iter().enumerate() {
                        let onset = k as f32 * 0.004;
                        if t < onset {
                            continue;
                        }
                        let f = root * mult * det;
                        s += saw((t - onset) * f + gi as f32 * 0.3, f / sr) * 0.33;
                    }
                    let env = (t / 0.003).min(1.0) * (-t / tau).exp();
                    let s = (s * 2.2).tanh() * env;
                    let cut = if muted { 900.0 } else { 3200.0 };
                    lpz += (1.0 - (-2.0 * PI * cut / sr).exp()) * (s - lpz);
                    add(&mut out, start + lag + n, lpz * 0.28 * pan_l, lpz * 0.28 * pan_r);
                }
            }

            // bass on every 8th, root an octave down
            let blen = (eighth * sr * 0.95) as usize;
            for n in 0..blen {
                let t = n as f32 / sr;
                let f = root * 0.5;
                let s = ((t * f * 2.0 * PI).sin() * 0.8 + saw(t * f, f / sr) * 0.2) * (-t / 0.4).exp() * (t / 0.004).min(1.0);
                add(&mut out, start + n, s * 0.32, s * 0.32);
            }

            // drums
            let kick = e == 0 || e == 4 || (e == 5 && bar % 2 == 1);
            let snare = e == 2 || e == 6;
            if kick {
                let mut ph = 0.0f32;
                for n in 0..(0.3 * sr) as usize {
                    let t = n as f32 / sr;
                    let f = 45.0 + 110.0 * (-t / 0.03).exp();
                    ph += f / sr;
                    let s = (ph * 2.0 * PI).sin() * (-t / 0.18).exp() * 0.75;
                    add(&mut out, start + n, s, s);
                }
            }
            if snare {
                let mut lp = 0.0f32;
                for n in 0..(0.25 * sr) as usize {
                    let t = n as f32 / sr;
                    let nz = rng.next_f();
                    lp += 0.5 * (nz - lp);
                    let body = (t * 185.0 * 2.0 * PI).sin() * (-t / 0.05).exp() * 0.5;
                    let s = (lp * (-t / 0.11).exp() * 0.55 + body) * 0.7;
                    add(&mut out, start + n, s * 0.9, s);
                }
            }
            // hats
            let mut prev = 0.0f32;
            let hl = if e % 2 == 0 { 0.38 } else { 0.22 };
            for n in 0..(0.06 * sr) as usize {
                let t = n as f32 / sr;
                let nz = rng.next_f();
                let hp = nz - prev;
                prev = nz;
                let s = hp * (-t / 0.018).exp() * hl * 0.35;
                add(&mut out, start + n, s * 0.7, s);
            }
            // crash on bar 1 and 5
            if e == 0 && (bar == 0 || bar == 4) {
                let mut prev = 0.0f32;
                for n in 0..(1.6 * sr) as usize {
                    let t = n as f32 / sr;
                    let nz = rng.next_f();
                    let hp = nz - prev;
                    prev = nz;
                    let s = hp * (-t / 0.6).exp() * 0.16;
                    add(&mut out, start + n, s, s * 0.8);
                }
            }
        }

        // lead line, second half
        if bar >= 4 {
            let notes = lead[bar - 4];
            for (q, f) in notes.iter().enumerate() {
                let start = ((bar * 8 + q * 2) as f32 * eighth * sr) as usize;
                let len = (eighth * 2.0 * sr) as usize;
                let mut ph = 0.0f32;
                for n in 0..len {
                    let t = n as f32 / sr;
                    let vib = 1.0 + 0.006 * (t * 5.5 * 2.0 * PI).sin() * (t * 3.0).min(1.0);
                    ph += f * vib / sr;
                    let tri = 1.0 - 4.0 * ((ph - ph.floor()) - 0.5).abs();
                    let sq = if (ph - ph.floor()) < 0.5 { 1.0 } else { -1.0 };
                    let env = (t / 0.02).min(1.0) * (1.0 - n as f32 / len as f32).powf(0.5);
                    let s = (tri * 0.7 + sq * 0.12) * env * 0.16;
                    add(&mut out, start + n, s * 0.6, s);
                }
            }
        }
    }

    let peak = out.iter().fold(0.0f32, |m, &x| m.max(x.abs())).max(1e-6);
    for x in out.iter_mut() {
        *x *= 0.7 / peak;
    }
    out
}
