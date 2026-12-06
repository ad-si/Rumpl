//! System effect parameters: what GS, XG and GM2 SysEx set, turned into
//! settings for the reverb, chorus and delay/variation effects.
//!
//! GS (Roland SC-88 and later, `40 01 30`–`5A`): reverb, chorus and delay
//! macros and their individual parameters, with the macro presets of the
//! SC-8850 manual. XG (`02 01 00`–`75`): reverb, chorus and variation type
//! and parameters, returns and inter-effect sends, variation connection
//! (system or insertion on one part). GM2 Global Parameter Control: reverb
//! and chorus type and parameters.
//!
//! GS ranges are relative (time 0–127, rate 0–127 …): they are mapped so
//! that each type's preset reproduces rumpl's calibrated default sound and
//! other values scale from there, using the GM2 formulas where GM2 defines
//! them (reverb time `exp((v − 40)·0.025)` s, chorus rate `0.122·v` Hz).
//! XG parameters are absolute (seconds, Hz, ms) and come from Yamaha's
//! tables. XG does not publish the parameter values each type loads; the
//! per-type defaults below are approximations.

use crate::synth::chorus::ChorusSettings;
use crate::synth::delay::{DelaySettings, Feedback, Input, gs_delay};
use crate::synth::reverb::{ReverbMode, ReverbSettings};
use crate::synth::xg_tables as xg;

/// The send effect on the CC94 bus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Variation {
  Off,
  Delay(DelaySettings),
  Chorus(ChorusSettings),
  Reverb(ReverbSettings),
}

/// Everything the synth needs to run its effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectConfig {
  pub reverb: ReverbSettings,
  /// Return level of each effect (1 = calibrated default; 0 = off).
  pub reverb_level: f32,
  pub chorus: ChorusSettings,
  pub chorus_level: f32,
  /// Chorus output sent on to the reverb / delay.
  pub chorus_to_reverb: f32,
  pub chorus_to_delay: f32,
  pub variation: Variation,
  pub variation_level: f32,
  pub variation_to_reverb: f32,
  pub variation_to_chorus: f32,
  /// XG: the variation runs before the chorus (it feeds it); GS: the chorus
  /// feeds the delay.
  pub variation_first: bool,
  /// XG insertion: the variation processes this channel directly with this
  /// wet fraction, and the CC94 bus is unused.
  pub insertion: Option<(usize, f32)>,
}

/// GS pre-LPF 0–7 as a low-pass corner (0 = off).
const PRE_LPF_HZ: [f32; 8] =
  [0.0, 8000.0, 5600.0, 4000.0, 2800.0, 2000.0, 1400.0, 1000.0];

/// GS reverb characters 0–5 (Room 1–3, Hall 1–2, Plate): size, RT60 at
/// time 64, damping corner, diffusion and built-in pre-delay. Hall 2 is
/// rumpl's calibrated default room.
const GS_ROOMS: [(f32, f32, f32, f32, f32); 6] = [
  (0.45, 0.71, 5000.0, 0.6, 0.004),
  (0.40, 0.71, 4500.0, 0.6, 0.003),
  (0.60, 1.10, 7000.0, 0.6, 0.008),
  (0.90, 1.60, 5500.0, 0.65, 0.020),
  (1.00, 1.90, 7000.0, 0.65, 0.018),
  (0.50, 1.19, 9000.0, 0.75, 0.002),
];

/// GS reverb macros: character, pre-LPF, time, delay feedback (level 64,
/// pre-delay 0), from the SC-8850 manual.
const GS_REVERB_MACROS: [[u8; 4]; 8] = [
  [0, 3, 80, 0],
  [1, 4, 56, 0],
  [2, 0, 64, 0],
  [3, 4, 72, 0],
  [4, 0, 64, 0],
  [5, 0, 88, 0],
  [6, 0, 32, 40],
  [7, 0, 64, 32],
];

/// GS chorus macros: feedback, delay, rate, depth (level 64, pre-LPF 0,
/// sends 0).
const GS_CHORUS_MACROS: [[u8; 4]; 8] = [
  [0, 112, 3, 5],
  [5, 80, 9, 19],
  [8, 80, 3, 19],
  [16, 64, 9, 16],
  [64, 127, 2, 24],
  [112, 127, 1, 5],
  [0, 127, 0, 127],
  [80, 127, 0, 127],
];

