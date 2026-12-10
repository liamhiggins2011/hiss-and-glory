//! Hiss & Glory as a VST3 / CLAP audio effect.
//!
//! The DSP and the factory presets are the app's own `src/dsp.rs` and `src/presets.rs`, compiled
//! in unchanged, so the plug-in sounds exactly like the standalone machine. Every knob, footswitch
//! and type selector is a host-automatable parameter; the editor is a preset picker plus sliders.

#![allow(dead_code)]

#[path = "../../src/dsp.rs"]
mod dsp;
#[path = "../../src/presets.rs"]
mod presets;

use dsp::{Chain, BOX_TYPES, FUZZ_TYPES, QUACK_TYPES, SPACE_TYPES, TAPE_TYPES, WARBLE_TYPES};
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, egui, widgets::ParamSlider, EguiState};
use presets::PRESETS;
use std::num::NonZeroU32;
use std::sync::Arc;

fn knob(name: &str, v: f32) -> FloatParam {
    FloatParam::new(name, v, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_value_to_string(Arc::new(|v| format!("{:.0}", v * 100.0)))
        .with_string_to_value(Arc::new(|s| s.trim().parse::<f32>().ok().map(|v| (v / 100.0).clamp(0.0, 1.0))))
}

fn switch(name: &str, v: bool) -> BoolParam {
    BoolParam::new(name, v).with_value_to_string(Arc::new(|v| if v { "On".into() } else { "Off".into() }))
}

fn kind(name: &str, v: u8, labels: &'static [&'static str]) -> IntParam {
    IntParam::new(name, v as i32, IntRange::Linear { min: 0, max: labels.len() as i32 - 1 })
        .with_value_to_string(Arc::new(move |v| labels.get(v as usize).copied().unwrap_or("?").to_string()))
        .with_string_to_value(Arc::new(move |s| {
            let s = s.trim();
            labels.iter().position(|l| l.eq_ignore_ascii_case(s)).map(|i| i as i32).or_else(|| s.parse().ok())
        }))
}

/// Declares the parameter struct, its defaults (from preset 0), the mapping to `dsp::Params`, the
/// preset loader and the editor layout from one table, so the five can never drift apart.
macro_rules! hg_params {
    ($( $section:literal { $( $field:ident : $ty:ident $ctor:ident ( $id:literal, $name:literal $(, $labels:expr)? ) ),* $(,)? } )*) => {
        #[derive(Params)]
        pub struct HgParams {
            #[persist = "editor-state"]
            editor_state: Arc<EguiState>,
            $( $( #[id = $id] pub $field: $ty, )* )*
        }

        impl Default for HgParams {
            fn default() -> Self {
                let d = PRESETS[0].params;
                Self {
                    editor_state: EguiState::from_size(560, 640),
                    $( $( $field: hg_params!(@new $ctor, $name, d.$field $(, $labels)?), )* )*
                }
            }
        }

        impl HgParams {
            fn to_dsp(&self) -> dsp::Params {
                dsp::Params { $( $( $field: hg_params!(@get $ctor, self.$field), )* )* }
            }

            fn load_preset(&self, setter: &ParamSetter, p: &dsp::Params) {
                $( $(
                    setter.begin_set_parameter(&self.$field);
                    setter.set_parameter(&self.$field, hg_params!(@put $ctor, p.$field));
                    setter.end_set_parameter(&self.$field);
                )* )*
            }

            fn draw(&self, ui: &mut egui::Ui, setter: &ParamSetter) {
                $(
                    ui.add_space(6.0);
                    ui.heading($section);
                    egui::Grid::new($section).num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                        $(
                            ui.label($name);
                            ui.add(ParamSlider::for_param(&self.$field, setter).with_width(260.0));
                            ui.end_row();
                        )*
                    });
                )*
            }
        }
    };
    (@new knob, $name:expr, $v:expr) => { knob($name, $v) };
    (@new switch, $name:expr, $v:expr) => { switch($name, $v) };
    (@new kind, $name:expr, $v:expr, $labels:expr) => { kind($name, $v, &$labels) };
    (@get knob, $p:expr) => { $p.value() };
    (@get switch, $p:expr) => { $p.value() };
    (@get kind, $p:expr) => { $p.value() as u8 };
    (@put knob, $v:expr) => { $v };
    (@put switch, $v:expr) => { $v };
    (@put kind, $v:expr) => { $v as i32 };
}

