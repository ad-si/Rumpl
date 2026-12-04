# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

`rumpl` is a sample-free General MIDI player and renderer written in Rust. There is no SoundFont or sample library: every voice is generated algorithmically from oscillator stacks, ADSR envelopes, filters, LFOs, and 2-op FM. The aesthetic is chiptune / analog-synth, not Sound Canvas. The `--soundfont` flag exists for compatibility but is intentionally ignored.

## Common commands

Use the makefile targets — they are the canonical entry points.

- `make build` — `cargo build --release`
- `make test` — `cargo test -- --show-output` (runs unit tests in `src/` and the `render_smoke` integration test, which shells out to the built binary via `CARGO_BIN_EXE_rumpl`)
- `make format` — `cargo clippy --fix` + `cargo fmt`
- `make install` — `cargo install --path .`

Run a single test: `cargo test <name> -- --show-output` (e.g. `cargo test honours_set_tempo_at_tick_zero`).

Run the binary directly: `cargo run --release -- play file.mid` or `cargo run --release -- render file.mid out.wav`.

## Architecture

The pipeline is a strict three-stage pull: parse → sequence → synth → output.

### `midi.rs` — parse
`midly` decodes the SMF. The parser walks every track to build a tempo map of `(absolute_tick, microseconds_per_quarter)` pairs, deduped per tick (later overrides earlier). Default 120 BPM is only inserted if no tempo event lands on tick 0. SMPTE timecode files are coerced into a quasi-PPQ. A second pass merges all tracks into a flat `Vec<TimedEvent>` sorted by absolute tick, then converts to seconds via the tempo map. The result is a `Sequence { events, duration }` indexed by seconds, not ticks — the synth never sees tempo again.

### `sequencer.rs` — drive synth in fixed blocks
`Sequencer::render_block` walks through `seq.events` and the sample clock together. For each block it splits the block at every event boundary, calls `Synth::render` on each subspan, and dispatches the event in between. Events are converted to sample positions via `time * sr`. There is no internal scheduling drift across blocks; the sample clock is the source of truth.

