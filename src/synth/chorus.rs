//! The global chorus (CC93 send bus), modelled on the GM2 default chorus
//! (Roland "Chorus 3": a slow, fairly deep three-voice chorus with a little
//! feedback). Each side reads three modulated taps of its own delay line at
//! its own delays, and the right side's LFOs run a quarter period behind the
//! left's, which spreads the chorus across the stereo field. Deterministic.
//!
//! [`ChorusSettings`] reshape it for the other GS / XG / GM2 chorus types:
//! fewer voices, a short delay and strong feedback make a flanger; no
//! modulation makes a short delay.

use crate::synth::reverb::InputFilter;
use crate::synth::waveguide::Delay;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Centre delay of the default chorus (s).
const CENTRE: f32 = 0.0155;
/// Offsets of the three voices from the centre delay, left and right (s):
/// 11.3/14.7/18.1 ms and 12.9/16.3/19.7 ms by default.
const OFFSETS: [[f32; 3]; 2] =
  [[-0.0042, -0.0008, 0.0026], [-0.0026, 0.0008, 0.0042]];
/// Delay sweep, peak (s).
const DEPTH: f32 = 0.0021;
/// LFO rates of the three voices (Hz).
const RATE: [f32; 3] = [0.41, 0.53, 0.67];
/// Feedback from the mixed taps into the delay line.
const FEEDBACK: f32 = 0.08;
/// Output level of the wet signal per unit of send.
const WET: f32 = 0.7;
/// Longest centre delay plus sweep the lines hold (s).
const MAX_DELAY: f32 = 0.1;

/// Shape of the chorus. `Default` is the GM2/GS default (Chorus 3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChorusSettings {
  /// Voices per side: 3 (chorus), 2, or 1 (flanger, short delay).
  pub voices: usize,
  /// Centre delay, s.
  pub delay: f32,
  /// Scale of the voices' offsets from the centre delay.
  pub spread: f32,
  /// Delay sweep, peak, s.
  pub depth: f32,
  /// LFO rate as a multiple of the default rates (0.41/0.53/0.67 Hz);
  /// 0 = static.
  pub rate: f32,
  /// Feedback, −0.95..0.95.
  pub feedback: f32,
  /// Input low-pass (GS pre-LPF), Hz; 0 = off.
  pub lowpass_hz: f32,
}

impl Default for ChorusSettings {
  fn default() -> Self {
    Self {
      voices: 3,
      delay: CENTRE,
      spread: 1.0,
      depth: DEPTH,
      rate: 1.0,
      feedback: FEEDBACK,
      lowpass_hz: 0.0,
    }
  }
}

pub struct Chorus {
  sr: f32,
  settings: ChorusSettings,
  input: [InputFilter; 2],
  lines: [Delay; 2],
  phase: [f32; 3],
  inc: [f32; 3],
  base: [[f32; 3]; 2],
  depth: f32,
  /// Taps used (indices into the three voices) and their normalisation.
  taps: &'static [usize],
  norm: f32,
  feedback: f32,
  /// Samples since the send last carried signal; the effect is skipped once
  /// its delay lines have emptied.
  quiet: usize,
  tail: usize,
}

impl Chorus {
  pub fn new(sr: f32) -> Self {
    let max = MAX_DELAY * sr + 8.0;
    let mut c = Self {
      sr,
      settings: ChorusSettings::default(),
      input: [InputFilter::default(); 2],
      lines: [Delay::new(max), Delay::new(max)],
      phase: [0.0, 0.33, 0.67],
      inc: [0.0; 3],
      base: [[0.0; 3]; 2],
      depth: 0.0,
      taps: &[0, 1, 2],
      norm: 0.0,
      feedback: 0.0,
      quiet: usize::MAX,
      tail: 0,
    };
    c.configure(&ChorusSettings::default());
    c
  }

  pub fn settings(&self) -> &ChorusSettings {
    &self.settings
  }

  pub fn configure(&mut self, s: &ChorusSettings) {
    let sr = self.sr;
    let depth = s.depth.clamp(0.0, 0.02);
    let lo = 2.0 / sr + depth;
    let hi = MAX_DELAY - depth;
    self.base = OFFSETS.map(|side| {
      side.map(|off| (s.delay + s.spread * off).clamp(lo, hi) * sr)
    });
    self.depth = depth * sr;
    self.inc = RATE.map(|r| r * s.rate.max(0.0) / sr);
    const ONE: &[usize] = &[1];
    const TWO: &[usize] = &[0, 2];
    const THREE: &[usize] = &[0, 1, 2];
    (self.taps, self.norm) = match s.voices {
      0 | 1 => (ONE, 1.0),
      2 => (TWO, std::f32::consts::FRAC_1_SQRT_2),
      _ => (THREE, 0.577_350_3),
    };
    self.feedback = s.feedback.clamp(-0.95, 0.95);
    self.input = [InputFilter::new(s.lowpass_hz, 0.0, sr); 2];
    // Ring until the feedback has decayed by 80 dB.
    let longest = self.base[1][2] + self.depth + 8.0;
    let fb = self.feedback.abs().max(1e-3);
    let passes = (-9.2 / fb.ln()).ceil().max(4.0);
    self.tail = (longest * passes) as usize;
    self.settings = *s;
  }

  /// Run the interleaved stereo `send` bus through the chorus and add the
  /// wet signal to `out`.
  pub fn process(&mut self, send: &[f32], out: &mut [f32]) {
    if send.iter().any(|&x| x != 0.0) {
      self.quiet = 0;
    } else if self.quiet >= self.tail {
      return;
    }
    for (x, o) in send.as_chunks::<2>().0.iter().zip(out.chunks_exact_mut(2)) {
      let mut wet = [0.0f32; 2];
      for &v in self.taps {
        let ph = self.phase[v] * TAU;
        for (side, w) in wet.iter_mut().enumerate() {
          let lfo = (ph + side as f32 * FRAC_PI_2).sin();
          *w += self.lines[side].read(self.base[side][v] + self.depth * lfo);
        }
      }
      for v in 0..3 {
        self.phase[v] += self.inc[v];
        if self.phase[v] >= 1.0 {
          self.phase[v] -= 1.0;
        }
      }
      for side in 0..2 {
        // The taps are largely uncorrelated: normalise their power.
        let w = wet[side] * self.norm;
        let input = if self.input[side].is_off() {
          x[side]
        } else {
          self.input[side].process(x[side])
        };
        self.lines[side].write(input + self.feedback * w);
        o[side] += WET * w;
      }
    }
    self.quiet = self.quiet.saturating_add(send.len() / 2);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn chorus_is_silent_without_send_and_wet_with_it() {
    let sr = 44_100.0;
    let mut c = Chorus::new(sr);
    let zeros = vec![0.0; 1024];
    let mut out = vec![0.0; 1024];
    c.process(&zeros, &mut out);
    assert!(out.iter().all(|&x| x == 0.0));

    // A sine through the chorus comes out delayed, at a comparable level,
    // and different on the two sides.
    let n = 8192;
    let send: Vec<f32> = (0..n)
      .flat_map(|i| {
        let s = (TAU * 440.0 * i as f32 / sr).sin();
        [s, s]
      })
      .collect();
    let mut out = vec![0.0; 2 * n];
    c.process(&send, &mut out);
    let tail = &out[2 * 4096..];
    let rms =
      (tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32).sqrt();
    assert!(rms > 0.1 && rms < 1.0, "wet rms {rms}");
    let diff: f32 = tail.chunks(2).map(|f| (f[0] - f[1]).abs()).sum();
    assert!(diff > 1.0, "left and right are identical");
  }
}