hg_params! {
    "INPUT" {
        input: FloatParam knob("input", "Input"),
    }
    "FUZZ" {
        fuzz_on: BoolParam switch("fuzz_on", "Fuzz On"),
        fuzz_type: IntParam kind("fuzz_type", "Fuzz Circuit", FUZZ_TYPES),
        drive: FloatParam knob("drive", "Fuzz Drive"),
        tone: FloatParam knob("tone", "Fuzz Tone"),
        fuzz_blend: FloatParam knob("fuzz_blend", "Fuzz Blend"),
        gate: FloatParam knob("gate", "Fuzz Gate"),
    }
    "QUACK" {
        quack_on: BoolParam switch("quack_on", "Quack On"),
        quack_type: IntParam kind("quack_type", "Quack Mode", QUACK_TYPES),
        q_sens: FloatParam knob("q_sens", "Quack Sens"),
        q_reso: FloatParam knob("q_reso", "Quack Reso"),
        q_range: FloatParam knob("q_range", "Quack Range"),
        q_mix: FloatParam knob("q_mix", "Quack Mix"),
    }
    "WARBLE" {
        warble_on: BoolParam switch("warble_on", "Warble On"),
        warble_type: IntParam kind("warble_type", "Warble Mode", WARBLE_TYPES),
        w_rate: FloatParam knob("w_rate", "Warble Rate"),
        w_depth: FloatParam knob("w_depth", "Warble Depth"),
        w_mix: FloatParam knob("w_mix", "Warble Mix"),
    }
    "TREMOLO" {
        trem_on: BoolParam switch("trem_on", "Trem On"),
        t_rate: FloatParam knob("t_rate", "Trem Rate"),
        t_depth: FloatParam knob("t_depth", "Trem Depth"),
        t_shape: FloatParam knob("t_shape", "Trem Shape"),
    }
    "4-TRACK TAPE" {
        tape_on: BoolParam switch("tape_on", "Tape On"),
        tape_type: IntParam kind("tape_type", "Tape Stock", TAPE_TYPES),
        saturation: FloatParam knob("saturation", "Saturation"),
        wow: FloatParam knob("wow", "Wow"),
        flutter: FloatParam knob("flutter", "Flutter"),
        hiss: FloatParam knob("hiss", "Hiss"),
    }
    "DUB" {
        dub_on: BoolParam switch("dub_on", "Dub On"),
        generations: FloatParam knob("generations", "Generations"),
        dropouts: FloatParam knob("dropouts", "Dropouts"),
        bits: FloatParam knob("bits", "Bits"),
        downsample: FloatParam knob("downsample", "Downsample"),
    }
    "SPEAKER" {
        box_on: BoolParam switch("box_on", "Speaker On"),
        box_type: IntParam kind("box_type", "Speaker Box", BOX_TYPES),
        bandwidth: FloatParam knob("bandwidth", "Bandwidth"),
        crunch: FloatParam knob("crunch", "Crunch"),
        mono: FloatParam knob("mono", "Mono"),
        honk: FloatParam knob("honk", "Honk"),
    }
    "SPACE" {
        space_on: BoolParam switch("space_on", "Space On"),
        space_type: IntParam kind("space_type", "Space Room", SPACE_TYPES),
        slap: FloatParam knob("slap", "Slap"),
        feedback: FloatParam knob("feedback", "Feedback"),
        spring: FloatParam knob("spring", "Spring"),
        space_mix: FloatParam knob("space_mix", "Space Mix"),
    }
    "SQUASH" {
        squash_on: BoolParam switch("squash_on", "Squash On"),
        squash: FloatParam knob("squash", "Squash"),
        pump: FloatParam knob("pump", "Pump"),
    }
    "MASTER" {
        speed: FloatParam knob("speed", "Tape Speed"),
        mix: FloatParam knob("mix", "Mix"),
        output: FloatParam knob("output", "Output"),
    }
}