### `synth/` — voice manager and DSP
- `Synth` owns 16 `Channel`s and up to `MAX_VOICES = 64` `Voice`s. Voice stealing prefers the oldest released voice, falling back to the oldest overall. `Synth::render` mixes channel by channel (scratch buffer) so each channel's mix goes to the dry bus and, scaled by its CC91, to a send bus; the send bus runs through `Reverb` and is added before master gain and the `tanh` soft clip.
- `Reverb` (in `reverb.rs`) is the global room: pre-delay → 4 all-pass diffusers → 8 modulated delay lines (mutually prime, 30–73 ms) with Householder feedback, per-line RT60 gain and an in-loop damping low-pass → two orthogonal output tap patterns for stereo. Deterministic. `WET` is calibrated so that at CC91 = 40 the reverb sits ~15 dB below the dry signal (about FluidSynth's default).
- `Channel` holds per-channel MIDI state: program, CC7/11 volume/expression, pan, mod wheel, CC91 reverb send (default 40/127), sustain, pitch bend, RPN selector. Channel index 9 is the GM drum channel (`is_drums`).
- `Voice` is a tagged union: `VoiceKind::Tonal` (oscillator stack ± 2-op FM ± filter ± LFO), `VoiceKind::Drum` (tone+noise + downward pitch sweep + filter), `VoiceKind::Plucked` (one or more Karplus-Strong `KsString`s, then the patch's optional `drive` and a static `filter` as pickup/cabinet tone), `VoiceKind::Piano` (the modal `Piano` model in `piano.rs`), or `VoiceKind::Modal` (the struck bar/tube/tine model in `modal.rs`). All share an `Env` (unused by piano and modal voices, which own their whole decay and damping). Tonal voices also honour `Patch::drive` (normalized `tanh` before the filter) and a per-oscillator `OscSpec::decay` (percussive partials: Hammond percussion, key click, pipe chiff). For plucked voices the env is only a note-on gate plus a note-off damper — the actual pitched decay comes from the string loop, and idle detection additionally watches a per-voice energy follower so a held string is retired once it rings out.
- `KsString` (in `voice.rs`) is the physical-modelled plucked string: a delay line excited at note-on with a triangular initial displacement peaking at the plucking point (modal spectrum sin(n·π·p)/n² — strong fundamental, gentle roll-off, pluck-position comb built in) plus a little noise for the plectrum chiff, velocity-low-passed for dynamics and DC-removed; fed back through a first-order loop low-pass and a first-order tuning all-pass (fractional-sample delay for exact pitch; the loop filter's phase delay at f0 is subtracted). The loop filter is either the two-tap average set by `damp` (guitars, harpsichord) or, when `PluckSpec::hf_decay` > 0, a one-pole whose loss makes a 1 kHz partial fall 60 dB in `hf_decay` seconds for every note — the two-tap filter's loss per second scales with pitch and leaves bass strings buzzy; the feedback gain is corrected for the one-pole's loss at f0. `decay_gain` sets the feedback so the fundamental falls ~60 dB in the requested ring time; `key_decay_scale` shortens that ring for higher notes. `noise` sets the chiff mixed into the excitation; `magnetic` differentiates the initial shape (rectangular pulse, harmonics ∝ 1/n) to model a velocity-sensing pickup. Live pitch bend is tracked: the buffer has 2 octaves of headroom and `set_bend` retunes the delay once per render block.
- `Piano` (in `piano.rs`) is a modal struck-string model used by GM programs 0–3: every partial is a decaying complex rotor (`z ← z·r·e^{iω}`), processed in 8-wide lanes so the loop vectorizes. Note-on sets up stiff-string inharmonicity (`fₙ = n·f₀·√(1+Bn²)`), 1–3 detuned unison strings (at least 2 rotors per partial, as string polarizations) plus one slow "aftersound" rotor per partial (two-stage decay), deterministic per-key/per-partial scatter of level (±5 dB), frequency (±0.45 Hz, so every partial beats at its own rate) and decay (±30%) — a resynthesis of the real samples from their tracked partials alone (no noise) still sounded like a piano, and those partials move like this; a static, smooth partial set sounds synthetic — a fitted spectral envelope (partials ∝ n^−1.15 × a felt low-pass of ~−22 dB/oct above ≈2.4 kHz at mf, corner ∝ hammer speed), a prompt decay of ≈20 dB/s at C4 doubling every two octaves up, an aftersound plateau around −30 dB (−15 dB in the low bass, −38 dB in the top octaves), an S-shaped string onset (two cascaded one-poles: ~2 ms from the middle up, ~8 ms in the low bass), a strike transient (one extra fast-decaying rotor per partial, ~250 dB/s, growing with partial frequency and hammer speed — listeners judged attacks without it too soft), a fixed random starting phase per partial (the soundboard scrambles phases; in-phase partials make a buzzy once-per-period click in the bass), a shallow strike-position comb, a deterministic soundboard response (steep 85 Hz radiation high-pass + a few dB of ripple over frequency), a bank of fixed soundboard/frame body modes knocked at note-on, weighted by a bell around 0.7× the note pitch (as measured; a fixed low thud sounds like a mallet), much louder and longer-ringing in the top octave (scattered phases + 5 ms fade-in; not damped), Railsback stretch tuning, band-passed hammer noise, and key-position stereo panning. The constants were fitted to 182 dry notes of the Logic Pro Yamaha Grand sample set (`/Library/Application Support/Logic/EXS Factory Samples/01 Acoustic Pianos/Yamaha Grand Piano`, analysis only, never shipped); keep that in mind before retuning by ear. Note-off drops dampers (one flat damping rate for every string rotor, so notes stop crisply without darkening; keys above 88 are undamped). High-frequency losses are deliberately gentle: steep ones (and an impulsive attack) give the bright-then-dull, ringing character of a plucked string — the regression tests `attack_is_struck_not_plucked`, `held_note_keeps_its_brightness` and `release_is_crisp` guard this. `cull()` runs once per render block, drops rotors below −94 dB and drives idle detection. Live pitch bend is not tracked.
- `Modal` (in `modal.rs`) is a bank of decaying complex rotors, one per vibration mode listed in a `ModalSpec` (ratio, level, relative T60), used for EP 1/2 and the mallets/bells (8, 9, 11–14). The mallet is a 2nd-order low-pass on the mode levels whose corner rises with velocity, plus a short band-passed contact noise; modes above 12 kHz are skipped. Options: doublet `spread_cents` (beating/chorus), `pickup` (Rhodes magnetic-pickup quadratic nonlinearity = velocity-dependent bark, DC-blocked), `damper` (T60 after note-off, 0 = undamped), and amplitude `tremolo` whose phase is derived from absolute note-on time so all notes share one "motor" (vibraphone). Tubular bells place modes at (2n+1)²/81·2 × the note, so the strike tone (an octave below mode 4) lands on the played pitch. Live pitch bend is not tracked.
- `patches.rs` maps the 128 GM programs to a static `[Patch; 128]` table built `const`, indexed by `gm_patch(program)`. Edit ranges of programs together — the table is dense, not sparse.
- `drums.rs` maps GM drum note numbers (35..81) to `DrumPatch`s. Drums use mute groups (e.g. open/closed hi-hats choke each other) via the non-zero `group` field — `note_on` on a drum channel scans existing voices in the same group and releases them.
- `osc.rs` / `env.rs` / `filter.rs` are the small DSP primitives: `Wave` (sine/triangle/saw/square/noise), `Env` (ADSR with idle detection), `Svf` (state-variable filter, lowpass/highpass/bandpass).
- LFOs target one of `Pitch` / `Filter` / `Amp` and have a per-voice ramp-in delay. Pitch-bend reads `Channel::pitch_bend` per sample inside the voice render loop, so it tracks live without re-keying.

### `output/` — sinks
- `render.rs`: blocking pull through `Sequencer` for `total_samples` frames, each block written as 16-bit interleaved stereo via `hound`. Block size 512 frames.
- `play.rs`: producer thread renders into a `ringbuf` `HeapRb<f32>` (~185 ms at 44.1 kHz); `cpal` audio callback drains it. Block size 256 frames. Handles f32/i16/u16 device formats and downmixes/fans-out to non-stereo devices. Uses an `AtomicBool` stop flag for shutdown coordination.

## Adding or tweaking sounds

- New tonal program: add a match arm in `patch_for` in `src/synth/patches.rs`. Reuse the existing `OscSpec` constants (`SAW`, `STRING_OSC`, `PAD_OSC`, …) where possible. The `every_program_has_a_patch` test enforces non-empty oscillators and non-zero gain for all 128 slots.
- New drum: add a match arm in `drum_patch` in `src/synth/drums.rs`. Use `group(...)` to wrap a `DrumPatch` for choke behavior.
- New plucked-string program (guitar, bass, harp, pizzicato, …): give the patch a `PluckSpec` via the `plucked(...)` helper in `patches.rs` (see `PLUCK_HARPSI`). The patch's `oscs`/`env` then only serve as an inert fallback that satisfies `every_program_has_a_patch`; `note_on` routes any patch with `pluck: Some(_)` to `Voice::new_plucked`. Tune the timbre with `damp` or `hf_decay` (brightness / decay of the highs), `pluck_pos` (comb colour), `decay` (ring time), `noise` (chiff), `magnetic` (pickup), and the per-rank `StringSpec`s. The basses (32–37, `PLUCK_UPRIGHT` … `PLUCK_POP`) use `hf_decay`; `basses_are_plucked_strings` guards them.
- Mallets, bells, tine/FM electric pianos: give the patch a `ModalSpec` via the `modal(...)` helper (see `MARIMBA`, `TUBULAR_BELLS`, `EP_RHODES`). The `sound_tests` in `patches.rs` guard mallet brightness, EP1 ≠ EP2, pairwise-distinct organs, the bell strike tone and guitar ring/brightness.
- Plucked electric/driven sounds: `plucked(...).with_filter(lp(...)).with_drive(...)` (see programs 26–30).
- Piano variants: give the patch a `PianoSpec` via the `piano(...)` helper in `patches.rs` (see `PIANO_GRAND`). Tune with `decay` (prompt-sound ring at middle C), `brightness` (hammer hardness), `unison_cents` (string detune; large = honky-tonk), `strike_pos`, `hammer` (contact-noise level), `damper`, and `body` (soundboard knock).
- New oscillator waveform or filter mode: extend the `Wave` / `FilterMode` enum and the corresponding `tick`/processing in `osc.rs` / `filter.rs`, then thread it through `OscSpec` / `FilterSpec`.

## Conventions

- Rust edition 2024.
- Nothing depends on a SoundFont, sample file, or external audio asset. Don't add one.
- The render pipeline is deterministic given (sequence, sample rate, gain, tail). The smoke test in `tests/render_smoke.rs` relies on this — peak and frame count are asserted within tolerances.
- Use `Edit`/`Read` over `sed`/`cat`. Use the project search tool over shelling to `grep`.
