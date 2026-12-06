use crate::midi::{Event, Sequence};
use crate::synth::Synth;

/// Drives a `Synth` from a `Sequence` in fixed-size sample blocks.
pub struct Sequencer<'a> {
  seq: &'a Sequence,
  /// Index of the next pending event in `seq.events`.
  next: usize,
  /// Current sample-clock position (song time × sr).
  sample: u64,
  sr: f64,
  /// Total samples to render (last event time × sr + tail).
  total_samples: u64,
}

impl<'a> Sequencer<'a> {
  pub fn new(seq: &'a Sequence, sr: u32, tail_seconds: f32) -> Self {
    let total =
      ((seq.duration + tail_seconds as f64) * sr as f64).ceil() as u64;
    Self {
      seq,
      next: 0,
      sample: 0,
      sr: sr as f64,
      total_samples: total,
    }
  }

  pub fn total_samples(&self) -> u64 {
    self.total_samples
  }

  /// Current song position in samples.
  pub fn position(&self) -> u64 {
    self.sample
  }

  /// Current song position in seconds.
  pub fn time(&self) -> f64 {
    self.sample as f64 / self.sr
  }

  /// Whether the position has reached the sequence's musical end
  /// (`Sequence::end`) and every event has been dispatched.
  pub fn at_end(&self) -> bool {
    self.next >= self.seq.events.len()
      && self.sample as f64 >= self.seq.end * self.sr
  }

  /// Jump to `time` seconds: everything sounding is cut, the synth is reset
  /// to its power-on state, and every event before `time` except notes is
  /// replayed silently (programs, controllers, pitch bend, SysEx), so the
  /// song continues with the right sounds. Notes that started earlier are
  /// not resumed.
  pub fn seek(&mut self, synth: &mut Synth, time: f64) {
    let gain = synth.master_gain;
    *synth = Synth::new(synth.sr);
    synth.master_gain = gain;
    self.chase(synth, time);
  }

  /// Return to `time` for another pass of a loop: sounding notes are
  /// released (not cut), so their tails and the effects ring on into the
  /// next pass; the channels are reset and the events before `time` chased
  /// as in [`seek`](Self::seek).
  pub fn rewind(&mut self, synth: &mut Synth, time: f64) {
    synth.reset();
    self.chase(synth, time);
  }

  fn chase(&mut self, synth: &mut Synth, time: f64) {
    let time = time.clamp(0.0, self.seq.end.max(self.seq.duration));
    let target = (time * self.sr) as u64;
    self.next = 0;
    while let Some(ev) = self.seq.events.get(self.next) {
      if (ev.time * self.sr) as u64 >= target {
        break;
      }
      if !matches!(
        ev.event,
        Event::NoteOn { .. }
          | Event::NoteOff { .. }
          | Event::PolyPressure { .. }
      ) {
        apply(synth, &ev.event);
      }
      self.next += 1;
    }
    self.sample = target;
  }

  /// Render up to `frames` frames into `out` (interleaved stereo, length 2*frames),
  /// applying any events scheduled within that block. Returns the number of frames
  /// written (always == frames; partial-block handling is the caller's job).
  pub fn render_block(&mut self, synth: &mut Synth, out: &mut [f32]) -> usize {
    let frames = out.len() / 2;
    let block_end = self.sample + frames as u64;
    let mut cursor = 0usize; // frame within out

    while self.next < self.seq.events.len() {
      let ev = &self.seq.events[self.next];
      let ev_sample = (ev.time * self.sr) as u64;
      if ev_sample >= block_end {
        break;
      }
      let target_frame = if ev_sample <= self.sample {
        cursor
      } else {
        (ev_sample - self.sample) as usize
      }
      .min(frames);

      if target_frame > cursor {
        let slice = &mut out[cursor * 2..target_frame * 2];
        synth.render(slice);
        cursor = target_frame;
      }

      apply(synth, &ev.event);
      self.next += 1;
    }

    if cursor < frames {
      let slice = &mut out[cursor * 2..frames * 2];
      synth.render(slice);
    }

    self.sample = block_end;
    frames
  }
}

