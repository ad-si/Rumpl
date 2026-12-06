//! The GM percussion map: which model and spec plays each drum key.
//!
//! Suspended cymbals and hi-hats are `Cymbal`s (`cymbal.rs`); every other
//! drum is a `Perc` (`perc.rs`): body modes, band noise, particle collisions
//! and/or a gliding tone. Specs were fitted to recordings (Logic Pro's Drum
//! Kit Designer kit pieces and percussion library; analysis only) by
//! third-octave energy over time and tracked partials.

use crate::synth::cymbal::{CymbalBand, CymbalSpec};
use crate::synth::perc::{
  Particles, PercMode, PercNoise, PercSpec, PercTone, Resonator,
};

#[derive(Clone, Copy, Debug)]
pub enum DrumSound {
  Perc(&'static PercSpec),
  Cymbal(&'static CymbalSpec),
}

#[derive(Clone, Copy, Debug)]
pub struct DrumPatch {
  pub sound: DrumSound,
  pub gain: f32,
  /// Mute group: voices with the same non-zero group choke each other.
  pub group: u8,
  /// Position in the kit, −1 (left) .. 1 (right), from the drummer's seat;
  /// added to the channel pan.
  pub pan: f32,
}

const fn perc(spec: &'static PercSpec, gain: f32) -> DrumPatch {
  DrumPatch {
    sound: DrumSound::Perc(spec),
    gain,
    group: 0,
    pan: 0.0,
  }
}

const fn cymbal(spec: &'static CymbalSpec, gain: f32) -> DrumPatch {
  DrumPatch {
    sound: DrumSound::Cymbal(spec),
    gain,
    group: 0,
    pan: 0.0,
  }
}

const fn group(mut p: DrumPatch, g: u8) -> DrumPatch {
  p.group = g;
  p
}

const fn pan(mut p: DrumPatch, x: f32) -> DrumPatch {
  p.pan = x;
  p
}

/// Keys of the GM2 percussion map (High Q … Open Surdo): GM's 35–81 plus the
/// GS/GM2 additions 27–34 and 82–87. `drum_patch` has a dedicated sound for each.
pub const DRUM_KEYS: std::ops::RangeInclusive<u8> = 27..=87;

/// GM2 name of the percussion sound on `key`, if it is in `DRUM_KEYS`.
pub fn gm_drum_name(key: u8) -> Option<&'static str> {
  const NAMES: [&str; 61] = [
    "High Q",
    "Slap",
    "Scratch Push",
    "Scratch Pull",
    "Sticks",
    "Square Click",
    "Metronome Click",
    "Metronome Bell",
    "Acoustic Bass Drum",
    "Bass Drum 1",
    "Side Stick",
    "Acoustic Snare",
    "Hand Clap",
    "Electric Snare",
    "Low Floor Tom",
    "Closed Hi-Hat",
    "High Floor Tom",
    "Pedal Hi-Hat",
    "Low Tom",
    "Open Hi-Hat",
    "Low-Mid Tom",
    "Hi-Mid Tom",
    "Crash Cymbal 1",
    "High Tom",
    "Ride Cymbal 1",
    "Chinese Cymbal",
    "Ride Bell",
    "Tambourine",
    "Splash Cymbal",
    "Cowbell",
    "Crash Cymbal 2",
    "Vibraslap",
    "Ride Cymbal 2",
    "Hi Bongo",
    "Low Bongo",
    "Mute Hi Conga",
    "Open Hi Conga",
    "Low Conga",
    "High Timbale",
    "Low Timbale",
    "High Agogo",
    "Low Agogo",
    "Cabasa",
    "Maracas",
    "Short Whistle",
    "Long Whistle",
    "Short Guiro",
    "Long Guiro",
    "Claves",
    "Hi Wood Block",
    "Low Wood Block",
    "Mute Cuica",
    "Open Cuica",
    "Mute Triangle",
    "Open Triangle",
    "Shaker",
    "Jingle Bell",
    "Belltree",
    "Castanets",
    "Mute Surdo",
    "Open Surdo",
  ];
  DRUM_KEYS
    .contains(&key)
    .then(|| NAMES[(key - DRUM_KEYS.start()) as usize])
}

const fn band(hz: f32, db: f32, bloom: f32, tau: f32) -> CymbalBand {
  CymbalBand { hz, db, bloom, tau }
}

// Crash: energy peaked around 3 kHz; the 300–600 Hz modes start hot (the
// strike) and settle, the 2–9 kHz modes swell ~9 dB over the first 50–100 ms.
// T60 ≈ 7 s up to 2 kHz, 5.5 s at 3 kHz, 2.7 s at 8 kHz. The mode floor is
// dense: peaks stand only ~10 dB out. Averaged over three Drum Kit Designer
// crashes.
const CRASH_BANDS: [CymbalBand; 10] = [
  band(150.0, -30.0, 0.0, 0.05),
  band(250.0, -16.0, -1.5, 0.06),
  band(400.0, -4.0, -4.0, 0.05),
  band(600.0, -3.0, -1.0, 0.05),
  band(1_100.0, -11.0, -0.5, 0.1),
  band(2_000.0, -2.0, 0.85, 0.05),
  band(3_150.0, 8.5, 0.9, 0.05),
  band(5_000.0, 3.0, 0.85, 0.07),
  band(9_000.0, -6.0, 0.7, 0.1),
  band(13_000.0, -18.0, 0.0, 0.1),
];

const CRASH_1: CymbalSpec = CymbalSpec {
  seed: 49,
  lo: 140.0,
  hi: 13_000.0,
  density: 3.0,
  scatter_db: 4.0,
  floor_db: -4.0,
  bands: &CRASH_BANDS,
  ring: 7.5,
  ring_corner: 4_500.0,
  brightness: 7_000.0,
  noise_hz: 11_000.0,
  stick: 0.2,
  stick_tau: 0.03,
  sizzle: 0.08,
  sizzle_t60: 1.2,
  drive: 0.0,
  wobble: 1.2,
};

// A larger, darker crash.
const CRASH_2: CymbalSpec = CymbalSpec {
  seed: 57,
  lo: 110.0,
  ring: 6.5,
  ring_corner: 4_600.0,
  brightness: 6_000.0,
  ..CRASH_1
};

// Small and thin: everything an octave or so higher, short.
const SPLASH_BANDS: [CymbalBand; 7] = [
  band(300.0, -15.0, 0.0, 0.05),
  band(500.0, 0.0, -1.5, 0.05),
  band(1_000.0, 2.0, -1.0, 0.05),
  band(2_000.0, 3.0, -0.5, 0.08),
  band(4_000.0, 8.0, 0.5, 0.025),
  band(8_000.0, 8.0, 0.5, 0.04),
  band(13_000.0, -2.0, 0.3, 0.05),
];

const SPLASH: CymbalSpec = CymbalSpec {
  seed: 55,
  lo: 300.0,
  hi: 13_000.0,
  density: 3.0,
  scatter_db: 4.0,
  floor_db: -2.0,
  bands: &SPLASH_BANDS,
  ring: 2.2,
  ring_corner: 7_000.0,
  brightness: 8_000.0,
  noise_hz: 11_000.0,
  stick: 0.25,
  stick_tau: 0.02,
  sizzle: 0.12,
  sizzle_t60: 0.7,
  drive: 0.0,
  wobble: 1.2,
};

// China: mid-heavy, strong swell, short and trashy (the turned-up edge
// clips the vibration).
const CHINA_BANDS: [CymbalBand; 8] = [
  band(150.0, -20.0, 0.0, 0.05),
  band(300.0, 2.0, -1.5, 0.06),
  band(600.0, 6.0, -1.0, 0.08),
  band(1_200.0, 8.0, 0.6, 0.04),
  band(2_400.0, 9.0, 0.7, 0.05),
  band(4_800.0, 5.0, 0.6, 0.06),
  band(9_000.0, -6.0, 0.4, 0.1),
  band(13_000.0, -15.0, 0.0, 0.1),
];

const CHINA: CymbalSpec = CymbalSpec {
  seed: 52,
  lo: 140.0,
  hi: 13_000.0,
  density: 3.5,
  scatter_db: 5.0,
  floor_db: 0.0,
  bands: &CHINA_BANDS,
  ring: 3.0,
  ring_corner: 4_000.0,
  brightness: 6_000.0,
  noise_hz: 11_000.0,
  stick: 0.25,
  stick_tau: 0.03,
  sizzle: 0.06,
  sizzle_t60: 0.8,
  drive: 0.6,
  wobble: 1.2,
};

// Ride: no swell; a bright stick tick (the loudest band for the first
// ~30 ms is above 10 kHz) and a modest 3–8 kHz ping over a long 0.5–3 kHz
// wash (T60 ≈ 12 s at 1–2 kHz, 8.5 s at 3 kHz, 3 s at 8 kHz). Prominent
// partials stand ~15 dB above the floor. Decay and texture averaged over four
// Drum Kit Designer rides; the spectral balance is brighter than their
// average (500 Hz down ~13 dB, 3–8 kHz and the stick tick up), matched by
// ear and spectral centroid (~5 kHz over the first 0.6 s) to the FluidSynth
// GM ride.
const RIDE_BANDS: [CymbalBand; 10] = [
  band(150.0, -30.0, 0.0, 0.05),
  band(200.0, -24.0, -2.0, 0.05),
  band(315.0, -4.0, -1.8, 0.08),
  band(500.0, -13.0, -0.3, 0.1),
  band(800.0, -1.0, 0.0, 0.1),
  band(1_250.0, -8.0, 0.0, 0.1),
  band(2_000.0, -7.0, 0.3, 0.08),
  band(3_150.0, 1.0, -0.4, 0.12),
  band(5_000.0, -3.0, -1.0, 0.12),
  band(8_000.0, -4.0, -1.8, 0.12),
];

const RIDE_1: CymbalSpec = CymbalSpec {
  seed: 51,
  lo: 150.0,
  hi: 13_000.0,
  density: 4.5,
  scatter_db: 12.0,
  floor_db: -22.0,
  bands: &RIDE_BANDS,
  ring: 12.0,
  ring_corner: 4_000.0,
  brightness: 8_000.0,
  noise_hz: 8_000.0,
  stick: 16.0,
  stick_tau: 0.02,
  sizzle: 0.015,
  sizzle_t60: 1.5,
  drive: 0.0,
  wobble: 1.2,
};

// A thinner, brighter ride: less below 1.5 kHz, more 5–12 kHz.
const RIDE_2_BANDS: [CymbalBand; 10] = [
  band(150.0, -30.0, 0.0, 0.05),
  band(200.0, -24.0, -2.0, 0.05),
  band(315.0, -8.0, -1.8, 0.08),
  band(500.0, -14.0, -0.3, 0.1),
  band(800.0, -5.0, 0.0, 0.1),
  band(1_250.0, -9.0, 0.0, 0.1),
  band(2_000.0, -7.0, 0.3, 0.08),
  band(3_150.0, 0.0, -0.4, 0.12),
  band(5_000.0, -1.0, -1.0, 0.12),
  band(8_000.0, -1.0, -1.8, 0.12),
];

const RIDE_2: CymbalSpec = CymbalSpec {
  seed: 59,
  bands: &RIDE_2_BANDS,
  ring: 11.0,
  ..RIDE_1
};

// Bell of the ride: sparse modes with a wide level scatter, so a few
// partials dominate and it clangs instead of washing.
const RIDE_BELL_BANDS: [CymbalBand; 6] = [
  band(400.0, -6.0, 0.0, 0.05),
  band(800.0, 4.0, 0.0, 0.05),
  band(1_600.0, 6.0, 0.0, 0.05),
  band(3_200.0, 3.0, -0.5, 0.08),
  band(6_000.0, -6.0, -1.5, 0.08),
  band(9_000.0, -14.0, -1.5, 0.08),
];

const RIDE_BELL: CymbalSpec = CymbalSpec {
  seed: 53,
  lo: 400.0,
  hi: 9_000.0,
  density: 1.0,
  scatter_db: 9.0,
  floor_db: -15.0,
  bands: &RIDE_BELL_BANDS,
  ring: 7.0,
  ring_corner: 4_000.0,
  brightness: 6_000.0,
  noise_hz: 10_000.0,
  stick: 0.3,
  stick_tau: 0.015,
  sizzle: 0.02,
  sizzle_t60: 1.0,
  drive: 0.0,
  wobble: 0.4,
};

// ---------------------------------------------------------------------------
// Percussion specs.

const fn m(hz: f32, db: f32, t60: f32) -> PercMode {
  PercMode {
    hz,
    db,
    t60,
    delay: 0.0,
  }
}

const fn nz(lo: f32, hi: f32, db: f32, t60: f32) -> PercNoise {
  PercNoise {
    lo,
    hi,
    db,
    delay: 0.0,
    attack: 0.0005,
    hold: 0.0,
    t60,
    bursts: 1,
    spacing: 0.0,
    vel: 0.0,
  }
}

const fn rz(hz: f32, q: f32, db: f32) -> Resonator {
  Resonator { hz, q, db }
}

/// Modes measured on a recording, as (ratio to `f0`, dB, T60) rows.
const fn tuned<const N: usize>(
  f0: f32,
  rows: [(f32, f32, f32); N],
) -> [PercMode; N] {
  let mut out = [m(0.0, 0.0, 0.0); N];
  let mut k = 0;
  while k < N {
    out[k] = m(f0 * rows[k].0, rows[k].1, rows[k].2);
    k += 1;
  }
  out
}

/// Modes of a drum head: the ideal-membrane ratios (Bessel zeros; (0,1),
/// (1,1), (2,1), (0,2), (3,1), (1,2), (4,1), (2,2)) — the air load and the
/// second head pull the first overtone down to `second` × f0 — with levels
/// for an off-centre hit and ring times falling with frequency.
const fn membrane(f0: f32, second: f32, t60: f32, slope: f32) -> [PercMode; 8] {
  const RATIO: [f32; 8] =
    [1.0, 1.594, 2.136, 2.296, 2.653, 2.918, 3.156, 3.501];
  const LEVEL: [f32; 8] = [0.0, -4.0, -8.0, -11.0, -13.0, -15.0, -17.0, -19.0];
  let mut out = [m(0.0, 0.0, 0.0); 8];
  let mut k = 0;
  while k < 8 {
    let r = if k == 1 { second } else { RATIO[k] };
    // T60 ∝ r^-slope (higher modes radiate and lose energy faster).
    let mut d = 1.0;
    let mut j = 0;
    while j < 4 {
      d *= 1.0 + (r - 1.0) * slope * 0.25;
      j += 1;
    }
    out[k] = m(f0 * r, LEVEL[k], t60 / d);
    k += 1;
  }
  out
}

// --- Kicks ---------------------------------------------------------------
// A heavily damped head: the fundamental falls ~25 dB per 100 ms and drops in
// pitch as the head's tension relaxes; the beater adds a 1–5 kHz click
// ~30 dB down and a short 300–900 Hz knock.

const KICK_MODES: [PercMode; 8] = membrane(52.0, 1.62, 0.3, 2.2);
const KICK_NOISE: [PercNoise; 3] = [
  // Beater on the head: broadband 0.5–4 kHz, ~30 ms.
  PercNoise {
    vel: 0.6,
    ..nz(500.0, 4_000.0, 3.0, 0.035)
  },
  nz(200.0, 800.0, 0.0, 0.03),
  // Shell and the resonant head ringing on, ~50 dB down.
  PercNoise {
    attack: 0.01,
    ..nz(150.0, 1_500.0, -14.0, 0.2)
  },
];
const KICK: PercSpec = PercSpec {
  modes: &KICK_MODES,
  glide: 0.9,
  glide_tau: 0.015,
  hardness: 2_500.0,
  noise: &KICK_NOISE,
  ..PercSpec::EMPTY
};

// Acoustic bass drum: a bigger, lower head that rings longer, with the same
// felt-beater click and knock as bass drum 1 (a weak, short click made it
// sound muffled).
const KICK_BIG_MODES: [PercMode; 8] = membrane(50.0, 1.58, 0.42, 1.8);
const KICK_BIG_NOISE: [PercNoise; 3] = [
  PercNoise {
    vel: 0.6,
    ..nz(600.0, 5_000.0, 2.0, 0.03)
  },
  nz(200.0, 900.0, -2.0, 0.035),
  PercNoise {
    attack: 0.01,
    ..nz(150.0, 1_500.0, -12.0, 0.25)
  },
];
const KICK_BIG: PercSpec = PercSpec {
  modes: &KICK_BIG_MODES,
  glide: 0.6,
  glide_tau: 0.02,
  hardness: 2_500.0,
  noise: &KICK_BIG_NOISE,
  ..PercSpec::EMPTY
};

// --- Snares --------------------------------------------------------------
// Head modes 183, 300, 450–600 Hz (T60 0.4–0.6 s), a broadband stick
// transient, and the wires: a 2–10 kHz noise band peaking at 5–6 kHz that
// follows the head (T60 ≈ 0.45 s).

const SNARE_MODES: [PercMode; 10] = [
  m(185.0, -5.0, 0.2),
  m(300.0, -3.0, 0.35),
  m(420.0, -14.0, 0.35),
  m(498.0, -14.0, 0.4),
  m(590.0, -14.0, 0.45),
  m(705.0, -14.0, 0.35),
  m(905.0, -18.0, 0.3),
  m(1_150.0, -20.0, 0.25),
  m(1_420.0, -23.0, 0.2),
  m(1_760.0, -25.0, 0.18),
];
const SNARE_NOISE: [PercNoise; 3] = [
  // Wires.
  PercNoise {
    delay: 0.002,
    attack: 0.002,
    ..nz(2_200.0, 11_000.0, 1.0, 0.55)
  },
  // Wire rattle lower down / shell.
  PercNoise {
    delay: 0.001,
    attack: 0.002,
    ..nz(500.0, 2_200.0, -16.0, 0.25)
  },
  // Stick.
  PercNoise {
    vel: 0.6,
    ..nz(1_500.0, 14_000.0, -10.0, 0.01)
  },
];
const SNARE: PercSpec = PercSpec {
  modes: &SNARE_MODES,
  glide: 0.06,
  glide_tau: 0.02,
  hardness: 2_500.0,
  noise: &SNARE_NOISE,
  ..PercSpec::EMPTY
};

// Electric snare: a smaller, tighter, higher-tuned snare with crisper wires.
const SNARE_TIGHT_MODES: [PercMode; 8] = [
  m(240.0, 0.0, 0.35),
  m(392.0, -4.0, 0.3),
  m(545.0, -9.0, 0.28),
  m(650.0, -9.0, 0.3),
  m(770.0, -11.0, 0.3),
  m(920.0, -16.0, 0.22),
  m(1_180.0, -19.0, 0.2),
  m(1_500.0, -22.0, 0.15),
];
const SNARE_TIGHT_NOISE: [PercNoise; 3] = [
  PercNoise {
    delay: 0.0015,
    attack: 0.0015,
    ..nz(3_000.0, 12_000.0, 0.0, 0.3)
  },
  PercNoise {
    delay: 0.001,
    attack: 0.002,
    ..nz(700.0, 3_000.0, -12.0, 0.18)
  },
  PercNoise {
    vel: 0.6,
    ..nz(2_000.0, 15_000.0, -5.0, 0.008)
  },
];
const SNARE_TIGHT: PercSpec = PercSpec {
  modes: &SNARE_TIGHT_MODES,
  glide: 0.05,
  glide_tau: 0.015,
  hardness: 3_500.0,
  noise: &SNARE_TIGHT_NOISE,
  ..PercSpec::EMPTY
};

// Side stick (cross-stick): the stick laid on the head clacks against the
// rim — a woody 1.0–1.8 kHz cluster gone in ~50 ms over a little head.
const SIDE_STICK_MODES: [PercMode; 11] = [
  m(188.0, -12.0, 0.15),
  m(339.0, -13.0, 0.1),
  m(468.0, -17.0, 0.08),
  m(711.0, -18.0, 0.08),
  m(1_007.0, -2.0, 0.06),
  m(1_125.0, 0.0, 0.08),
  m(1_346.0, -8.0, 0.07),
  m(1_453.0, -8.0, 0.06),
  m(1_820.0, -5.0, 0.05),
  m(2_864.0, -8.0, 0.04),
  m(3_900.0, -12.0, 0.03),
];
const SIDE_STICK_NOISE: [PercNoise; 1] = [PercNoise {
  vel: 0.4,
  ..nz(1_500.0, 14_000.0, 12.0, 0.015)
}];
const SIDE_STICK: PercSpec = PercSpec {
  modes: &SIDE_STICK_MODES,
  hardness: 6_000.0,
  noise: &SIDE_STICK_NOISE,
  ..PercSpec::EMPTY
};

// --- Hand clap -------------------------------------------------------------
// A few hands a few ms apart: each clap is a sharp ~2 ms burst coloured by
// the cupped-palm air cavity (1–2.5 kHz), then the room (fitted to the Logic
// percussion claps: tail ≈25 dB down, T60 ≈0.5 s).
const CLAP_NOISE: [PercNoise; 2] = [
  PercNoise {
    bursts: 3,
    spacing: 0.011,
    ..nz(900.0, 2_200.0, 2.0, 0.02)
  },
  PercNoise {
    delay: 0.008,
    attack: 0.006,
    ..nz(400.0, 2_400.0, -14.0, 0.45)
  },
];
const CLAP: PercSpec = PercSpec {
  noise: &CLAP_NOISE,
  ..PercSpec::EMPTY
};

// --- Toms --------------------------------------------------------------------
// Two-headed toms: membrane modes with the coupled first overtone at ~1.6–1.9
// × f0, a long-ringing fundamental (≈1 s on floor toms) and a tension pitch
// drop after the stroke; stick click on top.
const TOM_STICK: PercNoise = PercNoise {
  vel: 0.6,
  ..nz(900.0, 5_000.0, -5.0, 0.012)
};
// The dense upper head modes and the shell: darker and shorter on the big
// floor toms, wider and longer-ringing on the small rack toms (fitted).
const TOM_NOISE_FLOOR: [PercNoise; 2] = [
  TOM_STICK,
  PercNoise {
    attack: 0.002,
    ..nz(250.0, 1_500.0, -2.0, 0.4)
  },
];
const TOM_NOISE_RACK: [PercNoise; 2] = [
  TOM_STICK,
  PercNoise {
    attack: 0.002,
    ..nz(300.0, 3_000.0, -2.0, 0.6)
  },
];
const TOM_FLOOR_LO_MODES: [PercMode; 8] = membrane(82.0, 1.84, 2.6, 1.0);
const TOM_FLOOR_HI_MODES: [PercMode; 8] = membrane(98.0, 1.8, 2.2, 1.0);
const TOM_LO_MODES: [PercMode; 8] = membrane(117.0, 1.75, 1.8, 1.0);
const TOM_LO_MID_MODES: [PercMode; 8] = membrane(148.0, 1.7, 1.5, 1.0);
const TOM_HI_MID_MODES: [PercMode; 8] = membrane(178.0, 1.68, 1.3, 1.0);
const TOM_HI_MODES: [PercMode; 8] = membrane(215.0, 1.65, 1.1, 1.0);
const TOM: PercSpec = PercSpec {
  glide: 0.12,
  glide_tau: 0.04,
  hardness: 1_800.0,
  noise: &TOM_NOISE_RACK,
  ..PercSpec::EMPTY
};
const TOM_FLOOR_LO: PercSpec = PercSpec {
  modes: &TOM_FLOOR_LO_MODES,
  noise: &TOM_NOISE_FLOOR,
  ..TOM
};
const TOM_FLOOR_HI: PercSpec = PercSpec {
  modes: &TOM_FLOOR_HI_MODES,
  noise: &TOM_NOISE_FLOOR,
  ..TOM
};
const TOM_LO: PercSpec = PercSpec {
  modes: &TOM_LO_MODES,
  ..TOM
};
const TOM_LO_MID: PercSpec = PercSpec {
  modes: &TOM_LO_MID_MODES,
  ..TOM
};
const TOM_HI_MID: PercSpec = PercSpec {
  modes: &TOM_HI_MID_MODES,
  ..TOM
};
const TOM_HI: PercSpec = PercSpec {
  modes: &TOM_HI_MODES,
  ..TOM
};

// --- Hand drums -------------------------------------------------------------
// Bongos and congas: single heads struck by hand, fitted to the Logic
// percussion bongos and congas. Unlike a stick-struck drum the fundamental is
// short (the hand stays on the head a moment) while the upper modes — not at
// ideal-membrane ratios: the shell and the air column pull them about — ring
// as long or longer, so the open tone is rich rather than a pure "boom"; the
// congas add the shell's air resonance a little below the fundamental. A
// skin-slap of noise rides on top. Muted strokes have the other hand on the
// head: a lower, dead fundamental and a few surviving upper modes.
const HAND_SLAP: [PercNoise; 1] = [PercNoise {
  vel: 0.6,
  ..nz(800.0, 8_000.0, -10.0, 0.03)
}];
const BONGO_HI_MODES: [PercMode; 8] = tuned(
  420.0,
  [
    (1.0, 0.0, 0.12),
    (1.246, -11.0, 0.09),
    (1.47, -19.0, 0.1),
    (2.62, -18.0, 0.05),
    (4.35, -30.0, 0.06),
    (5.57, -30.0, 0.05),
    (6.69, -35.0, 0.1),
    (8.79, -28.0, 0.04),
  ],
);
const BONGO_LO_MODES: [PercMode; 7] = tuned(
  300.0,
  [
    (1.0, -2.0, 0.18),
    (1.617, 0.0, 0.08),
    (2.40, -9.0, 0.35),
    (3.26, -16.0, 0.22),
    (3.52, -7.0, 0.07),
    (4.62, -27.0, 0.05),
    (5.76, -27.0, 0.13),
  ],
);
const CONGA_HI_MODES: [PercMode; 10] = tuned(
  336.0,
  [
    (0.79, -7.0, 0.28),
    (1.0, 0.0, 0.39),
    (1.568, -11.0, 0.4),
    (2.17, -20.0, 0.16),
    (2.37, -25.0, 0.16),
    (2.76, -24.0, 0.25),
    (3.0, -23.0, 0.18),
    (3.12, -25.0, 0.04),
    (4.39, -29.0, 0.13),
    (5.6, -30.0, 0.06),
  ],
);
const CONGA_MUTE_MODES: [PercMode; 8] = tuned(
  300.0,
  [
    (1.0, 0.0, 0.06),
    (1.33, -11.0, 0.19),
    (2.47, -25.0, 0.13),
    (3.29, -34.0, 0.25),
    (4.07, -34.0, 0.1),
    (4.36, -38.0, 0.25),
    (6.8, -33.0, 0.04),
    (8.03, -32.0, 0.04),
  ],
);
const CONGA_LO_MODES: [PercMode; 10] = tuned(
  207.0,
  [
    (1.0, 0.0, 0.45),
    (1.377, -6.0, 0.39),
    (1.686, -4.0, 0.25),
    (2.338, -10.0, 0.07),
    (2.58, -8.0, 0.13),
    (3.256, -17.0, 0.19),
    (4.02, -26.0, 0.1),
    (4.22, -24.0, 0.12),
    (7.22, -18.0, 0.04),
    (8.25, -20.0, 0.06),
  ],
);
const SURDO_MODES: [PercMode; 8] = membrane(64.0, 1.6, 1.0, 1.4);
const SURDO_MUTE_MODES: [PercMode; 8] = membrane(66.0, 1.6, 0.18, 1.0);
const HAND: PercSpec = PercSpec {
  glide: 0.04,
  glide_tau: 0.03,
  hardness: 1_600.0,
  noise: &HAND_SLAP,
  ..PercSpec::EMPTY
};
const BONGO_HI: PercSpec = PercSpec {
  modes: &BONGO_HI_MODES,
  hardness: 2_400.0,
  ..HAND
};
const BONGO_LO: PercSpec = PercSpec {
  modes: &BONGO_LO_MODES,
  hardness: 2_000.0,
  ..HAND
};
const CONGA_MUTE: PercSpec = PercSpec {
  modes: &CONGA_MUTE_MODES,
  hardness: 2_200.0,
  ..HAND
};
const CONGA_HI: PercSpec = PercSpec {
  modes: &CONGA_HI_MODES,
  ..HAND
};
const CONGA_LO: PercSpec = PercSpec {
  modes: &CONGA_LO_MODES,
  ..HAND
};
const SURDO_NOISE: [PercNoise; 1] = [nz(300.0, 2_500.0, -24.0, 0.03)];
const SURDO: PercSpec = PercSpec {
  modes: &SURDO_MODES,
  glide: 0.1,
  glide_tau: 0.05,
  hardness: 900.0,
  noise: &SURDO_NOISE,
  ..PercSpec::EMPTY
};
const SURDO_MUTE: PercSpec = PercSpec {
  modes: &SURDO_MUTE_MODES,
  ..SURDO
};

// Timbales: thin heads on open-bottomed metal shells struck with sticks,
// fitted to the Logic percussion timbales: the main tone has a partner an
// octave below (the air column through the open shell), a couple of very
// short stick-contact modes, a few long-ringing upper head modes and a quiet
// 2.5–6 kHz ring from the steel shell.
const TIMBALE_HI_MODES: [PercMode; 15] = tuned(
  434.0,
  [
    (0.514, -2.0, 0.42),
    (1.0, 0.0, 0.42),
    (1.11, -7.0, 0.43),
    (1.40, -9.0, 0.37),
    (1.54, -2.0, 0.04),
    (1.90, -11.0, 0.07),
    (2.23, -13.0, 0.04),
    (3.15, -8.0, 0.19),
    (3.54, -13.0, 0.15),
    (6.93, -16.0, 0.16),
    // Steel shell.
    (5.67, -26.0, 0.35),
    (6.70, -24.0, 0.4),
    (7.23, -24.0, 0.4),
    (9.56, -27.0, 0.35),
    (13.9, -30.0, 0.3),
  ],
);
const TIMBALE_LO_MODES: [PercMode; 15] = tuned(
  282.0,
  [
    (0.507, 0.0, 0.61),
    (1.0, -3.0, 1.5),
    (1.43, -4.0, 0.04),
    (1.97, -13.0, 0.72),
    (2.60, -20.0, 0.51),
    (2.92, -17.0, 0.55),
    (3.32, -21.0, 0.09),
    (3.72, -19.0, 0.31),
    (4.73, -17.0, 0.42),
    (5.79, -19.0, 0.12),
    // Steel shell.
    (6.99, -28.0, 0.45),
    (10.75, -26.0, 0.5),
    (12.38, -26.0, 0.5),
    (14.7, -29.0, 0.4),
    (21.5, -31.0, 0.35),
  ],
);
const STICK_CLICK: [PercNoise; 1] = [PercNoise {
  vel: 0.5,
  ..nz(1_500.0, 12_000.0, -12.0, 0.01)
}];
const TIMBALE_HI: PercSpec = PercSpec {
  modes: &TIMBALE_HI_MODES,
  glide: 0.03,
  glide_tau: 0.02,
  hardness: 5_000.0,
  noise: &STICK_CLICK,
  ..PercSpec::EMPTY
};
const TIMBALE_LO: PercSpec = PercSpec {
  modes: &TIMBALE_LO_MODES,
  ..TIMBALE_HI
};

// --- Metal -------------------------------------------------------------------
// Fitted to the Logic percussion cowbell, agogô and triangle.
// Cowbell: a stubby box-shaped bell. A strong fundamental with a beating
// partner just below it, an octave-ish partial and a cluster at 2–2.8 kHz
// that rings longer than the fundamental; choked by the hand holding it.
const COWBELL_MODES: [PercMode; 12] = tuned(
  540.0,
  [
    (0.91, -12.0, 0.25),
    (1.0, 0.0, 0.31),
    (2.063, -14.0, 0.6),
    (2.668, -24.0, 0.5),
    (3.386, -29.0, 0.37),
    (3.994, -13.0, 0.25),
    (4.990, -14.0, 0.48),
    (5.042, -15.0, 0.39),
    (5.320, -28.0, 0.4),
    (5.451, -28.0, 0.21),
    (6.66, -25.0, 0.3),
    (8.226, -31.0, 0.25),
  ],
);
const COWBELL: PercSpec = PercSpec {
  modes: &COWBELL_MODES,
  hardness: 5_000.0,
  noise: &STICK_CLICK,
  ..PercSpec::EMPTY
};

// Agogô: two conical bells. A clear, long tone (a close pair that beats),
// short-lived stick-contact modes just below it and sparse upper partials.
const AGOGO_HI_MODES: [PercMode; 10] = tuned(
  1_189.0,
  [
    (0.842, -8.0, 0.07),
    (0.919, -17.0, 0.07),
    (1.0, 0.0, 0.6),
    (1.022, -8.0, 0.6),
    (1.100, -26.0, 0.19),
    (1.833, -25.0, 0.06),
    (2.0, -27.0, 0.34),
    (2.514, -27.0, 0.55),
    (2.999, -32.0, 0.43),
    (4.151, -31.0, 0.15),
  ],
);
const AGOGO_LO_MODES: [PercMode; 10] = tuned(
  882.0,
  [
    (0.910, -3.0, 0.09),
    (1.0, 0.0, 0.5),
    (1.139, -22.0, 1.5),
    (2.294, -18.0, 0.4),
    (4.051, -23.0, 0.4),
    (4.819, -21.0, 0.34),
    (6.314, -19.0, 0.24),
    (8.575, -20.0, 0.19),
    (8.855, -10.0, 0.06),
    (9.348, -17.0, 0.15),
  ],
);
const AGOGO_HI: PercSpec = PercSpec {
  modes: &AGOGO_HI_MODES,
  hardness: 6_000.0,
  noise: &STICK_CLICK,
  ..PercSpec::EMPTY
};
const AGOGO_LO: PercSpec = PercSpec {
  modes: &AGOGO_LO_MODES,
  ..AGOGO_HI
};

// Triangle: a bent steel rod — a few partials from 2.7 to 7 kHz ringing
// 1–4 s and a dense, strong set at 9–14 kHz ringing under a second; the
// muted stroke is stopped by the fingers, the top partials surviving longest.
const TRIANGLE_MODES: [PercMode; 12] = tuned(
  1.0,
  [
    (2_748.0, -14.0, 4.0),
    (3_297.0, -5.0, 2.9),
    (4_354.0, -15.0, 3.3),
    (5_633.0, -2.0, 2.1),
    (6_429.0, -3.0, 2.5),
    (6_920.0, -7.0, 1.1),
    (8_975.0, -6.0, 1.0),
    (10_066.0, -5.0, 0.9),
    (11_207.0, 0.0, 0.73),
    (12_215.0, -13.0, 0.64),
    (13_381.0, -4.0, 0.64),
    (13_921.0, -1.0, 0.55),
  ],
);
const TRIANGLE: PercSpec = PercSpec {
  modes: &TRIANGLE_MODES,
  hardness: 9_000.0,
  ..PercSpec::EMPTY
};
const TRIANGLE_MUTE_MODES: [PercMode; 10] = tuned(
  1.0,
  [
    (2_750.0, -16.0, 0.25),
    (5_632.0, -14.0, 0.6),
    (6_430.0, -7.0, 0.34),
    (6_730.0, -10.0, 0.28),
    (6_917.0, -10.0, 0.34),
    (8_934.0, -3.0, 0.19),
    (8_972.0, -2.0, 0.25),
    (11_203.0, -11.0, 0.45),
    (13_373.0, -19.0, 0.27),
    (13_914.0, 0.0, 0.3),
  ],
);
const TRIANGLE_MUTE: PercSpec = PercSpec {
  modes: &TRIANGLE_MUTE_MODES,
  ..TRIANGLE
};

// Bell tree: a stack of small cups struck top to bottom in a quick sweep.
const BELLTREE_MODES: [PercMode; 16] = {
  let mut out = [m(0.0, 0.0, 0.0); 16];
  let mut k = 0;
  while k < 16 {
    // From ~5.3 kHz down to ~2 kHz, 30 ms apart, each with an inharmonic
    // overtone.
    let mut f = 5_300.0;
    let mut j = 0;
    while j < k / 2 {
      f *= 0.885;
      j += 1;
    }
    let hz = if k % 2 == 0 { f } else { f * 2.76 };
    out[k] = PercMode {
      hz,
      db: if k % 2 == 0 { 0.0 } else { -10.0 },
      t60: if k % 2 == 0 { 1.6 } else { 0.8 },
      delay: 0.032 * (k / 2) as f32,
    };
    k += 1;
  }
  out
};
const BELLTREE: PercSpec = PercSpec {
  modes: &BELLTREE_MODES,
  hardness: 9_000.0,
  ..PercSpec::EMPTY
};

// Metronome bell: a small desk bell.
const METRO_BELL_MODES: [PercMode; 4] = [
  m(2_640.0, 0.0, 0.7),
  m(6_270.0, -9.0, 0.35),
  m(6_420.0, -11.0, 0.35),
  m(10_900.0, -18.0, 0.2),
];
const METRO_BELL: PercSpec = PercSpec {
  modes: &METRO_BELL_MODES,
  hardness: 8_000.0,
  noise: &STICK_CLICK,
  ..PercSpec::EMPTY
};

// Vibraslap: the ball strikes a wooden box and sets the steel handle
// vibrating; on every cycle (~60 Hz) it slaps the loose metal teeth in the box
// against the wood. So: a very regular rattle at the handle's frequency, each
// rattle a short broadband burst (0.8–8 kHz, peaking near 2.5 kHz) from many
// teeth at once, dying slowly over ~1.5 s, after the knock of the ball.
const VIBRASLAP_RES: [Resonator; 6] = [
  rz(900.0, 4.0, -12.0),
  rz(1_600.0, 5.0, -9.0),
  rz(2_500.0, 6.0, 0.0),
  rz(3_500.0, 6.0, -4.0),
  rz(5_200.0, 5.0, -6.0),
  rz(7_800.0, 4.0, -7.0),
];
const VIBRASLAP_MODES: [PercMode; 3] = [
  m(620.0, 0.0, 0.05),
  m(1_340.0, -6.0, 0.04),
  m(2_150.0, -10.0, 0.03),
];
const VIBRASLAP_KNOCK: [PercNoise; 1] = [nz(500.0, 5_000.0, 6.0, 0.02)];
const VIBRASLAP: PercSpec = PercSpec {
  modes: &VIBRASLAP_MODES,
  modes_db: -10.0,
  noise: &VIBRASLAP_KNOCK,
  particles: Some(Particles {
    rate: 62.0,
    regular: 0.97,
    delay: 0.008,
    attack: 0.002,
    hold: 0.05,
    t60: 2.2,
    scatter: 0.35,
    grain: 0.05,
    groups: 0,
    click: 0.0,
    resonators: &VIBRASLAP_RES,
    db: 10.8,
  }),
  ..PercSpec::EMPTY
};

// --- Shakers and jingles (particle collisions) --------------------------------
// Tambourine: the frame's thump plus pairs of jingles colliding for ~0.1 s
// after the hit, each ringing at its own metal resonances.
const TAMBOURINE_RES: [Resonator; 6] = [
  rz(3_100.0, 22.0, -16.0),
  rz(4_350.0, 22.0, 0.0),
  rz(5_600.0, 20.0, 0.0),
  rz(7_200.0, 18.0, 0.0),
  rz(8_900.0, 16.0, 0.0),
  rz(11_200.0, 14.0, -1.0),
];
const TAMBOURINE_MODES: [PercMode; 3] = [
  m(260.0, 0.0, 0.08),
  m(415.0, -6.0, 0.06),
  m(560.0, -10.0, 0.05),
];
const TAMBOURINE_NOISE: [PercNoise; 1] = [nz(5_000.0, 14_000.0, -18.0, 0.12)];
const TAMBOURINE: PercSpec = PercSpec {
  modes: &TAMBOURINE_MODES,
  modes_db: -30.0,
  noise: &TAMBOURINE_NOISE,
  particles: Some(Particles {
    rate: 1_400.0,
    regular: 0.0,
    delay: 0.0,
    attack: 0.02,
    hold: 0.01,
    t60: 0.3,
    scatter: 0.8,
    grain: 0.0,
    groups: 0,
    click: 0.0,
    resonators: &TAMBOURINE_RES,
    db: 6.0,
  }),
  ..PercSpec::EMPTY
};

// Jingle (sleigh) bells: a strap of small closed bells, each with a ball
// inside. Each collision strikes one bell (a resonator group) with a metallic
// click; every bell has partials near 1, 2.4–2.65, 4.1 and 6 × its pitch
// (the Logic sleigh bells: 2.6, 6.1–6.9, 10.7, 15.7 kHz; FluidSynth's: 2.5,
// 5–6.3, 10 kHz). Bells differ slightly, so the strap shimmers instead of
// repeating one chord.
const fn bell(f0: f32, second: f32) -> [Resonator; 4] {
  [
    rz(f0, 200.0, -10.0),
    rz(f0 * second, 300.0, 0.0),
    rz(f0 * 4.08, 300.0, -10.0),
    rz(f0 * 5.95, 200.0, -16.0),
  ]
}
const JINGLE_RES: [Resonator; 24] = {
  let bells = [
    bell(2_450.0, 2.62),
    bell(2_560.0, 2.45),
    bell(2_630.0, 2.63),
    bell(2_710.0, 2.38),
    bell(2_820.0, 2.55),
    bell(2_930.0, 2.42),
  ];
  let mut out = [rz(1_000.0, 1.0, 0.0); 24];
  let mut k = 0;
  while k < 24 {
    out[k] = bells[k / 4][k % 4];
    k += 1;
  }
  out
};
const JINGLE_BELL: PercSpec = PercSpec {
  particles: Some(Particles {
    rate: 350.0,
    regular: 0.0,
    delay: 0.0,
    attack: 0.005,
    hold: 0.04,
    t60: 0.5,
    scatter: 0.7,
    grain: 0.0,
    groups: 6,
    click: 0.012,
    resonators: &JINGLE_RES,
    db: 43.8,
  }),
  ..PercSpec::EMPTY
};
// Cabasa: steel bead chains rolled against a textured cylinder — a dense,
// bright scrape.
const CABASA_RES: [Resonator; 3] = [
  rz(5_200.0, 1.5, 0.0),
  rz(8_000.0, 2.0, -2.0),
  rz(11_500.0, 2.0, -6.0),
];
const CABASA: PercSpec = PercSpec {
  particles: Some(Particles {
    rate: 4_000.0,
    regular: 0.0,
    delay: 0.0,
    attack: 0.05,
    hold: 0.08,
    t60: 0.2,
    scatter: 0.9,
    grain: 0.0,
    groups: 0,
    click: 0.0,
    resonators: &CABASA_RES,
    db: 0.0,
  }),
  ..PercSpec::EMPTY
};

// Maracas: seeds hitting a gourd shell — a short, grainy burst.
const MARACAS_RES: [Resonator; 2] =
  [rz(4_000.0, 3.0, 0.0), rz(6_500.0, 3.0, -8.0)];
const MARACAS: PercSpec = PercSpec {
  particles: Some(Particles {
    rate: 2_500.0,
    regular: 0.0,
    delay: 0.0,
    attack: 0.04,
    hold: 0.01,
    t60: 0.25,
    scatter: 0.9,
    grain: 0.0,
    groups: 0,
    click: 0.0,
    resonators: &MARACAS_RES,
    db: 0.0,
  }),
  ..PercSpec::EMPTY
};

// Shaker: one shake of a tube of beads — the stream builds, peaks as the
// beads hit the end, and dies.
const SHAKER_RES: [Resonator; 4] = [
  rz(1_800.0, 1.5, -20.0),
  rz(4_800.0, 2.5, -4.0),
  rz(7_400.0, 2.2, -2.0),
  rz(10_000.0, 2.0, 0.0),
];
const SHAKER: PercSpec = PercSpec {
  particles: Some(Particles {
    rate: 3_000.0,
    regular: 0.0,
    delay: 0.0,
    attack: 0.035,
    hold: 0.01,
    t60: 0.25,
    scatter: 0.9,
    grain: 0.0,
    groups: 0,
    click: 0.0,
    resonators: &SHAKER_RES,
    db: 0.0,
  }),
  ..PercSpec::EMPTY
};

// Guiro: a stick drawn over the ridges of a gourd. Every ridge is a short
// scrape (a noise grain, not a click: isolated impulses crackle) through the
// gourd's resonances at 1.3–1.7 and 3–4 kHz. The quick short stroke passes
// ~180 ridges/s and fuses into one rasp; the slow long stroke is a ~55 Hz
// "rrrr" whose level dips ~15 dB between ridges.
const GUIRO_RES: [Resonator; 5] = [
  rz(1_300.0, 6.0, 0.0),
  rz(1_700.0, 6.0, -3.0),
  rz(3_300.0, 5.0, 0.0),
  rz(4_200.0, 5.0, -2.0),
  rz(6_000.0, 4.0, -16.0),
];
const GUIRO_SHORT: PercSpec = PercSpec {
  particles: Some(Particles {
    rate: 180.0,
    regular: 0.9,
    delay: 0.0,
    attack: 0.006,
    hold: 0.035,
    t60: 0.06,
    scatter: 0.3,
    grain: 0.012,
    groups: 0,
    click: 0.0,
    resonators: &GUIRO_RES,
    db: 14.3,
  }),
  ..PercSpec::EMPTY
};
const GUIRO_LONG: PercSpec = PercSpec {
  particles: Some(Particles {
    rate: 55.0,
    regular: 0.92,
    delay: 0.0,
    attack: 0.02,
    hold: 0.36,
    t60: 0.06,
    scatter: 0.3,
    grain: 0.04,
    groups: 0,
    click: 0.0,
    resonators: &GUIRO_RES,
    db: 4.6,
  }),
  ..PercSpec::EMPTY
};

// --- Wood --------------------------------------------------------------------
// Fitted to the Logic percussion claves, wood block, castanets and the
// Drum Kit Designer sticks.
// Claves: two hardwood sticks — a dominant bar mode near 2.2 kHz with close
// partners (the two sticks and their two bending planes) ringing ~0.15 s.
const CLAVES_MODES: [PercMode; 10] = tuned(
  2_230.0,
  [
    (1.0, 0.0, 0.15),
    (1.043, -3.0, 0.1),
    (1.06, -7.0, 0.1),
    (0.949, -24.0, 0.12),
    (0.917, -26.0, 0.16),
    (0.893, -27.0, 0.09),
    (0.718, -28.0, 0.15),
    (2.234, -26.0, 0.07),
    (2.383, -27.0, 0.07),
    (2.5, -23.0, 0.15),
  ],
);
const WOOD_CLICK: [PercNoise; 1] = [PercNoise {
  vel: 0.4,
  ..nz(1_200.0, 10_000.0, -16.0, 0.006)
}];
const CLAVES: PercSpec = PercSpec {
  modes: &CLAVES_MODES,
  hardness: 9_000.0,
  noise: &WOOD_CLICK,
  ..PercSpec::EMPTY
};

// Wood blocks: a slotted hardwood block — almost a single, quickly damped
// resonance (the slot cavity), everything else 20–50 dB down.
const fn woodblock(f0: f32, t60: f32) -> [PercMode; 9] {
  tuned(
    f0,
    [
      (1.0, 0.0, t60),
      (0.972, -20.0, t60 * 0.8),
      (0.886, -25.0, t60 * 0.8),
      (0.669, -31.0, t60),
      (0.61, -38.0, t60 * 0.7),
      (1.277, -42.0, 0.12),
      (1.396, -44.0, 0.1),
      (2.264, -48.0, 0.12),
      (3.228, -51.0, 0.16),
    ],
  )
}
const WOODBLOCK_HI_MODES: [PercMode; 9] = woodblock(1_640.0, 0.07);
const WOODBLOCK_LO_MODES: [PercMode; 9] = woodblock(1_150.0, 0.09);
const WOODBLOCK_HI: PercSpec = PercSpec {
  modes: &WOODBLOCK_HI_MODES,
  hardness: 6_000.0,
  noise: &WOOD_CLICK,
  ..PercSpec::EMPTY
};
const WOODBLOCK_LO: PercSpec = PercSpec {
  modes: &WOODBLOCK_LO_MODES,
  ..WOODBLOCK_HI
};

// Castanets: two shells clicked together — a sharp click, then the shells'
// modes (1.6–2.3 kHz, a few up to 6 kHz) ringing ~0.15 s some 20 dB down.
const CASTANETS_MODES: [PercMode; 9] = tuned(
  1_620.0,
  [
    (1.0, 0.0, 0.13),
    (1.13, -19.0, 0.15),
    (1.211, -15.0, 0.16),
    (1.441, -14.0, 0.19),
    (2.326, -34.0, 0.24),
    (3.196, -21.0, 0.18),
    (3.613, -25.0, 0.15),
    (3.897, -35.0, 0.13),
    (5.31, -26.0, 0.03),
  ],
);
const CASTANETS_NOISE: [PercNoise; 1] = [nz(1_500.0, 12_000.0, 8.0, 0.008)];
const CASTANETS: PercSpec = PercSpec {
  modes: &CASTANETS_MODES,
  modes_db: -14.0,
  hardness: 9_000.0,
  noise: &CASTANETS_NOISE,
  ..PercSpec::EMPTY
};

// Sticks: two hickory drumsticks knocked together. Wood damps fast: the
// stick's bending modes (2, 3 and 4.3 kHz in the Drum Kit Designer sticks)
// die within 30–50 ms. One mode per cluster: close pairs beat and ring like
// metal. The ~1 kHz knock and the broadband contact noise carry the "tock".
// The recording's slow 0.2 s tail is the room, decaying equally in every
// band, and is left to the reverb.
const STICKS_MODES: [PercMode; 5] = tuned(
  1.0,
  [
    (1_050.0, -4.0, 0.02),
    (2_019.0, -6.0, 0.04),
    (2_960.0, 0.0, 0.035),
    (4_290.0, -2.0, 0.03),
    (6_100.0, -10.0, 0.02),
  ],
);
const STICKS_NOISE: [PercNoise; 2] = [
  // Contact: a broadband knock.
  PercNoise {
    vel: 0.5,
    ..nz(700.0, 9_000.0, 8.0, 0.012)
  },
  // Hollow body knock of the two sticks.
  nz(600.0, 1_800.0, 6.0, 0.02),
];
const STICKS: PercSpec = PercSpec {
  modes: &STICKS_MODES,
  hardness: 9_000.0,
  noise: &STICKS_NOISE,
  ..PercSpec::EMPTY
};

// Slap (slapstick): two boards clapped together — a sharp crack.
const SLAP_MODES: [PercMode; 3] = [
  m(1_250.0, 0.0, 0.05),
  m(2_100.0, -4.0, 0.04),
  m(3_300.0, -8.0, 0.03),
];
const SLAP_NOISE: [PercNoise; 1] = [nz(800.0, 8_000.0, 0.0, 0.025)];
const SLAP: PercSpec = PercSpec {
  modes: &SLAP_MODES,
  modes_db: -4.0,
  noise: &SLAP_NOISE,
  ..PercSpec::EMPTY
};

// Metronome click: the escapement's plastic click.
const METRO_CLICK_MODES: [PercMode; 3] = [
  m(1_620.0, 0.0, 0.025),
  m(3_150.0, -4.0, 0.02),
  m(4_900.0, -10.0, 0.015),
];
const METRO_CLICK: PercSpec = PercSpec {
  modes: &METRO_CLICK_MODES,
  hardness: 9_000.0,
  noise: &WOOD_CLICK,
  ..PercSpec::EMPTY
};

// --- Tones -------------------------------------------------------------------
// Pea whistle: a ~2.8 kHz tone warbled irregularly by the pea at ~35 Hz,
// with breath.
const WHISTLE_BREATH_SHORT: [PercNoise; 1] = [PercNoise {
  attack: 0.015,
  hold: 0.1,
  ..nz(1_800.0, 7_000.0, -20.0, 0.05)
}];
const WHISTLE_BREATH_LONG: [PercNoise; 1] = [PercNoise {
  attack: 0.02,
  hold: 0.42,
  ..nz(1_800.0, 7_000.0, -20.0, 0.06)
}];
const WHISTLE_TONE: PercTone = PercTone {
  from: 2_700.0,
  to: 2_850.0,
  glide: 0.02,
  warble_hz: 36.0,
  warble: 0.035,
  rough: 0.6,
  drive: 0.4,
  formant: 0.0,
  formant_q: 1.0,
  attack: 0.015,
  hold: 0.1,
  t60: 0.05,
  db: 0.0,
};
const WHISTLE_SHORT: PercSpec = PercSpec {
  noise: &WHISTLE_BREATH_SHORT,
  tone: Some(WHISTLE_TONE),
  ..PercSpec::EMPTY
};
const WHISTLE_LONG: PercSpec = PercSpec {
  noise: &WHISTLE_BREATH_LONG,
  tone: Some(PercTone {
    attack: 0.02,
    hold: 0.42,
    t60: 0.06,
    ..WHISTLE_TONE
  }),
  ..PercSpec::EMPTY
};

// Cuíca: a friction drum — a stick rubbed inside drives the head, giving a
// nasal, gliding voice; open strokes swoop up, muted ones squeak high.
const CUICA_OPEN: PercSpec = PercSpec {
  tone: Some(PercTone {
    from: 290.0,
    to: 470.0,
    glide: 0.06,
    warble_hz: 9.0,
    warble: 0.01,
    rough: 0.5,
    drive: 2.5,
    formant: 1_000.0,
    formant_q: 1.5,
    attack: 0.012,
    hold: 0.1,
    t60: 0.18,
    db: 6.0,
  }),
  ..PercSpec::EMPTY
};
const CUICA_MUTE: PercSpec = PercSpec {
  tone: Some(PercTone {
    from: 620.0,
    to: 760.0,
    glide: 0.02,
    warble_hz: 9.0,
    warble: 0.01,
    rough: 0.5,
    drive: 2.5,
    formant: 1_300.0,
    formant_q: 1.5,
    attack: 0.006,
    hold: 0.03,
    t60: 0.07,
    db: 6.0,
  }),
  ..PercSpec::EMPTY
};

// Scratch: a record pushed / pulled under the needle — a buzzy tone swept
// up (push) or down (pull).
const SCRATCH_NOISE: [PercNoise; 1] = [PercNoise {
  attack: 0.01,
  hold: 0.05,
  ..nz(500.0, 4_000.0, -14.0, 0.04)
}];
const SCRATCH_PUSH: PercSpec = PercSpec {
  noise: &SCRATCH_NOISE,
  tone: Some(PercTone {
    from: 260.0,
    to: 1_100.0,
    glide: 0.05,
    warble_hz: 0.0,
    warble: 0.0,
    rough: 0.0,
    drive: 4.0,
    formant: 1_400.0,
    formant_q: 0.8,
    attack: 0.01,
    hold: 0.06,
    t60: 0.05,
    db: 0.0,
  }),
  ..PercSpec::EMPTY
};
const SCRATCH_PULL: PercSpec = PercSpec {
  noise: &SCRATCH_NOISE,
  tone: Some(PercTone {
    from: 1_000.0,
    to: 220.0,
    glide: 0.05,
    warble_hz: 0.0,
    warble: 0.0,
    rough: 0.0,
    drive: 4.0,
    formant: 1_200.0,
    formant_q: 0.8,
    attack: 0.01,
    hold: 0.07,
    t60: 0.05,
    db: 0.0,
  }),
  ..PercSpec::EMPTY
};

// High Q: the drum machine "Q" blip — a fast downward chirp.
const HIGH_Q: PercSpec = PercSpec {
  tone: Some(PercTone {
    from: 3_200.0,
    to: 700.0,
    glide: 0.008,
    warble_hz: 0.0,
    warble: 0.0,
    rough: 0.0,
    drive: 0.5,
    formant: 0.0,
    formant_q: 1.0,
    attack: 0.0005,
    hold: 0.0,
    t60: 0.06,
    db: 0.0,
  }),
  ..PercSpec::EMPTY
};

// Square click: a sequencer's click — a single square-ish cycle burst.
const SQUARE_CLICK: PercSpec = PercSpec {
  tone: Some(PercTone {
    from: 1_800.0,
    to: 1_800.0,
    glide: 0.01,
    warble_hz: 0.0,
    warble: 0.0,
    rough: 0.0,
    drive: 6.0,
    formant: 0.0,
    formant_q: 1.0,
    attack: 0.0003,
    hold: 0.002,
    t60: 0.012,
    db: -4.0,
  }),
  ..PercSpec::EMPTY
};

// --- Hi-hats -------------------------------------------------------------------
// Two plates: flat from ~3 to 16 kHz with a 300–500 Hz "chick". Closed falls
// 30 dB in 60–70 ms; open sustains for seconds (until choked).
const HAT_CLOSED_BANDS: [CymbalBand; 8] = [
  band(300.0, -14.0, 0.0, 0.02),
  band(450.0, -6.0, -1.0, 0.02),
  band(800.0, -12.0, 0.0, 0.02),
  band(1_600.0, -12.0, 0.0, 0.02),
  band(3_200.0, -4.0, 0.0, 0.02),
  band(6_300.0, 0.0, 0.0, 0.02),
  band(10_000.0, 0.0, 0.0, 0.02),
  band(13_000.0, -3.0, 0.0, 0.02),
];
const HAT_CLOSED: CymbalSpec = CymbalSpec {
  seed: 42,
  lo: 300.0,
  hi: 13_000.0,
  density: 3.0,
  scatter_db: 5.0,
  floor_db: 0.0,
  bands: &HAT_CLOSED_BANDS,
  ring: 0.2,
  ring_corner: 30_000.0,
  brightness: 8_000.0,
  noise_hz: 7_000.0,
  stick: 0.6,
  stick_tau: 0.006,
  sizzle: 0.25,
  sizzle_t60: 0.15,
  drive: 0.0,
  wobble: 1.2,
};
// Foot-closed ("chick"): no stick. The plates clap shut, so every band swells
// over ~10–25 ms, holds for ~40 ms and dies with T60 ≈ 0.3 s, with the same
// ~10 kHz centroid as a closed hit (fitted to the Drum Kit Designer pedal
// hats).
const HAT_PEDAL_BANDS: [CymbalBand; 8] = [
  band(300.0, -18.0, 0.9, 0.015),
  band(450.0, -10.0, 0.9, 0.015),
  band(800.0, -16.0, 0.9, 0.015),
  band(1_600.0, -14.0, 0.9, 0.015),
  band(3_200.0, -5.0, 0.9, 0.015),
  band(6_300.0, 0.0, 0.9, 0.015),
  band(10_000.0, 0.0, 0.9, 0.015),
  band(13_000.0, -3.0, 0.9, 0.015),
];
const HAT_PEDAL: CymbalSpec = CymbalSpec {
  seed: 44,
  bands: &HAT_PEDAL_BANDS,
  ring: 0.35,
  stick: 0.0,
  sizzle: 0.05,
  sizzle_t60: 0.2,
  ..HAT_CLOSED
};
// A clear ~500 Hz ring over a darker 0.7–1.3 kHz; a flat 1–10 kHz spectrum
// reads as hiss.
const HAT_OPEN_BANDS: [CymbalBand; 10] = [
  band(300.0, -24.0, 0.0, 0.05),
  band(420.0, -3.0, -1.0, 0.05),
  band(550.0, -3.0, 0.0, 0.05),
  band(800.0, -22.0, 0.0, 0.05),
  band(1_000.0, -20.0, 0.0, 0.05),
  band(1_600.0, -6.0, 0.0, 0.05),
  band(3_200.0, -3.0, 0.0, 0.05),
  band(5_000.0, 0.0, 0.0, 0.05),
  band(8_000.0, -2.0, 0.0, 0.05),
  band(12_500.0, -8.0, 0.0, 0.05),
];
const HAT_OPEN: CymbalSpec = CymbalSpec {
  seed: 46,
  bands: &HAT_OPEN_BANDS,
  floor_db: -6.0,
  ring: 3.0,
  ring_corner: 16_000.0,
  stick: 0.5,
  sizzle: 0.1,
  sizzle_t60: 1.5,
  ..HAT_CLOSED
};

pub fn drum_patch(note: u8) -> DrumPatch {
  match note {
    27 => perc(&HIGH_Q, 1.17),
    28 => perc(&SLAP, 4.11),
    29 => perc(&SCRATCH_PUSH, 0.293),
    30 => perc(&SCRATCH_PULL, 0.321),
    31 => perc(&STICKS, 0.7),
    32 => perc(&SQUARE_CLICK, 0.836),
    33 => perc(&METRO_CLICK, 0.674),
    34 => perc(&METRO_BELL, 0.745),
    35 => perc(&KICK_BIG, 1.0),
    36 => perc(&KICK, 1.0),
    37 => perc(&SIDE_STICK, 0.6),
    38 => perc(&SNARE, 0.996),
    39 => perc(&CLAP, 6.73),
    40 => perc(&SNARE_TIGHT, 0.673),
    41 => pan(perc(&TOM_FLOOR_LO, 0.621), 0.4),
    42 => pan(group(cymbal(&HAT_CLOSED, 0.157), 1), -0.35),
    43 => pan(perc(&TOM_FLOOR_HI, 0.8), 0.3),
    44 => pan(group(cymbal(&HAT_PEDAL, 0.189), 1), -0.35),
    45 => pan(perc(&TOM_LO, 0.374), 0.15),
    46 => pan(group(cymbal(&HAT_OPEN, 0.0705), 1), -0.35),
    47 => pan(perc(&TOM_LO_MID, 0.44), 0.0),
    48 => pan(perc(&TOM_HI_MID, 0.455), -0.1),
    49 => pan(cymbal(&CRASH_1, 0.19), -0.4),
    50 => pan(perc(&TOM_HI, 0.425), -0.2),
    51 => pan(cymbal(&RIDE_1, 0.052), 0.45),
    52 => pan(cymbal(&CHINA, 0.36), 0.5),
    53 => pan(cymbal(&RIDE_BELL, 0.1), 0.45),
    54 => perc(&TAMBOURINE, 7.14),
    55 => pan(cymbal(&SPLASH, 0.24), -0.2),
    56 => perc(&COWBELL, 0.594),
    57 => pan(cymbal(&CRASH_2, 0.2), 0.35),
    58 => perc(&VIBRASLAP, 1.0),
    59 => pan(cymbal(&RIDE_2, 0.048), 0.45),
    60 => pan(perc(&BONGO_HI, 1.18), 0.2),
    61 => pan(perc(&BONGO_LO, 1.05), 0.1),
    62 => pan(perc(&CONGA_MUTE, 1.17), -0.1),
    63 => pan(perc(&CONGA_HI, 0.877), -0.1),
    64 => pan(perc(&CONGA_LO, 0.984), -0.25),
    65 => pan(perc(&TIMBALE_HI, 0.659), 0.25),
    66 => pan(perc(&TIMBALE_LO, 0.601), 0.15),
    67 => perc(&AGOGO_HI, 0.4),
    68 => perc(&AGOGO_LO, 0.4),
    69 => perc(&CABASA, 2.01),
    70 => perc(&MARACAS, 6.22),
    71 => group(perc(&WHISTLE_SHORT, 0.434), 2),
    72 => group(perc(&WHISTLE_LONG, 0.395), 2),
    73 => group(perc(&GUIRO_SHORT, 1.0), 3),
    74 => group(perc(&GUIRO_LONG, 1.0), 3),
    75 => perc(&CLAVES, 1.06),
    76 => perc(&WOODBLOCK_HI, 1.66),
    77 => perc(&WOODBLOCK_LO, 1.58),
    78 => group(perc(&CUICA_MUTE, 1.32), 4),
    79 => group(perc(&CUICA_OPEN, 1.47), 4),
    80 => group(perc(&TRIANGLE_MUTE, 0.3), 5),
    81 => group(perc(&TRIANGLE, 0.201), 5),
    82 => perc(&SHAKER, 2.62),
    83 => perc(&JINGLE_BELL, 1.0),
    84 => perc(&BELLTREE, 0.386),
    85 => perc(&CASTANETS, 1.2),
    86 => group(perc(&SURDO_MUTE, 1.97), 6),
    87 => group(perc(&SURDO, 1.56), 6),
    // Outside the GM2 map: a neutral wood click.
    _ => perc(&METRO_CLICK, 0.3),
  }
}

// ===========================================================================
// Alternative drum kits (GS / GM2 drum sets), selected by Program Change on a
// drum channel. Like Roland GS, a kit only replaces the keys where its
// instruments differ from the Standard set; `kit_patch` falls through to
// `drum_patch` for every other key (except SFX, whose keys are all its own).

/// GS / GM2 drum-set program numbers that have a kit of their own, with
/// their names. Other programs map to the nearest lower one (`kit_number`).
pub const KITS: [(u8, &str); 9] = [
  (0, "Standard"),
  (8, "Room"),
  (16, "Power"),
  (24, "Electronic"),
  (25, "TR-808"),
  (32, "Jazz"),
  (40, "Brush"),
  (48, "Orchestra"),
  (56, "SFX"),
];

/// The kit a drum-channel program selects: the nearest listed kit at or
/// below `program` for 0–56 (e.g. 26–31 → TR-808), Standard for 57–127.
pub fn kit_number(program: u8) -> u8 {
  if program > 56 {
    return 0;
  }
  KITS
    .iter()
    .rev()
    .find(|k| k.0 <= program)
    .map_or(0, |k| k.0)
}

/// The sound of `note` in the drum kit selected by `program` (see
/// `kit_number`). `None`: the kit has no sound on that key (silence).
pub fn kit_patch(program: u8, note: u8) -> Option<DrumPatch> {
  let own = match kit_number(program) {
    8 => room_kit(note),
    16 => power_kit(note),
    24 => electronic_kit(note),
    25 => tr808_kit(note),
    32 => jazz_drums(note),
    40 => brush_kit(note),
    48 => orchestra_kit(note),
    56 => return sfx_kit(note),
    _ => None,
  };
  Some(own.unwrap_or_else(|| drum_patch(note)))
}

/// Mode with a start delay, seconds.
const fn md(hz: f32, db: f32, t60: f32, delay: f32) -> PercMode {
  PercMode { hz, db, t60, delay }
}

/// `modes` with every ring time multiplied by `k`.
const fn retime<const N: usize>(
  mut modes: [PercMode; N],
  k: f32,
) -> [PercMode; N] {
  let mut i = 0;
  while i < N {
    modes[i].t60 *= k;
    i += 1;
  }
  modes
}

/// `modes` with every frequency multiplied by `ratio`.
const fn retune<const N: usize>(
  mut modes: [PercMode; N],
  ratio: f32,
) -> [PercMode; N] {
  let mut i = 0;
  while i < N {
    modes[i].hz *= ratio;
    i += 1;
  }
  modes
}

/// 20·log10(x) for x > 0, usable in `const` (float `log` isn't).
const fn to_db(x: f32) -> f32 {
  let bits = x.to_bits();
  let e = ((bits >> 23) & 0xff) as i32 - 127;
  let m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
  // ln(m) for m in 1..2 via the atanh series.
  let t = (m - 1.0) / (m + 1.0);
  let t2 = t * t;
  let ln_m = 2.0 * t * (1.0 + t2 * (1.0 / 3.0 + t2 * (0.2 + t2 / 7.0)));
  20.0 * (e as f32 * std::f32::consts::LN_2 + ln_m) / std::f32::consts::LN_10
}

/// Number of odd harmonics of the square waves `osc` in `lo..hi` Hz.
const fn square_count<const K: usize>(
  osc: [f32; K],
  lo: f32,
  hi: f32,
) -> usize {
  let mut count = 0;
  let mut k = 0;
  while k < K {
    let mut n = 1.0;
    while osc[k] * n < hi {
      if osc[k] * n >= lo {
        count += 1;
      }
      n += 2.0;
    }
    k += 1;
  }
  count
}

/// The odd harmonics of the square waves `osc` in `lo..hi` Hz as modes at
/// 1/n level: a bank of square oscillators behind a band-pass and a VCA
/// (TR-808 hats, cymbal and cowbell). Ring time moves linearly from `t60_lo`
/// at `lo` to `t60_hi` at `hi`.
const fn square_partials<const K: usize, const N: usize>(
  osc: [f32; K],
  lo: f32,
  hi: f32,
  t60_lo: f32,
  t60_hi: f32,
) -> [PercMode; N] {
  let mut out = [m(0.0, 0.0, 0.0); N];
  let mut i = 0;
  let mut k = 0;
  while k < K {
    let mut n = 1.0;
    while osc[k] * n < hi {
      let f = osc[k] * n;
      if f >= lo {
        let x = (f - lo) / (hi - lo);
        out[i] = m(f, to_db(1.0 / n), t60_lo + (t60_hi - t60_lo) * x);
        i += 1;
      }
      n += 2.0;
    }
    k += 1;
  }
  out
}

/// Equal-tempered frequency of a MIDI key (no `powf` in const).
const fn key_hz(key: u8) -> f32 {
  const SEMI: f32 = 1.059_463_1;
  let mut f = 440.0;
  let mut k = 69;
  while k < key {
    f *= SEMI;
    k += 1;
  }
  while k > key {
    f /= SEMI;
    k -= 1;
  }
  f
}

const PARTICLES: Particles = Particles {
  rate: 100.0,
  regular: 0.0,
  delay: 0.0,
  attack: 0.0,
  hold: 0.0,
  t60: 0.5,
  scatter: 0.5,
  grain: 0.0,
  groups: 0,
  click: 0.0,
  resonators: &[],
  db: 0.0,
};

const TONE: PercTone = PercTone {
  from: 1_000.0,
  to: 1_000.0,
  glide: 0.01,
  warble_hz: 0.0,
  warble: 0.0,
  rough: 0.0,
  drive: 0.0,
  formant: 0.0,
  formant_q: 1.0,
  attack: 0.001,
  hold: 0.0,
  t60: 0.1,
  db: 0.0,
};

/// The tom keys, low floor tom to high tom.
const TOM_KEYS: [u8; 6] = [41, 43, 45, 47, 48, 50];
/// Standard-kit pans of `TOM_KEYS`.
const TOM_PANS: [f32; 6] = [0.4, 0.3, 0.15, 0.0, -0.1, -0.2];

/// A set of six toms on `TOM_KEYS` with the Standard pans.
fn toms(
  note: u8,
  specs: &'static [PercSpec; 6],
  gains: [f32; 6],
) -> Option<DrumPatch> {
  let k = TOM_KEYS.iter().position(|&t| t == note)?;
  Some(pan(perc(&specs[k], gains[k]), TOM_PANS[k]))
}

// --- Room ------------------------------------------------------------------
// A small, damped kit: the same drums with much less ring (the reverb
// supplies the room).
const KICK_ROOM_MODES: [PercMode; 8] = membrane(54.0, 1.62, 0.2, 2.4);
const KICK_ROOM_NOISE: [PercNoise; 3] = [
  PercNoise {
    vel: 0.6,
    ..nz(500.0, 4_000.0, 4.0, 0.03)
  },
  nz(200.0, 800.0, 0.0, 0.025),
  PercNoise {
    attack: 0.006,
    ..nz(150.0, 1_500.0, -18.0, 0.1)
  },
];
const KICK_ROOM: PercSpec = PercSpec {
  modes: &KICK_ROOM_MODES,
  noise: &KICK_ROOM_NOISE,
  ..KICK
};
const KICK_BIG_ROOM_MODES: [PercMode; 8] = membrane(50.0, 1.58, 0.26, 2.0);
const KICK_BIG_ROOM: PercSpec = PercSpec {
  modes: &KICK_BIG_ROOM_MODES,
  noise: &KICK_ROOM_NOISE,
  ..KICK_BIG
};
const SNARE_ROOM_MODES: [PercMode; 10] = retime(SNARE_MODES, 0.55);
const SNARE_ROOM_NOISE: [PercNoise; 3] = [
  PercNoise {
    delay: 0.002,
    attack: 0.002,
    ..nz(2_200.0, 11_000.0, 1.0, 0.3)
  },
  PercNoise {
    delay: 0.001,
    attack: 0.002,
    ..nz(500.0, 2_200.0, -14.0, 0.15)
  },
  PercNoise {
    vel: 0.6,
    ..nz(1_500.0, 14_000.0, -8.0, 0.01)
  },
];
const SNARE_ROOM: PercSpec = PercSpec {
  modes: &SNARE_ROOM_MODES,
  noise: &SNARE_ROOM_NOISE,
  ..SNARE
};
const TOM_ROOM_NOISE: [PercNoise; 2] = [
  TOM_STICK,
  PercNoise {
    attack: 0.002,
    ..nz(300.0, 3_000.0, -2.0, 0.25)
  },
];
const TOM_ROOM_MODES: [[PercMode; 8]; 6] = [
  retime(TOM_FLOOR_LO_MODES, 0.35),
  retime(TOM_FLOOR_HI_MODES, 0.35),
  retime(TOM_LO_MODES, 0.38),
  retime(TOM_LO_MID_MODES, 0.4),
  retime(TOM_HI_MID_MODES, 0.42),
  retime(TOM_HI_MODES, 0.45),
];
const fn tom_room(k: usize) -> PercSpec {
  PercSpec {
    modes: &TOM_ROOM_MODES[k],
    glide: 0.1,
    noise: &TOM_ROOM_NOISE,
    ..TOM
  }
}
const TOMS_ROOM: [PercSpec; 6] = [
  tom_room(0),
  tom_room(1),
  tom_room(2),
  tom_room(3),
  tom_room(4),
  tom_room(5),
];

fn room_kit(note: u8) -> Option<DrumPatch> {
  match note {
    35 => Some(perc(&KICK_BIG_ROOM, 1.21)),
    36 => Some(perc(&KICK_ROOM, 1.17)),
    38 => Some(perc(&SNARE_ROOM, 1.34)),
    40 => Some(perc(&SNARE_ROOM, 1.04)),
    _ => toms(note, &TOMS_ROOM, [0.888, 1.18, 0.553, 0.654, 0.672, 0.616]),
  }
}

// --- Power -----------------------------------------------------------------
// Big rock kit: a fat, driven kick with a hard beater, a deep snare with
// gated wires, toms tuned down and cut short.
const KICK_POWER_MODES: [PercMode; 8] = membrane(46.0, 1.6, 0.5, 1.8);
const KICK_POWER_NOISE: [PercNoise; 3] = [
  PercNoise {
    vel: 0.6,
    ..nz(700.0, 6_000.0, 8.0, 0.03)
  },
  nz(200.0, 900.0, 4.0, 0.04),
  PercNoise {
    attack: 0.01,
    hold: 0.08,
    ..nz(100.0, 1_200.0, -10.0, 0.08)
  },
];
const KICK_POWER: PercSpec = PercSpec {
  modes: &KICK_POWER_MODES,
  glide: 1.0,
  glide_tau: 0.02,
  hardness: 3_000.0,
  noise: &KICK_POWER_NOISE,
  drive: 1.6,
  ..PercSpec::EMPTY
};
const KICK_POWER_2_MODES: [PercMode; 8] = membrane(41.0, 1.6, 0.6, 1.6);
const KICK_POWER_2: PercSpec = PercSpec {
  modes: &KICK_POWER_2_MODES,
  ..KICK_POWER
};
const SNARE_POWER_MODES: [PercMode; 8] = [
  m(172.0, 0.0, 0.3),
  m(285.0, -1.0, 0.35),
  m(410.0, -9.0, 0.3),
  m(492.0, -11.0, 0.3),
  m(585.0, -11.0, 0.3),
  m(700.0, -13.0, 0.25),
  m(900.0, -17.0, 0.2),
  m(1_150.0, -20.0, 0.18),
];
const SNARE_POWER_NOISE: [PercNoise; 4] = [
  // Wires through a gate: full for ~90 ms, then cut.
  PercNoise {
    delay: 0.002,
    attack: 0.002,
    hold: 0.09,
    ..nz(1_800.0, 11_000.0, 4.0, 0.1)
  },
  PercNoise {
    delay: 0.001,
    attack: 0.002,
    hold: 0.08,
    ..nz(400.0, 2_000.0, -10.0, 0.08)
  },
  PercNoise {
    vel: 0.6,
    ..nz(1_500.0, 14_000.0, -6.0, 0.012)
  },
  // The big room behind the gate.
  PercNoise {
    delay: 0.01,
    attack: 0.01,
    ..nz(500.0, 6_000.0, -20.0, 0.5)
  },
];
const SNARE_POWER: PercSpec = PercSpec {
  modes: &SNARE_POWER_MODES,
  glide: 0.08,
  glide_tau: 0.02,
  hardness: 2_500.0,
  noise: &SNARE_POWER_NOISE,
  drive: 1.3,
  ..PercSpec::EMPTY
};
const TOM_POWER_NOISE: [PercNoise; 2] = [
  PercNoise {
    vel: 0.6,
    ..nz(900.0, 5_000.0, -2.0, 0.015)
  },
  PercNoise {
    attack: 0.002,
    hold: 0.15,
    ..nz(200.0, 1_800.0, 0.0, 0.12)
  },
];
const TOM_POWER_MODES: [[PercMode; 8]; 6] = [
  membrane(70.0, 1.8, 1.1, 1.2),
  membrane(83.0, 1.78, 1.0, 1.2),
  membrane(100.0, 1.74, 0.9, 1.2),
  membrane(126.0, 1.7, 0.8, 1.2),
  membrane(151.0, 1.68, 0.75, 1.2),
  membrane(183.0, 1.65, 0.7, 1.2),
];
const fn tom_power(k: usize) -> PercSpec {
  PercSpec {
    modes: &TOM_POWER_MODES[k],
    glide: 0.2,
    glide_tau: 0.05,
    hardness: 2_000.0,
    noise: &TOM_POWER_NOISE,
    drive: 1.2,
    ..PercSpec::EMPTY
  }
}
const TOMS_POWER: [PercSpec; 6] = [
  tom_power(0),
  tom_power(1),
  tom_power(2),
  tom_power(3),
  tom_power(4),
  tom_power(5),
];

fn power_kit(note: u8) -> Option<DrumPatch> {
  match note {
    35 => Some(perc(&KICK_POWER_2, 1.26)),
    36 => Some(perc(&KICK_POWER, 1.17)),
    38 => Some(perc(&SNARE_POWER, 0.866)),
    40 => Some(perc(&SNARE_POWER, 0.673)),
    _ => toms(note, &TOMS_POWER, [1.07, 1.36, 0.622, 0.723, 0.723, 0.642]),
  }
}

// --- Electronic --------------------------------------------------------------
// Simmons-style pads: sine-like heads with a strong downward sweep and a
// burst of noise, a zappy kick, a tone + noise snare, a gated snare and a
// reverse cymbal.
const KICK_ELEC_MODES: [PercMode; 2] =
  [m(55.0, 0.0, 0.6), m(110.0, -20.0, 0.2)];
const KICK_ELEC_NOISE: [PercNoise; 1] = [PercNoise {
  vel: 0.5,
  ..nz(1_000.0, 6_000.0, -2.0, 0.006)
}];
const KICK_ELEC: PercSpec = PercSpec {
  modes: &KICK_ELEC_MODES,
  glide: 2.0,
  glide_tau: 0.012,
  noise: &KICK_ELEC_NOISE,
  drive: 1.2,
  ..PercSpec::EMPTY
};
const SNARE_ELEC_MODES: [PercMode; 2] =
  [m(190.0, 0.0, 0.15), m(380.0, -8.0, 0.1)];
const SNARE_ELEC_NOISE: [PercNoise; 2] = [
  PercNoise {
    attack: 0.001,
    ..nz(1_500.0, 12_000.0, 12.0, 0.25)
  },
  nz(400.0, 1_500.0, 0.0, 0.08),
];
const SNARE_ELEC: PercSpec = PercSpec {
  modes: &SNARE_ELEC_MODES,
  glide: 0.4,
  glide_tau: 0.02,
  noise: &SNARE_ELEC_NOISE,
  ..PercSpec::EMPTY
};
const SNARE_GATED_MODES: [PercMode; 10] = retime(SNARE_MODES, 0.4);
const SNARE_GATED_NOISE: [PercNoise; 3] = [
  PercNoise {
    delay: 0.002,
    attack: 0.002,
    hold: 0.13,
    ..nz(1_500.0, 11_000.0, 3.0, 0.03)
  },
  PercNoise {
    delay: 0.001,
    attack: 0.002,
    hold: 0.12,
    ..nz(400.0, 2_200.0, -8.0, 0.03)
  },
  PercNoise {
    vel: 0.6,
    ..nz(1_500.0, 14_000.0, -8.0, 0.01)
  },
];
const SNARE_GATED: PercSpec = PercSpec {
  modes: &SNARE_GATED_MODES,
  noise: &SNARE_GATED_NOISE,
  ..SNARE
};
const SIMMONS_NOISE: [PercNoise; 1] = [PercNoise {
  vel: 0.4,
  ..nz(300.0, 4_000.0, 4.0, 0.15)
}];
const fn simmons_modes(f0: f32) -> [PercMode; 2] {
  [m(f0, 0.0, 0.7), m(f0 * 2.0, -20.0, 0.25)]
}
const SIMMONS_MODES: [[PercMode; 2]; 6] = [
  simmons_modes(90.0),
  simmons_modes(108.0),
  simmons_modes(128.0),
  simmons_modes(155.0),
  simmons_modes(185.0),
  simmons_modes(225.0),
];
const fn simmons(k: usize) -> PercSpec {
  PercSpec {
    modes: &SIMMONS_MODES[k],
    glide: 0.6,
    glide_tau: 0.15,
    noise: &SIMMONS_NOISE,
    ..PercSpec::EMPTY
  }
}
const TOMS_ELEC: [PercSpec; 6] = [
  simmons(0),
  simmons(1),
  simmons(2),
  simmons(3),
  simmons(4),
  simmons(5),
];
// Reverse cymbal: a crash's wash swelling up for 1.4 s and cut dead.
const REVERSE_CYMBAL_NOISE: [PercNoise; 2] = [
  PercNoise {
    attack: 1.4,
    ..nz(2_500.0, 14_000.0, 0.0, 0.05)
  },
  PercNoise {
    attack: 1.4,
    ..nz(700.0, 3_000.0, -10.0, 0.05)
  },
];
const REVERSE_CYMBAL: PercSpec = PercSpec {
  noise: &REVERSE_CYMBAL_NOISE,
  ..PercSpec::EMPTY
};

fn electronic_kit(note: u8) -> Option<DrumPatch> {
  match note {
    36 => Some(perc(&KICK_ELEC, 0.985)),
    38 => Some(perc(&SNARE_ELEC, 0.584)),
    40 => Some(perc(&SNARE_GATED, 0.512)),
    52 => Some(pan(perc(&REVERSE_CYMBAL, 0.646), 0.5)),
    _ => toms(note, &TOMS_ELEC, [1.11, 1.37, 0.602, 0.669, 0.659, 0.571]),
  }
}

// --- TR-808 ------------------------------------------------------------------
// The analog drum machine: a sine kick with a short pitch drop and a long
// boom, a snare of two detuned tones and high-passed noise, sine toms and
// congas, rim shot, multi-burst clap, and the metal voices built from six
// square oscillators (205.3, 304.4, 369.6, 522.7, 540, 800 Hz) behind
// band-passes: hats above ~7 kHz, the cymbal from ~3 kHz, the cowbell from
// the 540 and 800 Hz pair alone.
const KICK_808_MODES: [PercMode; 2] = [m(50.0, 0.0, 1.2), m(100.0, -30.0, 0.3)];
const KICK_808_NOISE: [PercNoise; 1] = [nz(1_000.0, 5_000.0, -14.0, 0.004)];
const KICK_808: PercSpec = PercSpec {
  modes: &KICK_808_MODES,
  glide: 0.35,
  glide_tau: 0.008,
  noise: &KICK_808_NOISE,
  ..PercSpec::EMPTY
};
const KICK_808_LONG_MODES: [PercMode; 2] =
  [m(47.0, 0.0, 2.0), m(94.0, -30.0, 0.4)];
const KICK_808_LONG: PercSpec = PercSpec {
  modes: &KICK_808_LONG_MODES,
  ..KICK_808
};
const SNARE_808_MODES: [PercMode; 2] =
  [m(180.0, 0.0, 0.18), m(330.0, -3.0, 0.12)];
const SNARE_808_NOISE: [PercNoise; 1] = [nz(1_800.0, 12_000.0, 14.0, 0.22)];
const SNARE_808: PercSpec = PercSpec {
  modes: &SNARE_808_MODES,
  glide: 0.05,
  glide_tau: 0.01,
  noise: &SNARE_808_NOISE,
  ..PercSpec::EMPTY
};
const RIM_808_MODES: [PercMode; 2] =
  [m(455.0, -4.0, 0.025), m(1_667.0, 0.0, 0.02)];
const RIM_808_NOISE: [PercNoise; 1] = [nz(2_000.0, 10_000.0, 2.0, 0.004)];
const RIM_808: PercSpec = PercSpec {
  modes: &RIM_808_MODES,
  noise: &RIM_808_NOISE,
  drive: 1.5,
  ..PercSpec::EMPTY
};
const CLAP_808_NOISE: [PercNoise; 2] = [
  PercNoise {
    bursts: 4,
    spacing: 0.01,
    ..nz(900.0, 1_900.0, 2.0, 0.015)
  },
  PercNoise {
    delay: 0.03,
    attack: 0.002,
    ..nz(800.0, 2_000.0, -6.0, 0.3)
  },
];
const CLAP_808: PercSpec = PercSpec {
  noise: &CLAP_808_NOISE,
  ..PercSpec::EMPTY
};
const fn sine_drum(f0: f32, t60: f32) -> [PercMode; 2] {
  [m(f0, 0.0, t60), m(f0 * 2.0, -30.0, t60 * 0.3)]
}
const TOM_808_MODES: [[PercMode; 2]; 6] = [
  sine_drum(82.0, 0.9),
  sine_drum(98.0, 0.85),
  sine_drum(122.0, 0.75),
  sine_drum(146.0, 0.7),
  sine_drum(175.0, 0.6),
  sine_drum(220.0, 0.55),
];
const TOM_808_NOISE: [PercNoise; 1] = [nz(400.0, 3_000.0, -12.0, 0.02)];
const fn tom_808(k: usize) -> PercSpec {
  PercSpec {
    modes: &TOM_808_MODES[k],
    glide: 0.12,
    glide_tau: 0.06,
    noise: &TOM_808_NOISE,
    ..PercSpec::EMPTY
  }
}
const TOMS_808: [PercSpec; 6] = [
  tom_808(0),
  tom_808(1),
  tom_808(2),
  tom_808(3),
  tom_808(4),
  tom_808(5),
];
const CONGA_808_MODES: [[PercMode; 2]; 3] = [
  sine_drum(370.0, 0.22),
  sine_drum(280.0, 0.3),
  sine_drum(190.0, 0.38),
];
const fn conga_808(k: usize) -> PercSpec {
  PercSpec {
    modes: &CONGA_808_MODES[k],
    glide: 0.06,
    glide_tau: 0.03,
    noise: &TOM_808_NOISE,
    ..PercSpec::EMPTY
  }
}
const CONGAS_808: [PercSpec; 3] = [conga_808(0), conga_808(1), conga_808(2)];

const TR808_OSC: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
const HAT_808_N: usize = square_count(TR808_OSC, 6_500.0, 15_000.0);
const HAT_808_CLOSED_MODES: [PercMode; HAT_808_N] =
  square_partials(TR808_OSC, 6_500.0, 15_000.0, 0.09, 0.06);
const HAT_808_OPEN_MODES: [PercMode; HAT_808_N] =
  square_partials(TR808_OSC, 6_500.0, 15_000.0, 0.9, 0.6);
const HAT_808_CLOSED: PercSpec = PercSpec {
  modes: &HAT_808_CLOSED_MODES,
  ..PercSpec::EMPTY
};
const HAT_808_OPEN: PercSpec = PercSpec {
  modes: &HAT_808_OPEN_MODES,
  ..PercSpec::EMPTY
};
const CYMBAL_808_N: usize = square_count(TR808_OSC, 3_000.0, 15_000.0);
const CYMBAL_808_MODES: [PercMode; CYMBAL_808_N] =
  square_partials(TR808_OSC, 3_000.0, 15_000.0, 2.2, 0.7);
const CYMBAL_808_NOISE: [PercNoise; 1] = [nz(6_000.0, 14_000.0, 4.0, 0.15)];
const CYMBAL_808: PercSpec = PercSpec {
  modes: &CYMBAL_808_MODES,
  noise: &CYMBAL_808_NOISE,
  ..PercSpec::EMPTY
};
const COWBELL_808_OSC: [f32; 2] = [540.0, 800.0];
const COWBELL_808_N: usize = square_count(COWBELL_808_OSC, 500.0, 5_000.0);
const COWBELL_808_MODES: [PercMode; COWBELL_808_N] =
  square_partials(COWBELL_808_OSC, 500.0, 5_000.0, 0.3, 0.15);
const COWBELL_808: PercSpec = PercSpec {
  modes: &COWBELL_808_MODES,
  hardness: 2_000.0,
  ..PercSpec::EMPTY
};
const CLAVES_808_MODES: [PercMode; 1] = [m(2_500.0, 0.0, 0.08)];
const CLAVES_808: PercSpec = PercSpec {
  modes: &CLAVES_808_MODES,
  ..PercSpec::EMPTY
};
const MARACAS_808_NOISE: [PercNoise; 1] = [PercNoise {
  attack: 0.004,
  ..nz(5_000.0, 14_000.0, 0.0, 0.05)
}];
const MARACAS_808: PercSpec = PercSpec {
  noise: &MARACAS_808_NOISE,
  ..PercSpec::EMPTY
};

fn tr808_kit(note: u8) -> Option<DrumPatch> {
  Some(match note {
    35 => perc(&KICK_808_LONG, 0.631),
    36 => perc(&KICK_808, 0.632),
    37 => perc(&RIM_808, 2.83),
    38 => perc(&SNARE_808, 0.497),
    39 => perc(&CLAP_808, 6.06),
    40 => perc(&SNARE_808, 0.387),
    42 => pan(group(perc(&HAT_808_CLOSED, 1.33), 1), -0.35),
    44 => pan(group(perc(&HAT_808_CLOSED, 1.49), 1), -0.35),
    46 => pan(group(perc(&HAT_808_OPEN, 0.483), 1), -0.35),
    49 => pan(perc(&CYMBAL_808, 0.439), -0.4),
    56 => perc(&COWBELL_808, 0.45),
    62 => pan(perc(&CONGAS_808[0], 0.726), -0.1),
    63 => pan(perc(&CONGAS_808[1], 1.11), -0.1),
    64 => pan(perc(&CONGAS_808[2], 1.3), -0.25),
    70 => perc(&MARACAS_808, 2.45),
    75 => perc(&CLAVES_808, 1.82),
    _ => {
      return toms(note, &TOMS_808, [1.05, 1.32, 0.616, 0.708, 0.745, 0.681]);
    }
  })
}

// --- Jazz ----------------------------------------------------------------------
// A small bop kit: a lower-tension, longer-ringing kick with a felt beater
// and open toms tuned high.
const KICK_JAZZ_MODES: [PercMode; 8] = membrane(62.0, 1.6, 0.8, 1.4);
const KICK_JAZZ_NOISE: [PercNoise; 3] = [
  PercNoise {
    vel: 0.6,
    ..nz(400.0, 3_000.0, -2.0, 0.03)
  },
  nz(150.0, 700.0, -2.0, 0.04),
  PercNoise {
    attack: 0.01,
    ..nz(120.0, 1_200.0, -10.0, 0.4)
  },
];
const KICK_JAZZ: PercSpec = PercSpec {
  modes: &KICK_JAZZ_MODES,
  glide: 0.25,
  glide_tau: 0.03,
  hardness: 1_500.0,
  noise: &KICK_JAZZ_NOISE,
  ..PercSpec::EMPTY
};
const KICK_JAZZ_2_MODES: [PercMode; 8] = membrane(56.0, 1.6, 0.9, 1.4);
const KICK_JAZZ_2: PercSpec = PercSpec {
  modes: &KICK_JAZZ_2_MODES,
  ..KICK_JAZZ
};
const TOM_JAZZ_MODES: [[PercMode; 8]; 6] = [
  membrane(115.0, 1.8, 3.0, 0.9),
  membrane(137.0, 1.76, 2.6, 0.9),
  membrane(164.0, 1.72, 2.2, 0.9),
  membrane(207.0, 1.68, 1.8, 0.9),
  membrane(249.0, 1.66, 1.6, 0.9),
  membrane(300.0, 1.64, 1.4, 0.9),
];
const fn tom_jazz(k: usize) -> PercSpec {
  PercSpec {
    modes: &TOM_JAZZ_MODES[k],
    glide: 0.06,
    ..TOM
  }
}
const TOMS_JAZZ: [PercSpec; 6] = [
  tom_jazz(0),
  tom_jazz(1),
  tom_jazz(2),
  tom_jazz(3),
  tom_jazz(4),
  tom_jazz(5),
];

/// Kick and toms of the Jazz kit, shared by the Brush kit.
fn jazz_drums(note: u8) -> Option<DrumPatch> {
  match note {
    35 => Some(perc(&KICK_JAZZ_2, 0.714)),
    36 => Some(perc(&KICK_JAZZ, 0.641)),
    _ => toms(note, &TOMS_JAZZ, [0.59, 0.754, 0.348, 0.413, 0.418, 0.382]),
  }
}

// --- Brush -----------------------------------------------------------------------
// Wire brushes on the snare (GS: 38 tap, 39 slap, 40 swirl): hundreds of
// thin wires land over a few ms, so the attack is soft and the sound is
// mostly the snare wires' noise with little head.
const BRUSH_TAP_NOISE: [PercNoise; 2] = [
  PercNoise {
    attack: 0.003,
    ..nz(2_000.0, 10_000.0, 0.0, 0.12)
  },
  PercNoise {
    attack: 0.003,
    ..nz(600.0, 2_000.0, -12.0, 0.08)
  },
];
const BRUSH_TAP: PercSpec = PercSpec {
  modes: &SNARE_MODES,
  modes_db: -14.0,
  hardness: 1_200.0,
  noise: &BRUSH_TAP_NOISE,
  ..PercSpec::EMPTY
};
const BRUSH_SLAP_NOISE: [PercNoise; 2] = [
  PercNoise {
    attack: 0.004,
    bursts: 3,
    spacing: 0.004,
    ..nz(1_800.0, 11_000.0, 4.0, 0.3)
  },
  PercNoise {
    attack: 0.004,
    ..nz(500.0, 2_000.0, -10.0, 0.15)
  },
];
const BRUSH_SLAP: PercSpec = PercSpec {
  modes: &SNARE_MODES,
  modes_db: -8.0,
  hardness: 1_500.0,
  noise: &BRUSH_SLAP_NOISE,
  ..PercSpec::EMPTY
};
const BRUSH_SWIRL_NOISE: [PercNoise; 2] = [
  PercNoise {
    attack: 0.25,
    hold: 0.45,
    ..nz(1_500.0, 9_000.0, 0.0, 0.5)
  },
  PercNoise {
    delay: 0.1,
    attack: 0.35,
    hold: 0.3,
    ..nz(3_000.0, 8_000.0, -6.0, 0.4)
  },
];
const BRUSH_SWIRL: PercSpec = PercSpec {
  noise: &BRUSH_SWIRL_NOISE,
  ..PercSpec::EMPTY
};

fn brush_kit(note: u8) -> Option<DrumPatch> {
  match note {
    38 => Some(perc(&BRUSH_TAP, 3.31)),
    39 => Some(perc(&BRUSH_SLAP, 1.09)),
    40 => Some(perc(&BRUSH_SWIRL, 0.495)),
    _ => jazz_drums(note),
  }
}

// --- Orchestra -------------------------------------------------------------------
// Concert percussion: a big, low bass drum struck with a soft beater, a
// concert snare, timpani F2–F3 on 41–53, a pair of hand (clash) cymbals on
// 57 and a suspended concert cymbal on 59; the hi-hats and ride move to
// 27–30 (GS).
const CONCERT_BD_NOISE: [PercNoise; 1] = [nz(60.0, 500.0, -8.0, 0.15)];
const CONCERT_BD_MODES: [PercMode; 8] = membrane(42.0, 1.52, 3.0, 1.2);
const CONCERT_BD: PercSpec = PercSpec {
  modes: &CONCERT_BD_MODES,
  glide: 0.04,
  glide_tau: 0.05,
  hardness: 500.0,
  noise: &CONCERT_BD_NOISE,
  ..PercSpec::EMPTY
};
const CONCERT_BD_2_MODES: [PercMode; 8] = membrane(36.0, 1.5, 3.5, 1.2);
const CONCERT_BD_2: PercSpec = PercSpec {
  modes: &CONCERT_BD_2_MODES,
  ..CONCERT_BD
};
// Tighter heads, tuned higher, and more wires.
const CONCERT_SD_MODES: [PercMode; 10] = retune(retime(SNARE_MODES, 0.8), 1.2);
const CONCERT_SD_NOISE: [PercNoise; 2] = [
  PercNoise {
    delay: 0.0015,
    attack: 0.002,
    ..nz(3_000.0, 13_000.0, 3.0, 0.6)
  },
  PercNoise {
    vel: 0.6,
    ..nz(1_500.0, 14_000.0, -12.0, 0.008)
  },
];
const CONCERT_SD: PercSpec = PercSpec {
  modes: &CONCERT_SD_MODES,
  hardness: 3_000.0,
  noise: &CONCERT_SD_NOISE,
  ..SNARE
};
/// Timpani modes: the air-loaded membrane (as `patches::TIMPANI`), tuned so
/// the (1,1) mode — the heard pitch — lands on `key`; the (0,1) mode is a
/// short thump below it.
const fn timpani_modes(key: u8) -> [PercMode; 7] {
  tuned(
    key_hz(key),
    [
      (0.86, -6.0, 0.25),
      (1.0, 0.0, 3.2),
      (1.50, -5.2, 2.6),
      (1.98, -9.1, 2.1),
      (2.44, -14.0, 1.6),
      (2.94, -20.0, 1.3),
      (3.42, -26.0, 1.0),
    ],
  )
}
const TIMPANI_MODES: [[PercMode; 7]; 13] = {
  let mut out = [[m(0.0, 0.0, 0.0); 7]; 13];
  let mut k = 0;
  while k < 13 {
    out[k] = timpani_modes(41 + k as u8);
    k += 1;
  }
  out
};
const TIMPANI_NOISE: [PercNoise; 1] = [nz(200.0, 2_500.0, -14.0, 0.03)];
const fn timpani(k: usize) -> PercSpec {
  PercSpec {
    modes: &TIMPANI_MODES[k],
    glide: 0.02,
    glide_tau: 0.05,
    hardness: 900.0,
    noise: &TIMPANI_NOISE,
    ..PercSpec::EMPTY
  }
}
const TIMPANI: [PercSpec; 13] = [
  timpani(0),
  timpani(1),
  timpani(2),
  timpani(3),
  timpani(4),
  timpani(5),
  timpani(6),
  timpani(7),
  timpani(8),
  timpani(9),
  timpani(10),
  timpani(11),
  timpani(12),
];
// A pair of hand cymbals clashed together: crash-like, with more noise
// from the plates rubbing and a long ring.
const HAND_CYMBAL: CymbalSpec = CymbalSpec {
  seed: 157,
  lo: 120.0,
  ring: 9.0,
  floor_db: -2.0,
  brightness: 6_000.0,
  stick: 0.4,
  stick_tau: 0.04,
  sizzle: 0.12,
  ..CRASH_1
};
// Suspended cymbal with a soft mallet: dark, no stick, a slow swell.
const CONCERT_CYMBAL_BANDS: [CymbalBand; 8] = [
  band(150.0, -24.0, 0.0, 0.05),
  band(300.0, -6.0, 0.0, 0.08),
  band(600.0, 0.0, 0.0, 0.1),
  band(1_200.0, -2.0, 0.6, 0.12),
  band(2_400.0, 2.0, 0.9, 0.15),
  band(4_800.0, -2.0, 0.9, 0.2),
  band(9_000.0, -12.0, 0.8, 0.2),
  band(13_000.0, -24.0, 0.0, 0.2),
];
const CONCERT_CYMBAL: CymbalSpec = CymbalSpec {
  seed: 159,
  lo: 110.0,
  bands: &CONCERT_CYMBAL_BANDS,
  ring: 9.0,
  brightness: 3_500.0,
  stick: 0.02,
  sizzle: 0.05,
  ..CRASH_1
};

fn orchestra_kit(note: u8) -> Option<DrumPatch> {
  Some(match note {
    // GS moves the hi-hats and ride below the kit.
    27 => drum_patch(42),
    28 => drum_patch(44),
    29 => drum_patch(46),
    30 => drum_patch(51),
    35 => perc(&CONCERT_BD_2, 0.458),
    36 => perc(&CONCERT_BD, 0.4),
    38 => perc(&CONCERT_SD, 0.902),
    40 => perc(&CONCERT_SD, 0.701),
    39 => drum_patch(85),
    41..=53 => {
      let k = (note - 41) as usize;
      // Laid out low (left) to high (right), as the timpanist sees them.
      const GAIN: [f32; 13] = [
        0.722, 0.719, 0.723, 0.721, 0.723, 0.724, 0.722, 0.722, 0.722, 0.724,
        0.725, 0.724, 0.723,
      ];
      pan(perc(&TIMPANI[k], GAIN[k]), -0.3 + 0.05 * k as f32)
    }
    57 => pan(cymbal(&HAND_CYMBAL, 0.182), 0.35),
    59 => pan(cymbal(&CONCERT_CYMBAL, 0.179), 0.45),
    _ => return None,
  })
}

// --- SFX -------------------------------------------------------------------------
// The GS SFX set (keys 39–84). 39–46 are the Standard kit's effects moved
// up; the rest are built from the same layers. Laughing, screaming, car
// pass and dog can't be made convincingly from them and stay silent.

// Guitar fret noise: a finger sliding on a wound string — regular ridge
// scrapes through the string's resonances, over a faint low ring.
const FRET_RES: [Resonator; 3] = [
  rz(1_200.0, 4.0, 0.0),
  rz(2_300.0, 4.0, -3.0),
  rz(4_000.0, 3.0, -9.0),
];
const FRET_MODES: [PercMode; 2] = [m(110.0, 0.0, 0.6), m(220.0, -6.0, 0.4)];
const FRET_NOISE: PercSpec = PercSpec {
  modes: &FRET_MODES,
  modes_db: -26.0,
  particles: Some(Particles {
    rate: 140.0,
    regular: 0.8,
    attack: 0.02,
    hold: 0.15,
    t60: 0.1,
    scatter: 0.4,
    grain: 0.006,
    resonators: &FRET_RES,
    db: 10.0,
    ..PARTICLES
  }),
  ..PercSpec::EMPTY
};
// Cutting noise: a muted strum, the pick crossing six damped strings.
const CUT_UP_NOISE: [PercNoise; 1] = [PercNoise {
  bursts: 6,
  spacing: 0.007,
  ..nz(900.0, 6_000.0, 0.0, 0.015)
}];
const CUT_DOWN_NOISE: [PercNoise; 1] = [PercNoise {
  bursts: 6,
  spacing: 0.008,
  ..nz(600.0, 4_500.0, 0.0, 0.018)
}];
const CUT_MODES: [PercMode; 3] = [
  m(98.0, 0.0, 0.06),
  m(147.0, -3.0, 0.05),
  m(196.0, -6.0, 0.05),
];
const CUT_UP: PercSpec = PercSpec {
  modes: &CUT_MODES,
  modes_db: -22.0,
  noise: &CUT_UP_NOISE,
  ..PercSpec::EMPTY
};
const CUT_DOWN: PercSpec = PercSpec {
  modes: &CUT_MODES,
  modes_db: -20.0,
  noise: &CUT_DOWN_NOISE,
  ..PercSpec::EMPTY
};
// Double-bass string slap: the string snapping back onto the fingerboard.
const BASS_SLAP_MODES: [PercMode; 4] = [
  m(41.2, 0.0, 0.3),
  m(82.4, -4.0, 0.25),
  m(123.6, -8.0, 0.2),
  m(1_900.0, -18.0, 0.03),
];
const BASS_SLAP_NOISE: [PercNoise; 1] = [PercNoise {
  vel: 0.5,
  ..nz(1_200.0, 8_000.0, 0.0, 0.012)
}];
const BASS_SLAP: PercSpec = PercSpec {
  modes: &BASS_SLAP_MODES,
  noise: &BASS_SLAP_NOISE,
  ..PercSpec::EMPTY
};
// Flute key click: a pad closing on a tone hole.
const KEY_CLICK_MODES: [PercMode; 3] = [
  m(900.0, -6.0, 0.03),
  m(1_800.0, 0.0, 0.02),
  m(3_100.0, -6.0, 0.015),
];
const KEY_CLICK_NOISE: [PercNoise; 1] = [nz(1_000.0, 6_000.0, 4.0, 0.006)];
const KEY_CLICK: PercSpec = PercSpec {
  modes: &KEY_CLICK_MODES,
  noise: &KEY_CLICK_NOISE,
  ..PercSpec::EMPTY
};
// Punch: a fist on a body — a dull low thud and a skin slap.
const PUNCH_MODES: [PercMode; 3] = [
  m(85.0, 0.0, 0.14),
  m(150.0, -4.0, 0.09),
  m(260.0, -10.0, 0.06),
];
const PUNCH_NOISE: [PercNoise; 2] = [
  nz(200.0, 3_000.0, 18.0, 0.05),
  PercNoise {
    vel: 0.6,
    ..nz(2_000.0, 9_000.0, 10.0, 0.008)
  },
];
const PUNCH: PercSpec = PercSpec {
  modes: &PUNCH_MODES,
  glide: 0.3,
  glide_tau: 0.02,
  noise: &PUNCH_NOISE,
  ..PercSpec::EMPTY
};
// Heart beat: "lub-dub", two low thumps 0.17 s apart.
const HEART_MODES: [PercMode; 4] = [
  md(45.0, 0.0, 0.15, 0.0),
  md(70.0, -6.0, 0.1, 0.0),
  md(52.0, -3.0, 0.12, 0.17),
  md(82.0, -8.0, 0.08, 0.17),
];
const HEART_BEAT: PercSpec = PercSpec {
  modes: &HEART_MODES,
  hardness: 300.0,
  ..PercSpec::EMPTY
};
// Footsteps: a heel thud and the scuff of the sole; the second is a hard
// heel on a hard floor.
const STEP_MODES: [PercMode; 2] = [m(120.0, 0.0, 0.06), m(260.0, -6.0, 0.05)];
const STEP_NOISE: [PercNoise; 2] = [
  PercNoise {
    attack: 0.004,
    ..nz(300.0, 3_000.0, 14.0, 0.04)
  },
  PercNoise {
    delay: 0.03,
    attack: 0.02,
    ..nz(1_500.0, 6_000.0, 4.0, 0.06)
  },
];
const FOOTSTEP: PercSpec = PercSpec {
  modes: &STEP_MODES,
  noise: &STEP_NOISE,
  ..PercSpec::EMPTY
};
const HEEL_MODES: [PercMode; 3] = [
  m(180.0, -6.0, 0.05),
  m(1_400.0, 0.0, 0.04),
  m(2_700.0, -6.0, 0.03),
];
const HEEL_NOISE: [PercNoise; 1] = [nz(1_000.0, 10_000.0, 10.0, 0.012)];
const FOOTSTEP_2: PercSpec = PercSpec {
  modes: &HEEL_MODES,
  noise: &HEEL_NOISE,
  ..PercSpec::EMPTY
};
// Applause: a crowd's claps at random, each a short burst through the
// cupped-palm resonance.
const APPLAUSE_RES: [Resonator; 3] = [
  rz(800.0, 1.5, -6.0),
  rz(1_300.0, 2.0, 0.0),
  rz(2_500.0, 2.0, -3.0),
];
const APPLAUSE: PercSpec = PercSpec {
  particles: Some(Particles {
    rate: 70.0,
    attack: 0.3,
    hold: 1.4,
    t60: 1.5,
    scatter: 0.8,
    grain: 0.01,
    resonators: &APPLAUSE_RES,
    db: 12.0,
    ..PARTICLES
  }),
  ..PercSpec::EMPTY
};
// Door creak: the hinge's stick–slip, a buzzy pulse train slowly rising in
// rate, through the door panel's resonance.
const DOOR_CREAK: PercSpec = PercSpec {
  tone: Some(PercTone {
    from: 85.0,
    to: 150.0,
    glide: 0.5,
    warble_hz: 14.0,
    warble: 0.1,
    rough: 0.9,
    drive: 8.0,
    formant: 1_500.0,
    formant_q: 3.0,
    attack: 0.1,
    hold: 0.6,
    t60: 0.3,
    ..TONE
  }),
  ..PercSpec::EMPTY
};
// Door slam: the panel's low modes, the frame's crack, the latch a moment
// later.
const DOOR_MODES: [PercMode; 5] = [
  m(70.0, 0.0, 0.25),
  m(140.0, -4.0, 0.2),
  m(230.0, -8.0, 0.15),
  m(410.0, -12.0, 0.1),
  md(2_500.0, -14.0, 0.05, 0.025),
];
const DOOR_NOISE: [PercNoise; 1] = [nz(100.0, 2_500.0, 20.0, 0.08)];
const DOOR: PercSpec = PercSpec {
  modes: &DOOR_MODES,
  noise: &DOOR_NOISE,
  ..PercSpec::EMPTY
};
// Wind chimes: five tubes (an A pentatonic) knocked in a loose order, each
// with its inharmonic overtone.
const CHIME_MODES: [PercMode; 24] = {
  const TUBES: [f32; 5] = [1_760.0, 1_975.5, 2_349.3, 2_637.0, 2_960.0];
  const ORDER: [usize; 12] = [0, 3, 1, 4, 2, 0, 4, 1, 3, 2, 4, 0];
  const DB: [f32; 12] = [
    0.0, -3.0, -6.0, -2.0, -8.0, -4.0, -5.0, -9.0, -7.0, -10.0, -12.0, -14.0,
  ];
  const GAP: [f32; 12] = [
    0.0, 0.09, 0.21, 0.27, 0.4, 0.47, 0.62, 0.7, 0.86, 1.0, 1.18, 1.4,
  ];
  let mut out = [m(0.0, 0.0, 0.0); 24];
  let mut k = 0;
  while k < 12 {
    let f = TUBES[ORDER[k]];
    out[2 * k] = md(f, DB[k], 2.5, GAP[k]);
    out[2 * k + 1] = md(f * 2.76, DB[k] - 8.0, 1.2, GAP[k]);
    k += 1;
  }
  out
};
const WIND_CHIMES: PercSpec = PercSpec {
  modes: &CHIME_MODES,
  ..PercSpec::EMPTY
};
// Car engine idling: regular firing pulses through the exhaust's low
// resonances.
const ENGINE_RES: [Resonator; 3] = [
  rz(120.0, 2.0, 0.0),
  rz(300.0, 2.0, -4.0),
  rz(700.0, 2.0, -10.0),
];
const CAR_ENGINE: PercSpec = PercSpec {
  particles: Some(Particles {
    rate: 35.0,
    regular: 0.85,
    attack: 0.3,
    hold: 1.5,
    t60: 0.8,
    scatter: 0.3,
    grain: 0.02,
    resonators: &ENGINE_RES,
    db: 18.0,
    ..PARTICLES
  }),
  ..PercSpec::EMPTY
};
// Car stop: tyres screeching, a rough falling squeal over road noise.
const SKID_NOISE: [PercNoise; 1] = [PercNoise {
  attack: 0.03,
  hold: 0.7,
  ..nz(800.0, 5_000.0, 6.0, 0.3)
}];
const CAR_STOP: PercSpec = PercSpec {
  noise: &SKID_NOISE,
  tone: Some(PercTone {
    from: 1_800.0,
    to: 1_250.0,
    glide: 0.6,
    warble_hz: 30.0,
    warble: 0.04,
    rough: 0.7,
    drive: 1.0,
    formant: 1_600.0,
    formant_q: 1.5,
    attack: 0.03,
    hold: 0.8,
    t60: 0.3,
    ..TONE
  }),
  ..PercSpec::EMPTY
};
// Car crash: impact, crumpling metal and falling glass.
const CRASH_METAL: [PercMode; 6] = [
  m(95.0, 0.0, 0.3),
  m(410.0, -6.0, 0.6),
  m(737.0, -8.0, 0.7),
  m(1_190.0, -10.0, 0.8),
  m(1_830.0, -12.0, 0.6),
  m(2_710.0, -14.0, 0.5),
];
const CRASH_NOISE: [PercNoise; 2] = [
  nz(150.0, 8_000.0, 22.0, 0.5),
  PercNoise {
    delay: 0.04,
    bursts: 4,
    spacing: 0.08,
    ..nz(300.0, 3_000.0, 16.0, 0.12)
  },
];
const GLASS_RES: [Resonator; 4] = [
  rz(4_200.0, 30.0, 0.0),
  rz(5_600.0, 30.0, -2.0),
  rz(7_300.0, 30.0, -3.0),
  rz(9_100.0, 30.0, -5.0),
];
const CAR_CRASH: PercSpec = PercSpec {
  modes: &CRASH_METAL,
  noise: &CRASH_NOISE,
  particles: Some(Particles {
    rate: 250.0,
    delay: 0.05,
    attack: 0.05,
    hold: 0.2,
    t60: 0.8,
    scatter: 0.8,
    resonators: &GLASS_RES,
    db: 34.0,
    ..PARTICLES
  }),
  ..PercSpec::EMPTY
};
// Siren: a slow wail around 750 Hz.
const SIREN: PercSpec = PercSpec {
  tone: Some(PercTone {
    from: 750.0,
    to: 750.0,
    warble_hz: 0.35,
    warble: 0.3,
    drive: 0.6,
    attack: 0.2,
    hold: 2.5,
    t60: 0.8,
    ..TONE
  }),
  ..PercSpec::EMPTY
};
// Train: the chuff of a steam engine, with steam hiss.
const TRAIN_NOISE: [PercNoise; 2] = [
  PercNoise {
    bursts: 14,
    spacing: 0.17,
    attack: 0.01,
    ..nz(150.0, 1_800.0, 10.0, 0.12)
  },
  PercNoise {
    attack: 0.1,
    hold: 2.0,
    ..nz(2_000.0, 8_000.0, -8.0, 0.5)
  },
];
const TRAIN: PercSpec = PercSpec {
  noise: &TRAIN_NOISE,
  ..PercSpec::EMPTY
};
// Jet plane: a swelling roar and a turbine whine sinking as it passes.
const JET_NOISE: [PercNoise; 1] = [PercNoise {
  attack: 1.0,
  hold: 1.2,
  ..nz(200.0, 4_000.0, 0.0, 1.5)
}];
const JETPLANE: PercSpec = PercSpec {
  noise: &JET_NOISE,
  tone: Some(PercTone {
    from: 3_500.0,
    to: 2_400.0,
    glide: 1.5,
    attack: 0.8,
    hold: 1.4,
    t60: 1.5,
    db: -26.0,
    ..TONE
  }),
  ..PercSpec::EMPTY
};
// Helicopter: regular blade slaps through low resonances.
const ROTOR_RES: [Resonator; 3] = [
  rz(150.0, 1.5, 0.0),
  rz(400.0, 1.5, -6.0),
  rz(1_200.0, 1.5, -14.0),
];
const HELICOPTER: PercSpec = PercSpec {
  particles: Some(Particles {
    rate: 13.0,
    regular: 1.0,
    attack: 0.3,
    hold: 2.2,
    t60: 0.8,
    scatter: 0.1,
    grain: 0.04,
    resonators: &ROTOR_RES,
    db: 18.0,
    ..PARTICLES
  }),
  ..PercSpec::EMPTY
};
// Starship: a rising, throbbing drone.
const STARSHIP: PercSpec = PercSpec {
  tone: Some(PercTone {
    from: 200.0,
    to: 1_200.0,
    glide: 1.5,
    warble_hz: 6.0,
    warble: 0.05,
    drive: 1.5,
    attack: 0.3,
    hold: 1.5,
    t60: 1.0,
    ..TONE
  }),
  ..PercSpec::EMPTY
};
// Gun shot: muzzle crack, blast, a falling boom and the echo tail.
const GUN_MODES: [PercMode; 2] = [m(60.0, 0.0, 0.3), m(95.0, -4.0, 0.2)];
const GUN_NOISE: [PercNoise; 3] = [
  nz(1_000.0, 12_000.0, 26.0, 0.02),
  nz(100.0, 3_000.0, 22.0, 0.12),
  PercNoise {
    delay: 0.01,
    attack: 0.02,
    ..nz(200.0, 2_000.0, 8.0, 0.8)
  },
];
const GUN_SHOT: PercSpec = PercSpec {
  modes: &GUN_MODES,
  glide: 0.5,
  glide_tau: 0.03,
  noise: &GUN_NOISE,
  ..PercSpec::EMPTY
};
// Machine gun: a regular burst of shots.
const MG_RES: [Resonator; 3] = [
  rz(250.0, 1.2, 0.0),
  rz(1_200.0, 1.0, -3.0),
  rz(4_000.0, 1.0, -6.0),
];
// The first shot's crack (also keeps the voice alive until the particle
// envelope starts).
const MG_CRACK: [PercNoise; 1] = [nz(800.0, 8_000.0, 10.0, 0.03)];
const MACHINE_GUN: PercSpec = PercSpec {
  noise: &MG_CRACK,
  particles: Some(Particles {
    rate: 12.0,
    regular: 1.0,
    hold: 0.8,
    t60: 0.05,
    scatter: 0.2,
    grain: 0.02,
    click: 0.3,
    resonators: &MG_RES,
    db: 16.0,
    ..PARTICLES
  }),
  ..PercSpec::EMPTY
};
// Laser gun: a fast, driven downward zap.
const LASERGUN: PercSpec = PercSpec {
  tone: Some(PercTone {
    from: 3_000.0,
    to: 400.0,
    glide: 0.05,
    drive: 2.0,
    hold: 0.1,
    t60: 0.15,
    ..TONE
  }),
  ..PercSpec::EMPTY
};
// Explosion: a gliding boom, a broadband blast and a long rumble.
const BOOM_MODES: [PercMode; 2] = [m(40.0, 0.0, 1.0), m(65.0, -4.0, 0.8)];
const EXPLOSION_NOISE: [PercNoise; 3] = [
  PercNoise {
    attack: 0.02,
    hold: 0.2,
    ..nz(40.0, 1_500.0, 20.0, 2.0)
  },
  nz(1_000.0, 8_000.0, 14.0, 0.1),
  PercNoise {
    delay: 0.1,
    attack: 0.3,
    ..nz(30.0, 300.0, 20.0, 3.0)
  },
];
const EXPLOSION: PercSpec = PercSpec {
  modes: &BOOM_MODES,
  glide: 0.8,
  glide_tau: 0.15,
  noise: &EXPLOSION_NOISE,
  ..PercSpec::EMPTY
};
// Horse gallop: four strides of three hoof clops.
const GALLOP_MODES: [PercMode; 36] = {
  const AT: [f32; 3] = [0.0, 0.07, 0.14];
  const DB: [f32; 3] = [-4.0, -2.0, 0.0];
  let mut out = [m(0.0, 0.0, 0.0); 36];
  let mut k = 0;
  while k < 12 {
    let t = 0.36 * (k / 3) as f32 + AT[k % 3];
    out[3 * k] = md(480.0, DB[k % 3], 0.05, t);
    out[3 * k + 1] = md(1_050.0, DB[k % 3] - 8.0, 0.03, t);
    out[3 * k + 2] = md(240.0, DB[k % 3] - 4.0, 0.06, t);
    k += 1;
  }
  out
};
const HORSE_GALLOP: PercSpec = PercSpec {
  modes: &GALLOP_MODES,
  ..PercSpec::EMPTY
};
// Birds: a trilled, falling chirp.
const BIRD: PercSpec = PercSpec {
  tone: Some(PercTone {
    from: 5_500.0,
    to: 3_000.0,
    glide: 0.03,
    warble_hz: 28.0,
    warble: 0.08,
    rough: 0.2,
    attack: 0.005,
    hold: 0.06,
    t60: 0.1,
    ..TONE
  }),
  ..PercSpec::EMPTY
};
// Rain: random drops, each a short grain through broad resonances.
const RAIN_RES: [Resonator; 3] = [
  rz(1_200.0, 1.2, -8.0),
  rz(3_000.0, 1.5, 0.0),
  rz(7_000.0, 1.5, -2.0),
];
const RAIN: PercSpec = PercSpec {
  particles: Some(Particles {
    rate: 500.0,
    attack: 0.4,
    hold: 2.0,
    t60: 1.0,
    scatter: 0.9,
    grain: 0.004,
    resonators: &RAIN_RES,
    db: 8.0,
    ..PARTICLES
  }),
  ..PercSpec::EMPTY
};
// Thunder: a crack and a long, rolling rumble.
const THUNDER_NOISE: [PercNoise; 2] = [
  PercNoise {
    attack: 0.01,
    ..nz(500.0, 6_000.0, 6.0, 0.3)
  },
  PercNoise {
    delay: 0.05,
    attack: 0.4,
    hold: 0.3,
    bursts: 3,
    spacing: 0.45,
    ..nz(30.0, 400.0, 16.0, 3.0)
  },
];
const THUNDER: PercSpec = PercSpec {
  noise: &THUNDER_NOISE,
  ..PercSpec::EMPTY
};
// Wind: a swelling, falling whoosh.
const WIND_NOISE: [PercNoise; 2] = [
  PercNoise {
    attack: 0.8,
    hold: 1.0,
    ..nz(250.0, 1_500.0, 0.0, 1.5)
  },
  PercNoise {
    delay: 0.2,
    attack: 1.0,
    hold: 0.6,
    ..nz(1_200.0, 4_000.0, -12.0, 1.0)
  },
];
const WIND: PercSpec = PercSpec {
  noise: &WIND_NOISE,
  ..PercSpec::EMPTY
};
// Seashore: a wave rolling in and drawing back.
const SEA_NOISE: [PercNoise; 2] = [
  PercNoise {
    attack: 1.2,
    hold: 0.6,
    ..nz(100.0, 6_000.0, 0.0, 1.8)
  },
  PercNoise {
    attack: 1.0,
    hold: 0.8,
    ..nz(60.0, 400.0, -6.0, 2.0)
  },
];
const SEASHORE: PercSpec = PercSpec {
  noise: &SEA_NOISE,
  ..PercSpec::EMPTY
};
// Stream: babbling water, small bubbles each ringing one pitch.
const STREAM_RES: [Resonator; 5] = [
  rz(600.0, 25.0, 0.0),
  rz(900.0, 25.0, 0.0),
  rz(1_300.0, 25.0, 0.0),
  rz(1_800.0, 25.0, -2.0),
  rz(2_600.0, 25.0, -4.0),
];
const STREAM: PercSpec = PercSpec {
  particles: Some(Particles {
    rate: 250.0,
    attack: 0.3,
    hold: 2.0,
    t60: 1.0,
    scatter: 0.8,
    groups: 5,
    resonators: &STREAM_RES,
    db: 36.0,
    ..PARTICLES
  }),
  ..PercSpec::EMPTY
};
// Bubble: a single bubble's rising "bloop".
const BUBBLE: PercSpec = PercSpec {
  tone: Some(PercTone {
    from: 350.0,
    to: 1_100.0,
    glide: 0.03,
    attack: 0.002,
    hold: 0.01,
    t60: 0.06,
    ..TONE
  }),
  ..PercSpec::EMPTY
};

fn sfx_kit(note: u8) -> Option<DrumPatch> {
  Some(match note {
    39..=46 => drum_patch(note - 12),
    47 => perc(&FRET_NOISE, 2.31),
    48 => perc(&CUT_UP, 2.97),
    49 => perc(&CUT_DOWN, 3.06),
    50 => perc(&BASS_SLAP, 0.651),
    51 => perc(&KEY_CLICK, 2.7),
    54 => perc(&PUNCH, 0.577),
    55 => perc(&HEART_BEAT, 0.803),
    56 => perc(&FOOTSTEP, 0.835),
    57 => perc(&FOOTSTEP_2, 1.31),
    58 => perc(&APPLAUSE, 0.988),
    59 => perc(&DOOR_CREAK, 2.1),
    60 => perc(&DOOR, 0.4),
    61 => drum_patch(29),
    62 => perc(&WIND_CHIMES, 0.278),
    63 => perc(&CAR_ENGINE, 1.46),
    64 => perc(&CAR_STOP, 0.196),
    66 => perc(&CAR_CRASH, 0.088),
    67 => perc(&SIREN, 0.252),
    68 => perc(&TRAIN, 0.919),
    69 => perc(&JETPLANE, 0.736),
    70 => perc(&HELICOPTER, 1.3),
    71 => perc(&STARSHIP, 0.22),
    72 => perc(&GUN_SHOT, 0.176),
    73 => perc(&MACHINE_GUN, 0.514),
    74 => perc(&LASERGUN, 0.285),
    75 => perc(&EXPLOSION, 0.114),
    77 => perc(&HORSE_GALLOP, 1.08),
    78 => perc(&BIRD, 0.45),
    79 => perc(&RAIN, 0.64),
    80 => perc(&THUNDER, 0.348),
    81 => perc(&WIND, 1.3),
    82 => perc(&SEASHORE, 0.6),
    83 => perc(&STREAM, 0.917),
    84 => perc(&BUBBLE, 0.963),
    // 52 laughing, 53 screaming, 65 car pass, 76 dog; nothing outside
    // 39–84.
    _ => return None,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn hi_hats_choke_each_other() {
    for key in [42, 44, 46] {
      assert_eq!(drum_patch(key).group, 1, "key {key}");
    }
  }

  mod perc {
    use super::*;
    use crate::synth::perc::Perc;

    const SR: f32 = 44_100.0;

    /// Render a percussion key as the voice does: level tracking (and the
    /// idle check) once per 512-sample block, *before* the block.
    /// `choke_at` releases the voice (mute group / note-off on a choked
    /// instrument) at that time. Stops early once the voice goes idle.
    fn render(key: u8, secs: f32, choke_at: Option<f32>) -> (Vec<f32>, bool) {
      let DrumSound::Perc(spec) = drum_patch(key).sound else {
        panic!("key {key} is not a percussion model");
      };
      let mut p = Perc::new(spec, 0.6, 12_345, SR);
      let mut out = Vec::new();
      while out.len() < (secs * SR) as usize {
        if choke_at.is_some_and(|t| out.len() as f32 >= t * SR) {
          p.damp();
        }
        p.update_level();
        if p.is_silent() {
          return (out, true);
        }
        out.extend((0..512).map(|_| p.tick()));
      }
      (out, false)
    }

    fn rms_db(x: &[f32], a: f32, b: f32) -> f32 {
      let (a, b) = ((a * SR) as usize, ((b * SR) as usize).min(x.len()));
      if a >= b {
        return -200.0;
      }
      let p = x[a..b].iter().map(|v| v * v).sum::<f32>() / (b - a) as f32;
      10.0 * p.max(1e-20).log10()
    }

    fn perc_keys() -> impl Iterator<Item = u8> {
      (27..=87).filter(|&k| matches!(drum_patch(k).sound, DrumSound::Perc(_)))
    }

    #[test]
    fn every_drum_sounds_and_dies_away() {
      for key in perc_keys() {
        let (x, idle) = render(key, 8.0, None);
        assert!(x.iter().all(|v| v.is_finite()), "key {key}: not finite");
        let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak > 1e-3, "key {key}: silent (peak {peak})");
        assert!(idle, "key {key}: still sounding after 8 s");
      }
    }

    #[test]
    fn slow_onsets_are_not_retired_at_note_on() {
      // Shakers swell for tens of ms; idle detection at the first block once
      // dropped them before they made a sound.
      for key in [54, 69, 70, 82, 83] {
        let (x, _) = render(key, 0.3, None);
        let late = rms_db(&x, 0.03, 0.1);
        assert!(late > -60.0, "key {key}: {late:.0} dB at 30–100 ms");
      }
    }

    #[test]
    fn choking_stops_the_sound() {
      // Mute groups (whistle, guiro, cuica, triangle, surdo) and note-off on
      // a ringing instrument must cut it within a fraction of a second.
      for key in [71, 72, 74, 79, 81, 87] {
        let (x, idle) = render(key, 2.0, Some(0.05));
        let before = rms_db(&x, 0.0, 0.05);
        let after = rms_db(&x, 0.3, 0.4);
        assert!(idle, "key {key}: never went idle after the choke");
        assert!(
          after < before - 40.0,
          "key {key}: {before:.0} dB → {after:.0} dB"
        );
      }
    }

    #[test]
    fn open_strokes_ring_longer_than_muted() {
      for (open, muted) in [(63, 62), (81, 80), (87, 86)] {
        let (o, _) = render(open, 1.0, None);
        let (m, _) = render(muted, 1.0, None);
        let fall = |x: &[f32]| rms_db(x, 0.0, 0.03) - rms_db(x, 0.15, 0.25);
        assert!(
          fall(&o) + 10.0 < fall(&m),
          "open {open} falls {:.0} dB, muted {muted} {:.0} dB",
          fall(&o),
          fall(&m)
        );
      }
    }
  }

  mod cymbals {
    use super::*;
    use crate::synth::cymbal::Cymbal;
    use crate::synth::waveguide::Biquad;

    const SR: f32 = 44_100.0;
    const CYMBAL_KEYS: [u8; 7] = [49, 51, 52, 53, 55, 57, 59];

    fn render(key: u8, velocity: f32, secs: f32) -> Vec<f32> {
      let DrumSound::Cymbal(spec) = drum_patch(key).sound else {
        panic!("key {key} is not a cymbal");
      };
      let mut c = Cymbal::new(spec, SR);
      c.strike(velocity, 0);
      let mut out = Vec::new();
      while out.len() < (secs * SR) as usize {
        c.cull();
        out.extend((0..512).map(|_| c.tick()));
      }
      out
    }

    fn db(x: f32) -> f32 {
      10.0 * x.max(1e-20).log10()
    }

    /// Mean power of `x[a..b]` (seconds) in a ~half-octave band at `hz`.
    fn band_power(x: &[f32], hz: f32, a: f32, b: f32) -> f32 {
      let (mut b1, mut b2) =
        (Biquad::bandpass(hz, 3.0, SR), Biquad::bandpass(hz, 3.0, SR));
      let y: Vec<f32> = x.iter().map(|&v| b2.tick(b1.tick(v))).collect();
      let seg = &y[(a * SR) as usize..(b * SR) as usize];
      seg.iter().map(|v| v * v).sum::<f32>() / seg.len() as f32
    }

    #[test]
    fn cymbals_are_partials_neither_noise_nor_glass() {
      // Over 2–3 kHz at 4 Hz resolution, the top 10% of bins sit above the
      // median by ~5 dB for white noise, 9–12 dB for recorded crashes, 15–17
      // dB for recorded rides, and ~30 dB for a sparse set of perfectly
      // clean partials (which sounds glassy).
      for key in CYMBAL_KEYS {
        let x = render(key, 0.5, 0.6);
        let seg = &x[(0.3 * SR) as usize..(0.55 * SR) as usize];
        let n = seg.len();
        let mut bins: Vec<f32> = (0..250)
          .map(|k| {
            let w = std::f32::consts::TAU * (2_000.0 + 4.0 * k as f32) / SR;
            let (mut re, mut im) = (0.0f32, 0.0f32);
            for (i, v) in seg.iter().enumerate() {
              let hann =
                0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos();
              re += v * hann * (w * i as f32).cos();
              im += v * hann * (w * i as f32).sin();
            }
            re * re + im * im
          })
          .collect();
        bins.sort_by(f32::total_cmp);
        let spread = db(bins[225]) - db(bins[125]);
        // The ride bell is meant to clang: a few partials dominate.
        let max = if key == 53 { 30.0 } else { 22.0 };
        assert!(
          (8.0..max).contains(&spread),
          "key {key}: p90/median {spread:.1} dB"
        );
      }
    }

    #[test]
    fn hitting_a_ringing_cymbal_restrikes_it() {
      // A cymbal is one object: a second hit excites the modes already
      // ringing instead of stacking up a second voice.
      let mut s = crate::synth::Synth::new(SR);
      let mut buf = vec![0.0f32; 1024];
      for _ in 0..4 {
        s.note_on(9, 51, 100);
        s.render(&mut buf);
      }
      assert_eq!(s.voices.len(), 1);
      assert!(buf.iter().any(|v| v.abs() > 1e-3));
    }

    #[test]
    fn crash_swells_and_ride_pings() {
      // Crash: the plate pumps energy up into 3–6 kHz after the strike.
      // Ride: the stick ping is the loudest moment there.
      for key in [49, 57] {
        let x = render(key, 0.6, 0.15);
        let (early, later) = (
          band_power(&x, 4_500.0, 0.0, 0.015),
          band_power(&x, 4_500.0, 0.06, 0.1),
        );
        assert!(
          db(later) - db(early) > 3.0,
          "key {key}: 4.5 kHz grows only {:.1} dB",
          db(later) - db(early)
        );
      }
      let x = render(51, 0.6, 0.15);
      let (early, later) = (
        band_power(&x, 4_500.0, 0.0, 0.015),
        band_power(&x, 4_500.0, 0.06, 0.1),
      );
      assert!(early > later, "ride swells instead of pinging");
    }

    #[test]
    fn cymbal_highs_die_first() {
      // The tail settles around 1–3 kHz: between 0.2 s and 1.5 s, 9 kHz
      // loses 10.5–25 dB more than 2 kHz in recorded crashes, 21–37 dB in
      // recorded rides.
      for (key, min) in [(49, 10.0), (57, 10.0), (51, 18.0), (59, 18.0)] {
        let x = render(key, 0.5, 1.6);
        let tilt = |a: f32, b: f32| {
          db(band_power(&x, 9_000.0, a, b)) - db(band_power(&x, 2_000.0, a, b))
        };
        let drop = tilt(0.2, 0.3) - tilt(1.4, 1.5);
        assert!(drop > min, "key {key}: highs fall only {drop:.1} dB faster");
      }
    }

    #[test]
    fn harder_hits_are_brighter() {
      let tilt = |v: f32| {
        let x = render(49, v, 0.5);
        db(band_power(&x, 9_000.0, 0.05, 0.4))
          - db(band_power(&x, 1_500.0, 0.05, 0.4))
      };
      let (soft, hard) = (tilt(0.1), tilt(1.0));
      assert!(
        hard - soft > 4.0,
        "ff only {:.1} dB brighter than pp",
        hard - soft
      );
    }
  }

  mod kits {
    use super::*;
    use crate::synth::cymbal::Cymbal;
    use crate::synth::perc::Perc;

    const SR: f32 = 44_100.0;
    const VELOCITY: f32 = 0.6;

    /// Render a patch as the voice does (output × patch gain, × velocity
    /// for percussion), stopping once the model goes idle. Returns the
    /// samples and whether it went idle.
    fn render(p: &DrumPatch, secs: f32) -> (Vec<f32>, bool) {
      let n = (secs * SR) as usize;
      let mut out = Vec::with_capacity(n);
      match p.sound {
        DrumSound::Perc(spec) => {
          let mut m = Perc::new(spec, VELOCITY, 12_345, SR);
          while out.len() < n {
            m.update_level();
            if m.is_silent() {
              return (out, true);
            }
            out.extend((0..512).map(|_| m.tick() * p.gain * VELOCITY));
          }
        }
        DrumSound::Cymbal(spec) => {
          let mut c = Cymbal::new(spec, SR);
          c.strike(VELOCITY, 0);
          while out.len() < n {
            c.cull();
            if c.is_silent() {
              return (out, true);
            }
            out.extend((0..512).map(|_| c.tick() * p.gain));
          }
        }
      }
      (out, false)
    }

    /// Loudest 200 ms RMS, dB.
    fn loudness(p: &DrumPatch) -> f32 {
      let (x, _) = render(p, 4.0);
      let w = (0.2 * SR) as usize;
      let step = (0.01 * SR) as usize;
      let mut best = 0.0f32;
      let mut a = 0;
      loop {
        let b = (a + w).min(x.len());
        let p = x[a..b].iter().map(|v| v * v).sum::<f32>() / w as f32;
        best = best.max(p);
        if b == x.len() {
          break;
        }
        a += step;
      }
      10.0 * best.max(1e-20).log10()
    }

    /// Keys a kit plays with a sound of its own (not Standard's).
    fn own_keys(kit: u8) -> Vec<u8> {
      (0..=127)
        .filter(|&n| {
          let own = match kit {
            8 => room_kit(n),
            16 => power_kit(n),
            24 => electronic_kit(n),
            25 => tr808_kit(n),
            32 => jazz_drums(n),
            40 => brush_kit(n),
            48 => orchestra_kit(n),
            56 => sfx_kit(n),
            _ => None,
          };
          own.is_some()
        })
        .collect()
    }

    /// The Standard key a kit sound is level-matched to, or `None` for
    /// sounds borrowed unchanged from Standard. SFX sounds sit about 4 dB
    /// under the Standard snare.
    fn reference(kit: u8, key: u8) -> Option<u8> {
      match (kit, key) {
        (48, 27..=30 | 39) | (56, 39..=46 | 61) => None,
        (48, 41..=53) => Some(43),
        (56, _) => Some(38),
        _ => Some(key),
      }
    }

    #[test]
    fn programs_select_kits() {
      assert_eq!(kit_number(0), 0);
      assert_eq!(kit_number(7), 0);
      assert_eq!(kit_number(8), 8);
      assert_eq!(kit_number(25), 25);
      for p in 26..=31 {
        assert_eq!(kit_number(p), 25);
      }
      assert_eq!(kit_number(55), 48);
      assert_eq!(kit_number(56), 56);
      for p in 57..=127 {
        assert_eq!(kit_number(p), 0);
      }
    }

    #[test]
    fn standard_kit_is_drum_patch() {
      for note in 0..=127 {
        let (a, b) = (kit_patch(0, note).unwrap(), drum_patch(note));
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "key {note}");
      }
    }

    #[test]
    fn kits_fall_through_to_standard() {
      // Room has its own kick, snare and toms, but Standard's cymbals and
      // Latin percussion.
      for (kit, key) in [(8, 49), (8, 60), (25, 51), (40, 42), (48, 81)] {
        let (a, b) = (kit_patch(kit, key).unwrap(), drum_patch(key));
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "kit {kit} key {key}");
      }
      // SFX has nothing outside its own keys.
      assert!(kit_patch(56, 36).is_none());
      assert!(kit_patch(56, 52).is_none());
    }

    #[test]
    fn every_kit_sound_sounds_and_dies_away() {
      for &(kit, name) in &KITS {
        for key in 0..=127 {
          let Some(p) = kit_patch(kit, key) else {
            continue;
          };
          // Cymbals ring long; their decay is covered by `cymbals`.
          let secs = if matches!(p.sound, DrumSound::Cymbal(_)) {
            1.0
          } else {
            8.0
          };
          let (x, idle) = render(&p, secs);
          assert!(x.iter().all(|v| v.is_finite()), "{name} {key}: not finite");
          let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
          assert!(peak > 1e-3, "{name} {key}: silent (peak {peak})");
          assert!(peak < 4.0, "{name} {key}: peak {peak}");
          if matches!(p.sound, DrumSound::Perc(_)) {
            assert!(idle, "{name} {key}: still sounding after 8 s");
          }
        }
      }
    }

    #[test]
    fn kits_differ_from_standard_on_their_signature_keys() {
      let signature = [
        (8, [36, 38, 45]),
        (16, [36, 38, 41]),
        (24, [36, 38, 48]),
        (25, [36, 38, 42]),
        (32, [36, 45, 50]),
        (40, [38, 39, 40]),
        (48, [36, 38, 47]),
        (56, [55, 60, 72]),
      ];
      // Per 20 ms frame: level (dB re the loudest frame, floored at −60)
      // and zero-crossing rate (a brightness proxy), over 0.5 s.
      let print = |p: &DrumPatch| {
        let (x, _) = render(p, 0.5);
        let n = (0.02 * SR) as usize;
        let frames: Vec<(f32, f32)> = (0..25)
          .map(|k| {
            let seg = x.get(k * n..((k + 1) * n).min(x.len())).unwrap_or(&[]);
            let p = seg.iter().map(|v| v * v).sum::<f32>() / n as f32;
            let zc = seg.windows(2).filter(|w| w[0] * w[1] < 0.0).count();
            (10.0 * p.max(1e-20).log10(), zc as f32 + 1.0)
          })
          .collect();
        let top = frames.iter().map(|f| f.0).fold(-200.0, f32::max);
        frames
          .into_iter()
          .map(|(db, zc)| ((db - top).max(-60.0), zc))
          .collect::<Vec<_>>()
      };
      for (kit, keys) in signature {
        for key in keys {
          let a = print(&kit_patch(kit, key).unwrap());
          let b = print(&drum_patch(key));
          // Mean level-envelope difference (dB) plus brightness difference
          // (6 dB per octave of zero-crossing rate), in frames that sound.
          let (mut sum, mut count) = (0.0, 0);
          for (x, y) in a.iter().zip(&b) {
            if x.0 > -60.0 || y.0 > -60.0 {
              let bright = if x.0 > -40.0 && y.0 > -40.0 {
                6.0 * (x.1 / y.1).log2().abs()
              } else {
                0.0
              };
              sum += (x.0 - y.0).abs() + bright;
              count += 1;
            }
          }
          let d = sum / count.max(1) as f32;
          assert!(d > 3.0, "kit {kit} key {key} sounds like Standard ({d:.1})");
        }
      }
    }

    #[test]
    fn kits_are_level_matched() {
      let mut bad = Vec::new();
      for &(kit, name) in &KITS[1..] {
        for key in own_keys(kit) {
          let Some(r) = reference(kit, key) else {
            continue;
          };
          let p = kit_patch(kit, key).unwrap();
          let target =
            loudness(&drum_patch(r)) - if kit == 56 { 4.0 } else { 0.0 };
          let got = loudness(&p);
          let tol = if kit == 56 { 4.0 } else { 1.5 };
          if (got - target).abs() > tol {
            bad.push(format!(
              "{name} {key}: {got:.1} dB vs {target:.1} (gain ×{:.3})",
              p.gain * 10f32.powf((target - got) / 20.0)
            ));
          }
        }
      }
      assert!(bad.is_empty(), "not level-matched:\n{}", bad.join("\n"));
    }
  }

