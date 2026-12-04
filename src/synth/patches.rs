use crate::synth::env::EnvSpec;
use crate::synth::filter::FilterMode;
use crate::synth::osc::Wave;

#[derive(Clone, Copy, Debug)]
pub struct OscSpec {
  pub wave: Wave,
  pub detune_cents: f32,
  pub mix: f32,
  pub octave: i32,
}

impl OscSpec {
  pub const fn new(wave: Wave, detune_cents: f32, mix: f32) -> Self {
    Self {
      wave,
      detune_cents,
      mix,
      octave: 0,
    }
  }

  pub const fn at(
    wave: Wave,
    detune_cents: f32,
    mix: f32,
    octave: i32,
  ) -> Self {
    Self {
      wave,
      detune_cents,
      mix,
      octave,
    }
  }
}

#[derive(Clone, Copy, Debug)]
pub struct FilterSpec {
  pub mode: FilterMode,
  pub cutoff: f32,
  pub res: f32,
  pub key_track: f32,  // 0..1
  pub env_amount: f32, // semitones-equivalent multiplier (0..1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoTarget {
  Pitch,
  Filter,
  Amp,
}

#[derive(Clone, Copy, Debug)]
pub struct LfoSpec {
  pub rate: f32, // Hz
  pub depth: f32,
  pub target: LfoTarget,
  pub delay: f32, // seconds before LFO ramps in
}

/// One string rank of a plucked-string (Karplus-Strong) voice. A harpsichord
/// stop is several of these — e.g. an 8' rank plus a 4' rank an octave up.
#[derive(Clone, Copy, Debug)]
pub struct StringSpec {
  pub detune_cents: f32,
  pub octave: i32,
  pub mix: f32,
}

/// Parameters for a plucked-string voice synthesised with an extended
/// Karplus-Strong loop (delay line + damping loop filter + noise excitation).
/// When a `Patch` carries one of these the synth builds a `VoiceKind::Plucked`
/// instead of the oscillator-based `VoiceKind::Tonal`.
#[derive(Clone, Copy, Debug)]
pub struct PluckSpec {
  pub strings: &'static [StringSpec],
  pub decay: f32, // ring time in seconds at middle C (scaled shorter for higher notes)
  pub damp: f32, // loop low-pass amount 0..0.5 — higher damps the highs faster (darker)
  pub pluck_pos: f32, // 0..0.5 plucking point; shapes the comb colouration of the attack
  pub damper: f32,    // note-off damping time in seconds
}

/// Parameters for a modal piano voice (see `synth::piano`). When a `Patch`
/// carries one of these the synth builds a `VoiceKind::Piano`.
#[derive(Clone, Copy, Debug)]
pub struct PianoSpec {
  pub decay: f32, // prompt-sound T60 at middle C, seconds (halves per 2 octaves up)
  pub brightness: f32, // hammer hardness: shortens contact, raises brilliance
  pub unison_cents: f32, // detune spread between the 2–3 strings of a key
  pub strike_pos: f32, // hammer position as a fraction of string length
  pub hammer: f32, // level of the hammer/action knock
  pub damper: f32, // damper T60 at middle C, seconds
  pub body: f32,  // level of the soundboard/frame knock at the attack
}

/// Two-operator FM: modulator/carrier ratio and modulation index in radians,
/// both encoded as fixed-point ×10 to keep `const` evaluation simple.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FmSpec {
  pub ratio_x10: u32,
  pub index_x10: u32,
}

impl FmSpec {
  pub const fn new(ratio_x10: u32, index_x10: u32) -> Self {
    Self {
      ratio_x10,
      index_x10,
    }
  }

  pub fn parts(self) -> (f32, f32) {
    (self.ratio_x10 as f32 / 10.0, self.index_x10 as f32 / 10.0)
  }
}

#[derive(Clone, Copy, Debug)]
pub struct Patch {
  pub oscs: &'static [OscSpec],
  pub env: EnvSpec,
  pub filter: Option<FilterSpec>,
  pub lfo: Option<LfoSpec>,
  pub fm: Option<FmSpec>,
  pub gain: f32,
  pub pluck: Option<PluckSpec>,
  pub piano: Option<PianoSpec>,
}

const fn p(
  oscs: &'static [OscSpec],
  env: EnvSpec,
  filter: Option<FilterSpec>,
  lfo: Option<LfoSpec>,
  fm: Option<FmSpec>,
  gain: f32,
) -> Patch {
  Patch {
    oscs,
    env,
    filter,
    lfo,
    fm,
    gain,
    pluck: None,
    piano: None,
  }
}