/// Dispatch one MIDI event to the synth.
pub fn apply(synth: &mut Synth, ev: &Event) {
  match *ev {
    Event::NoteOn {
      channel,
      note,
      velocity,
    } => synth.note_on(channel, note, velocity),
    Event::NoteOff {
      channel,
      note,
      velocity,
    } => synth.note_off_velocity(channel, note, velocity),
    Event::Cc { channel, cc, value } => {
      synth.control_change(channel, cc, value)
    }
    Event::Program { channel, program } => {
      synth.program_change(channel, program)
    }
    Event::PitchBend { channel, bend } => synth.pitch_bend(channel, bend),
    Event::ChannelPressure { channel, value } => {
      synth.channel_pressure(channel, value)
    }
    Event::PolyPressure {
      channel,
      note,
      value,
    } => synth.poly_pressure(channel, note, value),
    Event::SysEx(ref data) => synth.sysex(data),
    Event::EndOfTrack => {}
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::midi::TimedEvent;

  const SR: u32 = 44_100;

  fn seq(events: Vec<(f64, Event)>, end: f64) -> Sequence {
    let duration = events.last().map_or(0.0, |e| e.0);
    Sequence {
      events: events
        .into_iter()
        .map(|(time, event)| TimedEvent { time, event })
        .collect(),
      duration,
      end,
    }
  }

  fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
  }

  #[test]
  fn seek_chases_controllers_but_not_notes() {
    let s = seq(
      vec![
        (
          0.0,
          Event::Program {
            channel: 0,
            program: 40,
          },
        ),
        (
          0.0,
          Event::Cc {
            channel: 0,
            cc: 7,
            value: 50,
          },
        ),
        (
          0.1,
          Event::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
          },
        ),
        (
          0.5,
          Event::Cc {
            channel: 0,
            cc: 10,
            value: 0,
          },
        ),
        (
          2.0,
          Event::NoteOff {
            channel: 0,
            note: 60,
            velocity: 64,
          },
        ),
      ],
      2.0,
    );
    let mut synth = Synth::new(SR as f32);
    let mut q = Sequencer::new(&s, SR, 0.0);
    q.seek(&mut synth, 1.0);
    assert_eq!(q.position(), SR as u64);
    assert_eq!(synth.channels[0].program, 40);
    assert!((synth.channels[0].volume - 50.0 / 127.0).abs() < 1e-6);
    assert_eq!(synth.channels[0].pan, -1.0);
    // The note started before the seek point is not resumed.
    let mut out = vec![0.0; 2048];
    q.render_block(&mut synth, &mut out);
    assert_eq!(rms(&out), 0.0);
  }

  #[test]
  fn seeking_back_cuts_what_was_sounding() {
    let s = seq(
      vec![
        (
          0.0,
          Event::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
          },
        ),
        (
          0.5,
          Event::NoteOn {
            channel: 0,
            note: 64,
            velocity: 100,
          },
        ),
        (
          3.0,
          Event::NoteOff {
            channel: 0,
            note: 60,
            velocity: 64,
          },
        ),
      ],
      3.0,
    );
    let mut synth = Synth::new(SR as f32);
    let mut q = Sequencer::new(&s, SR, 0.0);
    let mut out = vec![0.0; 2 * SR as usize];
    q.render_block(&mut synth, &mut out);
    assert!(rms(&out) > 0.0);
    q.seek(&mut synth, 0.25);
    let mut out = vec![0.0; 1024];
    q.render_block(&mut synth, &mut out);
    assert_eq!(rms(&out), 0.0, "voices survived the seek");
  }

  #[test]
  fn rewind_replays_from_the_start() {
    let s = seq(
      vec![
        (
          0.0,
          Event::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
          },
        ),
        (
          0.4,
          Event::NoteOff {
            channel: 0,
            note: 60,
            velocity: 64,
          },
        ),
      ],
      0.5,
    );
    let mut synth = Synth::new(SR as f32);
    let mut q = Sequencer::new(&s, SR, 0.0);
    let mut out = vec![0.0; 512];
    while !q.at_end() {
      q.render_block(&mut synth, &mut out);
    }
    assert!(q.time() >= 0.5);
    q.rewind(&mut synth, 0.0);
    assert_eq!(q.position(), 0);
    let mut out = vec![0.0; 1024];
    q.render_block(&mut synth, &mut out);
    assert!(rms(&out) > 0.0, "nothing plays after the rewind");
  }
}
