//! Real-time playback of a sequence on the default output device, with
//! pause, seek and loop controls.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use ringbuf::HeapRb;
use ringbuf::traits::{Consumer, Observer, Producer, Split};

use super::device::OutputDevice;
use crate::midi::Sequence;
use crate::sequencer::Sequencer;
use crate::synth::Synth;

const RING_FRAMES: usize = 8_192; // ~185 ms at 44.1 kHz
const BLOCK_FRAMES: usize = 256;
const NO_SEEK: u64 = u64::MAX;

/// Settings for real-time playback.
#[derive(Clone, Copy, Debug)]
pub struct PlayOptions {
  /// Master gain (the CLI uses `0.8`).
  pub gain: f32,
  /// Seconds played after the last event so released notes ring out
  /// (not used between loop passes).
  pub tail_seconds: f32,
  /// Start position in seconds; loops return here too.
  pub start: f64,
  /// Loop from `start` to the end of the sequence (`Sequence::end`) until
  /// stopped.
  pub looping: bool,
}

impl Default for PlayOptions {
  fn default() -> Self {
    Self {
      gain: 0.8,
      tail_seconds: 3.0,
      start: 0.0,
      looping: false,
    }
  }
}

/// State shared between the controls, the render thread and the audio
/// callback.
struct Shared {
  paused: AtomicBool,
  looping: AtomicBool,
  stop: AtomicBool,
  /// Requested seek target (`f64` bits), or `NO_SEEK`.
  seek: AtomicU64,
  /// Set by the render thread after a seek: the callback drops the queued
  /// audio and clears it.
  flush: AtomicBool,
  /// Frames taken from the ring by the callback (played or dropped).
  played: AtomicU64,
  /// Song position of the frame being heard, seconds (`f64` bits).
  position: AtomicU64,
  /// The render thread has finished and the ring has drained.
  done: AtomicBool,
}

/// A sequence playing on the default output device. Dropping it stops
/// playback.
pub struct Player {
  shared: Arc<Shared>,
  duration: f64,
  stream: Option<cpal::Stream>,
  thread: Option<JoinHandle<()>>,
}

impl Player {
  /// Start playing `seq` and return immediately.
  pub fn start(seq: Sequence, opts: PlayOptions) -> Result<Self> {
    let device = OutputDevice::default_output(None)?;
    let sr = device.sample_rate();
    let duration = seq.duration;

    let shared = Arc::new(Shared {
      paused: AtomicBool::new(false),
      looping: AtomicBool::new(opts.looping),
      stop: AtomicBool::new(false),
      seek: AtomicU64::new(NO_SEEK),
      flush: AtomicBool::new(false),
      played: AtomicU64::new(0),
      position: AtomicU64::new(opts.start.max(0.0).to_bits()),
      done: AtomicBool::new(false),
    });

    let (prod, mut cons) = HeapRb::<f32>::new(RING_FRAMES * 2).split();

    let cb = shared.clone();
    let stream = device.start(move |out: &mut [f32]| {
      if cb.flush.load(Ordering::Acquire) {
        let n = cons.clear();
        cb.played.fetch_add(n as u64 / 2, Ordering::AcqRel);
        cb.flush.store(false, Ordering::Release);
      }
      if cb.paused.load(Ordering::Relaxed) {
        out.fill(0.0);
        return;
      }
      let n = cons.pop_slice(out);
      out[n..].fill(0.0);
      cb.played.fetch_add(n as u64 / 2, Ordering::AcqRel);
    })?;

    let th = shared.clone();
    let thread = thread::Builder::new()
      .name("rumpl-render".into())
      .spawn(move || render_thread(seq, sr, opts, prod, &th))?;

    Ok(Self {
      shared,
      duration,
      stream: Some(stream),
      thread: Some(thread),
    })
  }

  /// Length of the sequence (time of its last event), seconds.
  pub fn duration(&self) -> f64 {
    self.duration
  }

  /// Song position being heard, seconds.
  pub fn position(&self) -> f64 {
    f64::from_bits(self.shared.position.load(Ordering::Relaxed))
  }

  pub fn is_paused(&self) -> bool {
    self.shared.paused.load(Ordering::Relaxed)
  }

  pub fn pause(&self) {
    self.shared.paused.store(true, Ordering::Relaxed);
  }

  pub fn resume(&self) {
    self.shared.paused.store(false, Ordering::Relaxed);
  }

  /// Toggle pause; returns whether playback is now paused.
  pub fn toggle_pause(&self) -> bool {
    !self.shared.paused.fetch_xor(true, Ordering::Relaxed)
  }

  pub fn is_looping(&self) -> bool {
    self.shared.looping.load(Ordering::Relaxed)
  }

  pub fn set_looping(&self, looping: bool) {
    self.shared.looping.store(looping, Ordering::Relaxed);
  }