/// GS delay macros: time C, ratio L, ratio R, level C, L, R, feedback, send
/// to reverb (level 64, pre-LPF 0), from the SC-8850 manual.
const GS_DELAY_MACROS: [[u8; 8]; 10] = [
  [0x61, 1, 1, 127, 0, 0, 80, 0],
  [0x6A, 1, 1, 127, 0, 0, 80, 0],
  [0x73, 1, 1, 127, 0, 0, 72, 0],
  [0x53, 1, 1, 127, 0, 0, 72, 0],
  [0x69, 12, 24, 0, 125, 60, 74, 0],
  [0x6D, 12, 24, 0, 125, 60, 71, 0],
  [0x73, 12, 24, 0, 120, 64, 73, 0],
  [0x5F, 12, 24, 0, 120, 64, 72, 0],
  [0x6D, 12, 24, 0, 114, 60, 61, 36],
  [0x6E, 21, 32, 97, 127, 67, 40, 0],
];

/// GS delay time (0x01–0x73) in seconds: 0.1 ms to 1 s in segments of
/// finer and coarser steps (340 ms at the default 0x61).
pub fn gs_delay_time(v: u8) -> f32 {
  const SEGMENTS: [(u8, f32, f32); 9] = [
    (0x01, 0.1, 0.1),
    (0x14, 2.0, 0.2),
    (0x23, 5.0, 0.5),
    (0x2D, 10.0, 1.0),
    (0x37, 20.0, 2.0),
    (0x46, 50.0, 5.0),
    (0x50, 100.0, 10.0),
    (0x5A, 200.0, 20.0),
    (0x69, 500.0, 50.0),
  ];
  let v = v.clamp(0x01, 0x73);
  let &(start, ms, step) = SEGMENTS
    .iter()
    .rev()
    .find(|s| v >= s.0)
    .unwrap_or(&SEGMENTS[0]);
  (ms + (v - start) as f32 * step) / 1000.0
}

/// GM2 reverb types (0 small room … 4 large hall, 8 plate) as GS macros.
fn gm2_reverb_macro(t: u8) -> Option<u8> {
  match t {
    0 => Some(1),
    1 => Some(0),
    2 => Some(2),
    3 => Some(3),
    4 => Some(4),
    8 => Some(5),
    _ => None,
  }
}

/// GM2 default reverb time of each type (parameter value).
fn gm2_reverb_time(t: u8) -> u8 {
  match t {
    0 => 44,
    1 => 50,
    2 => 56,
    3 | 4 => 64,
    _ => 50,
  }
}

/// XG reverb presets: size, damping and the default parameters P1 (time,
/// table #4), P2 (diffusion), P3 (initial delay, table #5), P4 (HPF, table
/// #3), P5 (LPF, table #3).
fn xg_reverb_preset(msb: u8, lsb: u8) -> Option<(f32, f32, [u8; 5])> {
  Some(match (msb, lsb) {
    (0x01, 0) => (1.0, 6500.0, [16, 10, 8, 0, 60]),
    (0x01, _) => (0.9, 8000.0, [14, 10, 6, 0, 60]),
    (0x02, 0) => (0.45, 5500.0, [7, 8, 3, 0, 58]),
    (0x02, 1) => (0.35, 4500.0, [3, 8, 2, 0, 56]),
    (0x02, _) => (0.6, 7000.0, [11, 9, 5, 0, 60]),
    (0x03, 0) => (0.8, 8000.0, [15, 10, 6, 0, 60]),
    (0x03, _) => (0.75, 9000.0, [12, 10, 5, 0, 60]),
    (0x04, _) => (0.5, 10_000.0, [13, 10, 1, 0, 60]),
    (0x10, _) => (0.5, 9000.0, [9, 10, 30, 0, 60]),
    (0x11, _) => (1.0, 5000.0, [30, 10, 10, 0, 56]),
    (0x13, _) => (0.55, 4000.0, [8, 6, 25, 0, 52]),
    _ => return None,
  })
}

/// XG chorus-family defaults P1–P4 (LFO Hz table #1, depth, feedback,
/// delay offset table #2) and voices, spread and base delay (s).
fn xg_chorus_preset(msb: u8, lsb: u8) -> Option<([u8; 4], usize, f32, f32)> {
  Some(match (msb, lsb) {
    (0x41, 1) => ([10, 60, 70, 40], 3, 1.0, 0.010),
    (0x41, 2) => ([8, 70, 70, 50], 3, 1.0, 0.010),
    (0x41, _) => ([12, 50, 74, 30], 3, 1.0, 0.010),
    (0x42, _) => ([12, 32, 64, 0], 3, 1.0, 0.010),
    (0x43, _) => ([3, 80, 100, 10], 1, 0.0, 0.001),
    (0x44, _) => ([15, 80, 64, 30], 3, 1.5, 0.010),
    _ => return None,
  })
}

