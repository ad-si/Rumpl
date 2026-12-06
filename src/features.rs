//! Demo MIDI files for the MIDI features rumpl implements: one short file per
//! feature (`examples/features/`), each playing a phrase with the feature off
//! and then on — or swept through its range — so its effect can be heard in
//! isolation. Every demo is written out as a Standard MIDI File, so it is
//! rendered or played like any other `.mid`.

use anyhow::{Context, Result};
use midly::num::{u4, u14, u15, u24, u28};
use midly::{
  Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent,
  TrackEventKind,
};

/// Ticks per quarter note.
const TPQ: f64 = 480.0;

const DRUMS: u8 = 9;

// GM programs used by the demos.
const PIANO: u8 = 0;
const EPIANO: u8 = 4;
const ORGAN: u8 = 16;
const NYLON: u8 = 24;
const FINGER_BASS: u8 = 33;
const VIOLIN: u8 = 40;
const STRINGS: u8 = 48;
const CHOIR: u8 = 52;
const TRUMPET: u8 = 56;
const ALTO_SAX: u8 = 65;
const FLUTE: u8 = 73;
const SQUARE_LEAD: u8 = 80;
const SAW_LEAD: u8 = 81;
const WARM_PAD: u8 = 89;

/// A message at a time in beats.
enum Msg {
  Midi(u8, MidiMessage),
  SysEx(Vec<u8>),
  Tempo(u32),
}

/// A demo under construction: messages at beat positions.
struct Demo {
  evs: Vec<(f64, u8, Msg)>,
}

impl Demo {
  fn new(bpm: u32) -> Self {
    let mut d = Self { evs: Vec::new() };
    d.push(
      0.0,
      0,
      Msg::Tempo((60_000_000.0 / bpm as f64).round() as u32),
    );
    d
  }

  /// `order` sorts simultaneous messages: setup (0), note-offs (1),
  /// note-ons (2). Equal keys keep insertion order.
  fn push(&mut self, t: f64, order: u8, m: Msg) {
    self.evs.push((t, order, m));
  }

  fn midi(&mut self, t: f64, ch: u8, m: MidiMessage) {
    self.push(t, 0, Msg::Midi(ch, m));
  }

  fn program(&mut self, t: f64, ch: u8, program: u8) {
    self.midi(
      t,
      ch,
      MidiMessage::ProgramChange {
        program: program.into(),
      },
    );
  }

  fn cc(&mut self, t: f64, ch: u8, cc: u8, value: u8) {
    self.midi(
      t,
      ch,
      MidiMessage::Controller {
        controller: cc.into(),
        value: value.into(),
      },
    );
  }

  /// Controller ramp from `v0` to `v1` over `t0..t1`, 32 steps per beat.
  fn cc_ramp(&mut self, t0: f64, t1: f64, ch: u8, cc: u8, v0: u8, v1: u8) {
    ramp(t0, t1, v0 as f64, v1 as f64, |t, v| {
      self.cc(t, ch, cc, v.round() as u8)
    });
  }

  /// Note with release velocity `rel` (0 = none).
  fn note_rel(&mut self, t: f64, dur: f64, ch: u8, key: u8, vel: u8, rel: u8) {
    self.push(
      t,
      2,
      Msg::Midi(
        ch,
        MidiMessage::NoteOn {
          key: key.into(),
          vel: vel.into(),
        },
      ),
    );
    self.push(
      t + dur,
      1,
      Msg::Midi(
        ch,
        MidiMessage::NoteOff {
          key: key.into(),
          vel: rel.into(),
        },
      ),
    );
  }

  fn note(&mut self, t: f64, dur: f64, ch: u8, key: u8, vel: u8) {
    self.note_rel(t, dur, ch, key, vel, 0);
  }

  fn chord(&mut self, t: f64, dur: f64, ch: u8, keys: &[u8], vel: u8) {
    for &k in keys {
      self.note(t, dur, ch, k, vel);
    }
  }

  /// Notes `step` beats apart, each lasting `dur`.
  fn line(
    &mut self,
    t: f64,
    step: f64,
    dur: f64,
    ch: u8,
    keys: &[u8],
    vel: u8,
  ) {
    for (i, &k) in keys.iter().enumerate() {
      self.note(t + i as f64 * step, dur, ch, k, vel);
    }
  }

  /// Pitch bend, −1..1 of the bend range.
  fn bend(&mut self, t: f64, ch: u8, x: f64) {
    let raw = (8192.0 + x.clamp(-1.0, 1.0) * 8191.0).round() as u16;
    self.midi(
      t,
      ch,
      MidiMessage::PitchBend {
        bend: midly::PitchBend(u14::from(raw)),
      },
    );
  }

  fn bend_ramp(&mut self, t0: f64, t1: f64, ch: u8, x0: f64, x1: f64) {
    ramp(t0, t1, x0, x1, |t, x| self.bend(t, ch, x));
  }

  fn pressure_ramp(&mut self, t0: f64, t1: f64, ch: u8, v0: u8, v1: u8) {
    ramp(t0, t1, v0 as f64, v1 as f64, |t, v| {
      self.midi(
        t,
        ch,
        MidiMessage::ChannelAftertouch {
          vel: (v.round() as u8).into(),
        },
      )
    });
  }

  fn poly_ramp(&mut self, t0: f64, t1: f64, ch: u8, key: u8, v0: u8, v1: u8) {
    ramp(t0, t1, v0 as f64, v1 as f64, |t, v| {
      self.midi(
        t,
        ch,
        MidiMessage::Aftertouch {
          key: key.into(),
          vel: (v.round() as u8).into(),
        },
      )
    });
  }

  /// Set a registered parameter (data entry MSB, optional LSB).
  fn rpn(&mut self, t: f64, ch: u8, param: u8, msb: u8, lsb: Option<u8>) {
    self.cc(t, ch, 101, 0);
    self.cc(t, ch, 100, param);
    self.cc(t, ch, 6, msb);
    if let Some(l) = lsb {
      self.cc(t, ch, 38, l);
    }
    // RPN null, so stray data entry can't change it.
    self.cc(t, ch, 101, 127);
    self.cc(t, ch, 100, 127);
  }

  /// Set a GS/XG non-registered parameter.
  fn nrpn(&mut self, t: f64, ch: u8, msb: u8, lsb: u8, value: u8) {
    self.cc(t, ch, 99, msb);
    self.cc(t, ch, 98, lsb);
    self.cc(t, ch, 6, value);
  }

  /// SysEx message body (without F0 / F7).
  fn sysex(&mut self, t: f64, body: &[u8]) {
    self.push(t, 0, Msg::SysEx(body.to_vec()));
  }

  /// Roland GS data set to `addr` with the checksum filled in.
  fn gs(&mut self, t: f64, addr: [u8; 3], data: &[u8]) {
    let mut body = vec![0x41, 0x10, 0x42, 0x12];
    body.extend_from_slice(&addr);
    body.extend_from_slice(data);
    let sum: u32 = addr.iter().chain(data).map(|&b| b as u32).sum();
    body.push(((128 - sum % 128) % 128) as u8);
    self.sysex(t, &body);
  }

