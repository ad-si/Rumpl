//! The global chorus (CC93 send bus), modelled on the GM2 default chorus
//! (Roland "Chorus 3": a slow, fairly deep three-voice chorus with a little
//! feedback). Each side reads three modulated taps of its own delay line at
//! its own delays, and the right side's LFOs run a quarter period behind the
//! left's, which spreads the chorus across the stereo field. Deterministic.

use crate::synth::waveguide::Delay;
use std::f32::consts::{FRAC_PI_2, TAU};

const FRAC_1_SQRT_3: f32 = 0.577_350_3;

/// Centre delays of the three voices, left and right (s).
const BASE: [[f32; 3]; 2] =
  [[0.0113, 0.0147, 0.0181], [0.0129, 0.0163, 0.0197]];
/// Delay sweep, peak (s).
const DEPTH: f32 = 0.0021;
/// LFO rates of the three voices (Hz).
const RATE: [f32; 3] = [0.41, 0.53, 0.67];
/// Feedback from the mixed taps into the delay line.
const FEEDBACK: f32 = 0.08;
/// Output level of the wet signal per unit of send.
const WET: f32 = 0.7;

pub struct Chorus {
  lines: [Delay; 2],
  phase: [f32; 3],
  inc: [f32; 3],
  base: [[f32; 3]; 2],
  depth: f32,
  /// Samples since the send last carried signal; the effect is skipped once
  /// its delay lines have emptied.
  quiet: usize,
  tail: usize,
}

impl Chorus {
  pub fn new(sr: f32) -> Self {
    let max = (BASE[1][2] + DEPTH) * sr + 8.0;
    Self {
      lines: [Delay::new(max), Delay::new(max)],
      phase: [0.0, 0.33, 0.67],
      inc: RATE.map(|r| r / sr),
      base: BASE.map(|side| side.map(|b| b * sr)),
      depth: DEPTH * sr,
      quiet: usize::MAX,
      tail: (4.0 * max) as usize,
    }
  }

  /// Run the interleaved stereo `send` bus through the chorus and add the
  /// wet signal to `out`.
  pub fn process(&mut self, send: &[f32], out: &mut [f32]) {
    if send.iter().any(|&x| x != 0.0) {
      self.quiet = 0;
    } else if self.quiet >= self.tail {
      return;
    }
    for (x, o) in send.chunks_exact(2).zip(out.chunks_exact_mut(2)) {
      let mut wet = [0.0f32; 2];
      for v in 0..3 {
        let ph = self.phase[v] * TAU;
        for (side, w) in wet.iter_mut().enumerate() {
          let lfo = (ph + side as f32 * FRAC_PI_2).sin();
          *w += self.lines[side].read(self.base[side][v] + self.depth * lfo);
        }
        self.phase[v] += self.inc[v];
        if self.phase[v] >= 1.0 {
          self.phase[v] -= 1.0;
        }
      }
      for side in 0..2 {
        // The taps are largely uncorrelated: normalise their power.
        let w = wet[side] * FRAC_1_SQRT_3;
        self.lines[side].write(x[side] + FEEDBACK * w);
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
