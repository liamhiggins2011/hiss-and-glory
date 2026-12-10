# Hiss & Glory

A four-track fuzz tape machine for people making lo-fi indie rock records.

![Hiss & Glory, Side A](docs/side-a.png)

I started this after going back through every Guided by Voices album, a pile of Sebadoh and the first Wavves record. Those albums sound the way they do because somebody plugged a cheap guitar into a blown amp, recorded it to cassette in a basement, bounced it down three times to free up a track, and didn't care that the tape was warbling. The songs were great, and the hiss stayed in. I wanted a tool that gets you to that sound fast, without hunting down a Tascam on eBay or stacking ten plugins and fiddling with them for an hour.

So Hiss & Glory is one window that looks like the cheap gear it's pretending to be: a cassette deck, two VU meters and a row of pedal cards. You drop a WAV on it, pick a tape, mess with the knobs and export.

It's an early, rough project and I'd really like some help with it (see [below](#help-wanted)).

## What's in the box

The signal chain runs left to right across two pages.

Side A is the pedalboard:

- **Fuzz** with four broken circuits (germ, saw, amp, spit), plus drive, tone, blend and a gate. Oversampled 4x so it doesn't alias into whistles.
- **Quack**, an envelope filter in lowpass or bandpass.
- **Warble**: thrift-store chorus, vibrato, or "seasick" for the woozy stuff.
- **Tremolo**, surf-amp style, with speed, depth and a chop control.

Side B is tape and room:

- **4-Track**: tape saturation, wow, flutter and hiss, with four tape stocks (Type I, CrO2, microcassette, VHS).
- **Dub**: a copy of a copy. Generation loss, dropouts, bit rot and crumble.
- **Speaker**: what's it playing on? Boombox, AM radio, phone or Walkman.
- **Space**: slapback, spring, stairwell or tiled bathroom.
- **Squash**, a compressor that breathes and pumps.

The master section has input, varispeed, mix and output. The transport has rewind, fast-forward, loop, a tape-stop "brake", live input, and an A/B bypass so you can hear how far you've wandered from the dry track.

There are 14 tape presets to start from: Basement Anthem, Kitchen Table, Blown Beach Party, Garage Boombox, 4th Generation Dub, Slacker Jangle, Shoebox of Demos, Surf Tremolo, Seasick Chorus, AM Radio Hit, Microcassette Memo, VHS Summer, Stairwell Quack and Clean-ish. None of them are sacred. Shuffle rolls a random one.

**Match a Record** listens to a song you already own and nudges the knobs toward it. It measures the low and high end, the hiss floor, stereo width and how squashed the mix is. It all happens on your machine; nothing gets uploaded.

Exports are 24-bit stereo WAV. If you haven't loaded anything, an 8-bar garage loop is built in so there's something to play with.

Small things: drag knobs to turn them, hold shift for fine moves, double-click to reset to noon.

## Building it

You need a recent Rust toolchain.

```sh
git clone https://github.com/liamhiggins2011/hiss-and-glory
cd hiss-and-glory
cargo run --release
```

### As a VST3 / CLAP plug-in

Hiss & Glory also runs as an audio effect inside your DAW, built with [nih-plug](https://github.com/robbert-vdh/nih-plug). It uses the same DSP and the same 14 presets as the standalone app, and every knob, footswitch and type selector is automatable. On Linux:

```sh
cd plugin
./install.sh
```

That builds it and installs `Hiss and Glory.vst3` into `~/.vst3` and `Hiss and Glory.clap` into `~/.clap`. Rescan plug-ins in your DAW. It's been tested in Ardour on Fedora.

It's written in Rust with [egui/eframe](https://github.com/emilk/egui) for the UI and [cpal](https://github.com/RustAudio/cpal) for audio. I've only run it on Fedora Linux so far. It should build on macOS and Windows, but nobody has tried yet.

## Help wanted

I'm a musician first, and there's a lot here I'd like more experienced audio developers to look at. If any of this is your thing, please open an issue or a PR, even a small one.

- **The plug-in.** The VST3/CLAP version in `plugin/` works in Ardour on Linux. Its editor is still a preset picker and plain sliders, not the full pedalboard, and it hasn't been tried on macOS or Windows or in other DAWs. Reports and help are welcome.
- **DSP ears.** The fuzz, tape and room models are my best guesses at what those circuits and machines do. If you know how real cassette saturation, wow and flutter, or a spring tank behave, tell me where I'm wrong.
- **Testing on Mac and Windows.** Does it build? Does audio come out? Do the fonts load?
- **Presets.** If you make records like this, send me your settings. A preset that nails a specific basement or bedroom sound is worth more than any feature I could add.
- **Bugs and clicks.** Glitches, crashes, CPU spikes, anything that sounds broken in a way that isn't the good kind.

If you just use it to make a record, I'd love to hear that too.

## Credits and license

Hiss & Glory is licensed under the GNU GPL v3 or later (see `LICENSE`).

Bundled fonts: Noto Sans Condensed Bold and Extra Condensed Black (SIL Open Font License) and Nimbus Mono PS Bold (URW++, distributed under the GPL with a font exception).

The bands mentioned above are just what I was listening to while building it. This project isn't affiliated with any of them.
