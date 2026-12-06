/// Which parameter number data entry (CC6/38/96/97) currently addresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
  None,
  Rpn(u8, u8),
  Nrpn(u8, u8),
}

/// Per-key overrides on a drum channel (GS/XG drum-instrument NRPNs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrumNote {
  /// Pitch offset in semitones (coarse + fine).
  pub pitch: f32,
  /// Level multiplier (NRPN 26 / 0x1A: value / 127).
  pub level: f32,
  /// Absolute pan −1..1 replacing the kit position; `None` = kit default;
  /// `Some(f32::NAN)` = random per hit (GS value 0).
  pub pan: Option<f32>,
  /// Reverb and chorus send multipliers (value / 127).
  pub reverb: f32,
  pub chorus: f32,
}

impl Default for DrumNote {
  fn default() -> Self {
    Self {
      pitch: 0.0,
      level: 1.0,
      pan: None,
      reverb: 1.0,
      chorus: 1.0,
    }
  }
}

#[derive(Clone, Debug)]
pub struct Channel {
  pub program: u8,
  pub volume: f32,     // CC7 0..1
  pub expression: f32, // CC11 0..1
  pub pan: f32,        // -1 (L) .. 1 (R)
  pub mod_wheel: f32,  // CC1 0..1
  pub reverb: f32,     // CC91 reverb send 0..1
  pub chorus: f32,     // CC93 chorus send 0..1
  pub delay: f32,      // CC94 delay / variation send 0..1
  pub sustain: bool,   // CC64
  pub sostenuto: bool, // CC66
  pub soft: bool,      // CC67
  pub pitch_bend: f32, // -1..1 (semitones range applied separately)
  /// Channel pressure (aftertouch) 0..1.
  pub pressure: f32,
  /// Breath controller (CC2) 0..1; `None` until the file first sends a
  /// non-zero value, so a stray reset to 0 doesn't silence the winds.
  pub breath: Option<f32>,
  /// Foot controller (CC4) 0..1. On a drum channel it is the hi-hat pedal
  /// (electronic-kit convention: 0 open, 1 closed).
  pub foot: f32,
  /// CC65 portamento switch and CC5 portamento time (0..127).
  pub portamento: bool,
  pub portamento_time: u8,
  /// CC84 portamento control: the next note glides from this key.
  pub portamento_from: Option<u8>,
  /// Most recent note-on key (portamento source).
  pub last_note: Option<u8>,
  /// Mono mode (CC126) vs poly (CC127).
  pub mono: bool,
  /// Keys held down in mono mode, oldest first, with their velocity.
  pub held_keys: Vec<(u8, u8)>,
  /// Sound controllers CC71–78 (GS NRPN 1/xx alias them), 64 = neutral.
  pub resonance: u8,
  pub release: u8,
  pub attack: u8,
  pub brightness: u8,
  pub decay: u8,
  pub vibrato_rate: u8,
  pub vibrato_depth: u8,
  pub vibrato_delay: u8,
  /// True for a rhythm channel: channel 10 by default, or switched by bank
  /// select (MSB 120/126/127) or GS/XG SysEx.
  pub is_drums: bool,
  pub bank_msb: u8,
  pub bank_lsb: u8,
  /// Bank (MSB, LSB) latched by the last program change: selects GS / GM2
  /// variation tones.
  pub bank: (u8, u8),
  /// Parameter-number selection and the RPN values (14-bit).
  pub param: Param,
  pub rpn_msb: u8,
  pub rpn_lsb: u8,
  pub nrpn_msb: u8,
  pub nrpn_lsb: u8,
  /// RPN 0: pitch-bend range (MSB semitones, LSB cents).
  pub bend_range_raw: u16,
  /// RPN 1: channel fine tuning, 8192 = centre, ±100 cents.
  pub fine_tune_raw: u16,
  /// RPN 2: channel coarse tuning, MSB 64 = centre, semitones.
  pub coarse_tune_raw: u16,
  /// RPN 5: modulation depth range (MSB semitones, LSB 128ths of 100 cents).
  pub mod_depth_raw: u16,
  /// Synth-wide tuning (master tune / key shift SysEx), semitones; copied
  /// into every channel so voices only need their channel.
  pub master_tune: f32,
  /// Per-key drum overrides.
  pub drum_notes: Box<[DrumNote; 128]>,
}

/// Default modulation depth range (GM2): 50 cents. The voices' built-in
/// mod-wheel vibrato depths are calibrated to it.
const DEFAULT_MOD_DEPTH_CENTS: f32 = 50.0;