/// Raw system-effect parameters as set by SysEx.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectParams {
  /// GS `40 01 30`–`37`, `38`–`40`, `50`–`5A`.
  gs_reverb: [u8; 8],
  gs_chorus: [u8; 9],
  gs_delay: [u8; 11],
  /// GM2 reverb time (absolute), overriding the GS time.
  gm2_time: Option<u8>,
  xg_reverb_type: (u8, u8),
  xg_reverb: [u8; 16],
  xg_reverb_return: u8,
  xg_chorus_type: (u8, u8),
  xg_chorus: [u8; 16],
  xg_chorus_return: u8,
  xg_chorus_to_reverb: u8,
  xg_var_type: (u8, u8),
  xg_var: [u16; 16],
  xg_var_return: u8,
  xg_var_to_reverb: u8,
  xg_var_to_chorus: u8,
  xg_var_connection: u8,
  xg_var_part: u8,
  /// Which dialect last set each block (after an XG System On, all XG).
  reverb_xg: bool,
  chorus_xg: bool,
  variation_xg: bool,
}

impl Default for EffectParams {
  /// The GS / GM2 power-on state.
  fn default() -> Self {
    let mut p = Self {
      gs_reverb: [0; 8],
      gs_chorus: [0; 9],
      gs_delay: [0; 11],
      gm2_time: None,
      xg_reverb_type: (0, 0),
      xg_reverb: [0; 16],
      xg_reverb_return: 64,
      xg_chorus_type: (0, 0),
      xg_chorus: [0; 16],
      xg_chorus_return: 64,
      xg_chorus_to_reverb: 0,
      xg_var_type: (0, 0),
      xg_var: [0; 16],
      xg_var_return: 64,
      xg_var_to_reverb: 0,
      xg_var_to_chorus: 0,
      xg_var_connection: 0,
      xg_var_part: 0x7F,
      reverb_xg: false,
      chorus_xg: false,
      variation_xg: false,
    };
    p.gs_reverb_macro(4);
    p.gs_chorus_macro(2);
    p.gs_delay_macro(0);
    p.xg_set_reverb_type(0x01, 0);
    p.xg_set_chorus_type(0x41, 0);
    p.xg_set_var_type(0x05, 0);
    p
  }
}

impl EffectParams {
  /// The XG System On state: Hall 1, Chorus 1, Delay L,C,R (insertion, on
  /// no part).
  pub fn xg() -> Self {
    Self {
      reverb_xg: true,
      chorus_xg: true,
      variation_xg: true,
      ..Self::default()
    }
  }

  fn gs_reverb_macro(&mut self, m: u8) {
    let [ch, lpf, time, fb] = GS_REVERB_MACROS[(m & 7) as usize];
    self.gs_reverb = [m & 7, ch, lpf, 64, time, fb, 0, 0];
    self.gm2_time = None;
  }

  fn gs_chorus_macro(&mut self, m: u8) {
    let [fb, delay, rate, depth] = GS_CHORUS_MACROS[(m & 7) as usize];
    self.gs_chorus = [m & 7, 0, 64, fb, delay, rate, depth, 0, 0];
  }

  fn gs_delay_macro(&mut self, m: u8) {
    let m = m.min(9);
    let [t, rl, rr, lc, ll, lr, fb, rev] = GS_DELAY_MACROS[m as usize];
    self.gs_delay = [m, 0, t, rl, rr, lc, ll, lr, 64, fb, rev];
  }

  /// GS system effect parameters `40 01 <addr>` with `data` (consecutive
  /// addresses for several bytes).
  pub fn gs_set(&mut self, addr: u8, data: &[u8]) {
    for (i, &v) in data.iter().enumerate() {
      let a = addr.wrapping_add(i as u8);
      let v = v & 0x7F;
      match a {
        0x30 => self.gs_reverb_macro(v),
        0x31..=0x37 => {
          self.gs_reverb[(a - 0x30) as usize] = v;
          if a == 0x34 {
            self.gm2_time = None;
          }
        }
        0x38 => self.gs_chorus_macro(v),
        0x39..=0x40 => self.gs_chorus[(a - 0x38) as usize] = v,
        0x50 => self.gs_delay_macro(v),
        0x51..=0x5A => self.gs_delay[(a - 0x50) as usize] = v,
        _ => continue,
      }
      match a {
        0x30..=0x37 => self.reverb_xg = false,
        0x38..=0x40 => self.chorus_xg = false,
        _ => self.variation_xg = false,
      }
    }
  }

