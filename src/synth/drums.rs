use crate::synth::cymbal::{CymbalBand, CymbalSpec};
use crate::synth::env::EnvSpec;
use crate::synth::filter::FilterMode;
use crate::synth::osc::Wave;

#[derive(Clone, Copy, Debug)]
pub struct DrumTone {
  pub wave: Wave,
  pub freq: f32,
  pub mix: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct DrumFilter {
  pub mode: FilterMode,
  pub cutoff: f32,
  pub res: f32,
}

/// Initial pitch multiplier; sweeps to 1.0 over `time` seconds.
#[derive(Clone, Copy, Debug)]
pub struct DrumSweep {
  pub from: f32,
  pub time: f32,
}

/// A simple percussion voice: a tonal layer (optional) + a noise layer (optional)
/// + a downward pitch sweep + amplitude envelope. Filter is always present.
#[derive(Clone, Copy, Debug)]
pub struct DrumPatch {
  pub tone: Option<DrumTone>,
  pub noise_mix: f32,
  pub filter: DrumFilter,
  pub env: EnvSpec,
  pub sweep: DrumSweep,
  pub gain: f32,
  /// Mute group: voices with the same non-zero group choke each other.
  pub group: u8,
  /// Modal cymbal; replaces the tone/noise voice when set.
  pub cymbal: Option<&'static CymbalSpec>,
}

const fn drum(
  tone: Option<DrumTone>,
  noise_mix: f32,
  filter: DrumFilter,
  env: EnvSpec,
  sweep: DrumSweep,
  gain: f32,
) -> DrumPatch {
  DrumPatch {
    tone,
    noise_mix,
    filter,
    env,
    sweep,
    gain,
    group: 0,
    cymbal: None,
  }
}

/// A modal cymbal. The tone/noise fields are an inert fallback.
const fn cymbal(spec: &'static CymbalSpec, gain: f32) -> DrumPatch {
  let mut p = drum(
    None,
    1.0,
    DrumFilter {
      mode: FilterMode::High,
      cutoff: 5_000.0,
      res: 0.7,
    },
    EnvSpec::ad(0.002, 1.5),
    DrumSweep {
      from: 1.0,
      time: 0.01,
    },
    gain,
  );
  p.cymbal = Some(spec);
  p
}

const fn group(mut p: DrumPatch, g: u8) -> DrumPatch {
  p.group = g;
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

pub fn drum_patch(note: u8) -> DrumPatch {
  use FilterMode::*;
  use Wave::*;
  match note {
    // 27 high q
    27 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 1_800.0,
        mix: 0.6,
      }),
      0.4,
      DrumFilter {
        mode: Band,
        cutoff: 4_000.0,
        res: 4.0,
      },
      EnvSpec::ad(0.001, 0.05),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.6,
    ),
    // 28 slap
    28 => drum(
      None,
      1.0,
      DrumFilter {
        mode: High,
        cutoff: 4_000.0,
        res: 1.0,
      },
      EnvSpec::ad(0.001, 0.04),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.6,
    ),
    // 29/30 scratch push/pull
    29 | 30 => drum(
      None,
      1.0,
      DrumFilter {
        mode: Band,
        cutoff: 2_500.0,
        res: 2.0,
      },
      EnvSpec::ad(0.005, 0.08),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 31 sticks
    31 => drum(
      Some(DrumTone {
        wave: Triangle,
        freq: 1_200.0,
        mix: 0.4,
      }),
      0.6,
      DrumFilter {
        mode: Band,
        cutoff: 4_500.0,
        res: 2.0,
      },
      EnvSpec::ad(0.001, 0.03),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 32 square click
    32 => drum(
      Some(DrumTone {
        wave: Square,
        freq: 1_500.0,
        mix: 0.6,
      }),
      0.4,
      DrumFilter {
        mode: Band,
        cutoff: 4_000.0,
        res: 2.0,
      },
      EnvSpec::ad(0.001, 0.03),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 33 metronome click
    33 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 2_000.0,
        mix: 0.7,
      }),
      0.3,
      DrumFilter {
        mode: Band,
        cutoff: 4_000.0,
        res: 4.0,
      },
      EnvSpec::ad(0.001, 0.04),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.6,
    ),
    // 34 metronome bell
    34 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 2_500.0,
        mix: 0.8,
      }),
      0.2,
      DrumFilter {
        mode: Band,
        cutoff: 4_000.0,
        res: 6.0,
      },
      EnvSpec::ad(0.001, 0.4),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.6,
    ),

    // 35 acoustic bass drum, 36 bass drum 1
    35 | 36 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 55.0,
        mix: 0.9,
      }),
      0.2,
      DrumFilter {
        mode: Low,
        cutoff: 1_800.0,
        res: 0.7,
      },
      EnvSpec::ad(0.001, 0.25),
      DrumSweep {
        from: 4.0,
        time: 0.04,
      },
      1.0,
    ),

    // 37 side stick
    37 => drum(
      Some(DrumTone {
        wave: Triangle,
        freq: 800.0,
        mix: 0.5,
      }),
      0.5,
      DrumFilter {
        mode: Band,
        cutoff: 2_500.0,
        res: 2.0,
      },
      EnvSpec::ad(0.001, 0.04),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.6,
    ),

    // 38 acoustic snare
    38 => drum(
      Some(DrumTone {
        wave: Triangle,
        freq: 200.0,
        mix: 0.6,
      }),
      1.0,
      DrumFilter {
        mode: Band,
        cutoff: 2_000.0,
        res: 1.5,
      },
      EnvSpec::ad(0.001, 0.18),
      DrumSweep {
        from: 2.0,
        time: 0.02,
      },
      0.85,
    ),
    // 39 hand clap
    39 => drum(
      None,
      1.0,
      DrumFilter {
        mode: Band,
        cutoff: 1_500.0,
        res: 2.0,
      },
      EnvSpec::ad(0.002, 0.12),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.7,
    ),
    // 40 electric snare
    40 => drum(
      Some(DrumTone {
        wave: Square,
        freq: 250.0,
        mix: 0.5,
      }),
      1.0,
      DrumFilter {
        mode: Band,
        cutoff: 2_500.0,
        res: 1.5,
      },
      EnvSpec::ad(0.001, 0.15),
      DrumSweep {
        from: 2.0,
        time: 0.02,
      },
      0.8,
    ),

    // 41 low floor tom
    41 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 80.0,
        mix: 0.9,
      }),
      0.3,
      DrumFilter {
        mode: Low,
        cutoff: 1_500.0,
        res: 0.8,
      },
      EnvSpec::ad(0.001, 0.5),
      DrumSweep {
        from: 2.5,
        time: 0.05,
      },
      0.85,
    ),
    // 42 closed hi-hat
    42 => group(
      drum(
        None,
        1.0,
        DrumFilter {
          mode: High,
          cutoff: 8_000.0,
          res: 1.0,
        },
        EnvSpec::ad(0.001, 0.05),
        DrumSweep {
          from: 1.0,
          time: 0.01,
        },
        0.55,
      ),
      1,
    ),
    // 43 high floor tom
    43 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 100.0,
        mix: 0.9,
      }),
      0.3,
      DrumFilter {
        mode: Low,
        cutoff: 1_500.0,
        res: 0.8,
      },
      EnvSpec::ad(0.001, 0.45),
      DrumSweep {
        from: 2.5,
        time: 0.05,
      },
      0.85,
    ),
    // 44 pedal hi-hat
    44 => group(
      drum(
        None,
        1.0,
        DrumFilter {
          mode: High,
          cutoff: 7_500.0,
          res: 1.0,
        },
        EnvSpec::ad(0.001, 0.08),
        DrumSweep {
          from: 1.0,
          time: 0.01,
        },
        0.5,
      ),
      1,
    ),
    // 45 low tom
    45 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 120.0,
        mix: 0.9,
      }),
      0.3,
      DrumFilter {
        mode: Low,
        cutoff: 1_800.0,
        res: 0.8,
      },
      EnvSpec::ad(0.001, 0.4),
      DrumSweep {
        from: 2.5,
        time: 0.05,
      },
      0.85,
    ),
    // 46 open hi-hat
    46 => group(
      drum(
        None,
        1.0,
        DrumFilter {
          mode: High,
          cutoff: 7_000.0,
          res: 1.0,
        },
        EnvSpec::ad(0.001, 0.4),
        DrumSweep {
          from: 1.0,
          time: 0.01,
        },
        0.55,
      ),
      1,
    ),
    // 47 low-mid tom
    47 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 150.0,
        mix: 0.9,
      }),
      0.3,
      DrumFilter {
        mode: Low,
        cutoff: 1_800.0,
        res: 0.8,
      },
      EnvSpec::ad(0.001, 0.35),
      DrumSweep {
        from: 2.5,
        time: 0.05,
      },
      0.85,
    ),
    // 48 hi-mid tom
    48 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 180.0,
        mix: 0.9,
      }),
      0.3,
      DrumFilter {
        mode: Low,
        cutoff: 2_000.0,
        res: 0.8,
      },
      EnvSpec::ad(0.001, 0.3),
      DrumSweep {
        from: 2.5,
        time: 0.05,
      },
      0.85,
    ),
    // 49 crash 1
    49 => cymbal(&CRASH_1, 0.19),
    // 50 high tom
    50 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 220.0,
        mix: 0.9,
      }),
      0.3,
      DrumFilter {
        mode: Low,
        cutoff: 2_200.0,
        res: 0.8,
      },
      EnvSpec::ad(0.001, 0.28),
      DrumSweep {
        from: 2.5,
        time: 0.05,
      },
      0.8,
    ),
    // 51 ride 1
    51 => cymbal(&RIDE_1, 0.052),
    // 52 chinese cymbal
    52 => cymbal(&CHINA, 0.36),
    // 53 ride bell
    53 => cymbal(&RIDE_BELL, 0.1),
    // 54 tambourine
    54 => drum(
      None,
      1.0,
      DrumFilter {
        mode: High,
        cutoff: 6_000.0,
        res: 1.0,
      },
      EnvSpec::ad(0.002, 0.15),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.55,
    ),
    // 55 splash cymbal
    55 => cymbal(&SPLASH, 0.24),
    // 56 cowbell
    56 => drum(
      Some(DrumTone {
        wave: Square,
        freq: 800.0,
        mix: 0.7,
      }),
      0.3,
      DrumFilter {
        mode: Band,
        cutoff: 2_500.0,
        res: 2.5,
      },
      EnvSpec::ad(0.001, 0.2),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.6,
    ),
    // 57 crash 2
    57 => cymbal(&CRASH_2, 0.2),
    // 58 vibraslap
    58 => drum(
      None,
      1.0,
      DrumFilter {
        mode: Band,
        cutoff: 4_000.0,
        res: 1.5,
      },
      EnvSpec::ad(0.005, 0.5),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 59 ride 2
    59 => cymbal(&RIDE_2, 0.048),
    // 60 high bongo
    60 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 350.0,
        mix: 0.8,
      }),
      0.2,
      DrumFilter {
        mode: Band,
        cutoff: 3_500.0,
        res: 1.5,
      },
      EnvSpec::ad(0.001, 0.2),
      DrumSweep {
        from: 1.5,
        time: 0.02,
      },
      0.7,
    ),
    // 61 low bongo
    61 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 280.0,
        mix: 0.8,
      }),
      0.2,
      DrumFilter {
        mode: Band,
        cutoff: 3_000.0,
        res: 1.5,
      },
      EnvSpec::ad(0.001, 0.22),
      DrumSweep {
        from: 1.5,
        time: 0.02,
      },
      0.7,
    ),
    // 62 mute hi conga
    62 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 250.0,
        mix: 0.8,
      }),
      0.3,
      DrumFilter {
        mode: Band,
        cutoff: 2_500.0,
        res: 1.5,
      },
      EnvSpec::ad(0.001, 0.18),
      DrumSweep {
        from: 1.5,
        time: 0.02,
      },
      0.7,
    ),
    // 63 open hi conga
    63 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 220.0,
        mix: 0.8,
      }),
      0.3,
      DrumFilter {
        mode: Band,
        cutoff: 2_500.0,
        res: 1.5,
      },
      EnvSpec::ad(0.001, 0.3),
      DrumSweep {
        from: 1.5,
        time: 0.02,
      },
      0.7,
    ),
    // 64 low conga
    64 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 170.0,
        mix: 0.8,
      }),
      0.3,
      DrumFilter {
        mode: Band,
        cutoff: 2_000.0,
        res: 1.5,
      },
      EnvSpec::ad(0.001, 0.32),
      DrumSweep {
        from: 1.5,
        time: 0.02,
      },
      0.7,
    ),
    // 65 high timbale
    65 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 300.0,
        mix: 0.7,
      }),
      0.3,
      DrumFilter {
        mode: Band,
        cutoff: 3_000.0,
        res: 1.5,
      },
      EnvSpec::ad(0.001, 0.3),
      DrumSweep {
        from: 1.5,
        time: 0.02,
      },
      0.7,
    ),
    // 66 low timbale
    66 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 240.0,
        mix: 0.7,
      }),
      0.3,
      DrumFilter {
        mode: Band,
        cutoff: 2_500.0,
        res: 1.5,
      },
      EnvSpec::ad(0.001, 0.32),
      DrumSweep {
        from: 1.5,
        time: 0.02,
      },
      0.7,
    ),
    // 67 high agogo
    67 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 1_200.0,
        mix: 0.8,
      }),
      0.2,
      DrumFilter {
        mode: Band,
        cutoff: 3_500.0,
        res: 3.0,
      },
      EnvSpec::ad(0.001, 0.25),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.6,
    ),
    // 68 low agogo
    68 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 900.0,
        mix: 0.8,
      }),
      0.2,
      DrumFilter {
        mode: Band,
        cutoff: 3_000.0,
        res: 3.0,
      },
      EnvSpec::ad(0.001, 0.25),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.6,
    ),
    // 69 cabasa
    69 => drum(
      None,
      1.0,
      DrumFilter {
        mode: High,
        cutoff: 6_500.0,
        res: 1.0,
      },
      EnvSpec::ad(0.001, 0.08),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 70 maracas
    70 => drum(
      None,
      1.0,
      DrumFilter {
        mode: High,
        cutoff: 5_500.0,
        res: 1.0,
      },
      EnvSpec::ad(0.001, 0.06),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 71 short whistle
    71 => drum(
      Some(DrumTone {
        wave: Square,
        freq: 2_400.0,
        mix: 0.8,
      }),
      0.2,
      DrumFilter {
        mode: Band,
        cutoff: 3_500.0,
        res: 3.0,
      },
      EnvSpec::ad(0.005, 0.2),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.55,
    ),
    // 72 long whistle
    72 => drum(
      Some(DrumTone {
        wave: Square,
        freq: 2_400.0,
        mix: 0.8,
      }),
      0.2,
      DrumFilter {
        mode: Band,
        cutoff: 3_500.0,
        res: 3.0,
      },
      EnvSpec::ad(0.005, 0.6),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.55,
    ),
    // 73 short guiro
    73 => drum(
      None,
      1.0,
      DrumFilter {
        mode: Band,
        cutoff: 2_500.0,
        res: 2.0,
      },
      EnvSpec::ad(0.005, 0.1),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 74 long guiro
    74 => drum(
      None,
      1.0,
      DrumFilter {
        mode: Band,
        cutoff: 2_500.0,
        res: 2.0,
      },
      EnvSpec::ad(0.01, 0.4),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 75 claves
    75 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 2_500.0,
        mix: 0.7,
      }),
      0.3,
      DrumFilter {
        mode: Band,
        cutoff: 4_000.0,
        res: 3.0,
      },
      EnvSpec::ad(0.001, 0.1),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 76 hi wood block
    76 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 1_500.0,
        mix: 0.8,
      }),
      0.2,
      DrumFilter {
        mode: Band,
        cutoff: 4_000.0,
        res: 2.5,
      },
      EnvSpec::ad(0.001, 0.12),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.6,
    ),
    // 77 lo wood block
    77 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 1_200.0,
        mix: 0.8,
      }),
      0.2,
      DrumFilter {
        mode: Band,
        cutoff: 3_500.0,
        res: 2.5,
      },
      EnvSpec::ad(0.001, 0.14),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.6,
    ),
    // 78 mute cuica
    78 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 600.0,
        mix: 0.7,
      }),
      0.3,
      DrumFilter {
        mode: Band,
        cutoff: 2_000.0,
        res: 2.0,
      },
      EnvSpec::ad(0.005, 0.1),
      DrumSweep {
        from: 1.5,
        time: 0.05,
      },
      0.55,
    ),
    // 79 open cuica
    79 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 600.0,
        mix: 0.7,
      }),
      0.3,
      DrumFilter {
        mode: Band,
        cutoff: 2_000.0,
        res: 2.0,
      },
      EnvSpec::ad(0.005, 0.3),
      DrumSweep {
        from: 1.5,
        time: 0.05,
      },
      0.55,
    ),
    // 80 mute triangle
    80 => group(
      drum(
        Some(DrumTone {
          wave: Sine,
          freq: 4_500.0,
          mix: 0.9,
        }),
        0.1,
        DrumFilter {
          mode: Band,
          cutoff: 4_500.0,
          res: 4.0,
        },
        EnvSpec::ad(0.001, 0.1),
        DrumSweep {
          from: 1.0,
          time: 0.01,
        },
        0.55,
      ),
      2,
    ),
    // 81 open triangle
    81 => group(
      drum(
        Some(DrumTone {
          wave: Sine,
          freq: 4_500.0,
          mix: 0.9,
        }),
        0.1,
        DrumFilter {
          mode: Band,
          cutoff: 4_500.0,
          res: 4.0,
        },
        EnvSpec::ad(0.001, 0.8),
        DrumSweep {
          from: 1.0,
          time: 0.01,
        },
        0.55,
      ),
      2,
    ),
    // 82 shaker
    82 => drum(
      None,
      1.0,
      DrumFilter {
        mode: High,
        cutoff: 6_000.0,
        res: 1.0,
      },
      EnvSpec::ad(0.001, 0.08),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 83 jingle bell
    83 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 5_500.0,
        mix: 0.5,
      }),
      0.5,
      DrumFilter {
        mode: High,
        cutoff: 5_500.0,
        res: 2.0,
      },
      EnvSpec::ad(0.002, 0.4),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 84 belltree
    84 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 5_000.0,
        mix: 0.6,
      }),
      0.4,
      DrumFilter {
        mode: High,
        cutoff: 5_000.0,
        res: 2.0,
      },
      EnvSpec::ad(0.002, 0.6),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 85 castanets
    85 => drum(
      Some(DrumTone {
        wave: Triangle,
        freq: 1_400.0,
        mix: 0.6,
      }),
      0.4,
      DrumFilter {
        mode: Band,
        cutoff: 4_000.0,
        res: 3.0,
      },
      EnvSpec::ad(0.001, 0.08),
      DrumSweep {
        from: 1.0,
        time: 0.01,
      },
      0.5,
    ),
    // 86 mute surdo
    86 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 90.0,
        mix: 0.9,
      }),
      0.3,
      DrumFilter {
        mode: Low,
        cutoff: 1_500.0,
        res: 0.8,
      },
      EnvSpec::ad(0.001, 0.25),
      DrumSweep {
        from: 2.5,
        time: 0.04,
      },
      0.85,
    ),
    // 87 open surdo
    87 => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 90.0,
        mix: 0.9,
      }),
      0.3,
      DrumFilter {
        mode: Low,
        cutoff: 1_500.0,
        res: 0.8,
      },
      EnvSpec::ad(0.001, 0.5),
      DrumSweep {
        from: 2.5,
        time: 0.04,
      },
      0.85,
    ),

    _ => drum(
      Some(DrumTone {
        wave: Sine,
        freq: 200.0,
        mix: 0.5,
      }),
      0.5,
      DrumFilter {
        mode: Band,
        cutoff: 2_000.0,
        res: 1.0,
      },
      EnvSpec::ad(0.002, 0.15),
      DrumSweep {
        from: 1.5,
        time: 0.02,
      },
      0.6,
    ),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn standard_gm_keys_are_distinct_from_default() {
    // Spot-check that key drum keys produce specific patches.
    assert!(drum_patch(36).tone.unwrap().freq < 100.0); // bass drum is low
    assert_eq!(drum_patch(42).group, 1); // closed hi-hat is in choke group
    assert_eq!(drum_patch(46).group, 1); // open hi-hat is in choke group
  }

  mod cymbals {
    use super::*;
    use crate::synth::cymbal::Cymbal;
    use crate::synth::waveguide::Biquad;

    const SR: f32 = 44_100.0;
    const CYMBAL_KEYS: [u8; 7] = [49, 51, 52, 53, 55, 57, 59];

    fn render(key: u8, velocity: f32, secs: f32) -> Vec<f32> {
      let spec = drum_patch(key).cymbal.expect("modal cymbal");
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
}