/// Build a plucked-string patch. `oscs`/`env` are kept only as an inert
/// fallback (and to satisfy the patch-table invariants); the actual voice is
/// driven entirely by the Karplus-Strong `PluckSpec`.
const fn plucked(
  oscs: &'static [OscSpec],
  gain: f32,
  pluck: PluckSpec,
) -> Patch {
  Patch {
    oscs,
    env: EnvSpec::adsr(0.001, 0.5, 0.0, 0.1),
    filter: None,
    lfo: None,
    fm: None,
    gain,
    pluck: Some(pluck),
    piano: None,
  }
}

/// Build a modal piano patch. As with `plucked`, `oscs`/`env` are an inert
/// fallback; the voice is driven entirely by the `PianoSpec`.
const fn piano(gain: f32, spec: PianoSpec) -> Patch {
  Patch {
    oscs: PIANO_OSC,
    env: EnvSpec::adsr(0.001, 1.0, 0.0, 0.2),
    filter: None,
    lfo: None,
    fm: None,
    gain,
    pluck: None,
    piano: Some(spec),
  }
}

const fn lp(
  cutoff: f32,
  res: f32,
  key_track: f32,
  env_amount: f32,
) -> Option<FilterSpec> {
  Some(FilterSpec {
    mode: FilterMode::Low,
    cutoff,
    res,
    key_track,
    env_amount,
  })
}

const fn vibrato(rate: f32, depth: f32, delay: f32) -> Option<LfoSpec> {
  Some(LfoSpec {
    rate,
    depth,
    target: LfoTarget::Pitch,
    delay,
  })
}

// ---- oscillator stacks ---------------------------------------------------

const SINE: &[OscSpec] = &[OscSpec::new(Wave::Sine, 0.0, 1.0)];
const TRI: &[OscSpec] = &[OscSpec::new(Wave::Triangle, 0.0, 1.0)];
const SAW: &[OscSpec] = &[OscSpec::new(Wave::Saw, 0.0, 1.0)];
const SQR: &[OscSpec] = &[OscSpec::new(Wave::Square, 0.0, 1.0)];

// Inert oscillator fallback for the modal pianos.
const PIANO_OSC: &[OscSpec] = &[OscSpec::new(Wave::Sine, 0.0, 1.0)];

const PIANO_GRAND: PianoSpec = PianoSpec {
  decay: 2.6,
  brightness: 1.0,
  unison_cents: 0.7,
  strike_pos: 0.119,
  hammer: 1.0,
  damper: 0.36,
  body: 0.7,
};

// Same instrument, harder (voiced-up) hammers.
const PIANO_BRIGHT: PianoSpec = PianoSpec {
  brightness: 1.5,
  hammer: 1.2,
  ..PIANO_GRAND
};

// Electric grand (CP-70 style): short strings read by pickups, so no
// soundboard bloom — shorter sustain, brighter, more chorus between strings.
const PIANO_ELECTRIC_GRAND: PianoSpec = PianoSpec {
  decay: 1.6,
  brightness: 1.3,
  unison_cents: 2.5,
  strike_pos: 0.1,
  hammer: 0.5,
  damper: 0.3,
  body: 0.2, // pickups, no soundboard
};

// Honky-tonk: an upright whose unisons have drifted well apart.
const PIANO_HONKY_TONK: PianoSpec = PianoSpec {
  decay: 2.0,
  brightness: 1.1,
  unison_cents: 14.0,
  strike_pos: 0.125,
  hammer: 1.3,
  damper: 0.4,
  body: 1.3, // upright: boxy, knocky
};

const EP_OSC: &[OscSpec] = &[OscSpec::new(Wave::Sine, 0.0, 1.0)];

const ORGAN_OSC: &[OscSpec] = &[
  OscSpec::at(Wave::Sine, 0.0, 0.7, 0), // 8'
  OscSpec::at(Wave::Sine, 0.0, 0.5, 1), // 4'
  OscSpec::at(Wave::Sine, 0.0, 0.3, 2), // 2'
];

const STRING_OSC: &[OscSpec] = &[
  OscSpec::new(Wave::Saw, -7.0, 0.6),
  OscSpec::new(Wave::Saw, 7.0, 0.6),
];

const ENS_OSC: &[OscSpec] = &[
  OscSpec::new(Wave::Saw, -10.0, 0.5),
  OscSpec::new(Wave::Saw, 0.0, 0.5),
  OscSpec::new(Wave::Saw, 10.0, 0.5),
];