  fn write(self, path: &std::path::Path) -> Result<()> {
    let mut evs = self.evs;
    let end = evs.iter().map(|e| e.0).fold(0.0, f64::max) + 1.0;
    // Stable: equal (time, order) keep insertion order.
    evs.sort_by(|a, b| {
      (a.0, a.1).partial_cmp(&(b.0, b.1)).expect("finite times")
    });
    // SysEx packets carry their terminating F7.
    let sysex: Vec<Vec<u8>> = evs
      .iter()
      .map(|(_, _, m)| match m {
        Msg::SysEx(b) => [b.as_slice(), &[0xF7]].concat(),
        _ => Vec::new(),
      })
      .collect();
    let mut track = Vec::with_capacity(evs.len() + 1);
    let mut prev = 0u64;
    let mut delta = |t: f64| {
      let tick = (t * TPQ).round() as u64;
      let d = tick - prev;
      prev = tick;
      u28::from(d as u32)
    };
    for ((t, _, m), sx) in evs.iter().zip(&sysex) {
      let kind = match m {
        Msg::Midi(ch, msg) => TrackEventKind::Midi {
          channel: u4::from(*ch),
          message: *msg,
        },
        Msg::Tempo(us) => {
          TrackEventKind::Meta(MetaMessage::Tempo(u24::from(*us)))
        }
        Msg::SysEx(_) => TrackEventKind::SysEx(sx),
      };
      track.push(TrackEvent {
        delta: delta(*t),
        kind,
      });
    }
    track.push(TrackEvent {
      delta: delta(end),
      kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });
    let smf = Smf {
      header: Header::new(
        Format::SingleTrack,
        Timing::Metrical(u15::from(TPQ as u16)),
      ),
      tracks: vec![track],
    };
    smf
      .save(path)
      .with_context(|| format!("writing {}", path.display()))
  }
}

/// Call `f(t, value)` along a linear ramp, 32 steps per beat (at least 2).
fn ramp(t0: f64, t1: f64, v0: f64, v1: f64, mut f: impl FnMut(f64, f64)) {
  let n = (((t1 - t0) * 32.0).round() as usize).max(2);
  for i in 0..=n {
    let a = i as f64 / n as f64;
    f(t0 + (t1 - t0) * a, v0 + (v1 - v0) * a);
  }
}

// A few recurring phrases.
const C_MAJOR: [u8; 8] = [60, 62, 64, 65, 67, 69, 71, 72];
const MELODY: [u8; 8] = [67, 64, 65, 67, 72, 71, 69, 67];

/// The demos: file name (without extension), one-line description of what to
/// listen for, and the builder.
type Feature = (&'static str, &'static str, fn() -> Demo);

const FEATURES: &[Feature] = &[
  (
    "01-velocity",
    "The same notes from pp to ff (velocity 20 → 127) on piano, strings, sax and nylon guitar: louder and brighter.",
    velocity,
  ),
  (
    "02-release-velocity",
    "Pad and piano notes released slowly (release velocity 1), normally (64) and fast (127): long, normal and short releases.",
    release_velocity,
  ),
  (
    "03-program-change",
    "One phrase, the program changing every bar on one channel: piano, organ, strings, trumpet, flute, lead.",
    program_change,
  ),
  (
    "04-pitch-bend",
    "Bends of ±2 semitones and bend vibrato on a lead, a guitar, a violin, a sax and a piano.",
    pitch_bend,
  ),
  (
    "05-bend-range",
    "RPN 0: the same full bend with range 2, 7, 12 and 24 semitones, then 1.5 (CC38 cents).",
    bend_range,
  ),
  (
    "06-tuning",
    "RPN 1/2: two unison leads, one detuned by +5, +15 and +50 cents (beating), then coarse tuned ±12.",
    tuning,
  ),
  (
    "07-mod-wheel",
    "CC1 swept up and down on a lead, strings, flute and choir (vibrato); on the organ it switches the Leslie to fast.",
    mod_wheel,
  ),
  (
    "08-modulation-depth",
    "RPN 5: full mod wheel with modulation depth 50 (default), 100 and 300 cents.",
    modulation_depth,
  ),
  (
    "09-channel-pressure",
    "Channel aftertouch swells on held strings, sax and a lead: louder, more vibrato, harder bow/breath.",
    channel_pressure,
  ),
  (
    "10-poly-pressure",
    "Polyphonic aftertouch on one note of a held string chord, then on each note in turn.",
    poly_pressure,
  ),
  (
    "11-breath",
    "CC2 breath controller shaping each note of a flute and a sax phrase (swells and fades).",
    breath,
  ),
  (
    "12-volume-expression",
    "CC7 fade out and in, then CC11 expression swells, on strings.",
    volume_expression,
  ),
  (
    "13-pan",
    "CC10: a phrase panned left, centre, right, then swept across.",
    pan,
  ),
  (
    "14-sustain",
    "A piano phrase without, then with, the sustain pedal (CC64), pedalled on each chord change.",
    sustain,
  ),
  (
    "15-sostenuto",
    "A bass note held by the sostenuto pedal (CC66) while staccato chords above stay dry; then the same with sustain, which blurs them.",
    sostenuto,
  ),
  (
    "16-soft-pedal",
    "A piano phrase normally, then with the soft pedal (CC67): quieter and darker.",
    soft_pedal,
  ),
  (
    "17-portamento",
    "CC65/CC5: a lead melody without portamento, then with short, medium and long glides; then CC84 slides into notes.",
    portamento,
  ),
  (
    "18-mono-mode",
    "CC126/127: overlapping (legato) notes in poly, then mono mode with portamento — one voice gliding, falling back to held keys.",
    mono_mode,
  ),
  (
    "19-brightness-resonance",
    "CC74 brightness swept down and up, with CC71 resonance raised, on a saw lead; then brightness on piano and strings.",
    brightness_resonance,
  ),
  (
    "20-envelope-controllers",
    "CC73 attack, CC75 decay and CC72 release: slow vs fast attacks on strings, short vs long decay on piano, short vs long release on a pad.",
    envelope_controllers,
  ),
  (
    "21-vibrato-controllers",
    "CC76 rate, CC77 depth and CC78 delay of the vibrato on a violin and a lead.",
    vibrato_controllers,
  ),
  (
    "22-gs-nrpn",
    "GS/XG NRPNs for the same part controls: vibrato rate/depth, cutoff/resonance and attack/release.",
    gs_nrpn,
  ),
  (
    "23-reverb-send",
    "CC91: the same phrase with reverb send 0, 40 (default) and 127.",
    reverb_send,
  ),
  (
    "24-chorus-send",
    "CC93: electric piano and strings with chorus send 0, 64 and 127.",
    chorus_send,
  ),
  (
    "25-channel-mode",
    "Ending a held chord with CC123 all notes off (it releases), CC120 all sound off (it stops), and CC121 resetting a bend and the mod wheel.",
    channel_mode,
  ),
  (
    "26-drum-kits",
    "A groove and fill on each GS drum kit: Standard, Room, Power, Electronic, TR-808, Jazz, Brush; an orchestral pattern on Orchestra (timpani, snare roll, cymbals); then a tour of the SFX kit.",
    drum_kits,
  ),
  (
    "27-drum-nrpn",
    "Per-key drum NRPNs: snare pitch steps, toms panned across, hi-hat level, a dry vs wet kick.",
    drum_nrpn,
  ),
  (
    "28-hi-hat-pedal",
    "CC4 as the hi-hat pedal: open hats played with the pedal closed turn closed, and closing the pedal chokes a ringing open hat.",
    hi_hat_pedal,
  ),
  (
    "29-bank-select",
    "Bank select MSB 120 turns channel 1 into a drum channel; MSB 121 turns channel 10 into a melodic one.",
    bank_select,
  ),
  (
    "30-sysex-master",
    "SysEx: universal master volume fade, master balance left/right, master tuning, GS key shift.",
    sysex_master,
  ),
  (
    "31-sysex-reset",
    "SysEx: GS rhythm-part assignment and XG drum part mode on melodic channels, then GM System On resetting everything.",
    sysex_reset,
  ),
  (
    "32-gs-reverb-chorus",
    "GS SysEx: reverb macros Room 1 → Panning Delay, then Hall 1 with reverb time 20, 64 and 127; chorus macros Chorus 1 → Short Delay (FB).",
    gs_reverb_chorus,
  ),
  (
    "33-delay-send",
    "CC94: the GS delay with send 0 and 127, then the delay macros Delay 1–3, Pan Delay 1–3 and Pan Repeat, then delay time and feedback raised.",
    delay_send,
  ),
  (
    "34-gm2-effects",
    "GM2 Global Parameter Control: reverb type small room → plate and reverb time; chorus type Chorus 1 → Flanger and chorus rate.",
    gm2_effects,
  ),
  (
    "35-xg-variation",
    "XG: reverb types Hall 1, Room 1, Stage, Plate; chorus, celeste and flanger; then the variation effect as a system effect fed by CC94 (Delay L,C,R, Echo, Cross Delay) and inserted on one part.",
    xg_variation,
  ),
  (
    "36-variation-banks",
    "Bank select variations, each after its capital tone: GS (MSB 8/16) and GM2 (MSB 121, LSB 1/2) — 12-string and mandolin, detuned and 60s organ, church bell and carillon, synth bass 101; then GS orchestra.",
    variation_banks,
  ),
];

