# Rumpl

Sample-free General MIDI player and renderer. Every voice is generated
algorithmically — no SoundFont, no sample library, no FluidSynth.
Expect a chiptune / analog-synth aesthetic.


## Listen

**[▶ Play the demos in your browser](https://ad-si.github.io/Rumpl/)** —
every General MIDI program, drum kit, drum sound and MIDI feature.

Or open single renders of the demo MIDIs in
[`examples/`](https://github.com/ad-si/Rumpl/tree/main/examples) (Opus):

- Keys:
  [acoustic grand piano][piano],
  [electric piano][ep],
  [drawbar organ][organ],
  [marimba][marimba]
- Strings:
  [nylon guitar][guitar],
  [slap bass][bass],
  [violin][violin],
  [string ensemble][strings]
- Winds and voices:
  [trumpet][trumpet],
  [alto sax][sax],
  [flute][flute],
  [choir][choir]
- Synths:
  [sawtooth lead][saw],
  [warm pad][pad]
- Drums:
  [rock groove and GM drum map][drums],
  [TR-808 kit][808],
  [brush kit][brush]

All 128 programs: [`examples/instruments/`][instruments],
every drum sound: [`examples/drums/`][drumdir],
every MIDI feature (off vs. on): [`examples/features/`][features].

[piano]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/000-acoustic-grand-piano.opus
[ep]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/004-electric-piano-1.opus
[organ]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/016-drawbar-organ.opus
[marimba]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/012-marimba.opus
[guitar]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/024-acoustic-guitar-nylon.opus
[bass]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/036-slap-bass-1.opus
[violin]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/040-violin.opus
[strings]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/048-string-ensemble-1.opus
[trumpet]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/056-trumpet.opus
[sax]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/065-alto-sax.opus
[flute]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/073-flute.opus
[choir]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/052-choir-aahs.opus
[saw]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/081-lead-2-sawtooth.opus
[pad]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/089-pad-2-warm.opus
[drums]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/instruments/128-drum-kit.opus
[808]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/kits/025-tr-808.opus
[brush]: https://raw.githubusercontent.com/ad-si/Rumpl/main/examples/kits/040-brush.opus
[instruments]: https://github.com/ad-si/Rumpl/tree/main/examples/instruments
[drumdir]: https://github.com/ad-si/Rumpl/tree/main/examples/drums
[features]: https://github.com/ad-si/Rumpl/tree/main/examples/features


## Install

```sh
cargo install rumpl
```

Or from a local checkout:

```sh
cargo install --path .
```


## Usage

```sh
rumpl play   file.mid               # real-time playback
rumpl play   file.mid --start 1:30 --loop
rumpl render file.mid               # render to file.wav alongside the input
rumpl render file.mid out.wav       # offline render to 44.1 kHz / 16-bit stereo WAV
rumpl render file.mid - | sox -t wav - out.flac   # render to stdout
rumpl listen                        # play the synth from a MIDI input port
rumpl info   file.mid               # format, length, tempos and voices
rumpl instruments                   # list the 128 GM programs
rumpl demo   <target> <out>         # write a demo MIDI file (see `rumpl demo --help`)
```

Input files can be Standard MIDI Files of format 0, 1 or 2
(metrical or SMPTE timing), or RIFF-wrapped RMID (`.rmi`) files.

Flags:

- `--gain <f32>` — master gain (default `0.8`)
- `--sample-rate <u32>` — render sample rate (default `44100`)
- `--tail <f32>` — render seconds of release tail after last note-off (default `3.0`)

`play`:

- `--start <time>` — start position: seconds, `m:ss` or `h:mm:ss`
- `--loop` — loop from the start position to the end of the song
- `-q`, `--quiet` — no status line

While playing in a terminal a status line shows the position, the length
and a progress bar. Keys: space or `p` pause, `←`/`→` seek 5 s,
`↓`/`↑` seek 30 s, `Home` or `0` back to the start, `l` toggle the loop,
`q`/`Esc` quit. Seeking chases controllers, programs and SysEx, so a jump
into the middle of a song sounds the same as playing up to it.

`render`:

- `--format s16|s24|f32` — 16-bit (default), 24-bit or 32-bit float WAV
- `--no-dither` — 16-bit and 24-bit output is TPDF-dithered by default
  (deterministic, so renders stay reproducible); this turns it off
- An output path of `-` writes the WAV to stdout

`listen`:

- `--list`, `-l` — list the MIDI input ports
- `--port <index|name>`, `-p` — the port to use (default: the first one;
  a virtual `rumpl` port if there is none)
- `--virtual` — create a virtual input port named `rumpl` (macOS, Linux)
- `--buffer <frames>` — audio buffer size (default `256`, ≈ 6 ms)


## Library

`rumpl` can also be used as a library.
Disable the default features to skip the CLI dependencies:

```toml
rumpl = { version = "0.4", default-features = false, features = ["play"] }
```

```rust
use std::path::Path;
let seq = rumpl::midi::load(Path::new("song.mid"))?;
rumpl::output::play::play(seq, 0.8, 3.0)?; // gain, tail seconds; blocks until done
```

`output::play::Player` plays in the background with `pause`, `seek`,
`set_looping` and `position`.
To render to a file instead:
`rumpl::output::render::render_to_wav(&seq, Path::new("song.wav"), 44_100, 0.8, 3.0)?`,
or `render_to_path` / `render_to_writer` with `RenderOptions`
(sample format, dither) for 24-bit, float or any `Write`.

`play` needs the `play` feature, which uses `cpal`
(on Linux this requires the ALSA headers, e.g. `libasound2-dev`).
Live MIDI input (`output::listen`) needs the `live` feature (`midir`).
Rendering is always available.
See [docs.rs/rumpl](https://docs.rs/rumpl) for the API.


## How it works

- `midly` parses the SMF; events are merged across tracks (format 2 tracks
  are played one after another) and stamped with absolute times in seconds
  via the tempo map.
- A 64-voice synth maps each MIDI program to a static `Patch` (oscillator stack,
  ADSR, filter, LFO). Channel 10 uses a separate per-key drum patch table.
  Acoustic instruments are physical models instead: plucked strings
  (Karplus-Strong: guitars, basses, harp, sitar, …), struck strings (pianos),
  struck bars, tubes and membranes (mallets, bells, timpani, drums), bowed
  strings and wind instruments (self-oscillating digital waveguides driven by
  a bow, a reed, the lips or an air jet).
- Every channel feeds a shared stereo room reverb (8-line feedback delay
  network, RT60 ≈ 1.9 s). The send level is MIDI CC91 (default 40, as in
  GM2/GS); a file can set CC91 to 0 for a dry channel.
- A chorus send bus (CC93, default 0) and a delay send bus (CC94, default
  0) sit next to the reverb. GS, XG and GM2 SysEx select their types and
  parameters.
- Output goes to `cpal` for `play` and `listen`, or a streaming WAV writer
  for `render`.


## MIDI support

- Channel messages: note on/off with velocity and release velocity,
  program change, pitch bend, channel and polyphonic pressure.
- Controllers: bank select (0/32: GM2/XG drum banks switch a channel to drums;
  GS variation banks (MSB 1–63) and GM2 variation banks (MSB 121, LSB 1–9)
  select the variation tones rumpl models — about 40, e.g. 12-string,
  mandolin, detuned and 60s organs, church bell, carillon, synth bass 101,
  orchestra; others fall back to the capital tone), modulation (1), breath
  (2), foot (4, hi-hat pedal on drum channels), portamento time/switch/control
  (5/65/84), data entry and increment/decrement (6/38/96/97), volume (7), pan
  (10), expression (11), sustain/sostenuto/soft pedals (64/66/67), sound
  controllers 71–78 (resonance, release, attack, brightness, decay, vibrato
  rate/depth/delay), reverb, chorus and delay/variation sends (91/93/94), all
  sound off, reset all controllers, all notes off, omni (as all notes off),
  mono/poly (120–127).
- RPNs: pitch-bend range, fine and coarse tuning, modulation depth range.
  GS/XG NRPNs: vibrato, cutoff/resonance, envelope, and per-key drum pitch,
  level, pan, reverb and chorus send.
- Drum kits by program change on a drum channel (GS/GM2 numbering).
- SysEx: GM/GM2 System On, GS reset, XG System On; master volume, balance
  and tuning (universal, GS and XG); GS key shift and rhythm-part
  assignment; XG transpose and drum part mode.
- Effect SysEx: GS reverb (macro, character, pre-LPF, level, time,
  feedback, pre-delay), chorus (macro, pre-LPF, level, feedback, delay,
  rate, depth, send to reverb/delay) and delay (macro, times, levels,
  feedback, send to reverb) and the GS part sends; GM2 Global Parameter
  Control for reverb and chorus type and time/rate/depth/feedback/send;
  XG reverb, chorus and variation types and parameters, returns, pans and
  sends, the variation as system or insertion effect, and XG part sends.
  Unsupported XG variation types (early reflections, phaser, distortion,
  rotary, EQ, …) are silent.