const PAD_OSC: &[OscSpec] = &[
  OscSpec::new(Wave::Saw, -12.0, 0.45),
  OscSpec::new(Wave::Saw, 12.0, 0.45),
  OscSpec::at(Wave::Sine, 0.0, 0.3, 1),
];

const SQR_TRI: &[OscSpec] = &[
  OscSpec::new(Wave::Square, 0.0, 0.6),
  OscSpec::new(Wave::Triangle, 0.0, 0.4),
];

const NOISE_OSC: &[OscSpec] = &[OscSpec::new(Wave::Noise, 0.0, 1.0)];

// Inert oscillator fallback for the harpsichord; the real voice is the
// Karplus-Strong pluck below.
const HARPSI_OSC: &[OscSpec] = &[OscSpec::new(Wave::Saw, 0.0, 1.0)];

// Harpsichord: an 8' rank plus the octave-up 4' rank. The 4' is mixed lower and
// detuned a few cents sharp so the two strings beat against each other.
const HARPSI_STRINGS: &[StringSpec] = &[
  StringSpec {
    detune_cents: 0.0,
    octave: 0,
    mix: 1.0,
  }, // 8'
  StringSpec {
    detune_cents: 4.0,
    octave: 1,
    mix: 0.5,
  }, // 4'
];

const PLUCK_HARPSI: PluckSpec = PluckSpec {
  strings: HARPSI_STRINGS,
  decay: 1.6,
  damp: 0.03,
  pluck_pos: 0.15,
  damper: 0.08,
};

const ACCORDION_OSC: &[OscSpec] = &[
  OscSpec::new(Wave::Saw, -5.0, 0.5),
  OscSpec::new(Wave::Saw, 5.0, 0.5),
];

const TANGO_OSC: &[OscSpec] = &[
  OscSpec::new(Wave::Saw, -8.0, 0.5),
  OscSpec::new(Wave::Saw, 8.0, 0.5),
];

const CHOIR_OSC: &[OscSpec] = &[
  OscSpec::new(Wave::Saw, -5.0, 0.4),
  OscSpec::new(Wave::Saw, 5.0, 0.4),
  OscSpec::new(Wave::Sine, 0.0, 0.3),
];

const FIFTHS_OSC: &[OscSpec] = &[
  OscSpec::new(Wave::Saw, 0.0, 0.6),
  OscSpec::at(Wave::Saw, 700.0, 0.5, 0),
];

const CRYSTAL_OSC: &[OscSpec] = &[
  OscSpec::new(Wave::Sine, 0.0, 0.6),
  OscSpec::at(Wave::Sine, 700.0, 0.4, 0),
];

// ---- patch table ---------------------------------------------------------

pub fn gm_patch(program: u8) -> Patch {
  let prog = program.min(127);
  PATCHES[prog as usize]
}

/// General MIDI program name for a 0-based program number (clamped to 0..=127).
pub fn gm_program_name(program: u8) -> &'static str {
  GM_NAMES[program.min(127) as usize]
}