  /// GM2 Global Parameter Control: `slot` 1 = reverb, 2 = chorus.
  pub fn gm2_set(&mut self, slot: u8, param: u8, value: u8) {
    match (slot, param) {
      (1, 0) => {
        if let Some(m) = gm2_reverb_macro(value) {
          self.gs_reverb_macro(m);
          self.gm2_time = Some(gm2_reverb_time(value));
        }
      }
      (1, 1) => self.gm2_time = Some(value),
      (2, 0) if value <= 5 => self.gs_chorus_macro(value),
      (2, 1) => self.gs_chorus[5] = value,
      (2, 2) => self.gs_chorus[6] = value,
      (2, 3) => self.gs_chorus[3] = value,
      (2, 4) => self.gs_chorus[7] = value,
      _ => return,
    }
    if slot == 1 {
      self.reverb_xg = false;
    } else {
      self.chorus_xg = false;
    }
  }

  fn xg_set_reverb_type(&mut self, msb: u8, lsb: u8) {
    self.xg_reverb_type = (msb, lsb);
    if let Some((_, _, d)) = xg_reverb_preset(msb, lsb) {
      self.xg_reverb = [0; 16];
      self.xg_reverb[..5].copy_from_slice(&d);
      self.xg_reverb[9] = 64; // dry/wet
    }
  }

  fn xg_set_chorus_type(&mut self, msb: u8, lsb: u8) {
    self.xg_chorus_type = (msb, lsb);
    if let Some((d, ..)) = xg_chorus_preset(msb, lsb) {
      self.xg_chorus = [0; 16];
      self.xg_chorus[..4].copy_from_slice(&d);
      self.xg_chorus[9] = 64;
    }
  }

  fn xg_set_var_type(&mut self, msb: u8, lsb: u8) {
    self.xg_var_type = (msb, lsb);
    let mut p = [0u16; 16];
    match msb {
      0x05 => p[..7].copy_from_slice(&[2500, 3750, 5000, 5000, 74, 100, 8]),
      0x06 => p[..6].copy_from_slice(&[2500, 3750, 2500, 3750, 74, 8]),
      0x07 => p[..8].copy_from_slice(&[1700, 80, 1900, 80, 8, 3000, 3300, 64]),
      0x08 => p[..5].copy_from_slice(&[1500, 2300, 84, 2, 8]),
      0x14 => {
        let t = [63, 50, 75][lsb.min(2) as usize];
        p[..4].copy_from_slice(&[t, 98, 0, 60]);
      }
      _ => {
        if let Some((_, _, d)) = xg_reverb_preset(msb, lsb) {
          for (o, v) in p.iter_mut().zip(d) {
            *o = v as u16;
          }
        } else if let Some((d, ..)) = xg_chorus_preset(msb, lsb) {
          for (o, v) in p.iter_mut().zip(d) {
            *o = v as u16;
          }
        }
      }
    }
    p[9] = 64;
    self.xg_var = p;
  }

  /// XG effect parameters `02 01 <addr>` with `data` (consecutive
  /// addresses).
  pub fn xg_set(&mut self, addr: u8, data: &[u8]) {
    let mut i = 0;
    while i < data.len() {
      let a = addr.wrapping_add(i as u8);
      let v = data[i] & 0x7F;
      let next = data.get(i + 1).map(|&n| n & 0x7F);
      match a {
        // Types are two bytes: MSB, then LSB (0 if not sent).
        0x00 | 0x20 | 0x40 => {
          let lsb = next.unwrap_or(0);
          match a {
            0x00 => self.xg_set_reverb_type(v, lsb),
            0x20 => self.xg_set_chorus_type(v, lsb),
            _ => self.xg_set_var_type(v, lsb),
          }
          i += 1;
        }
        0x01 => self.xg_set_reverb_type(self.xg_reverb_type.0, v),
        0x21 => self.xg_set_chorus_type(self.xg_chorus_type.0, v),
        0x41 => self.xg_set_var_type(self.xg_var_type.0, v),
        0x02..=0x0B => self.xg_reverb[(a - 0x02) as usize] = v,
        0x0C => self.xg_reverb_return = v,
        0x10..=0x15 => self.xg_reverb[(a - 0x10 + 10) as usize] = v,
        0x22..=0x2B => self.xg_chorus[(a - 0x22) as usize] = v,
        0x2C => self.xg_chorus_return = v,
        0x2E => self.xg_chorus_to_reverb = v,
        0x30..=0x35 => self.xg_chorus[(a - 0x30 + 10) as usize] = v,
        0x42..=0x55 => {
          let p = &mut self.xg_var[((a - 0x42) / 2) as usize];
          *p = if (a - 0x42).is_multiple_of(2) {
            (*p & 0x7F) | (v as u16) << 7
          } else {
            (*p & !0x7F) | v as u16
          };
        }
        0x56 => self.xg_var_return = v,
        0x58 => self.xg_var_to_reverb = v,
        0x59 => self.xg_var_to_chorus = v,
        0x5A => self.xg_var_connection = v,
        0x5B => self.xg_var_part = v,
        0x70..=0x75 => self.xg_var[(a - 0x70 + 10) as usize] = v as u16,
        _ => {
          i += 1;
          continue;
        }
      }
      match a {
        0x00..=0x15 => self.reverb_xg = true,
        0x20..=0x35 => self.chorus_xg = true,
        _ => self.variation_xg = true,
      }
      i += 1;
    }
  }

