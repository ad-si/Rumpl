use crate::synth::env::EnvSpec;
use crate::synth::filter::FilterMode;
use crate::synth::osc::Wave;

#[derive(Clone, Copy, Debug)]
pub struct OscSpec {
  pub wave: Wave,
  pub detune_cents: f32,
  pub mix: f32,
  pub octave: i32,
  /// T60 in seconds of this oscillator's own decay on top of the patch
  /// envelope (organ percussion, key click, chiff); 0 = sustained.
  pub decay: f32,
}

impl OscSpec {
  pub const fn new(wave: Wave, detune_cents: f32, mix: f32) -> Self {
    Self {
      wave,
      detune_cents,
      mix,
      octave: 0,
      decay: 0.0,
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
      decay: 0.0,
    }
  }

  /// A percussive partial: like `at`, but dying away with T60 `decay` s.
  pub const fn perc(
    wave: Wave,
    detune_cents: f32,
    mix: f32,
    octave: i32,
    decay: f32,
  ) -> Self {
    Self {
      wave,
      detune_cents,
      mix,
      octave,
      decay,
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
  /// T60 in seconds of a 1 kHz partial, the same for every note (one-pole
  /// loop filter; overrides `damp`). 0 = use the two-tap `damp` filter, whose
  /// high-frequency loss per second shrinks with pitch — too little for bass.
  pub hf_decay: f32,
  pub pluck_pos: f32, // 0..0.5 plucking point; shapes the comb colouration of the attack
  pub damper: f32,    // note-off damping time in seconds
  pub noise: f32,     // pluck noise mixed into the initial string shape (chiff)
  /// Magnetic pickup: output the string's velocity rather than its
  /// displacement, so harmonics fall as 1/n instead of 1/n².
  pub magnetic: bool,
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

/// One vibration mode of a struck bar/tube/tine (see `synth::modal`).
#[derive(Clone, Copy, Debug)]
pub struct Mode {
  pub ratio: f32, // frequency relative to the note's pitch
  pub level: f32, // amplitude before the mallet low-pass
  pub decay: f32, // T60 relative to `ModalSpec::decay`
}

const fn mode(ratio: f32, level: f32, decay: f32) -> Mode {
  Mode {
    ratio,
    level,
    decay,
  }
}

/// Parameters for a modal (struck bar / tube / tine) voice. When a `Patch`
/// carries one of these the synth builds a `VoiceKind::Modal`.
#[derive(Clone, Copy, Debug)]
pub struct ModalSpec {
  pub modes: &'static [Mode],
  pub decay: f32, // T60 of a `decay: 1.0` mode at middle C, seconds
  pub key_decay: f32, // T60 scales by 2^(-key_decay) per octave up
  pub corner: f32, // mallet low-pass corner at mf, Hz
  pub hardness: f32, // how strongly the corner follows velocity
  pub click: f32, // mallet contact noise level
  pub onset: f32, // attack ramp time constant, seconds
  pub spread_cents: f32, // split each mode into a beating doublet (0 = off)
  pub pickup: f32, // magnetic-pickup nonlinearity (Rhodes bark), 0 = off
  pub damper: f32, // T60 after note-off, seconds; 0 = undamped
  pub tremolo_hz: f32,
  pub tremolo_depth: f32, // 0..1 amplitude dip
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
  pub modal: Option<ModalSpec>,
  /// Soft-clipping drive (tanh) before the filter, for tonal and plucked
  /// voices; 0 = clean.
  pub drive: f32,
}

impl Patch {
  /// Same patch with a filter (for plucked voices: a static pickup/cabinet
  /// tone filter after the string).
  const fn with_filter(self, filter: Option<FilterSpec>) -> Self {
    Self { filter, ..self }
  }

  const fn with_drive(self, drive: f32) -> Self {
    Self { drive, ..self }
  }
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
    modal: None,
    drive: 0.0,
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
    modal: None,
    drive: 0.0,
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
    modal: None,
    drive: 0.0,
  }
}

/// Build a modal (struck bar / tube / tine) patch. As with `piano`,
/// `oscs`/`env` are an inert fallback.
const fn modal(gain: f32, spec: ModalSpec) -> Patch {
  Patch {
    oscs: SINE,
    env: EnvSpec::adsr(0.001, 1.0, 0.0, 0.2),
    filter: None,
    lfo: None,
    fm: None,
    gain,
    pluck: None,
    piano: None,
    modal: Some(spec),
    drive: 0.0,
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
  hf_decay: 0.0,
  damper: 0.08,
  noise: 0.85,
  magnetic: false,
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

// ---- electric pianos -----------------------------------------------------

// Rhodes: a tine + tone bar read by a magnetic pickup. The tine itself is
// almost a pure tone; a short inharmonic ping marks the strike and the
// pickup's asymmetric nonlinearity adds the even-harmonic "bark" that grows
// with velocity and fades with the note.
const EP_RHODES: ModalSpec = ModalSpec {
  modes: &[
    mode(1.0, 1.0, 1.0),
    mode(2.0, 0.06, 0.5),  // tone bar
    mode(7.2, 0.10, 0.04), // tine ping
  ],
  decay: 5.0,
  key_decay: 0.5,
  corner: 3_000.0,
  hardness: 0.6,
  click: 0.02,
  onset: 0.0015,
  spread_cents: 0.0,
  pickup: 1.2,
  damper: 0.15,
  tremolo_hz: 0.0,
  tremolo_depth: 0.0,
};

// DX-style FM electric piano: glassier, harmonic overtones that decay into a
// sine, a bright "tine" transient high up, and a chorus between two detuned
// copies of every partial. No pickup bark.
const EP_FM: ModalSpec = ModalSpec {
  modes: &[
    mode(1.0, 1.0, 1.0),
    mode(2.0, 0.45, 0.5),
    mode(3.0, 0.2, 0.3),
    mode(4.0, 0.1, 0.2),
    mode(5.0, 0.05, 0.12),
    mode(14.0, 0.25, 0.03),
  ],
  decay: 4.0,
  key_decay: 0.5,
  corner: 5_000.0,
  hardness: 0.8,
  click: 0.0,
  onset: 0.001,
  spread_cents: 7.0,
  pickup: 0.0,
  damper: 0.2,
  tremolo_hz: 0.0,
  tremolo_depth: 0.0,
};

// ---- chromatic percussion ------------------------------------------------

// Celesta: felt hammers on steel plates over wooden resonators — nearly a
// pure tone with a faint metallic shimmer; keyboard dampers.
const CELESTA: ModalSpec = ModalSpec {
  modes: &[
    mode(1.0, 1.0, 1.0),
    mode(2.76, 0.07, 0.3),
    mode(5.40, 0.02, 0.12),
  ],
  decay: 2.0,
  key_decay: 0.5,
  corner: 2_500.0,
  hardness: 0.5,
  click: 0.03,
  onset: 0.002,
  spread_cents: 0.0,
  pickup: 0.0,
  damper: 0.25,
  tremolo_hz: 0.0,
  tremolo_depth: 0.0,
};

// Glockenspiel: hard mallets on untuned steel bars (free-free beam ratios).
// Undamped; upper modes rolled off so the top octave doesn't sting.
const GLOCKENSPIEL: ModalSpec = ModalSpec {
  modes: &[
    mode(1.0, 1.0, 1.0),
    mode(2.76, 0.35, 0.4),
    mode(5.40, 0.12, 0.18),
    mode(8.93, 0.04, 0.08),
  ],
  decay: 4.0,
  key_decay: 0.4,
  corner: 5_000.0,
  hardness: 0.6,
  click: 0.05,
  onset: 0.0008,
  spread_cents: 0.0,
  pickup: 0.0,
  damper: 0.0,
  tremolo_hz: 0.0,
  tremolo_depth: 0.0,
};

// Vibraphone: aluminium bars tuned 1:4:10, soft yarn mallets, long sustain,
// damper bar, and the motor-driven resonator discs' tremolo.
const VIBRAPHONE: ModalSpec = ModalSpec {
  modes: &[
    mode(1.0, 1.0, 1.0),
    mode(4.0, 0.10, 0.2),
    mode(10.0, 0.02, 0.06),
  ],
  decay: 5.0,
  key_decay: 0.5,
  corner: 2_000.0,
  hardness: 0.6,
  click: 0.03,
  onset: 0.003,
  spread_cents: 0.0,
  pickup: 0.0,
  damper: 0.5,
  tremolo_hz: 5.5,
  tremolo_depth: 0.3,
};

// Marimba: rosewood bars tuned 1:4:10 (in practice ~1:3.9:9.2) over tube
// resonators. Rubber/yarn mallets; the resonator-supported fundamental rings,
// the overtones die almost at once. Undamped.
const MARIMBA: ModalSpec = ModalSpec {
  modes: &[
    mode(1.0, 1.0, 1.0),
    mode(3.93, 0.30, 0.18),
    mode(9.2, 0.08, 0.07),
  ],
  decay: 1.4,
  key_decay: 0.8,
  corner: 1_800.0,
  hardness: 0.8,
  click: 0.1,
  onset: 0.0015,
  spread_cents: 0.0,
  pickup: 0.0,
  damper: 0.0,
  tremolo_hz: 0.0,
  tremolo_depth: 0.0,
};

// Xylophone: hard mallets on rosewood bars tuned 1:3 (a twelfth), short ring.
const XYLOPHONE: ModalSpec = ModalSpec {
  modes: &[
    mode(1.0, 1.0, 1.0),
    mode(3.0, 0.40, 0.4),
    mode(6.1, 0.12, 0.2),
    mode(10.4, 0.04, 0.1),
  ],
  decay: 0.8,
  key_decay: 0.6,
  corner: 4_000.0,
  hardness: 1.0,
  click: 0.25,
  onset: 0.0005,
  spread_cents: 0.0,
  pickup: 0.0,
  damper: 0.0,
  tremolo_hz: 0.0,
  tremolo_depth: 0.0,
};

// Tubular bells: a free-free tube's modes go as (2n+1)², and the pitch you
// hear (the strike tone) is an octave below the 4th mode, implied by modes
// 4–6 standing near 2:3:4. So the modes sit at (2n+1)²/81·2 × the note:
// 0.62, 1.21, 2, 2.99, 4.17, 5.56, 7.14. Long ring, slowly beating
// doublets (the tube is never perfectly round), a hard-mallet clang.
const TUBULAR_BELLS: ModalSpec = ModalSpec {
  modes: &[
    mode(0.617, 0.20, 1.3),
    mode(1.210, 0.45, 1.15),
    mode(2.000, 1.00, 1.0),
    mode(2.988, 0.80, 0.8),
    mode(4.173, 0.55, 0.6),
    mode(5.556, 0.30, 0.45),
    mode(7.136, 0.15, 0.3),
  ],
  decay: 7.0,
  key_decay: 0.4,
  corner: 5_000.0,
  hardness: 0.6,
  click: 0.12,
  onset: 0.0008,
  spread_cents: 0.5,
  pickup: 0.0,
  damper: 0.0,
  tremolo_hz: 0.0,
  tremolo_depth: 0.0,
};

// ---- struck and plucked strings ------------------------------------------

const ONE_STRING: &[StringSpec] = &[StringSpec {
  detune_cents: 0.0,
  octave: 0,
  mix: 1.0,
}];

// Clavinet: a hammer tip strikes the string right next to its end, so the
// spectrum is bright and nasal; a yarn damper silences it the moment the key
// rises. Two pickups under the strings give the band-passed "quack".
const PLUCK_CLAV: PluckSpec = PluckSpec {
  strings: ONE_STRING,
  decay: 1.4,
  damp: 0.02,
  pluck_pos: 0.06,
  hf_decay: 0.0,
  damper: 0.02,
  noise: 0.85,
  magnetic: false,
};

// Hammered dulcimer: courses of three unison strings hit with light wooden
// hammers, slightly out of tune with each other, and no dampers.
const DULCIMER_STRINGS: &[StringSpec] = &[
  StringSpec {
    detune_cents: 0.0,
    octave: 0,
    mix: 1.0,
  },
  StringSpec {
    detune_cents: 3.0,
    octave: 0,
    mix: 0.9,
  },
  StringSpec {
    detune_cents: -2.5,
    octave: 0,
    mix: 0.8,
  },
];

const PLUCK_DULCIMER: PluckSpec = PluckSpec {
  strings: DULCIMER_STRINGS,
  decay: 4.0,
  damp: 0.1,
  pluck_pos: 0.1,
  hf_decay: 0.0,
  damper: 1.5,
  noise: 0.85,
  magnetic: false,
};

const PLUCK_NYLON: PluckSpec = PluckSpec {
  strings: ONE_STRING,
  decay: 2.5,
  damp: 0.3,
  pluck_pos: 0.18,
  hf_decay: 0.0,
  damper: 0.12,
  noise: 0.85,
  magnetic: false,
};

const PLUCK_STEEL: PluckSpec = PluckSpec {
  strings: ONE_STRING,
  decay: 3.5,
  damp: 0.15,
  pluck_pos: 0.13,
  hf_decay: 0.0,
  damper: 0.12,
  noise: 0.85,
  magnetic: false,
};

// Electric guitars: solid body, so the string rings long and its tone is
// set by the pickup (a resonant low-pass from the coil's inductance) and,
// for the driven sounds, the amp's clipping and the speaker cabinet.
const PLUCK_JAZZ: PluckSpec = PluckSpec {
  strings: ONE_STRING,
  decay: 3.0,
  damp: 0.15,
  pluck_pos: 0.25, // neck pickup region, thumb/pick near the neck
  hf_decay: 0.0,
  damper: 0.1,
  noise: 0.85,
  magnetic: false,
};

// Clean (chorused): a second, slightly detuned copy of the string stands in
// for the chorus pedal.
const CLEAN_STRINGS: &[StringSpec] = &[
  StringSpec {
    detune_cents: 0.0,
    octave: 0,
    mix: 1.0,
  },
  StringSpec {
    detune_cents: 6.0,
    octave: 0,
    mix: 0.35,
  },
];

const PLUCK_CLEAN: PluckSpec = PluckSpec {
  strings: CLEAN_STRINGS,
  decay: 3.5,
  damp: 0.04,
  pluck_pos: 0.12,
  hf_decay: 0.0,
  damper: 0.1,
  noise: 0.85,
  magnetic: false,
};

// Palm-muted: the hand on the bridge kills the highs and the ring.
const PLUCK_MUTED: PluckSpec = PluckSpec {
  strings: ONE_STRING,
  decay: 0.3,
  damp: 0.3,
  pluck_pos: 0.15,
  hf_decay: 0.0,
  damper: 0.05,
  noise: 0.85,
  magnetic: false,
};

const PLUCK_DRIVEN: PluckSpec = PluckSpec {
  strings: ONE_STRING,
  decay: 6.0,
  damp: 0.05,
  pluck_pos: 0.14,
  hf_decay: 0.0,
  damper: 0.08,
  noise: 0.85,
  magnetic: false,
};

// Natural harmonic at the 12th fret: the string sounds an octave up with
// only its even partials, chime-like and soft-edged.
const HARMONIC_STRINGS: &[StringSpec] = &[StringSpec {
  detune_cents: 0.0,
  octave: 1,
  mix: 1.0,
}];

const PLUCK_HARMONICS: PluckSpec = PluckSpec {
  strings: HARMONIC_STRINGS,
  decay: 3.0,
  damp: 0.12,
  pluck_pos: 0.25,
  hf_decay: 0.0,
  damper: 0.15,
  noise: 0.85,
  magnetic: false,
};

// Basses: long, heavy strings. The fundamental sustains for seconds while
// the upper partials die within a fraction of one (`hf_decay`), so the note
// opens with a bright attack and settles into a round, dark tone. The tone
// stage after the string stands in for the pickup and amp (or, for the
// upright, the body).

// Upright (pizzicato jazz bass): plucked with the side of the finger well up
// the string — a soft, round attack (little chiff) and a dark tone that
// blooms and sustains rather than thumping and dying away.
const PLUCK_UPRIGHT: PluckSpec = PluckSpec {
  strings: ONE_STRING,
  decay: 3.0,
  damp: 0.0,
  hf_decay: 0.25,
  pluck_pos: 0.3,
  damper: 0.12,
  noise: 0.1,
  magnetic: false,
};

// Fingered electric: roundwound steel plucked by fingertips between the
// pickups — warm, long sustain, and the upper partials ring on for a while
// rather than dying straight away.
const PLUCK_FINGER: PluckSpec = PluckSpec {
  strings: ONE_STRING,
  decay: 3.0,
  damp: 0.0,
  hf_decay: 0.8,
  pluck_pos: 0.2,
  damper: 0.1,
  noise: 0.2,
  magnetic: true,
};

// Picked electric: a plectrum near the bridge — brighter, with a click.
const PLUCK_PICK: PluckSpec = PluckSpec {
  strings: ONE_STRING,
  decay: 2.4,
  damp: 0.0,
  hf_decay: 0.7,
  pluck_pos: 0.09,
  damper: 0.06,
  noise: 0.85,
  magnetic: true,
};

// Fretless: the string stops on the fingertip instead of a fret, so the upper
// mids hang on and sing ("mwah") — even longer `hf_decay`, plucked near the
// bridge for a nasal tone, a resonant tone stage, and a faint second string a
// few cents sharp for the slightly loose intonation of a fretless.
const FRETLESS_STRINGS: &[StringSpec] = &[
  StringSpec {
    detune_cents: 0.0,
    octave: 0,
    mix: 1.0,
  },
  StringSpec {
    detune_cents: 4.0,
    octave: 0,
    mix: 0.25,
  },
];

const PLUCK_FRETLESS: PluckSpec = PluckSpec {
  strings: FRETLESS_STRINGS,
  decay: 3.5,
  damp: 0.0,
  hf_decay: 1.5,
  pluck_pos: 0.12,
  damper: 0.1,
  noise: 0.1,
  magnetic: true,
};

// Slap (thumb): the string is struck right at the end of the neck and
// smacks the frets — bright, percussive, sharp click.
const PLUCK_SLAP: PluckSpec = PluckSpec {
  strings: ONE_STRING,
  decay: 1.8,
  damp: 0.0,
  hf_decay: 0.5,
  pluck_pos: 0.05,
  damper: 0.05,
  noise: 1.0,
  magnetic: true,
};

// Pop: the string is pulled away and snapped back onto the frets — even
// brighter and more metallic than the thumb.
const PLUCK_POP: PluckSpec = PluckSpec {
  strings: ONE_STRING,
  decay: 1.8,
  damp: 0.0,
  hf_decay: 0.8,
  pluck_pos: 0.035,
  damper: 0.05,
  noise: 1.0,
  magnetic: true,
};

// ---- organs --------------------------------------------------------------
//
// Hammond drawbars as (octave, cents) above the 8' fundamental:
// 16' (-1), 5⅓' (0, +702), 8' (0), 4' (1), 2⅔' (1, +702), 2' (2),
// 1⅗' (2, +386), 1⅓' (2, +702), 1' (3). Each drawbar step is ~3 dB.

// Key click: the contacts closing on nine busbars at once.
const fn click(mix: f32) -> OscSpec {
  OscSpec::perc(Wave::Noise, 0.0, mix, 0, 0.012)
}

// "88 8000 000" — the full, round jazz/gospel registration.
const DRAWBAR_OSC: &[OscSpec] = &[
  OscSpec::at(Wave::Sine, 0.0, 1.0, -1),
  OscSpec::at(Wave::Sine, 702.0, 1.0, 0),
  OscSpec::at(Wave::Sine, 0.0, 1.0, 0),
  OscSpec::at(Wave::Sine, 0.0, 0.25, 1),
  click(0.08),
];

// "00 8000 000" + third-harmonic percussion (fast decay): the bright,
// plucky attack of the classic percussive organ.
const PERC_ORGAN_OSC: &[OscSpec] = &[
  OscSpec::at(Wave::Sine, 0.0, 0.35, -1),
  OscSpec::at(Wave::Sine, 0.0, 1.0, 0),
  OscSpec::at(Wave::Sine, 0.0, 0.5, 1),
  OscSpec::perc(Wave::Sine, 702.0, 1.6, 1, 0.45),
  click(0.12),
];

// "88 8888 888" — every drawbar out, for an overdriven Leslie'd rock organ.
const ROCK_ORGAN_OSC: &[OscSpec] = &[
  OscSpec::at(Wave::Sine, 0.0, 1.0, -1),
  OscSpec::at(Wave::Sine, 702.0, 1.0, 0),
  OscSpec::at(Wave::Sine, 0.0, 1.0, 0),
  OscSpec::at(Wave::Sine, 0.0, 0.8, 1),
  OscSpec::at(Wave::Sine, 702.0, 0.6, 1),
  OscSpec::at(Wave::Sine, 0.0, 0.6, 2),
  OscSpec::at(Wave::Sine, 386.0, 0.35, 2),
  OscSpec::at(Wave::Sine, 702.0, 0.35, 2),
  OscSpec::at(Wave::Sine, 0.0, 0.35, 3),
  click(0.1),
];

// Pipe organ principal chorus: 16' bourdon, 8' principal, 4' octave,
// 2⅔' twelfth, 2' fifteenth and a mixture rank. Independent pipes are never
// exactly in tune, hence the small detunes; flue pipes "chiff" as they speak.
const CHURCH_ORGAN_OSC: &[OscSpec] = &[
  OscSpec::at(Wave::Sine, 0.0, 0.45, -1),
  OscSpec::at(Wave::Saw, 0.0, 0.7, 0),
  OscSpec::at(Wave::Triangle, 1.5, 0.6, 0),
  OscSpec::at(Wave::Triangle, -1.2, 0.5, 1),
  OscSpec::at(Wave::Triangle, 703.0, 0.3, 1),
  OscSpec::at(Wave::Triangle, 0.8, 0.3, 2),
  OscSpec::at(Wave::Sine, 701.0, 0.15, 2),
  OscSpec::perc(Wave::Noise, 0.0, 0.08, 0, 0.06),
];

// Reed organ / harmonium: free reeds — a buzzy, odd-heavy tone, with a
// second set of reeds tuned slightly sharp (voix céleste) beating against
// the first. No vibrato (that is the accordion's).
const REED_ORGAN_OSC: &[OscSpec] = &[
  OscSpec::new(Wave::Square, 0.0, 0.6),
  OscSpec::new(Wave::Saw, 4.0, 0.5),
  OscSpec::at(Wave::Saw, -2.0, 0.2, 1),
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
    4 => modal(0.45, EP_RHODES),
    5 => modal(0.75, EP_FM),
    6 => plucked(
      // harpsichord: physically modelled plucked string (Karplus-Strong)
      HARPSI_OSC,
      0.9,
      PLUCK_HARPSI,
    ),
    7 => plucked(SAW, 2.0, PLUCK_CLAV)
      .with_filter(Some(FilterSpec {
        mode: FilterMode::Band,
        cutoff: 1_100.0,
        res: 0.6,
        key_track: 0.5,
        env_amount: 0.0,
      }))
      .with_drive(1.5),

    // 8..15 — Chromatic percussion
    8 => modal(0.7, CELESTA),
    9 => modal(0.6, GLOCKENSPIEL),
    10 => p(
      // music box
      TRI,
      EnvSpec::adsr(0.001, 0.8, 0.0, 0.3),
      None,
      None,
      Some(FmSpec::new(50, 20)),
      0.7,
    ),
    11 => modal(0.7, VIBRAPHONE),
    12 => modal(1.2, MARIMBA),
    13 => modal(1.2, XYLOPHONE),
    14 => modal(0.75, TUBULAR_BELLS),
    15 => plucked(TRI, 1.3, PLUCK_DULCIMER),

    // 16..23 — Organs
    16 => p(
      DRAWBAR_OSC,
      EnvSpec::adsr(0.005, 0.05, 1.0, 0.03),
      None,
      vibrato(0.8, 0.004, 0.0), // Leslie on slow (chorale)
      None,
      0.48,
    ),
    17 => p(
      PERC_ORGAN_OSC,
      EnvSpec::adsr(0.003, 0.05, 1.0, 0.02),
      None,
      None,
      None,
      0.6,
    ),
    18 => p(
      ROCK_ORGAN_OSC,
      EnvSpec::adsr(0.005, 0.05, 1.0, 0.03),
      lp(5_000.0, 0.7, 0.0, 0.0), // Leslie horn / speaker roll-off
      vibrato(6.7, 0.003, 0.0),   // Leslie on fast (tremolo)
      None,
      0.33,
    )
    .with_drive(3.0),
    19 => p(
      CHURCH_ORGAN_OSC,
      EnvSpec::adsr(0.06, 0.1, 1.0, 0.25),
      lp(4_500.0, 0.7, 0.3, 0.0),
      None,
      None,
      0.8,
    ),
    20 => p(
      REED_ORGAN_OSC,
      EnvSpec::adsr(0.05, 0.1, 0.95, 0.12),
      lp(2_000.0, 1.1, 0.5, 0.0),
      None,
      None,
      0.4,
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

    // 24..31 — Guitars (Karplus-Strong strings)
    24 => {
      plucked(TRI, 1.0, PLUCK_NYLON).with_filter(lp(3_500.0, 0.7, 0.5, 0.0))
    }
    25 => {
      plucked(TRI, 0.9, PLUCK_STEEL).with_filter(lp(6_000.0, 0.7, 0.5, 0.0))
    }
    26 => plucked(SAW, 0.8, PLUCK_JAZZ)
      .with_filter(lp(2_200.0, 0.9, 0.0, 0.0))
      .with_drive(1.2),
    27 => {
      plucked(SAW, 0.9, PLUCK_CLEAN).with_filter(lp(4_500.0, 1.4, 0.0, 0.0))
    }
    28 => plucked(SAW, 1.4, PLUCK_MUTED)
      .with_filter(lp(2_500.0, 0.9, 0.0, 0.0))
      .with_drive(1.5),
    29 => plucked(SAW, 0.45, PLUCK_DRIVEN)
      .with_filter(lp(4_000.0, 1.0, 0.0, 0.0))
      .with_drive(6.0),
    30 => plucked(SAW, 0.35, PLUCK_DRIVEN)
      .with_filter(lp(3_500.0, 1.2, 0.0, 0.0))
      .with_drive(18.0),
    31 => {
      plucked(SAW, 0.9, PLUCK_HARMONICS).with_filter(lp(5_000.0, 0.8, 0.0, 0.0))
    }

    // 32..39 — Bass (32–37 Karplus-Strong strings)
    32 => {
      plucked(TRI, 0.85, PLUCK_UPRIGHT).with_filter(lp(1_100.0, 0.9, 0.0, 0.0))
    }
    33 => {
      plucked(TRI, 0.9, PLUCK_FINGER).with_filter(lp(1_400.0, 1.6, 0.0, 0.0))
    }
    34 => plucked(SAW, 1.8, PLUCK_PICK)
      .with_filter(lp(3_500.0, 1.0, 0.0, 0.0))
      .with_drive(1.2),
    35 => {
      plucked(TRI, 1.0, PLUCK_FRETLESS).with_filter(lp(1_000.0, 2.4, 0.0, 0.0))
    }
    36 => plucked(SAW, 2.0, PLUCK_SLAP)
      .with_filter(lp(5_000.0, 0.8, 0.0, 0.0))
      .with_drive(1.5),
    37 => plucked(SAW, 1.6, PLUCK_POP)
      .with_filter(lp(6_000.0, 1.2, 0.0, 0.0))
      .with_drive(2.0),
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

#[cfg(test)]
mod sound_tests {
  use crate::synth::Synth;

  const SR: f32 = 44_100.0;

  /// Render one note of `program` (held for `hold` s) and return the mono mix.
  fn render(
    program: u8,
    note: u8,
    velocity: u8,
    hold: f32,
    len: f32,
  ) -> Vec<f32> {
    let mut s = Synth::new(SR);
    s.channels[0].reverb = 0.0;
    s.program_change(0, program);
    s.note_on(0, note, velocity);
    let mut out = Vec::new();
    let block = 512;
    let mut buf = vec![0.0f32; block * 2];
    let total = (len * SR) as usize;
    let off = (hold * SR) as usize;
    let mut n = 0;
    while n < total {
      if n <= off && off < n + block {
        s.note_off(0, note);
      }
      s.render(&mut buf);
      out.extend(buf.chunks(2).map(|f| 0.5 * (f[0] + f[1])));
      n += block;
    }
    out
  }

  fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
  }

  /// Power-weighted mean frequency, from the first difference: a sine at f
  /// has rms(diff)/rms(x) = 2·sin(π·f/sr).
  fn mean_freq(x: &[f32]) -> f32 {
    let d: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
    let r = (rms(&d) / rms(x).max(1e-9) / 2.0).min(1.0);
    r.asin() * SR / std::f32::consts::PI
  }

  /// Level (dB re the strongest) of the half-harmonics k·f/2, k = 1..=16, of
  /// a held note — catches sub-octave (16') ranks as well as overtones.
  fn harmonic_profile(program: u8, note: u8) -> Vec<f32> {
    let x = render(program, note, 100, 1.0, 0.6);
    let seg = &x[(0.1 * SR) as usize..(0.5 * SR) as usize];
    let f0 = 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0);
    let mags: Vec<f32> = (1..=16)
      .map(|k| {
        let w = std::f32::consts::TAU * f0 * k as f32 / 2.0 / SR;
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for (i, v) in seg.iter().enumerate() {
          let ph = w * i as f32;
          re += v * ph.cos();
          im += v * ph.sin();
        }
        (re * re + im * im).sqrt()
      })
      .collect();
    let max = mags.iter().cloned().fold(1e-12, f32::max);
    mags
      .iter()
      .map(|m| (20.0 * (m / max).log10()).max(-60.0))
      .collect()
  }

  fn profile_distance(a: u8, b: u8) -> f32 {
    let (pa, pb) = (harmonic_profile(a, 60), harmonic_profile(b, 60));
    pa.iter().zip(&pb).map(|(x, y)| (x - y).abs()).sum::<f32>()
      / pa.len() as f32
  }

  #[test]
  fn mallets_are_not_shrill() {
    // Celesta, glockenspiel, vibraphone, marimba, xylophone at C6, ff: the
    // sound's power-weighted mean frequency stays near the fundamental
    // (1047 Hz) rather than up in the ear's most sensitive 2–5 kHz band.
    for prog in [8u8, 9, 11, 12, 13] {
      let x = render(prog, 84, 127, 0.5, 0.5);
      let f = mean_freq(&x);
      assert!(f < 1_500.0, "program {prog}: mean frequency {f:.0} Hz");
    }
  }

  #[test]
  fn electric_pianos_differ() {
    let d = profile_distance(4, 5);
    assert!(
      d > 4.0,
      "EP1 and EP2 harmonic profiles differ by only {d:.1} dB"
    );
  }

  #[test]
  fn organs_differ() {
    for a in 16u8..=20 {
      for b in a + 1..=20 {
        let d = profile_distance(a, b);
        assert!(d > 4.0, "organs {a} and {b} differ by only {d:.1} dB");
      }
    }
  }

  #[test]
  fn tubular_bell_strike_tone_partials() {
    // The note's pitch is the strike tone, implied by modes near 2, 3 and 4
    // times it — those must dominate the actual fundamental.
    let p = harmonic_profile(14, 72);
    let (h2, h4, h6, h8) = (p[1], p[3], p[5], p[7]);
    assert!(h4 > h2 + 6.0, "2·f0 {h4:.1} dB vs f0 {h2:.1} dB");
    assert!(h6 > h2, "≈3·f0 {h6:.1} dB vs f0 {h2:.1} dB");
    assert!(
      h8 < h4,
      "4·f0 sits at 4.17×, not on the harmonic: {h8:.1} dB"
    );
  }

  #[test]
  fn guitars_ring_and_stay_bright() {
    // Acoustic and clean electric guitars: a string, not a filtered synth
    // tone — still ringing after a second and with real upper partials.
    for prog in [24u8, 25, 27] {
      let x = render(prog, 52, 100, 2.0, 1.5);
      let early = rms(&x[..(0.2 * SR) as usize]);
      let late = rms(&x[(1.0 * SR) as usize..(1.2 * SR) as usize]);
      assert!(late > early * 0.05, "program {prog} died: {early} → {late}");
      let f = mean_freq(&x[..(0.3 * SR) as usize]);
      assert!(f > 500.0, "program {prog} is muffled: {f:.0} Hz");
    }
  }

  #[test]
  fn basses_are_plucked_strings() {
    // Acoustic, finger, pick, fretless, slap, pop at E1 and E2: a string, not
    // a held synth tone — a bright attack that darkens, and a decaying level.
    for prog in 32u8..=37 {
      for note in [28u8, 40] {
        let x = render(prog, note, 100, 2.0, 1.5);
        let seg = |a: f32, b: f32| &x[(a * SR) as usize..(b * SR) as usize];
        let (attack, body) =
          (mean_freq(seg(0.0, 0.05)), mean_freq(seg(0.3, 0.5)));
        // The upright's finger pluck is soft: it darkens, but gently.
        let contrast = if prog == 32 { 1.2 } else { 1.5 };
        assert!(
          attack > contrast * body,
          "program {prog} note {note}: attack {attack:.0} Hz vs body {body:.0} Hz"
        );
        let (early, late) = (rms(seg(0.0, 0.3)), rms(seg(1.0, 1.3)));
        assert!(
          late < early * 0.5,
          "program {prog} note {note} does not decay: {early} → {late}"
        );
      }
    }
    // Electric basses (magnetic pickups) keep strong low harmonics; a lone
    // fundamental is the filtered-synth sound this replaces.
    for prog in 33u8..=37 {
      let p = harmonic_profile(prog, 40);
      let (h2, h3) = (p[3], p[5]); // 2·f0, 3·f0 (half-harmonic bins)
      assert!(
        h2 > -12.0 && h3 > -20.0,
        "program {prog}: h2 {h2:.1}, h3 {h3:.1} dB"
      );
    }
  }
}
