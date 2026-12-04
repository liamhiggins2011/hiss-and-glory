//! Audio engine: plays the loaded track (or live input) through the chain,
//! and publishes meters + a scope trace for the UI.

use crate::dsp::{Chain, Params};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub const SCOPE_LEN: usize = 512;

pub struct Shared {
    pub params: Params,
    pub playing: bool,
    pub looping: bool,
    pub live: bool,
    pub bypass: bool,
    pub buffer: Arc<Vec<f32>>, // stereo interleaved at engine rate
    pub pos: usize,            // frame index
    pub seek: Option<usize>,
    pub posf: f64,       // fractional play head (for varispeed)
    pub brake: bool,     // tape-stop in progress
    pub brake_env: f32,  // 1 = full speed, 0 = stopped
}

#[derive(Clone)]
pub struct Meters {
    pub peak: [f32; 2],
    pub rms: [f32; 2],
    pub in_peak: f32,
    pub gr_db: f32,
    pub scope: Vec<f32>,
}

impl Default for Meters {
    fn default() -> Self {
        Self { peak: [0.0; 2], rms: [0.0; 2], in_peak: 0.0, gr_db: 0.0, scope: vec![0.0; SCOPE_LEN] }
    }
}

pub struct Engine {
    pub shared: Arc<Mutex<Shared>>,
    pub meters: Arc<Mutex<Meters>>,
    pub sr: f32,
    pub has_device: bool,
    pub has_input: bool,
    pub status: String,
    live_q: Arc<Mutex<VecDeque<f32>>>,
    _out: Option<cpal::Stream>,
    _in: Option<cpal::Stream>,
    // silent fallback used when no sound card is available (and for screenshots)
    sim_chain: Option<Chain>,
}

/// Runs one block of the engine. Shared by the audio callback and the silent fallback.
fn run_block(
    shared: &Mutex<Shared>,
    meters: &Mutex<Meters>,
    chain: &mut Chain,
    live_q: &Mutex<VecDeque<f32>>,
    out: &mut [f32],
    channels: usize,
    sr: f32,
) {
    let frames = out.len() / channels.max(1);
    let (params, playing, looping, live, bypass, buf, mut posf, brake, mut benv) = {
        let mut s = shared.lock().unwrap();
        if let Some(sk) = s.seek.take() {
            s.pos = sk;
            s.posf = sk as f64;
        }
        if !s.brake {
            s.brake_env = 1.0;
        }
        (s.params, s.playing, s.looping, s.live, s.bypass, s.buffer.clone(), s.posf, s.brake, s.brake_env)
    };
    let rate = 0.5 + params.speed as f64; // 0.5x .. 1.5x tape speed
    let mut braked_out = false;
    chain.set_params(params);
    let n_frames = buf.len() / 2;
    let mut pk = [0f32; 2];
    let mut sq = [0f32; 2];
    let mut inpk = 0f32;
    let mut scope = Vec::with_capacity(frames);
    let mut q = if live { Some(live_q.lock().unwrap()) } else { None };
    for f in 0..frames {
        let (mut l, mut r) = (0.0, 0.0);
        if playing && !braked_out && (posf as usize) < n_frames {
            let i = posf as usize;
            let fr = (posf - i as f64) as f32;
            let j = if i + 1 < n_frames { i + 1 } else { i };
            l = buf[i * 2] + (buf[j * 2] - buf[i * 2]) * fr;
            r = buf[i * 2 + 1] + (buf[j * 2 + 1] - buf[i * 2 + 1]) * fr;
            let mut step = rate;
            if brake {
                benv = (benv - 1.0 / (0.9 * sr)).max(0.0);
                step *= (benv * benv) as f64;
                l *= benv.sqrt();
                r *= benv.sqrt();
                if benv <= 0.0 {
                    braked_out = true;
                }
            }
            posf += step;
            if posf as usize >= n_frames && looping {
                posf -= n_frames as f64;
            }
        }
        if let Some(q) = q.as_mut() {
            if let Some(s) = q.pop_front() {
                l += s;
                r += s;
            }
        }
        inpk = inpk.max(l.abs()).max(r.abs());
        let (ol, or) = if bypass { (l, r) } else { chain.process(l, r) };
        pk[0] = pk[0].max(ol.abs());
        pk[1] = pk[1].max(or.abs());
        sq[0] += ol * ol;
        sq[1] += or * or;
        scope.push((ol + or) * 0.5);
        for c in 0..channels {
            out[f * channels + c] = if c % 2 == 0 { ol } else { or };
        }
    }
    drop(q);
    {
        let mut s = shared.lock().unwrap();
        if s.playing {
            if posf as usize >= n_frames && !looping {
                s.playing = false;
                posf = 0.0;
            }
            if s.seek.is_none() {
                s.pos = posf as usize;
                s.posf = posf;
            }
            if braked_out {
                s.playing = false;
                s.brake = false;
                s.brake_env = 1.0;
            } else if s.brake {
                s.brake_env = benv;
            }
        }
    }
    let mut m = meters.lock().unwrap();
    for i in 0..2 {
        m.peak[i] = m.peak[i].max(pk[i]);
        let rms = (sq[i] / frames.max(1) as f32).sqrt();
        m.rms[i] = m.rms[i].max(rms);
    }
    m.in_peak = m.in_peak.max(inpk);
    m.gr_db = m.gr_db.min(chain.gain_reduction_db);
    let take = scope.len().min(SCOPE_LEN);
    let sc = &mut m.scope;
    sc.drain(0..take);
    sc.extend_from_slice(&scope[scope.len() - take..]);
}