/// Names (without extension) and descriptions of the feature demos.
pub fn list() -> impl Iterator<Item = (&'static str, &'static str)> {
  FEATURES.iter().map(|&(name, about, _)| (name, about))
}

/// Write every feature demo into `dir` as `<name>.mid`.
pub fn write_all(dir: &std::path::Path) -> Result<Vec<std::path::PathBuf>> {
  std::fs::create_dir_all(dir)
    .with_context(|| format!("creating {}", dir.display()))?;
  FEATURES
    .iter()
    .map(|(name, _, build)| {
      let path = dir.join(format!("{name}.mid"));
      build().write(&path)?;
      Ok(path)
    })
    .collect()
}

fn velocity() -> Demo {
  let mut d = Demo::new(100);
  let vels = [20u8, 45, 70, 95, 127];
  for (i, prog) in [PIANO, STRINGS, ALTO_SAX, NYLON].into_iter().enumerate() {
    let ch = i as u8;
    let t0 = i as f64 * 11.0;
    d.program(0.0, ch, prog);
    for (j, &v) in vels.iter().enumerate() {
      d.note(t0 + j as f64 * 2.0, 1.5, ch, 60, v);
    }
  }
  d
}

fn release_velocity() -> Demo {
  let mut d = Demo::new(90);
  d.program(0.0, 0, WARM_PAD);
  d.program(0.0, 1, PIANO);
  for (i, rel) in [1u8, 64, 127].into_iter().enumerate() {
    d.note_rel(i as f64 * 6.0, 2.0, 0, 60, 100, rel);
    d.note_rel(i as f64 * 6.0, 2.0, 0, 64, 100, rel);
    d.note_rel(i as f64 * 6.0, 2.0, 0, 67, 100, rel);
  }
  for (i, rel) in [1u8, 64, 127].into_iter().enumerate() {
    d.note_rel(18.0 + i as f64 * 3.0, 1.0, 1, 48, 100, rel);
  }
  d
}

fn program_change() -> Demo {
  let mut d = Demo::new(120);
  for (bar, prog) in [PIANO, ORGAN, STRINGS, TRUMPET, FLUTE, SQUARE_LEAD]
    .into_iter()
    .enumerate()
  {
    let t = bar as f64 * 4.0;
    d.program(t, 0, prog);
    d.line(t, 0.5, 0.45, 0, &MELODY, 96);
  }
  d
}

fn pitch_bend() -> Demo {
  let mut d = Demo::new(90);
  for (i, prog) in [SQUARE_LEAD, NYLON, VIOLIN, ALTO_SAX, PIANO]
    .into_iter()
    .enumerate()
  {
    let ch = i as u8;
    let t = i as f64 * 8.0;
    d.program(0.0, ch, prog);
    d.note(t, 3.5, ch, 64, 100);
    d.bend_ramp(t + 0.5, t + 1.25, ch, 0.0, 1.0);
    d.bend_ramp(t + 1.5, t + 2.25, ch, 1.0, -1.0);
    d.bend_ramp(t + 2.5, t + 3.0, ch, -1.0, 0.0);
    // Bend vibrato.
    d.note(t + 4.0, 3.0, ch, 67, 100);
    let mut x = t + 4.5;
    while x < t + 6.75 {
      d.bend_ramp(x, x + 0.125, ch, 0.0, 0.25);
      d.bend_ramp(x + 0.125, x + 0.25, ch, 0.25, 0.0);
      x += 0.25;
    }
  }
  d
}

fn bend_range() -> Demo {
  let mut d = Demo::new(90);
  d.program(0.0, 0, SAW_LEAD);
  let ranges: [(u8, Option<u8>); 5] =
    [(2, None), (7, None), (12, None), (24, None), (1, Some(50))];
  for (i, (msb, lsb)) in ranges.into_iter().enumerate() {
    let t = i as f64 * 5.0;
    d.rpn(t, 0, 0, msb, lsb);
    d.note(t, 4.0, 0, 60, 100);
    d.bend_ramp(t + 0.5, t + 2.0, 0, 0.0, 1.0);
    d.bend_ramp(t + 2.5, t + 3.5, 0, 1.0, 0.0);
  }
  d
}

fn tuning() -> Demo {
  let mut d = Demo::new(90);
  for ch in 0..2 {
    d.program(0.0, ch, SQUARE_LEAD);
    d.cc(0.0, ch, 10, if ch == 0 { 32 } else { 96 });
  }
  // Fine tuning, 14-bit around 8192 (±100 cents): +5, +15, +50 cents.
  for (i, cents) in [0.0f64, 5.0, 15.0, 50.0].into_iter().enumerate() {
    let t = i as f64 * 5.0;
    let raw = (8192.0 + cents / 100.0 * 8192.0).round() as u16;
    d.rpn(t, 1, 1, (raw >> 7) as u8, Some((raw & 0x7F) as u8));
    d.note(t, 4.0, 0, 69, 90);
    d.note(t, 4.0, 1, 69, 90);
  }
  // Coarse tuning of channel 2 alone: an octave up, then down.
  d.rpn(20.0, 1, 1, 64, Some(0));
  for (i, semis) in [12i32, -12].into_iter().enumerate() {
    let t = 20.0 + i as f64 * 5.0;
    d.rpn(t, 1, 2, (64 + semis) as u8, None);
    d.note(t, 4.0, 0, 69, 90);
    d.note(t, 4.0, 1, 69, 90);
  }
  d
}

fn mod_wheel() -> Demo {
  let mut d = Demo::new(90);
  for (i, prog) in [SQUARE_LEAD, STRINGS, FLUTE, CHOIR].into_iter().enumerate()
  {
    let ch = i as u8;
    let t = i as f64 * 8.0;
    d.program(0.0, ch, prog);
    d.note(t, 7.0, ch, 67, 96);
    d.cc_ramp(t + 1.0, t + 3.5, ch, 1, 0, 127);
    d.cc_ramp(t + 4.0, t + 6.5, ch, 1, 127, 0);
  }
  // Organ: slow Leslie, wheel up = fast (the rotors speed up), down = slow.
  d.program(0.0, 4, ORGAN);
  d.chord(32.0, 12.0, 4, &[48, 55, 60, 64, 67], 96);
  d.cc(36.0, 4, 1, 127);
  d.cc(41.0, 4, 1, 0);
  d
}

