use crate::dsp::Params;

pub struct Preset {
    pub name: &'static str,
    pub note: &'static str,
    pub params: Params,
}

/// Everything off except a kiss of tape; presets start from here.
const B: Params = Params {
    input: 0.5,
    fuzz_on: false,
    fuzz_type: 0,
    drive: 0.4,
    tone: 0.55,
    fuzz_blend: 0.6,
    gate: 0.0,
    quack_on: false,
    quack_type: 0,
    q_sens: 0.5,
    q_reso: 0.4,
    q_range: 0.5,
    q_mix: 0.8,
    warble_on: false,
    warble_type: 0,
    w_rate: 0.35,
    w_depth: 0.4,
    w_mix: 0.5,
    trem_on: false,
    t_rate: 0.45,
    t_depth: 0.5,
    t_shape: 0.2,
    tape_on: true,
    tape_type: 0,
    saturation: 0.3,
    wow: 0.15,
    flutter: 0.15,
    hiss: 0.2,
    dub_on: false,
    generations: 0.2,
    dropouts: 0.0,
    bits: 0.0,
    downsample: 0.0,
    box_on: false,
    box_type: 0,
    bandwidth: 0.3,
    crunch: 0.3,
    mono: 0.5,
    honk: 0.3,
    space_on: false,
    space_type: 1,
    slap: 0.2,
    feedback: 0.2,
    spring: 0.25,
    space_mix: 0.3,
    squash_on: true,
    squash: 0.25,
    pump: 0.3,
    speed: 0.5,
    mix: 1.0,
    output: 0.5,
};

