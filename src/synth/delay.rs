//! The delay send effect (CC94): the GS delay (SC-88 and later) and the XG
//! variation delay types.
//!
//! Two delay lines, each fed from the left, right or mono input, with a
//! feedback path from a tap of one line into the same or the other line
//! (cross delay), damped by a low-pass, and up to four output taps placed
//! anywhere in the stereo field. The GS delay is one line with centre, left
//! and right taps and feedback from the centre tap; XG Delay L,R and Echo
//! use one line per side; Cross Delay feeds each line into the other.
//! Deterministic.

use crate::synth::reverb::InputFilter;
use crate::synth::waveguide::Delay as Line;

/// Longest delay a line holds (s): GS 1 s, XG 715 ms.
const MAX_DELAY: f32 = 1.0;
/// Output level of a full-level tap per unit of send.
const WET: f32 = 0.6;

/// What feeds a delay line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
  Off,
  Mono,
  Left,
  Right,
}

/// A feedback path: the signal `time` seconds back in line `from` is fed,
/// scaled by `gain`, into line `into`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feedback {
  pub from: usize,
  pub time: f32,
  pub gain: f32,
  pub into: usize,
}

/// An output tap: line `line` read `time` seconds back, added to the left
/// and right outputs at `left` / `right`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tap {
  pub line: usize,
  pub time: f32,
  pub left: f32,
  pub right: f32,
}

const NO_TAP: Tap = Tap {
  line: 0,
  time: 0.0,
  left: 0.0,
  right: 0.0,
};