#[rustfmt::skip]
static GM_NAMES: [&str; 128] = [
  // 0-7 Piano
  "Acoustic Grand Piano", "Bright Acoustic Piano", "Electric Grand Piano",
  "Honky-tonk Piano", "Electric Piano 1", "Electric Piano 2", "Harpsichord",
  "Clavinet",
  // 8-15 Chromatic Percussion
  "Celesta", "Glockenspiel", "Music Box", "Vibraphone", "Marimba", "Xylophone",
  "Tubular Bells", "Dulcimer",
  // 16-23 Organ
  "Drawbar Organ", "Percussive Organ", "Rock Organ", "Church Organ",
  "Reed Organ", "Accordion", "Harmonica", "Tango Accordion",
  // 24-31 Guitar
  "Acoustic Guitar (nylon)", "Acoustic Guitar (steel)", "Electric Guitar (jazz)",
  "Electric Guitar (clean)", "Electric Guitar (muted)", "Overdriven Guitar",
  "Distortion Guitar", "Guitar Harmonics",
  // 32-39 Bass
  "Acoustic Bass", "Electric Bass (finger)", "Electric Bass (pick)",
  "Fretless Bass", "Slap Bass 1", "Slap Bass 2", "Synth Bass 1", "Synth Bass 2",
  // 40-47 Strings
  "Violin", "Viola", "Cello", "Contrabass", "Tremolo Strings",
  "Pizzicato Strings", "Orchestral Harp", "Timpani",
  // 48-55 Ensemble
  "String Ensemble 1", "String Ensemble 2", "Synth Strings 1",
  "Synth Strings 2", "Choir Aahs", "Voice Oohs", "Synth Voice", "Orchestra Hit",
  // 56-63 Brass
  "Trumpet", "Trombone", "Tuba", "Muted Trumpet", "French Horn", "Brass Section",
  "Synth Brass 1", "Synth Brass 2",
  // 64-71 Reed
  "Soprano Sax", "Alto Sax", "Tenor Sax", "Baritone Sax", "Oboe", "English Horn",
  "Bassoon", "Clarinet",
  // 72-79 Pipe
  "Piccolo", "Flute", "Recorder", "Pan Flute", "Blown Bottle", "Shakuhachi",
  "Whistle", "Ocarina",
  // 80-87 Synth Lead
  "Lead 1 (square)", "Lead 2 (sawtooth)", "Lead 3 (calliope)", "Lead 4 (chiff)",
  "Lead 5 (charang)", "Lead 6 (voice)", "Lead 7 (fifths)", "Lead 8 (bass + lead)",
  // 88-95 Synth Pad
  "Pad 1 (new age)", "Pad 2 (warm)", "Pad 3 (polysynth)", "Pad 4 (choir)",
  "Pad 5 (bowed)", "Pad 6 (metallic)", "Pad 7 (halo)", "Pad 8 (sweep)",
  // 96-103 Synth Effects
  "FX 1 (rain)", "FX 2 (soundtrack)", "FX 3 (crystal)", "FX 4 (atmosphere)",
  "FX 5 (brightness)", "FX 6 (goblins)", "FX 7 (echoes)", "FX 8 (sci-fi)",
  // 104-111 Ethnic
  "Sitar", "Banjo", "Shamisen", "Koto", "Kalimba", "Bag pipe", "Fiddle",
  "Shanai",
  // 112-119 Percussive
  "Tinkle Bell", "Agogo", "Steel Drums", "Woodblock", "Taiko Drum",
  "Melodic Tom", "Synth Drum", "Reverse Cymbal",
  // 120-127 Sound Effects
  "Guitar Fret Noise", "Breath Noise", "Seashore", "Bird Tweet",
  "Telephone Ring", "Helicopter", "Applause", "Gunshot",
];

static PATCHES: [Patch; 128] = build_patches();

const fn build_patches() -> [Patch; 128] {
  let mut out = [DEFAULT_PATCH; 128];
  let mut i = 0;
  while i < 128 {
    out[i] = patch_for(i as u8);
    i += 1;
  }
  out
}

const DEFAULT_PATCH: Patch = p(
  TRI,
  EnvSpec::adsr(0.005, 0.4, 0.3, 0.3),
  lp(4_000.0, 0.7, 0.5, 0.0),
  None,
  None,
  0.7,
);