impl Engine {
    pub fn new(want_device: bool) -> Self {
        let mut sr = 44100.0;
        let mut device_cfg = None;
        let host = cpal::default_host();
        if want_device {
            if let Some(dev) = host.default_output_device() {
                if let Ok(cfg) = dev.default_output_config() {
                    sr = cfg.sample_rate() as f32;
                    device_cfg = Some((dev, cfg));
                }
            }
        }
        let shared = Arc::new(Mutex::new(Shared {
            params: Params::default(),
            playing: false,
            looping: true,
            live: false,
            bypass: false,
            buffer: Arc::new(crate::demo::render(sr)),
            pos: 0,
            seek: None,
            posf: 0.0,
            brake: false,
            brake_env: 1.0,
        }));
        let meters = Arc::new(Mutex::new(Meters::default()));
        let live_q = Arc::new(Mutex::new(VecDeque::new()));
        let mut e = Engine {
            shared,
            meters,
            sr,
            has_device: false,
            has_input: false,
            status: String::new(),
            live_q,
            _out: None,
            _in: None,
            sim_chain: None,
        };

        if let Some((dev, cfg)) = device_cfg {
            let channels = cfg.channels() as usize;
            let mut config: cpal::StreamConfig = cfg.config();
            config.buffer_size = cpal::BufferSize::Default;
            let (sh, me, lq) = (e.shared.clone(), e.meters.clone(), e.live_q.clone());
            let mut chain = Chain::new(sr);
            let res = dev.build_output_stream::<f32, _, _>(
                config,
                move |data: &mut [f32], _| run_block(&sh, &me, &mut chain, &lq, data, channels, sr),
                |err| eprintln!("audio error: {err}"),
                None,
            );
            match res {
                Ok(stream) => {
                    if stream.play().is_ok() {
                        e._out = Some(stream);
                        e.has_device = true;
                        e.status = format!("SOUND CARD ONLINE · {} kHz", sr / 1000.0);
                    }
                }
                Err(err) => e.status = format!("No sound out ({err}) — running silent"),
            }
        } else if want_device {
            e.status = "No sound card found — running silent".into();
        }
        if !e.has_device {
            e.sim_chain = Some(Chain::new(sr));
        }
        e
    }

    /// Advance the silent engine by `dt` seconds when there is no sound card.
    pub fn tick_silent(&mut self, dt: f32) {
        if let Some(chain) = self.sim_chain.as_mut() {
            let frames = ((dt.min(0.1)) * self.sr) as usize;
            let mut buf = vec![0.0f32; frames * 2];
            run_block(&self.shared, &self.meters, chain, &self.live_q, &mut buf, 2, self.sr);
        }
    }