const NO_FEEDBACK: Feedback = Feedback {
  from: 0,
  time: 0.0,
  gain: 0.0,
  into: 0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DelaySettings {
  pub input: [Input; 2],
  pub feedback: [Feedback; 2],
  pub taps: [Tap; 4],
  /// Corner of the low-pass in the feedback path, Hz; 0 = off.
  pub damp_hz: f32,
  /// Input low-pass (GS pre-LPF, XG LPF), Hz; 0 = off.
  pub lowpass_hz: f32,
  /// Input high-pass (XG HPF), Hz; 0 = off.
  pub highpass_hz: f32,
}

impl Default for DelaySettings {
  /// GS Delay 1: 340 ms in the centre, feedback +16.
  fn default() -> Self {
    gs_delay(0.34, 0.04, 0.04, [1.0, 0.0, 0.0], 0.3, 0.0)
  }
}

/// A GS-style delay: centre time `tc`, left/right times as ratios of it
/// (capped at 1 s), centre/left/right levels (0..1) and the feedback from
/// the centre tap.
pub fn gs_delay(
  tc: f32,
  ratio_l: f32,
  ratio_r: f32,
  levels: [f32; 3],
  feedback: f32,
  lowpass_hz: f32,
) -> DelaySettings {
  let tl = (tc * ratio_l).min(MAX_DELAY);
  let tr = (tc * ratio_r).min(MAX_DELAY);
  DelaySettings {
    input: [Input::Mono, Input::Off],
    feedback: [
      Feedback {
        from: 0,
        time: tc,
        gain: feedback,
        into: 0,
      },
      NO_FEEDBACK,
    ],
    taps: [
      Tap {
        line: 0,
        time: tc,
        left: levels[0],
        right: levels[0],
      },
      Tap {
        line: 0,
        time: tl,
        left: levels[1],
        right: 0.0,
      },
      Tap {
        line: 0,
        time: tr,
        left: 0.0,
        right: levels[2],
      },
      NO_TAP,
    ],
    damp_hz: 0.0,
    lowpass_hz,
    highpass_hz: 0.0,
  }
}

impl DelaySettings {
  /// Two independent lines, left and right, each with its own output tap
  /// and feedback delay (XG Delay L,R; Echo uses two taps per side).
  pub fn stereo(
    taps: [Tap; 4],
    feedback: [(f32, f32); 2],
    damp_hz: f32,
  ) -> DelaySettings {
    DelaySettings {
      input: [Input::Left, Input::Right],
      feedback: [
        Feedback {
          from: 0,
          time: feedback[0].0,
          gain: feedback[0].1,
          into: 0,
        },
        Feedback {
          from: 1,
          time: feedback[1].0,
          gain: feedback[1].1,
          into: 1,
        },
      ],
      taps,
      damp_hz,
      lowpass_hz: 0.0,
      highpass_hz: 0.0,
    }
  }

  /// A tap of `line` at `time` to the left (`side` 0) or right (1).
  pub fn tap(line: usize, time: f32, side: usize, level: f32) -> Tap {
    Tap {
      line,
      time,
      left: if side == 0 { level } else { 0.0 },
      right: if side == 1 { level } else { 0.0 },
    }
  }

  pub const NO_TAP: Tap = NO_TAP;
}

pub struct Delay {
  sr: f32,
  settings: DelaySettings,
  lines: [Line; 2],
  input: InputFilter,
  /// Feedback path low-pass pole and states.
  damp: f32,
  lp: [f32; 2],
  quiet: usize,
  tail: usize,
}

impl Delay {
  pub fn new(sr: f32) -> Self {
    let cap = MAX_DELAY * sr + 8.0;
    let mut d = Self {
      sr,
      settings: DelaySettings::default(),
      lines: [Line::new(cap), Line::new(cap)],
      input: InputFilter::default(),
      damp: 0.0,
      lp: [0.0; 2],
      quiet: usize::MAX,
      tail: 0,
    };
    d.configure(&DelaySettings::default());
    d
  }

  pub fn settings(&self) -> &DelaySettings {
    &self.settings
  }

  pub fn configure(&mut self, s: &DelaySettings) {
    let sr = self.sr;
    let clamp_time = |t: f32| t.clamp(2.0 / sr, MAX_DELAY);
    let mut s = *s;
    for f in s.feedback.iter_mut() {
      f.time = clamp_time(f.time);
      f.gain = f.gain.clamp(-0.95, 0.95);
      f.from = f.from.min(1);
      f.into = f.into.min(1);
    }
    for t in s.taps.iter_mut() {
      t.time = clamp_time(t.time);
      t.line = t.line.min(1);
    }
    self.input = InputFilter::new(s.lowpass_hz, s.highpass_hz, sr);
    self.damp = if s.damp_hz > 0.0 && s.damp_hz < 0.45 * sr {
      (-std::f32::consts::TAU * s.damp_hz / sr).exp()
    } else {
      0.0
    };
    // Ring until the slowest-decaying loop has fallen by 80 dB.
    let mut tail = MAX_DELAY;
    for f in &s.feedback {
      let g = f.gain.abs();
      if g > 1e-3 {
        tail = tail.max(f.time * (-9.2 / g.ln()).ceil() + MAX_DELAY);
      }
    }
    self.tail = (tail * sr) as usize;
    self.settings = s;
  }

  /// Run the interleaved stereo `send` bus through the delay and add the
  /// wet signal to `out`.
  pub fn process(&mut self, send: &[f32], out: &mut [f32]) {
    if send.iter().any(|&x| x != 0.0) {
      self.quiet = 0;
    } else if self.quiet >= self.tail {
      return;
    }
    let sr = self.sr;
    let s = self.settings;
    let filtered = !self.input.is_off();
    for (x, o) in send.as_chunks::<2>().0.iter().zip(out.chunks_exact_mut(2)) {
      let (mut l, mut r) = (x[0], x[1]);
      if filtered {
        // One filter on the mono sum is enough for the GS delay; stereo
        // XG types filter both sides alike.
        let m = 0.5 * (l + r);
        let f = self.input.process(m);
        l += f - m;
        r += f - m;
      }
      let mut wet = [0.0f32; 2];
      for t in &s.taps {
        if t.left != 0.0 || t.right != 0.0 {
          let v = self.lines[t.line].read(t.time * sr);
          wet[0] += v * t.left;
          wet[1] += v * t.right;
        }
      }
      let mut fb = [0.0f32; 2];
      for (k, f) in s.feedback.iter().enumerate() {
        if f.gain != 0.0 {
          let mut v = self.lines[f.from].read(f.time * sr);
          if self.damp != 0.0 {
            self.lp[k] = v + self.damp * (self.lp[k] - v);
            v = self.lp[k];
          }
          fb[f.into] += v * f.gain;
        }
      }
      for (i, line) in self.lines.iter_mut().enumerate() {
        let input = match s.input[i] {
          Input::Off => 0.0,
          Input::Mono => 0.5 * (l + r),
          Input::Left => l,
          Input::Right => r,
        };
        line.write(input + fb[i]);
      }
      o[0] += WET * wet[0];
      o[1] += WET * wet[1];
    }
    self.quiet = self.quiet.saturating_add(send.len() / 2);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const SR: f32 = 44_100.0;

  fn impulse(d: &mut Delay, secs: f32) -> Vec<f32> {
    let n = (secs * SR) as usize;
    let mut send = vec![0.0; 2 * n];
    send[0] = 1.0;
    send[1] = 1.0;
    let mut out = vec![0.0; 2 * n];
    d.process(&send, &mut out);
    out
  }

  /// Frames where |sample| on `side` exceeds `thr`, collapsed to onsets.
  fn echoes(out: &[f32], side: usize, thr: f32) -> Vec<f32> {
    let mut t = Vec::new();
    let mut last = -1.0f32;
    for (i, f) in out.chunks(2).enumerate() {
      let time = i as f32 / SR;
      if f[side].abs() > thr && time - last > 0.01 {
        t.push(time);
        last = time;
      }
    }
    t
  }

  #[test]
  fn gs_delay_repeats_at_the_centre_time() {
    let mut d = Delay::new(SR);
    let out = impulse(&mut d, 1.2);
    let e = echoes(&out, 0, 1e-3);
    assert!(e.len() >= 3, "echoes {e:?}");
    for (k, t) in e.iter().take(3).enumerate() {
      let want = 0.34 * (k + 1) as f32;
      assert!((t - want).abs() < 0.002, "echo {k} at {t}, want {want}");
    }
  }

  #[test]
  fn pan_delay_alternates_sides() {
    // GS Pan Delay 1: 500 ms centre (silent), left at 50 %, right at 100 %.
    let mut d = Delay::new(SR);
    d.configure(&gs_delay(
      0.5,
      0.5,
      1.0,
      [0.0, 125.0 / 127.0, 60.0 / 127.0],
      0.2,
      0.0,
    ));
    let out = impulse(&mut d, 1.2);
    let l = echoes(&out, 0, 1e-3);
    let r = echoes(&out, 1, 1e-3);
    assert!((l[0] - 0.25).abs() < 0.002, "left {l:?}");
    assert!((r[0] - 0.5).abs() < 0.002, "right {r:?}");
  }

  #[test]
  fn cross_delay_bounces_between_lines() {
    let mut s = DelaySettings::stereo(
      [
        DelaySettings::tap(0, 0.1, 1, 1.0),
        DelaySettings::tap(1, 0.15, 0, 1.0),
        NO_TAP,
        NO_TAP,
      ],
      [(0.1, 0.5), (0.15, 0.5)],
      0.0,
    );
    s.input = [Input::Mono, Input::Off];
    s.feedback[0].into = 1;
    s.feedback[1].into = 0;
    let mut d = Delay::new(SR);
    d.configure(&s);
    let out = impulse(&mut d, 0.6);
    // Line 0 (fed by the input) → right after 100 ms; its feedback enters
    // line 1, which reaches the left 150 ms later.
    let r = echoes(&out, 1, 1e-3);
    let l = echoes(&out, 0, 1e-3);
    assert!((r[0] - 0.1).abs() < 0.002, "right {r:?}");
    assert!((l[0] - 0.25).abs() < 0.002, "left {l:?}");
  }

  #[test]
  fn silent_without_send() {
    let mut d = Delay::new(SR);
    let send = vec![0.0; 2048];
    let mut out = vec![0.0; 2048];
    d.process(&send, &mut out);
    assert!(out.iter().all(|&x| x == 0.0));
  }
}