fn modulation_depth() -> Demo {
  let mut d = Demo::new(90);
  d.program(0.0, 0, SQUARE_LEAD);
  d.cc(0.0, 0, 1, 127);
  // MSB semitones, LSB in 128ths of 100 cents.
  for (i, (msb, lsb)) in [(0u8, 64u8), (1, 0), (3, 0)].into_iter().enumerate() {
    let t = i as f64 * 5.0;
    d.rpn(t, 0, 5, msb, Some(lsb));
    d.note(t, 4.0, 0, 69, 96);
  }
  d
}

fn channel_pressure() -> Demo {
  let mut d = Demo::new(80);
  for (i, (prog, key)) in [(STRINGS, 60), (ALTO_SAX, 65), (SQUARE_LEAD, 67)]
    .into_iter()
    .enumerate()
  {
    let ch = i as u8;
    let t = i as f64 * 9.0;
    d.program(0.0, ch, prog);
    d.note(t, 8.0, ch, key, 80);
    d.pressure_ramp(t + 1.5, t + 4.0, ch, 0, 127);
    d.pressure_ramp(t + 4.5, t + 7.0, ch, 127, 0);
  }
  d
}

fn poly_pressure() -> Demo {
  let mut d = Demo::new(80);
  d.program(0.0, 0, STRINGS);
  let chord = [55u8, 60, 64, 67];
  d.chord(0.0, 16.0, 0, &chord, 80);
  // The top note swells alone…
  d.poly_ramp(1.0, 3.0, 0, 67, 0, 127);
  d.poly_ramp(3.5, 5.5, 0, 67, 127, 0);
  // …then each note in turn, bottom to top.
  for (i, &k) in chord.iter().enumerate() {
    let t = 6.0 + i as f64 * 2.5;
    d.poly_ramp(t, t + 1.0, 0, k, 0, 127);
    d.poly_ramp(t + 1.25, t + 2.25, 0, k, 127, 0);
  }
  d
}

fn breath() -> Demo {
  let mut d = Demo::new(80);
  for (i, (prog, keys)) in
    [(FLUTE, [72u8, 74, 76, 79]), (ALTO_SAX, [60, 62, 64, 67])]
      .into_iter()
      .enumerate()
  {
    let ch = i as u8;
    let t0 = i as f64 * 13.0;
    d.program(0.0, ch, prog);
    for (j, &k) in keys.iter().enumerate() {
      let t = t0 + j as f64 * 3.0;
      d.note(t, 2.75, ch, k, 90);
      // Alternate swells and fades.
      if j % 2 == 0 {
        d.cc_ramp(t, t + 2.5, ch, 2, 10, 127);
      } else {
        d.cc_ramp(t, t + 2.5, ch, 2, 127, 10);
      }
    }
  }
  d
}

fn volume_expression() -> Demo {
  let mut d = Demo::new(80);
  d.program(0.0, 0, STRINGS);
  d.chord(0.0, 10.0, 0, &[48, 55, 60, 64], 90);
  d.cc_ramp(1.0, 5.0, 0, 7, 100, 0);
  d.cc_ramp(5.5, 9.5, 0, 7, 0, 100);
  d.chord(11.0, 10.0, 0, &[50, 57, 62, 65], 90);
  for k in 0..4 {
    let t = 11.0 + k as f64 * 2.5;
    d.cc_ramp(t, t + 1.25, 0, 11, 40, 127);
    d.cc_ramp(t + 1.25, t + 2.5, 0, 11, 127, 40);
  }
  d
}

fn pan() -> Demo {
  let mut d = Demo::new(110);
  d.program(0.0, 0, SQUARE_LEAD);
  for (i, p) in [0u8, 64, 127].into_iter().enumerate() {
    let t = i as f64 * 4.0;
    d.cc(t, 0, 10, p);
    d.line(t, 0.5, 0.4, 0, &C_MAJOR, 90);
  }
  d.cc_ramp(12.0, 16.0, 0, 10, 0, 127);
  d.cc_ramp(16.0, 20.0, 0, 10, 127, 0);
  for i in 0..16 {
    d.note(12.0 + i as f64 * 0.5, 0.4, 0, C_MAJOR[i % 8], 90);
  }
  d
}

/// Four chords of a progression, a beat apart within each bar.
fn piano_progression(d: &mut Demo, t0: f64, pedal: bool) {
  let chords: [[u8; 4]; 4] = [
    [48, 60, 64, 67],
    [45, 60, 64, 69],
    [41, 60, 65, 69],
    [43, 59, 62, 67],
  ];
  for (i, c) in chords.iter().enumerate() {
    let t = t0 + i as f64 * 2.0;
    // Broken chord: bass, then the upper notes one after another, detached.
    d.note(t, 0.5, 0, c[0], 90);
    d.line(t + 0.5, 0.5, 0.4, 0, &c[1..], 80);
    if pedal {
      // Legato pedalling: up at the change, down just after.
      d.cc(t, 0, 64, 0);
      d.cc(t + 0.05, 0, 64, 127);
    }
  }
  if pedal {
    d.cc(t0 + 8.0, 0, 64, 0);
  }
}

fn sustain() -> Demo {
  let mut d = Demo::new(90);
  d.program(0.0, 0, PIANO);
  piano_progression(&mut d, 0.0, false);
  piano_progression(&mut d, 10.0, true);
  d
}

fn sostenuto() -> Demo {
  let mut d = Demo::new(100);
  d.program(0.0, 0, PIANO);
  for (i, pedal) in [66u8, 64].into_iter().enumerate() {
    let t0 = i as f64 * 10.0;
    d.note(t0, 0.5, 0, 36, 100);
    d.cc(t0 + 0.25, 0, pedal, 127);
    for b in 0..8 {
      let c: &[u8] = if b % 2 == 0 {
        &[60, 64, 67]
      } else {
        &[62, 65, 69]
      };
      d.chord(t0 + 1.0 + b as f64, 0.2, 0, c, 80);
    }
    d.cc(t0 + 9.0, 0, pedal, 0);
  }
  d
}

fn soft_pedal() -> Demo {
  let mut d = Demo::new(90);
  d.program(0.0, 0, PIANO);
  for (i, soft) in [0u8, 127].into_iter().enumerate() {
    let t = i as f64 * 9.0;
    d.cc(t, 0, 67, soft);
    d.line(t, 0.5, 0.45, 0, &MELODY, 96);
    d.chord(t + 4.0, 3.0, 0, &[48, 60, 64, 67], 96);
  }
  d
}

fn portamento() -> Demo {
  let mut d = Demo::new(100);
  d.program(0.0, 0, SAW_LEAD);
  let tune = [60u8, 67, 64, 72, 69, 60, 65, 62];
  for (i, time) in [None, Some(30u8), Some(60), Some(85)]
    .into_iter()
    .enumerate()
  {
    let t = i as f64 * 9.0;
    match time {
      None => d.cc(t, 0, 65, 0),
      Some(v) => {
        d.cc(t, 0, 65, 127);
        d.cc(t, 0, 5, v);
      }
    }
    d.line(t, 1.0, 0.95, 0, &tune, 96);
  }
  // CC84: slide into each note from a fifth below, portamento switch off.
  d.cc(36.0, 0, 65, 0);
  d.cc(36.0, 0, 5, 50);
  for (i, &k) in [64u8, 67, 72].iter().enumerate() {
    let t = 36.0 + i as f64 * 2.0;
    d.cc(t, 0, 84, k - 7);
    d.note(t, 1.75, 0, k, 96);
  }
  d
}