const fn patch_for(prog: u8) -> Patch {
  match prog {
    // 0..7 — Pianos
    0 => piano(0.29, PIANO_GRAND),
    1 => piano(0.29, PIANO_BRIGHT),
    2 => piano(0.40, PIANO_ELECTRIC_GRAND),
    3 => piano(0.46, PIANO_HONKY_TONK),
    4 | 5 => p(
      EP_OSC,
      EnvSpec::adsr(0.002, 1.5, 0.0, 0.3),
      lp(4_000.0, 0.7, 0.4, 0.3),
      None,
      Some(FmSpec::new(10, 30)),
      0.7,
    ),
    6 => plucked(
      // harpsichord: physically modelled plucked string (Karplus-Strong)
      HARPSI_OSC,
      0.9,
      PLUCK_HARPSI,
    ),
    7 => p(
      // clavi
      SAW,
      EnvSpec::adsr(0.002, 0.4, 0.0, 0.1),
      lp(3_000.0, 1.0, 0.7, 0.5),
      None,
      None,
      0.7,
    ),

    // 8..15 — Chromatic percussion
    8 | 9 => p(
      // celesta / glockenspiel
      SINE,
      EnvSpec::adsr(0.001, 1.5, 0.0, 0.5),
      None,
      None,
      Some(FmSpec::new(30, 25)),
      0.7,
    ),
    10 => p(
      // music box
      TRI,
      EnvSpec::adsr(0.001, 0.8, 0.0, 0.3),
      None,
      None,
      Some(FmSpec::new(50, 20)),
      0.7,
    ),
    11 | 12 => p(
      // vibraphone / marimba
      SINE,
      EnvSpec::adsr(0.002, 1.5, 0.0, 0.5),
      None,
      Some(LfoSpec {
        rate: 5.0,
        depth: 0.05,
        target: LfoTarget::Amp,
        delay: 0.1,
      }),
      Some(FmSpec::new(40, 15)),
      0.7,
    ),
    13 | 14 => p(
      // xylophone / tubular bells
      SINE,
      EnvSpec::adsr(0.001, 1.0, 0.0, 0.3),
      None,
      None,
      Some(FmSpec::new(35, 30)),
      0.7,
    ),
    15 => p(
      // dulcimer
      TRI,
      EnvSpec::adsr(0.001, 1.2, 0.0, 0.3),
      lp(4_000.0, 0.7, 0.6, 0.0),
      None,
      None,
      0.7,
    ),

    // 16..23 — Organs
    16..=18 => p(
      ORGAN_OSC,
      EnvSpec::adsr(0.01, 0.05, 0.95, 0.05),
      None,
      None,
      None,
      0.6,
    ),
    19 | 20 => p(
      // church/reed organ
      ORGAN_OSC,
      EnvSpec::adsr(0.05, 0.1, 0.95, 0.15),
      lp(3_500.0, 0.7, 0.5, 0.0),
      None,
      None,
      0.6,
    ),
    21 | 22 => p(
      // accordion / harmonica
      ACCORDION_OSC,
      EnvSpec::adsr(0.05, 0.1, 0.85, 0.1),
      lp(3_000.0, 0.8, 0.5, 0.0),
      vibrato(5.5, 0.02, 0.2),
      None,
      0.6,
    ),
    23 => p(
      // tango accordion
      TANGO_OSC,
      EnvSpec::adsr(0.05, 0.1, 0.85, 0.15),
      lp(2_800.0, 0.9, 0.5, 0.0),
      vibrato(6.0, 0.025, 0.2),
      None,
      0.6,
    ),

    // 24..31 — Guitars
    24 | 25 => p(
      // nylon / steel
      TRI,
      EnvSpec::adsr(0.005, 1.0, 0.0, 0.2),
      lp(2_500.0, 0.7, 0.6, 0.5),
      None,
      None,
      0.7,
    ),
    26 | 27 => p(
      // jazz / clean
      SAW,
      EnvSpec::adsr(0.005, 0.8, 0.0, 0.2),
      lp(2_500.0, 0.8, 0.6, 0.5),
      None,
      None,
      0.6,
    ),
    28 | 29 => p(
      // muted / overdriven
      SAW,
      EnvSpec::adsr(0.005, 0.4, 0.2, 0.1),
      lp(1_800.0, 1.5, 0.5, 0.5),
      None,
      None,
      0.6,
    ),
    30 | 31 => p(
      // distortion / harmonics
      SAW,
      EnvSpec::adsr(0.01, 1.5, 0.7, 0.2),
      lp(2_500.0, 2.0, 0.5, 0.4),
      None,
      None,
      0.5,
    ),

    // 32..39 — Bass
    32 | 33 => p(
      // acoustic / fingered
      TRI,
      EnvSpec::adsr(0.005, 0.6, 0.3, 0.1),
      lp(1_500.0, 0.9, 0.5, 0.6),
      None,
      None,
      0.8,
    ),
    34 | 35 => p(
      // picked / fretless
      SAW,
      EnvSpec::adsr(0.005, 0.5, 0.3, 0.1),
      lp(1_400.0, 1.0, 0.5, 0.6),
      None,
      None,
      0.7,
    ),
    36 | 37 => p(
      // slap
      SAW,
      EnvSpec::adsr(0.002, 0.3, 0.1, 0.05),
      lp(2_000.0, 1.5, 0.6, 0.7),
      None,
      None,
      0.7,
    ),
    38 | 39 => p(
      // synth bass 1/2
      SQR,
      EnvSpec::adsr(0.005, 0.4, 0.4, 0.1),
      lp(1_200.0, 1.5, 0.4, 0.6),
      None,
      None,
      0.7,
    ),

    // 40..47 — Solo strings
    40 | 41 => p(
      // violin / viola
      STRING_OSC,
      EnvSpec::adsr(0.08, 0.3, 0.85, 0.2),
      lp(3_500.0, 0.7, 0.5, 0.0),
      vibrato(5.5, 0.02, 0.4),
      None,
      0.6,
    ),
    42 | 43 => p(
      // cello / contrabass
      STRING_OSC,
      EnvSpec::adsr(0.06, 0.3, 0.85, 0.2),
      lp(2_500.0, 0.7, 0.5, 0.0),
      vibrato(5.0, 0.02, 0.3),
      None,
      0.6,
    ),
    44 => p(
      // tremolo strings
      STRING_OSC,
      EnvSpec::adsr(0.05, 0.2, 0.85, 0.15),
      lp(3_000.0, 0.7, 0.5, 0.0),
      Some(LfoSpec {
        rate: 7.0,
        depth: 0.4,
        target: LfoTarget::Amp,
        delay: 0.0,
      }),
      None,
      0.6,
    ),
    45 => p(
      // pizzicato strings
      TRI,
      EnvSpec::adsr(0.005, 0.3, 0.0, 0.1),
      lp(2_500.0, 0.7, 0.6, 0.4),
      None,
      None,
      0.7,
    ),
    46 => p(
      // orchestral harp
      TRI,
      EnvSpec::adsr(0.002, 1.5, 0.0, 0.3),
      lp(3_000.0, 0.7, 0.6, 0.0),
      None,
      None,
      0.7,
    ),
    47 => p(
      // timpani
      SINE,
      EnvSpec::adsr(0.005, 0.8, 0.0, 0.3),
      None,
      None,
      Some(FmSpec::new(14, 50)),
      0.8,
    ),

    // 48..55 — Ensemble
    48 | 49 => p(
      // string ensembles
      ENS_OSC,
      EnvSpec::adsr(0.15, 0.4, 0.85, 0.4),
      lp(3_500.0, 0.7, 0.5, 0.0),
      vibrato(5.0, 0.015, 0.3),
      None,
      0.55,
    ),
    50 | 51 => p(
      // synth strings
      ENS_OSC,
      EnvSpec::adsr(0.2, 0.5, 0.85, 0.5),
      lp(3_000.0, 0.8, 0.5, 0.0),
      vibrato(5.5, 0.02, 0.3),
      None,
      0.55,
    ),
    52 | 53 => p(
      // choir aahs / voice oohs
      CHOIR_OSC,
      EnvSpec::adsr(0.12, 0.3, 0.85, 0.4),
      lp(2_200.0, 1.2, 0.5, 0.0),
      vibrato(5.5, 0.015, 0.4),
      None,
      0.55,
    ),
    54 => p(
      // synth voice
      ENS_OSC,
      EnvSpec::adsr(0.1, 0.3, 0.85, 0.3),
      lp(2_500.0, 1.0, 0.5, 0.0),
      vibrato(5.5, 0.02, 0.3),
      None,
      0.55,
    ),
    55 => p(
      // orchestra hit
      ENS_OSC,
      EnvSpec::adsr(0.005, 0.6, 0.0, 0.2),
      lp(3_500.0, 0.8, 0.5, 0.5),
      None,
      None,
      0.7,
    ),

    // 56..63 — Brass
    56..=59 => p(
      // trumpet / trombone / tuba / muted trumpet
      SAW,
      EnvSpec::adsr(0.04, 0.15, 0.9, 0.15),
      lp(2_500.0, 0.9, 0.7, 0.5),
      vibrato(5.0, 0.012, 0.35),
      None,
      0.6,
    ),
    60 | 61 => p(
      // french horn / brass section
      SAW,
      EnvSpec::adsr(0.06, 0.2, 0.9, 0.2),
      lp(2_200.0, 0.8, 0.6, 0.4),
      vibrato(5.0, 0.01, 0.3),
      None,
      0.6,
    ),
    62 | 63 => p(
      // synth brass
      SAW,
      EnvSpec::adsr(0.04, 0.2, 0.85, 0.15),
      lp(2_500.0, 1.2, 0.6, 0.6),
      None,
      None,
      0.6,
    ),

    // 64..71 — Reed
    64..=67 => p(
      // saxophones
      SQR_TRI,
      EnvSpec::adsr(0.05, 0.15, 0.85, 0.15),
      lp(2_800.0, 1.0, 0.6, 0.4),
      vibrato(5.0, 0.012, 0.3),
      None,
      0.6,
    ),
    68 | 69 => p(
      // oboe / english horn
      SQR,
      EnvSpec::adsr(0.04, 0.15, 0.85, 0.15),
      lp(3_000.0, 0.9, 0.6, 0.3),
      vibrato(5.5, 0.012, 0.3),
      None,
      0.55,
    ),
    70 | 71 => p(
      // bassoon / clarinet
      SQR,
      EnvSpec::adsr(0.05, 0.15, 0.85, 0.15),
      lp(2_500.0, 0.8, 0.6, 0.3),
      vibrato(5.0, 0.01, 0.3),
      None,
      0.55,
    ),

    // 72..79 — Pipe
    72..=75 => p(
      // piccolo / flute / recorder / pan flute
      TRI,
      EnvSpec::adsr(0.06, 0.1, 0.9, 0.15),
      lp(4_000.0, 0.7, 0.6, 0.0),
      vibrato(5.5, 0.02, 0.3),
      None,
      0.55,
    ),
    76..=79 => p(
      // bottle / shakuhachi / whistle / ocarina
      SINE,
      EnvSpec::adsr(0.08, 0.1, 0.85, 0.2),
      lp(3_500.0, 0.7, 0.5, 0.0),
      vibrato(5.5, 0.02, 0.3),
      None,
      0.55,
    ),

    // 80..87 — Synth lead
    80 => p(
      // square lead
      SQR,
      EnvSpec::adsr(0.005, 0.1, 0.9, 0.1),
      lp(3_000.0, 0.9, 0.5, 0.0),
      None,
      None,
      0.6,
    ),
    81 => p(
      // saw lead
      SAW,
      EnvSpec::adsr(0.005, 0.1, 0.9, 0.1),
      lp(3_500.0, 0.9, 0.5, 0.0),
      None,
      None,
      0.6,
    ),
    82 | 83 => p(
      // calliope / chiff
      TRI,
      EnvSpec::adsr(0.01, 0.1, 0.9, 0.15),
      lp(2_500.0, 0.8, 0.5, 0.0),
      vibrato(5.5, 0.015, 0.2),
      None,
      0.55,
    ),
    84 | 85 => p(
      // charang / voice
      SAW,
      EnvSpec::adsr(0.01, 0.2, 0.85, 0.15),
      lp(2_500.0, 1.2, 0.5, 0.0),
      vibrato(5.0, 0.015, 0.3),
      None,
      0.55,
    ),
    86 | 87 => p(
      // fifths / bass+lead
      FIFTHS_OSC,
      EnvSpec::adsr(0.01, 0.2, 0.85, 0.15),
      lp(2_500.0, 1.0, 0.5, 0.0),
      None,
      None,
      0.55,
    ),

    // 88..95 — Synth pad
    88..=95 => p(
      PAD_OSC,
      EnvSpec::adsr(0.6, 1.0, 0.8, 1.0),
      lp(2_000.0, 1.2, 0.5, 0.4),
      Some(LfoSpec {
        rate: 0.5,
        depth: 200.0, // cutoff modulation in Hz
        target: LfoTarget::Filter,
        delay: 0.0,
      }),
      None,
      0.5,
    ),

    // 96..103 — Synth FX
    96 | 97 => p(
      // rain / soundtrack
      PAD_OSC,
      EnvSpec::adsr(1.0, 1.5, 0.7, 1.5),
      lp(1_800.0, 1.2, 0.5, 0.5),
      Some(LfoSpec {
        rate: 0.3,
        depth: 300.0,
        target: LfoTarget::Filter,
        delay: 0.0,
      }),
      None,
      0.5,
    ),
    98 | 99 => p(
      // crystal / atmosphere
      CRYSTAL_OSC,
      EnvSpec::adsr(0.05, 1.5, 0.4, 1.0),
      lp(3_000.0, 1.0, 0.5, 0.0),
      None,
      Some(FmSpec::new(30, 30)),
      0.55,
    ),
    100 | 101 => p(
      // brightness / goblins
      SAW,
      EnvSpec::adsr(0.5, 1.0, 0.8, 1.0),
      lp(2_500.0, 1.5, 0.5, 0.5),
      Some(LfoSpec {
        rate: 1.0,
        depth: 400.0,
        target: LfoTarget::Filter,
        delay: 0.0,
      }),
      None,
      0.5,
    ),
    102 | 103 => p(
      // echoes / sci-fi
      PAD_OSC,
      EnvSpec::adsr(0.4, 1.0, 0.6, 1.5),
      lp(2_500.0, 1.0, 0.5, 0.3),
      Some(LfoSpec {
        rate: 0.4,
        depth: 300.0,
        target: LfoTarget::Filter,
        delay: 0.0,
      }),
      None,
      0.5,
    ),

    // 104..111 — Ethnic
    104..=109 => p(
      // sitar / banjo / shamisen / koto / kalimba / bagpipe
      SAW,
      EnvSpec::adsr(0.005, 0.6, 0.0, 0.2),
      lp(2_500.0, 0.9, 0.6, 0.5),
      None,
      None,
      0.65,
    ),
    110 | 111 => p(
      // fiddle / shanai
      SAW,
      EnvSpec::adsr(0.05, 0.2, 0.85, 0.2),
      lp(2_800.0, 0.9, 0.6, 0.3),
      vibrato(5.5, 0.018, 0.3),
      None,
      0.6,
    ),

    // 112..119 — Percussive
    112 => p(
      // tinkle bell
      SINE,
      EnvSpec::adsr(0.001, 1.5, 0.0, 0.5),
      None,
      None,
      Some(FmSpec::new(35, 30)),
      0.7,
    ),
    113 | 114 => p(
      // agogo / steel drums
      TRI,
      EnvSpec::adsr(0.002, 0.6, 0.0, 0.2),
      lp(3_000.0, 0.9, 0.6, 0.0),
      None,
      Some(FmSpec::new(25, 20)),
      0.7,
    ),
    115 | 116 => p(
      // woodblock / taiko
      TRI,
      EnvSpec::adsr(0.002, 0.3, 0.0, 0.1),
      lp(2_000.0, 1.5, 0.5, 0.0),
      None,
      None,
      0.7,
    ),
    117 | 118 => p(
      // melodic / synth toms
      SINE,
      EnvSpec::adsr(0.002, 0.4, 0.0, 0.1),
      lp(1_500.0, 1.5, 0.5, 0.0),
      None,
      None,
      0.7,
    ),
    119 => p(
      // reverse cymbal — very rough approximation
      NOISE_OSC,
      EnvSpec::adsr(0.8, 0.05, 0.0, 0.05),
      Some(FilterSpec {
        mode: FilterMode::High,
        cutoff: 5_000.0,
        res: 0.7,
        key_track: 0.0,
        env_amount: 0.0,
      }),
      None,
      None,
      0.4,
    ),

    // 120..127 — Sound FX
    120 => p(
      // guitar fret noise
      NOISE_OSC,
      EnvSpec::adsr(0.001, 0.15, 0.0, 0.05),
      lp(2_500.0, 0.7, 0.0, 0.0),
      None,
      None,
      0.4,
    ),
    121 => p(
      // breath noise
      NOISE_OSC,
      EnvSpec::adsr(0.05, 0.5, 0.0, 0.1),
      Some(FilterSpec {
        mode: FilterMode::Band,
        cutoff: 1_500.0,
        res: 1.0,
        key_track: 0.0,
        env_amount: 0.0,
      }),
      None,
      None,
      0.35,
    ),
    122 => p(
      // seashore
      NOISE_OSC,
      EnvSpec::adsr(0.5, 1.0, 0.6, 1.0),
      lp(1_500.0, 0.7, 0.0, 0.0),
      Some(LfoSpec {
        rate: 0.2,
        depth: 500.0,
        target: LfoTarget::Filter,
        delay: 0.0,
      }),
      None,
      0.4,
    ),
    123 => p(
      // bird tweet — high FM
      SINE,
      EnvSpec::adsr(0.005, 0.2, 0.0, 0.05),
      None,
      Some(LfoSpec {
        rate: 12.0,
        depth: 0.05,
        target: LfoTarget::Pitch,
        delay: 0.0,
      }),
      Some(FmSpec::new(30, 30)),
      0.5,
    ),
    124 => p(
      // telephone ring
      SINE,
      EnvSpec::adsr(0.01, 0.05, 0.85, 0.05),
      None,
      None,
      None,
      0.5,
    ),
    125 => p(
      // helicopter
      NOISE_OSC,
      EnvSpec::adsr(0.05, 0.1, 0.85, 0.2),
      lp(800.0, 1.5, 0.0, 0.0),
      Some(LfoSpec {
        rate: 8.0,
        depth: 0.7,
        target: LfoTarget::Amp,
        delay: 0.0,
      }),
      None,
      0.5,
    ),
    126 => p(
      // applause
      NOISE_OSC,
      EnvSpec::adsr(0.3, 0.5, 0.6, 0.5),
      Some(FilterSpec {
        mode: FilterMode::High,
        cutoff: 1_500.0,
        res: 0.7,
        key_track: 0.0,
        env_amount: 0.0,
      }),
      None,
      None,
      0.4,
    ),
    _ => p(
      // 127 — gunshot
      NOISE_OSC,
      EnvSpec::adsr(0.001, 0.2, 0.0, 0.05),
      lp(2_000.0, 1.5, 0.0, 0.5),
      None,
      None,
      0.6,
    ),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn every_program_has_a_patch() {
    for prog in 0u8..128 {
      let pa = gm_patch(prog);
      assert!(!pa.oscs.is_empty(), "program {prog} has no oscillators");
      assert!(pa.gain > 0.0, "program {prog} has zero gain");
    }
  }
}