    pub fn start_input(&mut self) -> Result<(), String> {
        if self._in.is_some() {
            return Ok(());
        }
        let host = cpal::default_host();
        let dev = host.default_input_device().ok_or("No input device (plug in a mic or interface)")?;
        let cfg = dev.default_input_config().map_err(|e| e.to_string())?;
        let ch = cfg.channels() as usize;
        let mut config: cpal::StreamConfig = cfg.config();
        config.sample_rate = self.sr as u32;
        let q = self.live_q.clone();
        let stream = dev
            .build_input_stream::<f32, _, _>(
                config,
                move |data: &[f32], _| {
                    let mut q = q.lock().unwrap();
                    for fr in data.chunks(ch.max(1)) {
                        q.push_back(fr.iter().sum::<f32>() / ch.max(1) as f32);
                    }
                    let max = 48000 / 4;
                    while q.len() > max {
                        q.pop_front();
                    }
                },
                |err| eprintln!("input error: {err}"),
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        self._in = Some(stream);
        self.has_input = true;
        Ok(())
    }

    pub fn stop_input(&mut self) {
        self._in = None;
        self.has_input = false;
        self.live_q.lock().unwrap().clear();
    }

    pub fn take_meters(&self) -> Meters {
        let mut m = self.meters.lock().unwrap();
        let out = m.clone();
        m.peak = [0.0; 2];
        m.rms = [0.0; 2];
        m.in_peak = 0.0;
        m.gr_db = 0.0;
        out
    }
}

/// Load a WAV file as stereo interleaved f32 resampled to `sr`.
pub fn load_wav(path: &Path, sr: f32) -> Result<Vec<f32>, String> {
    let mut rd = hound::WavReader::open(path).map_err(|e| format!("Can't open: {e}"))?;
    let spec = rd.spec();
    let ch = spec.channels.max(1) as usize;
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => rd.samples::<f32>().filter_map(Result::ok).collect(),
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1i64 << (spec.bits_per_sample.clamp(8, 32) - 1)) as f32;
            rd.samples::<i32>().filter_map(Result::ok).map(|s| s as f32 * scale).collect()
        }
    };
    let frames = samples.len() / ch;
    if frames == 0 {
        return Err("That file is empty".into());
    }
    let src: Vec<(f32, f32)> = (0..frames)
        .map(|i| {
            let clean = |v: f32| if v.is_finite() { v.clamp(-4.0, 4.0) } else { 0.0 };
            let l = clean(samples[i * ch]);
            let r = if ch > 1 { clean(samples[i * ch + 1]) } else { l };
            (l, r)
        })
        .collect();
    let ratio = spec.sample_rate.max(1) as f32 / sr;
    let out_frames = (frames as f32 / ratio) as usize;
    let mut out = Vec::with_capacity(out_frames * 2);
    for i in 0..out_frames {
        let t = i as f32 * ratio;
        let j = t.floor() as usize;
        let f = t - j as f32;
        let a = src[j.min(frames - 1)];
        let b = src[(j + 1).min(frames - 1)];
        out.push(a.0 + (b.0 - a.0) * f);
        out.push(a.1 + (b.1 - a.1) * f);
    }
    Ok(out)
}

/// Render the whole buffer through a fresh chain and write a 24-bit WAV.
pub fn export(buf: &[f32], sr: f32, params: Params, path: &Path) -> Result<(), String> {
    let spec = hound::WavSpec { channels: 2, sample_rate: sr as u32, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).map_err(|e| e.to_string())?;
    let mut chain = Chain::new(sr);
    chain.set_params(params);
    chain.snap();
    let max = ((1 << 23) - 1) as f32;
    // honour varispeed like the tape deck does
    let rate = 0.5 + params.speed as f64;
    let n = buf.len() / 2;
    let mut posf = 0.0f64;
    while (posf as usize) < n {
        let i = posf as usize;
        let j = (i + 1).min(n - 1);
        let fr = (posf - i as f64) as f32;
        let il = buf[i * 2] + (buf[j * 2] - buf[i * 2]) * fr;
        let ir = buf[i * 2 + 1] + (buf[j * 2 + 1] - buf[i * 2 + 1]) * fr;
        posf += rate;
        let (l, r) = chain.process(il, ir);
        w.write_sample((l.clamp(-1.0, 1.0) * max) as i32).map_err(|e| e.to_string())?;
        w.write_sample((r.clamp(-1.0, 1.0) * max) as i32).map_err(|e| e.to_string())?;
    }
    // let the spring and echoes ring out
    for _ in 0..(sr * 1.5) as usize {
        let (l, r) = chain.process(0.0, 0.0);
        w.write_sample((l.clamp(-1.0, 1.0) * max) as i32).map_err(|e| e.to_string())?;
        w.write_sample((r.clamp(-1.0, 1.0) * max) as i32).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())
}