fn mono_mode() -> Demo {
  let mut d = Demo::new(100);
  d.program(0.0, 0, SAW_LEAD);
  // Overlapping notes: each held until after the next one starts, and a
  // trill over a held note.
  let legato = |d: &mut Demo, t0: f64| {
    d.line(t0, 1.0, 1.4, 0, &[60, 62, 64, 65, 67], 96);
    d.note(t0 + 5.0, 3.0, 0, 67, 96);
    for i in 0..5 {
      d.note(t0 + 5.25 + i as f64 * 0.5, 0.25, 0, 69, 96);
    }
  };
  legato(&mut d, 0.0);
  d.cc(9.0, 0, 126, 1);
  d.cc(9.0, 0, 65, 127);
  d.cc(9.0, 0, 5, 40);
  legato(&mut d, 9.5);
  d.cc(19.0, 0, 127, 0);
  d
}

fn brightness_resonance() -> Demo {
  let mut d = Demo::new(90);
  d.program(0.0, 0, SAW_LEAD);
  d.note(0.0, 8.0, 0, 48, 100);
  d.cc_ramp(0.5, 3.5, 0, 74, 64, 0);
  d.cc_ramp(4.0, 7.5, 0, 74, 0, 127);
  // Again with resonance up.
  d.cc(8.5, 0, 74, 64);
  d.cc(8.5, 0, 71, 120);
  d.note(9.0, 8.0, 0, 48, 100);
  d.cc_ramp(9.5, 12.5, 0, 74, 64, 0);
  d.cc_ramp(13.0, 16.5, 0, 74, 0, 127);
  // Piano and strings (no filter of their own: a tone stage): dark, normal,
  // bright.
  for (i, prog) in [PIANO, STRINGS].into_iter().enumerate() {
    let ch = 1 + i as u8;
    d.program(0.0, ch, prog);
    for (j, b) in [10u8, 64, 127].into_iter().enumerate() {
      let t = 18.0 + i as f64 * 9.0 + j as f64 * 3.0;
      d.cc(t, ch, 74, b);
      d.chord(t, 2.5, ch, &[60, 64, 67, 72], 90);
    }
  }
  d
}

fn envelope_controllers() -> Demo {
  let mut d = Demo::new(90);
  d.program(0.0, 0, STRINGS);
  for (i, a) in [64u8, 127, 0].into_iter().enumerate() {
    let t = i as f64 * 4.0;
    d.cc(t, 0, 73, a);
    d.chord(t, 3.0, 0, &[55, 60, 64], 96);
  }
  d.program(0.0, 1, PIANO);
  for (i, dec) in [64u8, 0, 127].into_iter().enumerate() {
    let t = 12.0 + i as f64 * 4.0;
    d.cc(t, 1, 75, dec);
    d.note(t, 3.5, 1, 48, 100);
  }
  d.program(0.0, 2, WARM_PAD);
  for (i, rel) in [64u8, 0, 127].into_iter().enumerate() {
    let t = 24.0 + i as f64 * 6.0;
    d.cc(t, 2, 72, rel);
    d.chord(t, 2.0, 2, &[60, 64, 67], 96);
  }
  d
}

fn vibrato_controllers() -> Demo {
  let mut d = Demo::new(80);
  for (i, prog) in [VIOLIN, SQUARE_LEAD].into_iter().enumerate() {
    let ch = i as u8;
    let t0 = i as f64 * 25.0;
    d.program(0.0, ch, prog);
    // Depth: none, normal, deep.
    for (j, depth) in [0u8, 64, 127].into_iter().enumerate() {
      let t = t0 + j as f64 * 3.0;
      d.cc(t, ch, 77, depth);
      d.note(t, 2.75, ch, 69, 90);
    }
    d.cc(t0 + 9.0, ch, 77, 110);
    // Rate: slow, normal, fast.
    for (j, rate) in [10u8, 64, 127].into_iter().enumerate() {
      let t = t0 + 9.0 + j as f64 * 3.0;
      d.cc(t, ch, 76, rate);
      d.note(t, 2.75, ch, 69, 90);
    }
    d.cc(t0 + 18.0, ch, 76, 64);
    // Delay: vibrato comes in later.
    for (j, delay) in [64u8, 127].into_iter().enumerate() {
      let t = t0 + 18.0 + j as f64 * 3.5;
      d.cc(t, ch, 78, delay);
      d.note(t, 3.25, ch, 69, 90);
    }
  }
  d
}

fn gs_nrpn() -> Demo {
  let mut d = Demo::new(90);
  d.program(0.0, 0, SAW_LEAD);
  // Vibrato rate (1/8) and depth (1/9).
  d.nrpn(0.0, 0, 1, 9, 120);
  d.nrpn(0.0, 0, 1, 8, 40);
  d.note(0.0, 3.0, 0, 69, 90);
  d.nrpn(3.5, 0, 1, 8, 110);
  d.note(3.5, 3.0, 0, 69, 90);
  d.nrpn(7.0, 0, 1, 9, 64);
  d.nrpn(7.0, 0, 1, 8, 64);
  // Cutoff (1/32) swept down with resonance (1/33) up.
  d.nrpn(7.0, 0, 1, 33, 115);
  d.note(7.0, 5.0, 0, 48, 100);
  for i in 0..=16 {
    d.nrpn(7.5 + i as f64 * 0.25, 0, 1, 32, 64 - i * 4);
  }
  d.nrpn(12.5, 0, 1, 32, 64);
  d.nrpn(12.5, 0, 1, 33, 64);
  // Attack (1/99) slow and release (1/102) long.
  d.program(12.5, 0, STRINGS);
  d.nrpn(13.0, 0, 1, 99, 120);
  d.nrpn(13.0, 0, 1, 102, 120);
  d.chord(13.0, 3.0, 0, &[55, 60, 64], 96);
  d
}

fn reverb_send() -> Demo {
  let mut d = Demo::new(100);
  d.program(0.0, 0, PIANO);
  for (i, r) in [0u8, 40, 127].into_iter().enumerate() {
    let t = i as f64 * 7.0;
    d.cc(t, 0, 91, r);
    d.line(t, 0.5, 0.3, 0, &MELODY[..6], 96);
    d.chord(t + 3.0, 0.5, 0, &[48, 60, 64, 67], 100);
  }
  d
}

fn chorus_send() -> Demo {
  let mut d = Demo::new(90);
  for (i, prog) in [EPIANO, STRINGS].into_iter().enumerate() {
    let ch = i as u8;
    d.program(0.0, ch, prog);
    for (j, c) in [0u8, 64, 127].into_iter().enumerate() {
      let t = i as f64 * 15.0 + j as f64 * 5.0;
      d.cc(t, ch, 93, c);
      d.chord(t, 4.0, ch, &[57, 60, 64, 67], 90);
    }
  }
  d
}

fn channel_mode() -> Demo {
  let mut d = Demo::new(90);
  d.program(0.0, 0, WARM_PAD);
  // The notes are "held" far past the controller that ends them.
  d.chord(0.0, 20.0, 0, &[60, 64, 67], 96);
  d.cc(3.0, 0, 123, 0);
  d.chord(7.0, 20.0, 0, &[62, 65, 69], 96);
  d.cc(10.0, 0, 120, 0);
  // Reset all controllers: a bent, vibrato-laden note snaps back.
  d.program(12.0, 1, SQUARE_LEAD);
  d.note(12.0, 6.0, 1, 67, 96);
  d.bend_ramp(12.5, 13.5, 1, 0.0, 1.0);
  d.cc_ramp(12.5, 13.5, 1, 1, 0, 127);
  d.cc(16.0, 1, 121, 0);
  d.cc(18.0, 0, 123, 0);
  d
}