pub struct HissAndGlory {
    params: Arc<HgParams>,
    chain: Option<Chain>,
}

impl Default for HissAndGlory {
    fn default() -> Self {
        Self { params: Arc::new(HgParams::default()), chain: None }
    }
}

impl Plugin for HissAndGlory {
    const NAME: &'static str = "Hiss and Glory";
    const VENDOR: &'static str = "Hiss and Glory";
    const URL: &'static str = "https://github.com/liamhiggins2011/hiss-and-glory";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
    ];

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let params = self.params.clone();
        create_egui_editor(
            self.params.editor_state.clone(),
            0usize,
            |_, _| {},
            move |ctx, setter, preset_idx| {
                egui::TopBottomPanel::top("presets").show(ctx, |ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.heading("HISS & GLORY");
                        ui.separator();
                        egui::ComboBox::from_label("preset")
                            .selected_text(PRESETS[*preset_idx].name)
                            .width(220.0)
                            .show_ui(ui, |ui| {
                                for (i, p) in PRESETS.iter().enumerate() {
                                    if ui.selectable_label(*preset_idx == i, p.name).on_hover_text(p.note).clicked() {
                                        *preset_idx = i;
                                        params.load_preset(setter, &p.params);
                                    }
                                }
                            });
                    });
                    ui.label(egui::RichText::new(PRESETS[*preset_idx].note).italics().small());
                    ui.add_space(4.0);
                });
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        params.draw(ui, setter);
                    });
                });
            },
        )
    }

    fn initialize(&mut self, _layout: &AudioIOLayout, config: &BufferConfig, _ctx: &mut impl InitContext<Self>) -> bool {
        let mut chain = Chain::new(config.sample_rate);
        chain.set_params(self.params.to_dsp());
        chain.snap();
        self.chain = Some(chain);
        true
    }

    fn reset(&mut self) {
        if let Some(chain) = self.chain.as_mut() {
            // rebuilding allocates, so only settle the parameters here; delay tails decay naturally
            chain.set_params(self.params.to_dsp());
            chain.snap();
        }
    }

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, _ctx: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let Some(chain) = self.chain.as_mut() else { return ProcessStatus::Normal };
        chain.set_params(self.params.to_dsp());
        for mut frame in buffer.iter_samples() {
            if frame.len() >= 2 {
                let (l, r) = chain.process(*frame.get_mut(0).unwrap(), *frame.get_mut(1).unwrap());
                *frame.get_mut(0).unwrap() = l;
                *frame.get_mut(1).unwrap() = r;
            } else if let Some(s) = frame.get_mut(0) {
                let (l, r) = chain.process(*s, *s);
                *s = 0.5 * (l + r);
            }
        }
        // tape hiss, wow and the space tails keep ringing on silence
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for HissAndGlory {
    const CLAP_ID: &'static str = "com.hiss-and-glory.hiss-and-glory";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Four-track fuzz tape machine for lo-fi indie rock");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::AudioEffect, ClapFeature::Stereo, ClapFeature::Mono, ClapFeature::Distortion];
}

impl Vst3Plugin for HissAndGlory {
    const VST3_CLASS_ID: [u8; 16] = *b"HissAndGloryTape";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Fx, Vst3SubCategory::Distortion];
}

nih_export_clap!(HissAndGlory);
nih_export_vst3!(HissAndGlory);