  /// The effect settings for the current parameters.
  pub fn config(&self) -> EffectConfig {
    let (reverb, reverb_level) = if self.reverb_xg {
      let p = self.xg_reverb.map(|v| v as u16);
      match xg_reverb(self.xg_reverb_type, &p) {
        Some(r) => (r, self.xg_reverb_return as f32 / 64.0),
        None => (ReverbSettings::default(), 0.0),
      }
    } else {
      self.gs_reverb()
    };

    let (chorus, chorus_level, chorus_to_reverb, chorus_to_delay) =
      if self.chorus_xg {
        let p = self.xg_chorus.map(|v| v as u16);
        match xg_chorus(self.xg_chorus_type, &p) {
          Some(c) => (
            c,
            self.xg_chorus_return as f32 / 64.0,
            self.xg_chorus_to_reverb as f32 / 64.0,
            0.0,
          ),
          None => (ChorusSettings::default(), 0.0, 0.0, 0.0),
        }
      } else {
        self.gs_chorus()
      };

    let mut cfg = EffectConfig {
      reverb,
      reverb_level,
      chorus,
      chorus_level,
      chorus_to_reverb,
      chorus_to_delay,
      variation: Variation::Off,
      variation_level: 0.0,
      variation_to_reverb: 0.0,
      variation_to_chorus: 0.0,
      variation_first: false,
      insertion: None,
    };
    if self.variation_xg {
      cfg.variation = xg_variation(self.xg_var_type, &self.xg_var);
      cfg.variation_first = true;
      if self.xg_var_connection == 0 {
        // Insertion on one part (none by default); dry/wet is P10.
        if self.xg_var_part < 16 {
          let wet = (self.xg_var[9].clamp(1, 127) - 1) as f32 / 126.0;
          cfg.insertion = Some((self.xg_var_part as usize, wet));
        }
      } else {
        cfg.variation_level = self.xg_var_return as f32 / 64.0;
        cfg.variation_to_reverb = self.xg_var_to_reverb as f32 / 64.0;
        cfg.variation_to_chorus = self.xg_var_to_chorus as f32 / 64.0;
      }
    } else {
      let (d, level, to_rev) = self.gs_delay();
      cfg.variation = Variation::Delay(d);
      cfg.variation_level = level;
      cfg.variation_to_reverb = to_rev;
    }
    cfg
  }

  fn gs_reverb(&self) -> (ReverbSettings, f32) {
    let [_, ch, lpf, level, time, fb, _, predelay] = self.gs_reverb;
    let lowpass_hz = PRE_LPF_HZ[(lpf & 7) as usize];
    let level = level as f32 / 64.0;
    let ch = (ch & 7) as usize;
    let s = if ch < 6 {
      let (size, rt64, damp_hz, diffusion, pre) = GS_ROOMS[ch];
      let rt60 = match self.gm2_time {
        Some(t) => ((t as f32 - 40.0) * 0.025).exp(),
        None => rt64 * ((time as f32 - 64.0) * 0.025).exp(),
      };
      ReverbSettings {
        mode: ReverbMode::Room,
        size,
        rt60,
        damp_hz,
        predelay: pre + predelay as f32 / 1000.0,
        diffusion,
        lowpass_hz,
        ..ReverbSettings::default()
      }
    } else {
      ReverbSettings {
        mode: if ch == 6 {
          ReverbMode::Delay
        } else {
          ReverbMode::PanDelay
        },
        predelay: predelay as f32 / 1000.0,
        lowpass_hz,
        echo_time: 0.004 * (time as f32 + 1.0),
        echo_feedback: fb as f32 / 127.0 * 0.95,
        ..ReverbSettings::default()
      }
    };
    (s, level)
  }