/// One bar of rock groove on channel 10.
fn groove(d: &mut Demo, t: f64) {
  for e in 0..8 {
    let x = t + e as f64 * 0.5;
    d.note(
      x,
      0.1,
      DRUMS,
      if e == 7 { 46 } else { 42 },
      if e % 2 == 0 { 96 } else { 70 },
    );
  }
  d.note(t, 0.1, DRUMS, 36, 110);
  d.note(t + 1.5, 0.1, DRUMS, 36, 96);
  d.note(t + 2.0, 0.1, DRUMS, 36, 110);
  d.note(t + 1.0, 0.1, DRUMS, 38, 104);
  d.note(t + 3.0, 0.1, DRUMS, 38, 104);
}

/// A fill down the toms onto a crash.
fn fill(d: &mut Demo, t: f64) {
  d.line(t, 0.25, 0.1, DRUMS, &[50, 50, 48, 48, 47, 47, 45, 41], 100);
  d.note(t + 2.0, 0.1, DRUMS, 49, 112);
  d.note(t + 2.0, 0.1, DRUMS, 36, 112);
}

fn drum_kits() -> Demo {
  let mut d = Demo::new(110);
  let kits = [0u8, 8, 16, 24, 25, 32, 40];
  for (i, &kit) in kits.iter().enumerate() {
    let t = i as f64 * 12.0;
    d.program(t, DRUMS, kit);
    groove(&mut d, t);
    groove(&mut d, t + 4.0);
    fill(&mut d, t + 8.0);
  }
  // Orchestra kit: GS puts timpani on 41–53 (where the toms and hats are),
  // so it gets an orchestral pattern: bass drum and timpani, a snare roll,
  // a cymbal clash over a timpani roll.
  let t = kits.len() as f64 * 12.0;
  d.program(t, DRUMS, 48);
  for b in 0..4 {
    let x = t + b as f64;
    d.note(x, 0.1, DRUMS, if b % 2 == 0 { 41 } else { 48 }, 100);
    if b % 2 == 0 {
      d.note(x, 0.1, DRUMS, 36, 100);
    }
  }
  for i in 0..16 {
    d.note(
      t + 4.0 + i as f64 * 0.25,
      0.1,
      DRUMS,
      38,
      (50 + i * 4) as u8,
    );
  }
  d.note(t + 8.0, 0.1, DRUMS, 57, 115);
  d.note(t + 8.0, 0.1, DRUMS, 36, 115);
  for i in 0..16 {
    d.note(
      t + 8.0 + i as f64 * 0.125,
      0.1,
      DRUMS,
      41,
      (110 - i * 4) as u8,
    );
  }
  // SFX kit: a tour of its sounds.
  let t = t + 12.0;
  d.program(t, DRUMS, 56);
  let sfx: Vec<u8> = (39..=84).collect();
  d.line(t, 1.0, 0.1, DRUMS, &sfx, 100);
  d
}

fn drum_nrpn() -> Demo {
  let mut d = Demo::new(110);
  // Snare pitch: −6, −3, 0, +3, +6 semitones.
  for (i, semis) in [-6i32, -3, 0, 3, 6].into_iter().enumerate() {
    let t = i as f64;
    d.nrpn(t, DRUMS, 24, 38, (64 + semis) as u8);
    d.note(t, 0.1, DRUMS, 38, 104);
  }
  d.nrpn(5.0, DRUMS, 24, 38, 64);
  // Toms panned hard left → hard right.
  let toms = [50u8, 48, 47, 45, 43, 41];
  for (i, &k) in toms.iter().enumerate() {
    d.nrpn(5.0, DRUMS, 28, k, (1 + i * 25) as u8);
  }
  d.line(6.0, 0.5, 0.1, DRUMS, &toms, 100);
  // Hi-hat level down and back.
  for (i, lvl) in [127u8, 90, 50, 20, 50, 90, 127].into_iter().enumerate() {
    let t = 10.0 + i as f64 * 0.5;
    d.nrpn(t, DRUMS, 26, 42, lvl);
    d.note(t, 0.1, DRUMS, 42, 100);
  }
  // Kick: dry (reverb send 0), then soaked (and the channel send at max).
  d.cc(14.0, DRUMS, 91, 127);
  for (i, send) in [0u8, 127].into_iter().enumerate() {
    let t = 14.0 + i as f64 * 3.0;
    d.nrpn(t, DRUMS, 29, 36, send);
    d.note(t, 0.1, DRUMS, 36, 110);
    d.note(t, 0.1, DRUMS, 38, 100);
  }
  d
}

fn hi_hat_pedal() -> Demo {
  let mut d = Demo::new(100);
  // Open hats with the pedal open…
  d.cc(0.0, DRUMS, 4, 0);
  d.line(0.0, 1.0, 0.1, DRUMS, &[46; 4], 100);
  // …and closed.
  d.cc(4.0, DRUMS, 4, 127);
  d.line(4.0, 1.0, 0.1, DRUMS, &[46; 4], 100);
  // Open hat, then the foot closes it on the off-beat.
  for i in 0..4 {
    let t = 8.0 + i as f64;
    d.cc(t, DRUMS, 4, 0);
    d.note(t, 0.1, DRUMS, 46, 100);
    d.cc(t + 0.5, DRUMS, 4, 127);
  }
  d
}

fn bank_select() -> Demo {
  let mut d = Demo::new(110);
  // Channel 1 becomes a rhythm channel (TR-808 kit)…
  d.cc(0.0, 0, 0, 120);
  d.program(0.0, 0, 25);
  // …and channel 10 a melodic one (finger bass).
  d.cc(0.0, DRUMS, 0, 121);
  d.program(0.0, DRUMS, FINGER_BASS);
  let beat = |d: &mut Demo, t0: f64| {
    for e in 0..16 {
      let t = t0 + e as f64 * 0.5;
      d.note(t, 0.1, 0, 42, 90);
      if e % 4 == 0 {
        d.note(t, 0.1, 0, 36, 110);
      }
      if e % 4 == 2 {
        d.note(t, 0.1, 0, 38, 100);
      }
    }
  };
  let bass = |d: &mut Demo, t0: f64| {
    for bar in 0..2 {
      let t = t0 + bar as f64 * 4.0;
      d.line(t, 0.5, 0.45, DRUMS, &[36, 36, 43, 36, 46, 36, 43, 41], 100);
    }
  };
  // Drums alone, bass alone, then together.
  beat(&mut d, 0.0);
  bass(&mut d, 8.0);
  beat(&mut d, 16.0);
  bass(&mut d, 16.0);
  d
}

fn sysex_master() -> Demo {
  let mut d = Demo::new(100);
  d.program(0.0, 0, STRINGS);
  d.program(0.0, 1, SQUARE_LEAD);
  d.chord(0.0, 8.0, 0, &[48, 55, 60, 64], 90);
  // Universal master volume: down to silence and back.
  ramp(1.0, 7.0, 0.0, 1.0, |t, a| {
    let v = (16383.0 * (1.0 - (2.0 * a - 1.0).abs())).round() as u16;
    let v = 16383 - v;
    d.sysex(
      t,
      &[0x7F, 0x7F, 0x04, 0x01, (v & 0x7F) as u8, (v >> 7) as u8],
    );
  });
  // Master balance: hard left, hard right, centre.
  for (i, bal) in [0u16, 16383, 8192].into_iter().enumerate() {
    let t = 9.0 + i as f64 * 2.0;
    d.sysex(
      t,
      &[0x7F, 0x7F, 0x04, 0x02, (bal & 0x7F) as u8, (bal >> 7) as u8],
    );
    d.line(t, 0.5, 0.4, 1, &[72, 76, 79], 90);
  }
  // Master coarse tuning +2, master fine tuning −50 cents, then reset.
  d.sysex(15.0, &[0x7F, 0x7F, 0x04, 0x04, 0, 66]);
  d.line(15.0, 0.5, 0.45, 1, &MELODY, 90);
  d.sysex(19.0, &[0x7F, 0x7F, 0x04, 0x04, 0, 64]);
  d.sysex(19.0, &[0x7F, 0x7F, 0x04, 0x03, 0, 32]);
  d.line(19.0, 0.5, 0.45, 1, &MELODY, 90);
  d.sysex(23.0, &[0x7F, 0x7F, 0x04, 0x03, 0, 64]);
  // GS key shift: +5 semitones.
  d.gs(23.0, [0x40, 0x00, 0x05], &[69]);
  d.line(23.0, 0.5, 0.45, 1, &MELODY, 90);
  d.gs(27.0, [0x40, 0x00, 0x05], &[64]);
  d.line(27.0, 0.5, 0.45, 1, &MELODY, 90);
  d
}