  mod tuning {
    use crate::synth::cymbal::Cymbal;
    use crate::synth::perc::Perc;

    use super::*;

    const SR: f32 = 44_100.0;

    /// Spectral centroid (Hz) of `x` over 0..`hi` Hz by a coarse DFT.
    fn centroid(x: &[f32], hi: f32) -> f32 {
      let n = x.len();
      let (mut num, mut den) = (0.0f32, 0.0f32);
      let mut f = 20.0;
      while f < hi {
        let w = std::f32::consts::TAU * f / SR;
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for (i, v) in x.iter().enumerate() {
          let hann =
            0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos();
          re += v * hann * (w * i as f32).cos();
          im += v * hann * (w * i as f32).sin();
        }
        let p = re * re + im * im;
        num += f * p;
        den += p;
        f *= 1.02;
      }
      num / den
    }

    #[test]
    fn perc_ratio_one_is_new() {
      for key in [36, 38, 45, 54, 71, 79] {
        let DrumSound::Perc(spec) = drum_patch(key).sound else {
          unreachable!()
        };
        let mut a = Perc::new(spec, 0.5, 99, SR);
        let mut b = Perc::new_tuned(spec, 0.5, 99, SR, 1.0);
        for _ in 0..20_000 {
          assert_eq!(a.tick().to_bits(), b.tick().to_bits(), "key {key}");
        }
      }
    }