impl Channel {
  pub fn new(index: u8) -> Self {
    Self {
      program: 0,
      volume: 100.0 / 127.0,
      expression: 1.0,
      pan: 0.0,
      mod_wheel: 0.0,
      // GM2 / GS default reverb send.
      reverb: 40.0 / 127.0,
      chorus: 0.0,
      delay: 0.0,
      sustain: false,
      sostenuto: false,
      soft: false,
      pitch_bend: 0.0,
      pressure: 0.0,
      breath: None,
      foot: 0.0,
      portamento: false,
      portamento_time: 0,
      portamento_from: None,
      last_note: None,
      mono: false,
      held_keys: Vec::new(),
      resonance: 64,
      release: 64,
      attack: 64,
      brightness: 64,
      decay: 64,
      vibrato_rate: 64,
      vibrato_depth: 64,
      vibrato_delay: 64,
      is_drums: index == 9,
      bank_msb: 0,
      bank_lsb: 0,
      bank: (0, 0),
      param: Param::None,
      rpn_msb: 0x7F,
      rpn_lsb: 0x7F,
      nrpn_msb: 0x7F,
      nrpn_lsb: 0x7F,
      bend_range_raw: 2 << 7,
      fine_tune_raw: 8192,
      coarse_tune_raw: 64 << 7,
      mod_depth_raw: 64,
      master_tune: 0.0,
      drum_notes: Box::new([DrumNote::default(); 128]),
    }
  }

  /// The melodic patch of the current program and bank.
  pub fn patch(&self) -> crate::synth::patches::Patch {
    crate::synth::patches::bank_patch(self.program, self.bank.0, self.bank.1)
  }

  /// Combined linear gain from CC7 × CC11. MIDI volume and expression are
  /// specified as 40·log10(v/127) dB (GM2 / RP-036), i.e. a squared curve;
  /// it is normalised so the default volume (100) keeps its old level.
  pub fn gain(&self) -> f32 {
    let g = self.volume * self.expression;
    g * g * (127.0 / 100.0)
  }

  /// Pitch-bend range in semitones (RPN 0).
  pub fn bend_range(&self) -> f32 {
    (self.bend_range_raw >> 7) as f32
      + (self.bend_range_raw & 0x7F) as f32 / 100.0
  }

  /// Channel tuning (RPN 1 + RPN 2 + master tune), semitones.
  pub fn tuning(&self) -> f32 {
    let fine = (self.fine_tune_raw as f32 - 8192.0) / 8192.0;
    let coarse = (self.coarse_tune_raw >> 7) as f32 - 64.0;
    fine + coarse + self.master_tune
  }

  /// Total pitch offset of the channel in semitones: pitch bend plus tuning.
  /// Rhythm channels ignore tuning (GM2).
  pub fn bend_semitones(&self) -> f32 {
    let bend = self.pitch_bend * self.bend_range();
    if self.is_drums {
      bend
    } else {
      bend + self.tuning()
    }
  }

  /// Vibrato amount from the mod wheel and pressure, scaled by the
  /// modulation depth range (RPN 5) so that 1.0 is the voices' default
  /// full-wheel depth.
  pub fn modulation(&self, pressure: f32) -> f32 {
    let depth = (self.mod_depth_raw >> 7) as f32 * 100.0
      + (self.mod_depth_raw & 0x7F) as f32 * 100.0 / 128.0;
    let amount = (self.mod_wheel + 0.5 * pressure).min(1.0);
    amount * depth / DEFAULT_MOD_DEPTH_CENTS
  }

  /// Reset controllers as RP-015 specifies (CC121): modulation, expression,
  /// pedals, parameter selection, pitch bend and pressure. Volume, pan,
  /// effect sends, bank, program and sound controllers stay.
  pub fn reset_controllers(&mut self) {
    self.mod_wheel = 0.0;
    self.expression = 1.0;
    self.sustain = false;
    self.portamento = false;
    self.sostenuto = false;
    self.soft = false;
    self.param = Param::None;
    self.rpn_msb = 0x7F;
    self.rpn_lsb = 0x7F;
    self.nrpn_msb = 0x7F;
    self.nrpn_lsb = 0x7F;
    self.pitch_bend = 0.0;
    self.pressure = 0.0;
  }
}

/// A sound controller value (64 = neutral) as an exponential factor spanning
/// `octaves` either way.
pub fn sc_factor(value: u8, octaves: f32) -> f32 {
  2f32.powf((value as f32 - 64.0) / 64.0 * octaves)
}

/// Time scale of the attack/decay/release sound controllers: 1/8 … 8×.
pub fn sc_time(value: u8) -> f32 {
  sc_factor(value, 3.0)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn rpn_defaults_and_tuning() {
    let mut ch = Channel::new(0);
    assert_eq!(ch.bend_range(), 2.0);
    assert_eq!(ch.tuning(), 0.0);
    assert!((ch.modulation(0.0)).abs() < 1e-6);
    ch.mod_wheel = 1.0;
    assert!((ch.modulation(0.0) - 1.0).abs() < 1e-6);
    ch.bend_range_raw = (12 << 7) | 50;
    assert!((ch.bend_range() - 12.5).abs() < 1e-6);
    ch.coarse_tune_raw = 62 << 7;
    ch.fine_tune_raw = 8192 + 4096;
    assert!((ch.tuning() - -1.5).abs() < 1e-6);
  }

  #[test]
  fn volume_curve_is_squared() {
    let mut ch = Channel::new(0);
    let full = ch.gain();
    assert!((full - 100.0 / 127.0).abs() < 1e-6, "default level kept");
    ch.volume /= 2.0;
    assert!((ch.gain() / full - 0.25).abs() < 1e-6);
  }
}