fn sysex_reset() -> Demo {
  let mut d = Demo::new(110);
  d.sysex(0.0, &[0x7E, 0x7F, 0x09, 0x01]); // GM System On
  // GS: part 2 (channel 2) used as a rhythm part.
  d.gs(0.0, [0x40, 0x12, 0x15], &[1]);
  for e in 0..8 {
    let t = e as f64 * 0.5;
    d.note(t, 0.1, 1, 42, 90);
    if e % 4 == 0 {
      d.note(t, 0.1, 1, 36, 110);
    }
    if e % 4 == 2 {
      d.note(t, 0.1, 1, 38, 100);
    }
  }
  // XG: part 3 in drum mode.
  d.sysex(4.0, &[0x43, 0x10, 0x4C, 0x08, 0x02, 0x07, 0x01]);
  d.line(4.0, 0.5, 0.1, 2, &[41, 43, 45, 47, 48, 50, 49], 100);
  // Mess up channel 1 (volume, pan, bend range, program), then GM System
  // On puts everything back: piano, centred, normal level.
  d.program(8.0, 0, SAW_LEAD);
  d.cc(8.0, 0, 7, 40);
  d.cc(8.0, 0, 10, 0);
  d.line(8.0, 0.5, 0.45, 0, &MELODY, 96);
  d.sysex(12.0, &[0x7E, 0x7F, 0x09, 0x01]);
  d.line(12.5, 0.5, 0.45, 0, &MELODY, 96);
  // Channels 2 and 3 are melodic again: piano.
  d.line(16.5, 0.5, 0.45, 1, &C_MAJOR, 90);
  d
}

/// XG data set to `addr` (model 4C).
fn xg(d: &mut Demo, t: f64, addr: [u8; 3], data: &[u8]) {
  let mut body = vec![0x43, 0x10, 0x4C];
  body.extend_from_slice(&addr);
  body.extend_from_slice(data);
  d.sysex(t, &body);
}

/// GM2 Global Parameter Control: `slot` 1 = reverb, 2 = chorus.
fn gm2_fx(d: &mut Demo, t: f64, slot: u8, param: u8, value: u8) {
  d.sysex(t, &[0x7F, 0x7F, 0x04, 0x05, 1, 1, 1, 1, slot, param, value]);
}

/// A short staccato phrase and a chord: what an effect does to a dry
/// attack and to its tail.
fn stab(d: &mut Demo, t: f64, ch: u8) {
  d.line(t, 0.5, 0.2, ch, &[60, 64, 67, 72], 100);
  d.chord(t + 2.0, 0.25, ch, &[48, 55, 64], 100);
}

fn gs_reverb_chorus() -> Demo {
  let mut d = Demo::new(100);
  d.gs(0.0, [0x40, 0x00, 0x7F], &[0]); // GS reset
  d.program(0.0, 0, PIANO);
  d.cc(0.0, 0, 91, 90);
  // Reverb macros 0–7: Room 1–3, Hall 1–2, Plate, Delay, Panning Delay.
  for m in 0..8u8 {
    let t = 0.5 + m as f64 * 5.0;
    d.gs(t, [0x40, 0x01, 0x30], &[m]);
    stab(&mut d, t, 0);
  }
  // Hall 1 with a short, the default and a long reverb time.
  for (i, time) in [20u8, 64, 127].into_iter().enumerate() {
    let t = 40.5 + i as f64 * 6.0;
    d.gs(t, [0x40, 0x01, 0x30], &[3]);
    d.gs(t, [0x40, 0x01, 0x34], &[time]);
    stab(&mut d, t, 0);
  }
  // Chorus macros 0–7 on strings: Chorus 1–4, Feedback Chorus, Flanger,
  // Short Delay, Short Delay (FB).
  d.cc(58.5, 0, 91, 30);
  d.cc(58.5, 0, 93, 127);
  d.program(58.5, 0, STRINGS);
  for m in 0..8u8 {
    let t = 59.0 + m as f64 * 5.0;
    d.gs(t, [0x40, 0x01, 0x38], &[m]);
    d.chord(t, 3.5, 0, &[55, 62, 67, 71], 90);
  }
  d
}

fn delay_send() -> Demo {
  let mut d = Demo::new(100);
  d.gs(0.0, [0x40, 0x00, 0x7F], &[0]); // GS reset
  d.program(0.0, 0, SQUARE_LEAD);
  d.cc(0.0, 0, 91, 20);
  let phrase = |d: &mut Demo, t: f64| {
    d.line(t, 1.0, 0.25, 0, &[72, 67, 64, 60], 100);
  };
  // Send off, then on (Delay 1, 340 ms).
  phrase(&mut d, 0.5);
  d.cc(6.0, 0, 94, 127);
  phrase(&mut d, 6.5);
  // Delay macros: Delay 1–3, Pan Delay 1–3, Pan Repeat.
  for (i, m) in [0u8, 1, 2, 4, 5, 6, 9].into_iter().enumerate() {
    let t = 13.0 + i as f64 * 7.0;
    d.gs(t, [0x40, 0x01, 0x50], &[m]);
    phrase(&mut d, t);
  }
  // Delay 1 with a longer centre time (0x6A = 550 ms), then more feedback.
  d.gs(62.0, [0x40, 0x01, 0x50], &[0]);
  d.gs(62.0, [0x40, 0x01, 0x52], &[0x6A]);
  phrase(&mut d, 62.0);
  d.gs(70.0, [0x40, 0x01, 0x59], &[64 + 50]);
  phrase(&mut d, 70.0);
  d
}

fn gm2_effects() -> Demo {
  let mut d = Demo::new(100);
  d.sysex(0.0, &[0x7E, 0x7F, 0x09, 0x03]); // GM2 System On
  d.program(0.0, 0, PIANO);
  d.cc(0.0, 0, 91, 90);
  // Reverb types: small, medium, large room, medium, large hall, plate.
  for (i, ty) in [0u8, 1, 2, 3, 4, 8].into_iter().enumerate() {
    let t = 0.5 + i as f64 * 5.0;
    gm2_fx(&mut d, t, 1, 0, ty);
    stab(&mut d, t, 0);
  }
  // Large hall, reverb time 0.37 s, 1 s, 4.5 s.
  for (i, time) in [0u8, 40, 100].into_iter().enumerate() {
    let t = 30.5 + i as f64 * 6.0;
    gm2_fx(&mut d, t, 1, 0, 4);
    gm2_fx(&mut d, t, 1, 1, time);
    stab(&mut d, t, 0);
  }
  // Chorus types: Chorus 1–4, FB Chorus, Flanger.
  d.program(48.5, 0, EPIANO);
  d.cc(48.5, 0, 91, 30);
  d.cc(48.5, 0, 93, 127);
  for ty in 0..6u8 {
    let t = 49.0 + ty as f64 * 5.0;
    gm2_fx(&mut d, t, 2, 0, ty);
    d.chord(t, 3.5, 0, &[57, 60, 64, 67], 90);
  }
  // Chorus 3, rate slow (0.4 Hz) and fast (4 Hz).
  for (i, rate) in [3u8, 33].into_iter().enumerate() {
    let t = 79.0 + i as f64 * 5.0;
    gm2_fx(&mut d, t, 2, 0, 2);
    gm2_fx(&mut d, t, 2, 1, rate);
    d.chord(t, 3.5, 0, &[57, 60, 64, 67], 90);
  }
  d
}