  fn gs_chorus(&self) -> (ChorusSettings, f32, f32, f32) {
    let [m, lpf, level, fb, delay, rate, depth, to_rev, to_dly] =
      self.gs_chorus;
    let lowpass_hz = PRE_LPF_HZ[(lpf & 7) as usize];
    let feedback = (fb as f32 * 0.01).min(0.95);
    let rate = rate as f32 / 3.0;
    let s = match m {
      // Flanger: one short, swept, resonant delay.
      5 => {
        let d = 0.0025 * 2f32.powf((delay as f32 - 127.0) / 48.0);
        ChorusSettings {
          voices: 1,
          delay: d,
          spread: 0.0,
          depth: (0.0004 * depth as f32).min(0.9 * d),
          rate,
          feedback,
          lowpass_hz,
        }
      }
      // Short delay: static, spread across the sides.
      6 | 7 => ChorusSettings {
        voices: 1,
        delay: 0.03 * 2f32.powf((delay as f32 - 127.0) / 48.0),
        spread: 4.0,
        depth: if rate > 0.0 { 0.0021 } else { 0.0 },
        rate,
        feedback,
        lowpass_hz,
      },
      _ => ChorusSettings {
        voices: 3,
        delay: ChorusSettings::default().delay
          * 2f32.powf((delay as f32 - 80.0) / 48.0),
        spread: 1.0,
        depth: ChorusSettings::default().depth * (depth as f32 + 1.0) / 20.0,
        rate,
        feedback,
        lowpass_hz,
      },
    };
    (
      s,
      level as f32 / 64.0,
      to_rev as f32 / 127.0,
      to_dly as f32 / 127.0,
    )
  }

  fn gs_delay(&self) -> (DelaySettings, f32, f32) {
    let [_, lpf, t, rl, rr, lc, ll, lr, level, fb, to_rev] = self.gs_delay;
    let ratio = |r: u8| r.clamp(1, 120) as f32 * 5.0 / 120.0;
    let d = gs_delay(
      gs_delay_time(t),
      ratio(rl),
      ratio(rr),
      [lc as f32 / 127.0, ll as f32 / 127.0, lr as f32 / 127.0],
      (fb as f32 - 64.0) / 64.0 * 1.2,
      PRE_LPF_HZ[(lpf & 7) as usize],
    );
    (d, level as f32 / 64.0, to_rev as f32 / 127.0)
  }
}

fn table(t: &[f32], v: u16) -> f32 {
  t[(v as usize).min(t.len() - 1)]
}

/// XG feedback level (1–127 = −63…+63) as a gain.
fn xg_feedback(v: u16) -> f32 {
  (v.clamp(1, 127) as f32 - 64.0) / 63.0 * 0.95
}

/// XG high damp (1–10 = 0.1–1.0 of the bandwidth) as a loop low-pass
/// corner; 10 = no damping.
fn xg_damp(v: u16) -> f32 {
  if v >= 10 {
    0.0
  } else {
    800.0 * 2f32.powf(v.max(1) as f32 * 0.5)
  }
}

/// XG HPF (table #3, 0 = thru) and LPF (table #3, 34–59; 60 = thru)
/// corners. Values outside the LPF's range (an optional parameter left at
/// 0) are thru.
fn xg_filters(hpf: u16, lpf: u16) -> (f32, f32) {
  let hp = if hpf == 0 {
    0.0
  } else {
    table(&xg::EQ_HZ, hpf)
  };
  let lp = if (34..60).contains(&lpf) {
    table(&xg::EQ_HZ, lpf)
  } else {
    0.0
  };
  (hp, lp)
}

fn xg_reverb(ty: (u8, u8), p: &[u16; 16]) -> Option<ReverbSettings> {
  let (size, damp_hz, _) = xg_reverb_preset(ty.0, ty.1)?;
  let (highpass_hz, lowpass_hz) = xg_filters(p[3], p[4]);
  Some(ReverbSettings {
    mode: ReverbMode::Room,
    size,
    rt60: table(&xg::REVERB_TIME_S, p[0]),
    damp_hz,
    predelay: table(&xg::DELAY_200_MS, p[2]) / 1000.0,
    diffusion: 0.35 + 0.04 * p[1].min(10) as f32,
    lowpass_hz,
    highpass_hz,
    ..ReverbSettings::default()
  })
}

fn xg_chorus(ty: (u8, u8), p: &[u16; 16]) -> Option<ChorusSettings> {
  let (_, voices, spread, base) = xg_chorus_preset(ty.0, ty.1)?;
  let flanger = ty.0 == 0x43;
  let delay = base + table(&xg::MOD_DELAY_MS, p[3]) / 1000.0;
  let depth = 0.004 * p[1].min(127) as f32 / 127.0;
  Some(ChorusSettings {
    voices,
    delay,
    spread,
    depth: if flanger {
      depth.min(0.9 * delay)
    } else {
      depth
    },
    rate: table(&xg::LFO_HZ, p[0]) / 0.53,
    feedback: xg_feedback(p[2]),
    lowpass_hz: 0.0,
  })
}

/// Milliseconds ×10 (XG delay parameters) to seconds.
fn ms10(v: u16) -> f32 {
  v.max(1) as f32 / 10_000.0
}