pub const PRESETS: [Preset; 14] = [
    Preset {
        name: "BASEMENT ANTHEM",
        note: "Fist-pump chorus bounced down a 4-track one too many times. Boxy, mono, hissy, pushed into the red.",
        params: Params {
            // tuned from Gemini's estimates for 90s basement 4-track rock
            fuzz_on: true, drive: 0.4, tone: 0.5, fuzz_blend: 0.65, gate: 0.1,
            saturation: 0.8, wow: 0.5, flutter: 0.4, hiss: 0.6,
            dub_on: true, generations: 0.55, dropouts: 0.3,
            box_on: true, bandwidth: 0.6, crunch: 0.7, mono: 0.9, honk: 0.45,
            space_on: true, space_type: 1, slap: 0.2, feedback: 0.15, spring: 0.2, space_mix: 0.3,
            squash: 0.55, pump: 0.5,
            ..B
        },
    },
    Preset {
        name: "KITCHEN TABLE",
        note: "Quiet acoustic confession taped at 2am. No pedal, lots of wow, hiss right up front.",
        params: Params {
            // Gemini's estimates for intimate 4-track confessionals (pedal off: acoustic night)
            saturation: 0.7, wow: 0.4, flutter: 0.3, hiss: 0.65,
            dub_on: true, generations: 0.45, dropouts: 0.25,
            box_on: true, bandwidth: 0.5, crunch: 0.4, mono: 0.7, honk: 0.3,
            space_on: true, space_type: 3, slap: 0.3, feedback: 0.1, spring: 0.3, space_mix: 0.2,
            squash: 0.5, pump: 0.3, input: 0.55,
            ..B
        },
    },
    Preset {
        name: "BLOWN BEACH PARTY",
        note: "Sun-fried surf punk. Fuzz to the max, squashed till it breathes, spring tank sloshing.",
        params: Params {
            // Gemini's estimates for blown-out late-2000s bedroom surf punk
            fuzz_on: true, drive: 0.9, tone: 0.7, fuzz_blend: 1.0,
            saturation: 0.9, wow: 0.6, flutter: 0.5, hiss: 0.55,
            dub_on: true, generations: 0.4, dropouts: 0.3, bits: 0.2, downsample: 0.1,
            box_on: true, bandwidth: 0.7, crunch: 0.9, mono: 0.3, honk: 0.5,
            space_on: true, space_type: 1, slap: 0.6, feedback: 0.35, spring: 0.7, space_mix: 0.55,
            squash: 0.9, pump: 0.8, input: 0.55, output: 0.45,
            ..B
        },
    },
    Preset {
        name: "GARAGE BOOMBOX",
        note: "Whole band around one portable stereo's built-in mic. Mono, honky, speaker crunching.",
        params: Params {
            fuzz_on: true, drive: 0.35, tone: 0.45, fuzz_blend: 0.5,
            saturation: 0.5, wow: 0.25, flutter: 0.3, hiss: 0.35,
            dub_on: true, generations: 0.3, dropouts: 0.1,
            box_on: true, bandwidth: 0.75, crunch: 0.8, mono: 1.0, honk: 0.7,
            space_on: true, space_type: 0, slap: 0.1, feedback: 0.1, spring: 0.15, space_mix: 0.2,
            squash: 0.6, pump: 0.4, output: 0.55,
            ..B
        },
    },
    Preset {
        name: "4TH GENERATION DUB",
        note: "A copy of a copy of a copy, mailed to a friend. Dropouts, droop, crumbling highs.",
        params: Params {
            saturation: 0.7, wow: 0.75, flutter: 0.6, hiss: 0.55,
            dub_on: true, generations: 0.85, dropouts: 0.55, bits: 0.2, downsample: 0.1,
            box_on: true, bandwidth: 0.45, crunch: 0.3, mono: 0.8, honk: 0.3,
            squash: 0.35, pump: 0.5, input: 0.55, output: 0.55,
            ..B
        },
    },
    Preset {
        name: "SLACKER JANGLE",
        note: "Bright, loose and lazy. Light grit, a cheap chorus pedal, a wide slapback.",
        params: Params {
            fuzz_on: true, drive: 0.2, tone: 0.8, fuzz_blend: 0.35,
            warble_on: true, warble_type: 0, w_rate: 0.3, w_depth: 0.45, w_mix: 0.55,
            tape_type: 1, saturation: 0.35, wow: 0.2, flutter: 0.2, hiss: 0.25,
            space_on: true, space_type: 0, slap: 0.4, feedback: 0.3, spring: 0.3, space_mix: 0.4,
            squash: 0.3, pump: 0.3,
            ..B
        },
    },
    Preset {
        name: "SHOEBOX OF DEMOS",
        note: "Bit-rotted, half-speed, found in a closet. Crushed digits meets tired tape.",
        params: Params {
            fuzz_on: true, fuzz_type: 3, drive: 0.5, tone: 0.4, fuzz_blend: 0.5, gate: 0.15,
            saturation: 0.6, wow: 0.5, flutter: 0.4, hiss: 0.5,
            dub_on: true, generations: 0.55, dropouts: 0.3, bits: 0.6, downsample: 0.45,
            box_on: true, bandwidth: 0.55, crunch: 0.5, mono: 0.7, honk: 0.45,
            space_on: true, space_type: 1, slap: 0.2, feedback: 0.25, spring: 0.25, space_mix: 0.3,
            squash: 0.55, pump: 0.45, speed: 0.42,
            ..B
        },
    },
    Preset {
        name: "SURF TREMOLO",
        note: "Choppy amp tremolo into a dripping spring tank. Wet hair, cheap sunglasses.",
        params: Params {
            fuzz_on: true, fuzz_type: 2, drive: 0.45, tone: 0.6, fuzz_blend: 0.8,
            trem_on: true, t_rate: 0.55, t_depth: 0.75, t_shape: 0.75,
            saturation: 0.45, wow: 0.15, flutter: 0.2, hiss: 0.25,
            space_on: true, space_type: 1, slap: 0.2, feedback: 0.2, spring: 0.85, space_mix: 0.6,
            squash: 0.45, pump: 0.4,
            ..B
        },
    },
    Preset {
        name: "SEASICK CHORUS",
        note: "Warped cassette chorus that never quite stays in tune. Dreamy and a bit nauseous.",
        params: Params {
            warble_on: true, warble_type: 2, w_rate: 0.25, w_depth: 0.7, w_mix: 0.7,
            tape_type: 0, saturation: 0.45, wow: 0.55, flutter: 0.3, hiss: 0.4,
            dub_on: true, generations: 0.3, dropouts: 0.1,
            space_on: true, space_type: 2, slap: 0.3, feedback: 0.2, spring: 0.45, space_mix: 0.35,
            squash: 0.35, pump: 0.5,
            ..B
        },
    },
    Preset {
        name: "AM RADIO HIT",
        note: "Your song, heard faintly from the next car over. Narrow, crackly, gloriously mono.",
        params: Params {
            fuzz_on: true, drive: 0.3, tone: 0.5, fuzz_blend: 0.4,
            saturation: 0.5, wow: 0.15, flutter: 0.2, hiss: 0.3,
            box_on: true, box_type: 1, bandwidth: 0.4, crunch: 0.5, mono: 1.0, honk: 0.5,
            space_on: true, space_type: 0, slap: 0.15, feedback: 0.1, spring: 0.1, space_mix: 0.2,
            squash: 0.75, pump: 0.35,
            ..B
        },
    },
    Preset {
        name: "MICROCASSETTE MEMO",
        note: "Song idea hummed into a dictaphone on the bus home. Tiny, wobbly, precious.",
        params: Params {
            tape_type: 2, saturation: 0.6, wow: 0.55, flutter: 0.6, hiss: 0.55,
            dub_on: true, generations: 0.25, dropouts: 0.2, bits: 0.25,
            box_on: true, box_type: 3, bandwidth: 0.5, crunch: 0.4, mono: 1.0, honk: 0.4,
            squash: 0.6, pump: 0.6, input: 0.6,
            ..B
        },
    },
    Preset {
        name: "VHS SUMMER",
        note: "Home-video soundtrack from a summer that may not have happened. Soft, drifting, hazy.",
        params: Params {
            warble_on: true, warble_type: 1, w_rate: 0.15, w_depth: 0.35, w_mix: 0.6,
            tape_type: 3, saturation: 0.35, wow: 0.5, flutter: 0.5, hiss: 0.35,
            dub_on: true, generations: 0.4, dropouts: 0.15,
            space_on: true, space_type: 2, slap: 0.35, feedback: 0.25, spring: 0.5, space_mix: 0.4,
            squash: 0.3, pump: 0.6,
            ..B
        },
    },
    Preset {
        name: "STAIRWELL QUACK",
        note: "Envelope-filter guitar bouncing round a concrete stairwell. Funky, then haunted.",
        params: Params {
            fuzz_on: true, fuzz_type: 1, drive: 0.55, tone: 0.65, fuzz_blend: 0.7,
            quack_on: true, quack_type: 0, q_sens: 0.6, q_reso: 0.6, q_range: 0.6, q_mix: 0.85,
            saturation: 0.45, wow: 0.2, flutter: 0.2, hiss: 0.25,
            space_on: true, space_type: 2, slap: 0.45, feedback: 0.35, spring: 0.6, space_mix: 0.45,
            squash: 0.5, pump: 0.4,
            ..B
        },
    },
    Preset {
        name: "CLEAN-ISH",
        note: "Just a kiss of tape. Start here and ruin it yourself.",
        params: Params { saturation: 0.25, wow: 0.1, flutter: 0.1, hiss: 0.15, squash: 0.2, ..B },
    },
];