fn xg_variation() -> Demo {
  let mut d = Demo::new(100);
  xg(&mut d, 0.0, [0x00, 0x00, 0x7E], &[0]); // XG System On
  d.program(0.0, 0, PIANO);
  d.cc(0.0, 0, 91, 90);
  // Reverb types: Hall 1, Room 1, Stage 1, Plate.
  for (i, ty) in [0x01u8, 0x02, 0x03, 0x04].into_iter().enumerate() {
    let t = 0.5 + i as f64 * 5.0;
    xg(&mut d, t, [0x02, 0x01, 0x00], &[ty, 0]);
    stab(&mut d, t, 0);
  }
  xg(&mut d, 20.5, [0x02, 0x01, 0x00], &[0x01, 0]);
  // Chorus types: Chorus 1, Celeste 1, Flanger 1.
  d.program(20.5, 0, EPIANO);
  d.cc(20.5, 0, 91, 30);
  d.cc(20.5, 0, 93, 127);
  for (i, ty) in [0x41u8, 0x42, 0x43].into_iter().enumerate() {
    let t = 21.0 + i as f64 * 5.0;
    xg(&mut d, t, [0x02, 0x01, 0x20], &[ty, 0]);
    d.chord(t, 3.5, 0, &[57, 60, 64, 67], 90);
  }
  d.cc(36.0, 0, 93, 0);
  // The variation as a system effect, fed by CC94: Delay L,C,R, Echo,
  // Cross Delay.
  d.program(36.0, 0, SQUARE_LEAD);
  d.cc(36.0, 0, 91, 20);
  d.cc(36.0, 0, 94, 127);
  xg(&mut d, 36.0, [0x02, 0x01, 0x5A], &[1]);
  for (i, ty) in [0x05u8, 0x07, 0x08].into_iter().enumerate() {
    let t = 36.5 + i as f64 * 7.0;
    xg(&mut d, t, [0x02, 0x01, 0x40], &[ty, 0]);
    d.line(t, 1.0, 0.25, 0, &[72, 67, 64, 60], 100);
  }
  // Chorus 1 inserted on part 2 (an organ) while part 1 plays dry:
  // insertion ignores the sends.
  xg(&mut d, 57.5, [0x02, 0x01, 0x5A], &[0]);
  xg(&mut d, 57.5, [0x02, 0x01, 0x40], &[0x41, 0]);
  xg(&mut d, 57.5, [0x02, 0x01, 0x5B], &[1]);
  d.program(57.5, 1, ORGAN);
  d.chord(58.0, 6.0, 1, &[55, 59, 62, 67], 90);
  d.line(58.0, 1.0, 0.25, 0, &[79, 76, 74, 72, 74, 76], 90);
  d
}

fn variation_banks() -> Demo {
  let mut d = Demo::new(110);
  const GUITAR: &[u8] = &[52, 57, 62, 67, 71, 76];
  const BELL: &[u8] = &[60, 67];
  const BASS: &[u8] = &[36, 43, 48, 36];
  // (bank MSB, bank LSB, program, keys, chord?): each variation after its
  // capital tone.
  let tones: [(u8, u8, u8, &[u8], bool); 12] = [
    (0, 0, 25, GUITAR, false),
    (8, 0, 25, GUITAR, false),  // GS 12-string
    (16, 0, 25, GUITAR, false), // GS mandolin
    (0, 0, ORGAN, &[48, 55, 60, 64, 67], true),
    (8, 0, ORGAN, &[48, 55, 60, 64, 67], true), // GS detuned organ
    (16, 0, ORGAN, &[48, 55, 60, 64, 67], true), // GS 60s organ
    (121, 0, 14, BELL, false),
    (121, 1, 14, BELL, false), // GM2 church bell
    (121, 2, 14, BELL, false), // GM2 carillon
    (0, 0, 38, BASS, false),
    (1, 0, 38, BASS, false), // GS synth bass 101
    (8, 0, STRINGS, &[43, 55, 62, 67, 71], true), // GS orchestra
  ];
  for (i, &(msb, lsb, prog, keys, chord)) in tones.iter().enumerate() {
    let t = i as f64 * 5.0;
    d.cc(t, 0, 0, msb);
    d.cc(t, 0, 32, lsb);
    d.program(t, 0, prog);
    if chord {
      d.chord(t + 0.5, 3.5, 0, keys, 90);
    } else {
      d.line(t + 0.5, 0.5, 0.45, 0, keys, 96);
    }
  }
  d
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::midi::{self, Event};

  fn parse(build: fn() -> Demo) -> midi::Sequence {
    static N: std::sync::atomic::AtomicUsize =
      std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir()
      .join(format!("rumpl-features-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("demo-{n}.mid"));
    build().write(&path).unwrap();
    midi::load(&path).unwrap()
  }

  #[test]
  fn every_demo_writes_and_parses() {
    for (name, about, build) in FEATURES {
      let seq = parse(*build);
      assert!(!about.is_empty());
      assert!(
        seq
          .events
          .iter()
          .any(|e| matches!(e.event, Event::NoteOn { .. })),
        "{name} has no notes"
      );
      assert!(
        seq.duration > 5.0 && seq.duration < 150.0,
        "{name}: {} s",
        seq.duration
      );
    }
  }

  #[test]
  fn names_are_unique_and_numbered() {
    for (i, (name, _, _)) in FEATURES.iter().enumerate() {
      assert!(name.starts_with(&format!("{:02}-", i + 1)), "{name}");
    }
  }

  #[test]
  fn demos_carry_their_messages() {
    let has = |build: fn() -> Demo, f: &dyn Fn(&Event) -> bool| {
      parse(build).events.iter().any(|e| f(&e.event))
    };
    assert!(has(release_velocity, &|e| matches!(
      e,
      Event::NoteOff { velocity: 127, .. }
    )));
    assert!(has(channel_pressure, &|e| matches!(
      e,
      Event::ChannelPressure { .. }
    )));
    assert!(has(poly_pressure, &|e| matches!(
      e,
      Event::PolyPressure { .. }
    )));
    assert!(has(sostenuto, &|e| matches!(e, Event::Cc { cc: 66, .. })));
    assert!(has(
      sysex_reset,
      &|e| matches!(e, Event::SysEx(d) if d == &[0x7E, 0x7F, 0x09, 0x01])
    ));
    // GS checksum: address + data + checksum ≡ 0 (mod 128).
    assert!(has(sysex_master, &|e| match e {
      Event::SysEx(d) if d.first() == Some(&0x41) =>
        d[4..].iter().map(|&b| b as u32).sum::<u32>() % 128 == 0,
      _ => false,
    }));
  }

  #[test]
  fn readme_describes_every_demo() {
    let readme = include_str!("../examples/features/readme.md");
    for (name, _, _) in FEATURES {
      assert!(
        readme.contains(&format!("{name}.mid")),
        "{name} missing from readme"
      );
    }
  }
}