fn xg_variation(ty: (u8, u8), p: &[u16; 16]) -> Variation {
  let tap = DelaySettings::tap;
  let no_tap = DelaySettings::NO_TAP;
  match ty.0 {
    0x05 => {
      // Delay L,C,R: one mono line, three taps, feedback from its own
      // delay time.
      let c = p[5].min(127) as f32 / 127.0;
      let mut d = gs_delay(ms10(p[2]), 1.0, 1.0, [c, 0.0, 0.0], 0.0, 0.0);
      d.taps[1] = tap(0, ms10(p[0]), 0, 1.0);
      d.taps[2] = tap(0, ms10(p[1]), 1, 1.0);
      d.feedback[0] = Feedback {
        from: 0,
        time: ms10(p[3]),
        gain: xg_feedback(p[4]),
        into: 0,
      };
      d.damp_hz = xg_damp(p[6]);
      (d.highpass_hz, d.lowpass_hz) = xg_filters(p[10], p[11]);
      Variation::Delay(d)
    }
    0x06 => {
      let g = xg_feedback(p[4]);
      let mut d = DelaySettings::stereo(
        [
          tap(0, ms10(p[0]), 0, 1.0),
          tap(1, ms10(p[1]), 1, 1.0),
          no_tap,
          no_tap,
        ],
        [(ms10(p[2]), g), (ms10(p[3]), g)],
        xg_damp(p[5]),
      );
      (d.highpass_hz, d.lowpass_hz) = xg_filters(p[10], p[11]);
      Variation::Delay(d)
    }
    0x07 => {
      let l2 = p[7].min(127) as f32 / 127.0;
      let mut d = DelaySettings::stereo(
        [
          tap(0, ms10(p[0]), 0, 1.0),
          tap(1, ms10(p[2]), 1, 1.0),
          tap(0, ms10(p[5]), 0, l2),
          tap(1, ms10(p[6]), 1, l2),
        ],
        [
          (ms10(p[0]), xg_feedback(p[1])),
          (ms10(p[2]), xg_feedback(p[3])),
        ],
        xg_damp(p[4]),
      );
      (d.highpass_hz, d.lowpass_hz) = xg_filters(p[10], p[11]);
      Variation::Delay(d)
    }
    0x08 => {
      // Cross delay: each line feeds the other; line 0 is heard on the
      // right, line 1 on the left.
      let (lr, rl, g) = (ms10(p[0]), ms10(p[1]), xg_feedback(p[2]));
      let mut d = DelaySettings::stereo(
        [tap(0, lr, 1, 1.0), tap(1, rl, 0, 1.0), no_tap, no_tap],
        [(lr, g), (rl, g)],
        xg_damp(p[4]),
      );
      d.feedback[0].into = 1;
      d.feedback[1].into = 0;
      d.input = match p[3] {
        0 => [Input::Left, Input::Off],
        1 => [Input::Off, Input::Right],
        _ => [Input::Left, Input::Right],
      };
      (d.highpass_hz, d.lowpass_hz) = xg_filters(p[10], p[11]);
      Variation::Delay(d)
    }
    0x14 => {
      // Karaoke: a mono echo with feedback.
      let t = table(&xg::DELAY_400_MS, p[0]) / 1000.0;
      let mut d =
        gs_delay(t, 1.0, 1.0, [1.0, 0.0, 0.0], xg_feedback(p[1]), 0.0);
      (d.highpass_hz, d.lowpass_hz) = xg_filters(p[2], p[3]);
      Variation::Delay(d)
    }
    // Thru: the send comes back unprocessed.
    0x40 => Variation::Delay(gs_delay(
      0.0001,
      1.0,
      1.0,
      [1.0 / 0.6, 0.0, 0.0],
      0.0,
      0.0,
    )),
    0x41..=0x44 => {
      let p7 = p.map(|v| v & 0x7F);
      xg_chorus(ty, &p7).map_or(Variation::Off, Variation::Chorus)
    }
    _ => {
      let p7 = p.map(|v| v & 0x7F);
      xg_reverb(ty, &p7).map_or(Variation::Off, Variation::Reverb)
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn defaults_are_the_calibrated_sound() {
    let cfg = EffectParams::default().config();
    assert_eq!(cfg.reverb, ReverbSettings::default());
    assert_eq!(cfg.reverb_level, 1.0);
    let c = ChorusSettings::default();
    assert_eq!(cfg.chorus.voices, c.voices);
    assert!((cfg.chorus.delay - c.delay).abs() < 1e-9);
    assert!((cfg.chorus.depth - c.depth).abs() < 1e-9);
    assert!((cfg.chorus.rate - c.rate).abs() < 1e-6);
    assert!((cfg.chorus.feedback - c.feedback).abs() < 1e-6);
    assert_eq!(cfg.chorus_level, 1.0);
    assert!(cfg.insertion.is_none());
    let Variation::Delay(d) = cfg.variation else {
      panic!("GS default variation is the delay");
    };
    assert!((d.taps[0].time - 0.34).abs() < 1e-6);
  }

  #[test]
  fn gs_delay_time_table() {
    assert!((gs_delay_time(0x01) - 0.0001).abs() < 1e-7);
    assert!((gs_delay_time(0x61) - 0.340).abs() < 1e-6);
    assert!((gs_delay_time(0x6A) - 0.550).abs() < 1e-6);
    assert!((gs_delay_time(0x53) - 0.130).abs() < 1e-6);
    assert!((gs_delay_time(0x73) - 1.0).abs() < 1e-6);
  }

  #[test]
  fn gs_macros_and_parameters() {
    let mut p = EffectParams::default();
    p.gs_set(0x30, &[0]); // Room 1
    let (r, _) = p.gs_reverb();
    assert!(r.rt60 < 1.5 && r.size < 0.5, "{r:?}");
    assert!(r.lowpass_hz > 0.0, "Room 1 has pre-LPF 3");
    p.gs_set(0x34, &[127]);
    let (r2, _) = p.gs_reverb();
    assert!(r2.rt60 > 3.0 * r.rt60, "time 127 is much longer");
    p.gs_set(0x33, &[0]);
    assert_eq!(p.config().reverb_level, 0.0);

    p.gs_set(0x30, &[6]); // Delay
    assert_eq!(p.config().reverb.mode, ReverbMode::Delay);

    p.gs_set(0x38, &[5]); // Flanger
    let c = p.config().chorus;
    assert_eq!(c.voices, 1);
    assert!(c.delay < 0.005 && c.feedback > 0.9);

    p.gs_set(0x50, &[4]); // Pan Delay 1
    let Variation::Delay(d) = p.config().variation else {
      panic!()
    };
    assert_eq!(d.taps[0].left, 0.0, "centre silent");
    assert!((d.taps[1].time - 0.25).abs() < 0.01, "left at 50 %");
    assert!((d.taps[2].time - 0.5).abs() < 0.01, "right at 100 %");
  }

  #[test]
  fn several_bytes_fill_consecutive_addresses() {
    let mut p = EffectParams::default();
    p.gs_set(0x33, &[10, 20]);
    assert_eq!(p.gs_reverb[3], 10);
    assert_eq!(p.gs_reverb[4], 20);
  }

  #[test]
  fn gm2_reverb_time_is_absolute() {
    let mut p = EffectParams::default();
    p.gm2_set(1, 1, 40);
    assert!((p.config().reverb.rt60 - 1.0).abs() < 1e-6);
    p.gm2_set(1, 0, 8); // plate
    assert_eq!(p.gs_reverb[1], 5);
  }

  #[test]
  fn xg_types_and_parameters() {
    let mut p = EffectParams::xg();
    let cfg = p.config();
    assert!(cfg.variation_first);
    assert!(cfg.insertion.is_none(), "insertion on no part by default");
    assert_eq!(cfg.variation_level, 0.0);

    p.xg_set(0x00, &[0x02, 0x00]); // Room 1
    p.xg_set(0x02, &[20]); // 2.3 s
    assert!((p.config().reverb.rt60 - 2.3).abs() < 1e-6);
    p.xg_set(0x00, &[0x00, 0x00]);
    assert_eq!(p.config().reverb_level, 0.0, "no effect");

    p.xg_set(0x20, &[0x43, 0x00]); // Flanger 1
    assert_eq!(p.config().chorus.voices, 1);

    // Variation: Echo in system connection, returned at 0 dB.
    p.xg_set(0x40, &[0x07, 0x00]);
    p.xg_set(0x5A, &[1]);
    p.xg_set(0x42, &[0x0D, 0x48]); // Lch delay 1 = 1736 → 173.6 ms
    let cfg = p.config();
    assert_eq!(cfg.variation_level, 1.0);
    let Variation::Delay(d) = cfg.variation else {
      panic!()
    };
    assert!((d.taps[0].time - 0.1736).abs() < 1e-6, "{:?}", d.taps[0]);

    // Insertion on part 3.
    p.xg_set(0x5A, &[0, 2]);
    assert_eq!(p.config().insertion.map(|i| i.0), Some(2));

    // Unsupported variation types are off.
    p.xg_set(0x40, &[0x49, 0x00]);
    assert_eq!(p.config().variation, Variation::Off);
  }
}