  /// Jump to `time` seconds (clamped to the sequence). Sounding notes are
  /// cut; controllers and programs are chased (see `Sequencer::seek`).
  pub fn seek(&self, time: f64) {
    let t = time.clamp(0.0, self.duration.max(0.0));
    self.shared.seek.store(t.to_bits(), Ordering::Relaxed);
  }

  /// Whether playback has reached the end (never, while looping).
  pub fn is_finished(&self) -> bool {
    self.shared.done.load(Ordering::Relaxed)
  }

  /// Block until playback has finished.
  pub fn wait(mut self) -> Result<()> {
    while !self.is_finished() {
      thread::sleep(Duration::from_millis(10));
    }
    self.join()
  }

  /// Stop playback now.
  pub fn stop(mut self) -> Result<()> {
    self.shared.stop.store(true, Ordering::Relaxed);
    self.join()
  }

  fn join(&mut self) -> Result<()> {
    self.shared.stop.store(true, Ordering::Relaxed);
    let res = match self.thread.take() {
      Some(t) => t.join().map_err(|_| anyhow!("render thread panicked")),
      None => Ok(()),
    };
    drop(self.stream.take());
    res
  }
}

impl Drop for Player {
  fn drop(&mut self) {
    let _ = self.join();
  }
}

/// Render `seq` into the ring until it ends (or forever while looping),
/// serving seek requests and publishing the audible position.
fn render_thread(
  seq: Sequence,
  sr: u32,
  opts: PlayOptions,
  mut prod: ringbuf::HeapProd<f32>,
  sh: &Shared,
) {
  let mut synth = Synth::new(sr as f32);
  synth.master_gain = opts.gain;
  let mut seqr = Sequencer::new(&seq, sr, opts.tail_seconds);
  let total = seqr.total_samples();
  let start = opts.start.clamp(0.0, seq.duration.max(0.0));
  if start > 0.0 {
    seqr.seek(&mut synth, start);
  }
  // A loop needs something to loop over.
  let can_loop = seq.end > start;

  let mut buf = vec![0.0f32; BLOCK_FRAMES * 2];
  // Frames pushed so far, and for each block in flight the frame count at
  // which it starts and its song position, to map played frames to song
  // time.
  let mut written: u64 = 0;
  let mut marks: VecDeque<(u64, u64)> = VecDeque::new();
  let publish =
    |secs: f64| sh.position.store(secs.to_bits(), Ordering::Relaxed);

  while !sh.stop.load(Ordering::Relaxed) {
    let played = sh.played.load(Ordering::Acquire);
    while marks.len() > 1 && marks[1].0 <= played {
      marks.pop_front();
    }
    if let Some(&(w, s)) = marks.front()
      && played >= w
    {
      publish((s + (played - w)) as f64 / sr as f64);
    }

    let req = sh.seek.swap(NO_SEEK, Ordering::Relaxed);
    if req != NO_SEEK {
      let t = f64::from_bits(req);
      seqr.seek(&mut synth, t);
      sh.flush.store(true, Ordering::Release);
      // The callback clears the ring on its next run (it keeps running
      // while paused); don't wait forever on a stalled device.
      let asked = Instant::now();
      while sh.flush.load(Ordering::Acquire)
        && asked.elapsed() < Duration::from_millis(500)
        && !sh.stop.load(Ordering::Relaxed)
      {
        thread::sleep(Duration::from_millis(1));
      }
      marks.clear();
      written = sh.played.load(Ordering::Acquire);
      publish(t);
      continue;
    }

    let looping = can_loop && sh.looping.load(Ordering::Relaxed);
    if looping && seqr.at_end() {
      seqr.rewind(&mut synth, start);
    }
    if !looping && seqr.position() >= total {
      // Everything is queued: wait for the device to play it.
      if played >= written {
        break;
      }
      thread::sleep(Duration::from_millis(5));
      continue;
    }
    if prod.vacant_len() < buf.len() {
      thread::sleep(Duration::from_millis(2));
      continue;
    }
    let frames = if looping {
      BLOCK_FRAMES
    } else {
      ((total - seqr.position()) as usize).min(BLOCK_FRAMES)
    };
    let slice = &mut buf[..frames * 2];
    marks.push_back((written, seqr.position()));
    seqr.render_block(&mut synth, slice);
    let pushed = prod.push_slice(slice);
    debug_assert_eq!(pushed, slice.len());
    written += frames as u64;
  }
  sh.done.store(true, Ordering::Relaxed);
}

/// Play `seq` in real time on the default audio output device.
///
/// Blocks until the sequence plus `tail_seconds` of release tail has
/// finished playing. `gain` scales the master output (the CLI uses `0.8`).
/// Requires the `play` feature. Use [`Player`] for pause, seek and loop.
pub fn play(seq: Sequence, gain: f32, tail_seconds: f32) -> Result<()> {
  let opts = PlayOptions {
    gain,
    tail_seconds,
    ..PlayOptions::default()
  };
  Player::start(seq, opts)?.wait()
}