    #[test]
    fn cymbal_ratio_one_is_new() {
      let DrumSound::Cymbal(spec) = drum_patch(49).sound else {
        unreachable!()
      };
      let mut a = Cymbal::new(spec, SR);
      let mut b = Cymbal::new_tuned(spec, SR, 1.0);
      a.strike(0.5, 7);
      b.strike(0.5, 7);
      for _ in 0..20_000 {
        assert_eq!(a.tick().to_bits(), b.tick().to_bits());
      }
    }

    #[test]
    fn tuning_a_tom_up_an_octave_doubles_its_pitch() {
      let DrumSound::Perc(spec) = drum_patch(45).sound else {
        unreachable!()
      };
      let render = |ratio: f32| {
        let mut p = Perc::new_tuned(spec, 0.5, 1, SR, ratio);
        // Skip the stick click and the pitch glide.
        let x: Vec<f32> = (0..(0.25 * SR) as usize).map(|_| p.tick()).collect();
        centroid(&x[(0.05 * SR) as usize..], 2_000.0)
      };
      let (lo, hi) = (render(1.0), render(2.0));
      let r = hi / lo;
      assert!((1.8..2.2).contains(&r), "centroid {lo:.0} → {hi:.0} Hz");
    }

    #[test]
    fn tuning_a_cymbal_moves_its_spectrum() {
      let DrumSound::Cymbal(spec) = drum_patch(49).sound else {
        unreachable!()
      };
      let render = |ratio: f32| {
        let mut c = Cymbal::new_tuned(spec, SR, ratio);
        c.strike(0.5, 0);
        let x: Vec<f32> = (0..(0.15 * SR) as usize).map(|_| c.tick()).collect();
        centroid(&x[(0.05 * SR) as usize..], 16_000.0)
      };
      let (lo, hi) = (render(0.7), render(1.0));
      assert!(hi > lo * 1.2, "centroid {lo:.0} → {hi:.0} Hz");
    }
  }
}
