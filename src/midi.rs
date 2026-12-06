use anyhow::{Context, Result, anyhow};
use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};

#[derive(Clone, Debug)]
pub enum Event {
  NoteOn {
    channel: u8,
    note: u8,
    velocity: u8,
  },
  /// `velocity` is the release velocity (64 when the file sends none).
  NoteOff {
    channel: u8,
    note: u8,
    velocity: u8,
  },
  Cc {
    channel: u8,
    cc: u8,
    value: u8,
  },
  Program {
    channel: u8,
    program: u8,
  },
  PitchBend {
    channel: u8,
    bend: f32,
  },
  /// Channel pressure (aftertouch), 0..127.
  ChannelPressure {
    channel: u8,
    value: u8,
  },
  /// Polyphonic key pressure, 0..127.
  PolyPressure {
    channel: u8,
    note: u8,
    value: u8,
  },
  /// A complete system-exclusive message, without the leading 0xF0 and the
  /// trailing 0xF7.
  SysEx(Vec<u8>),
  EndOfTrack,
}

#[derive(Clone, Debug)]
pub struct TimedEvent {
  /// Absolute time in seconds from the start of the song.
  pub time: f64,
  pub event: Event,
}

pub struct Sequence {
  pub events: Vec<TimedEvent>,
  /// Time of the last event, seconds.
  pub duration: f64,
  /// Musical end: the latest End-of-Track, at least `duration`. Playback
  /// loops here.
  pub end: f64,
}

/// Read and parse a Standard MIDI File into a [`Sequence`].
///
/// All tracks are merged and event times are converted to seconds using the
/// file's tempo map.
pub fn load(path: &std::path::Path) -> Result<Sequence> {
  let bytes = std::fs::read(path)
    .with_context(|| format!("reading {}", path.display()))?;
  parse(&bytes)
}

/// Per-channel usage summary derived from a parsed file.
#[derive(Clone, Debug)]
pub struct ChannelInfo {
  /// 0-based MIDI channel.
  pub channel: u8,
  /// Channel 9 is the GM drum channel.
  pub is_drums: bool,
  /// Last program selected on the channel (0 if none was set).
  pub program: u8,
  /// Number of note-on events (velocity > 0) on the channel.
  pub note_count: usize,
}

/// File-level metadata for the `info` subcommand.
#[derive(Clone, Debug)]
pub struct FileInfo {
  /// SMF format: 0 (single track), 1 (parallel), or 2 (sequential).
  pub format: u8,
  /// Number of tracks in the file.
  pub track_count: usize,
  /// Pulses per quarter note, or `None` for SMPTE-timed files.
  pub ppq: Option<u16>,
  /// Total length in seconds.
  pub duration: f64,
  /// Distinct tempos in BPM, in order of first appearance (empty for
  /// SMPTE-timed files, which ignore Set-Tempo).
  pub tempos_bpm: Vec<f64>,
  /// Total note-on events (velocity > 0) across all channels.
  pub note_count: usize,
  /// Channels that carry at least one event, sorted by channel number.
  pub channels: Vec<ChannelInfo>,
}

pub fn info(path: &std::path::Path) -> Result<FileInfo> {
  let bytes = std::fs::read(path)
    .with_context(|| format!("reading {}", path.display()))?;
  analyze(&bytes)
}

pub fn analyze(bytes: &[u8]) -> Result<FileInfo> {
  let smf = Smf::parse(bytes).map_err(|e| anyhow!("parse MIDI: {e}"))?;
  let seq = parse(bytes)?;

  let format = match smf.header.format {
    midly::Format::SingleTrack => 0,
    midly::Format::Parallel => 1,
    midly::Format::Sequential => 2,
  };
  let ppq = match smf.header.timing {
    Timing::Metrical(t) => Some(t.as_int()),
    Timing::Timecode(..) => None,
  };

  // Distinct tempos in order of first appearance. SMPTE-timed files have
  // none: their ticks are absolute time and Set-Tempo is ignored.
  let mut tempos_bpm: Vec<f64> = Vec::new();
  if ppq.is_some() {
    for track in smf.tracks.iter() {
      for ev in track.iter() {
        if let TrackEventKind::Meta(MetaMessage::Tempo(uspq)) = ev.kind {
          let bpm = 60_000_000.0 / uspq.as_int() as f64;
          if !tempos_bpm.iter().any(|&b| (b - bpm).abs() < 1e-3) {
            tempos_bpm.push(bpm);
          }
        }
      }
    }
    if tempos_bpm.is_empty() {
      tempos_bpm.push(120.0);
    }
  }

  // Per-channel program and note tallies from the merged event stream.
  let mut programs = [0u8; 16];
  let mut notes = [0usize; 16];
  let mut seen = [false; 16];
  for te in &seq.events {
    match te.event {
      Event::NoteOn {
        channel, velocity, ..
      } if velocity > 0 => {
        notes[channel as usize] += 1;
        seen[channel as usize] = true;
      }
      Event::Program { channel, program } => {
        programs[channel as usize] = program;
        seen[channel as usize] = true;
      }
      Event::NoteOn { channel, .. }
      | Event::NoteOff { channel, .. }
      | Event::Cc { channel, .. }
      | Event::PitchBend { channel, .. }
      | Event::ChannelPressure { channel, .. }
      | Event::PolyPressure { channel, .. } => {
        seen[channel as usize] = true;
      }
      Event::SysEx(_) | Event::EndOfTrack => {}
    }
  }

  let channels: Vec<ChannelInfo> = (0..16u8)
    .filter(|&c| seen[c as usize])
    .map(|c| ChannelInfo {
      channel: c,
      is_drums: c == 9,
      program: programs[c as usize],
      note_count: notes[c as usize],
    })
    .collect();

  Ok(FileInfo {
    format,
    track_count: smf.tracks.len(),
    ppq,
    duration: seq.duration,
    tempos_bpm,
    note_count: notes.iter().sum(),
    channels,
  })
}

/// Append a SysEx packet to `buf`; emit the message once it is terminated by
/// 0xF7, otherwise return it to wait for continuation packets.
fn push_sysex(
  events: &mut Vec<(u32, Event)>,
  tick: u32,
  mut buf: Vec<u8>,
  data: &[u8],
) -> Option<Vec<u8>> {
  match data.split_last() {
    Some((0xF7, body)) => {
      buf.extend_from_slice(body);
      events.push((tick, Event::SysEx(buf)));
      None
    }
    _ => {
      buf.extend_from_slice(data);
      Some(buf)
    }
  }
}

/// Absolute tick at which each track starts. In Format 0/1 every track starts
/// at 0 and they play together; in Format 2 each track is an independent
/// pattern that starts where the previous one ends.
fn track_offsets(smf: &Smf) -> Vec<u32> {
  let sequential = matches!(smf.header.format, midly::Format::Sequential);
  let mut start = 0u32;
  smf
    .tracks
    .iter()
    .map(|track| {
      let offset = start;
      if sequential {
        let len = track
          .iter()
          .fold(0u32, |t, ev| t.saturating_add(ev.delta.as_int()));
        start = start.saturating_add(len);
      }
      offset
    })
    .collect()
}

pub fn parse(bytes: &[u8]) -> Result<Sequence> {
  let smf = Smf::parse(bytes).map_err(|e| anyhow!("parse MIDI: {e}"))?;
  let offsets = track_offsets(&smf);
  let sequential = matches!(smf.header.format, midly::Format::Sequential);

  // Build a tempo map: list of (tick, microseconds-per-quarter) pairs sorted
  // by tick, on the merged timeline.
  let mut tempo_changes: Vec<(u32, u32)> = Vec::new();
  // SMPTE-timed files count ticks in absolute time; Set-Tempo has no effect.
  if let Timing::Metrical(_) = smf.header.timing {
    for (track, &offset) in smf.tracks.iter().zip(&offsets) {
      // A Format-2 pattern starts at the default tempo unless it sets its own.
      if sequential {
        tempo_changes.push((offset, 500_000));
      }
      let mut tick = offset;
      for ev in track.iter() {
        tick = tick.saturating_add(ev.delta.as_int());
        if let TrackEventKind::Meta(MetaMessage::Tempo(uspq)) = ev.kind {
          tempo_changes.push((tick, uspq.as_int()));
        }
      }
    }
  }
  // Stable sort, then keep the *last* tempo at each tick (later events
  // override earlier ones).
  tempo_changes.sort_by_key(|&(t, _)| t);
  tempo_changes.reverse();
  tempo_changes.dedup_by_key(|&mut (t, _)| t);
  tempo_changes.reverse();
  // Default 120 BPM applies only if the file never sets a tempo at tick 0.
  if tempo_changes.first().map(|&(t, _)| t) != Some(0) {
    tempo_changes.insert(0, (0, 500_000));
  }

  let ticks_per_q = match smf.header.timing {
    Timing::Metrical(t) => (t.as_int() as f64).max(1.0),
    Timing::Timecode(fps, sub) => {
      // The tempo map is a constant 120 BPM (0.5 s per quarter), so a
      // quarter is half a second's worth of ticks.
      (fps.as_f32() as f64 * sub as f64 * 0.5).max(0.5)
    }
  };

  let tick_to_seconds = |tick: u32| -> f64 {
    // Sum durations across tempo segments before `tick`.
    let mut secs = 0.0_f64;
    let mut last_tick = 0u32;
    let mut last_uspq = tempo_changes[0].1;
    for &(t, uspq) in tempo_changes.iter().skip(1) {
      if t >= tick {
        break;
      }
      let span = t - last_tick;
      secs += span as f64 * last_uspq as f64 / (ticks_per_q * 1_000_000.0);
      last_tick = t;
      last_uspq = uspq;
    }
    let span = tick.saturating_sub(last_tick);
    secs + span as f64 * last_uspq as f64 / (ticks_per_q * 1_000_000.0)
  };

  // Second pass: merge all tracks' events into absolute-tick timed events.
  let mut events: Vec<(u32, Event)> = Vec::new();
  for (track, &offset) in smf.tracks.iter().zip(&offsets) {
    let mut tick = offset;
    // A system-exclusive message split into an F0 packet and F7 (escape)
    // continuation packets, still waiting for its terminating 0xF7.
    let mut sysex: Option<Vec<u8>> = None;
    for ev in track.iter() {
      tick = tick.saturating_add(ev.delta.as_int());
      match ev.kind {
        TrackEventKind::SysEx(data) => {
          sysex = push_sysex(&mut events, tick, Vec::new(), data);
        }
        TrackEventKind::Escape(data) => {
          // Only a continuation of a pending message is SysEx; a lone escape
          // packet carries arbitrary bytes (e.g. real-time messages).
          if let Some(buf) = sysex.take() {
            sysex = push_sysex(&mut events, tick, buf, data);
          }
        }
        TrackEventKind::Midi { channel, message } => {
          let ch = channel.as_int();
          match message {
            MidiMessage::NoteOn { key, vel } => events.push((
              tick,
              Event::NoteOn {
                channel: ch,
                note: key.as_int(),
                velocity: vel.as_int(),
              },
            )),
            MidiMessage::NoteOff { key, vel } => events.push((
              tick,
              Event::NoteOff {
                channel: ch,
                note: key.as_int(),
                // Many files send 0 as "no release velocity"; the spec's
                // default is 64.
                velocity: match vel.as_int() {
                  0 => 64,
                  v => v,
                },
              },
            )),
            MidiMessage::ChannelAftertouch { vel } => events.push((
              tick,
              Event::ChannelPressure {
                channel: ch,
                value: vel.as_int(),
              },
            )),
            MidiMessage::Aftertouch { key, vel } => events.push((
              tick,
              Event::PolyPressure {
                channel: ch,
                note: key.as_int(),
                value: vel.as_int(),
              },
            )),
            MidiMessage::Controller { controller, value } => events.push((
              tick,
              Event::Cc {
                channel: ch,
                cc: controller.as_int(),
                value: value.as_int(),
              },
            )),
            MidiMessage::ProgramChange { program } => events.push((
              tick,
              Event::Program {
                channel: ch,
                program: program.as_int(),
              },
            )),
            MidiMessage::PitchBend { bend } => {
              let raw = bend.0.as_int() as i32 - 8192;
              let f = raw as f32 / 8192.0;
              events.push((
                tick,
                Event::PitchBend {
                  channel: ch,
                  bend: f,
                },
              ));
            }
          }
        }
        TrackEventKind::Meta(MetaMessage::EndOfTrack) => {
          events.push((tick, Event::EndOfTrack));
        }
        _ => {}
      }
    }
  }

  // Stable sort by tick — preserves original event order within a tick.
  events.sort_by_key(|(t, _)| *t);

  // The latest End-of-Track usually sits on the final bar line, after the
  // last note-off: the loop point.
  let end_tick = events
    .iter()
    .filter(|(_, e)| matches!(e, Event::EndOfTrack))
    .map(|(t, _)| *t)
    .max();
  let mut timed: Vec<TimedEvent> = events
    .into_iter()
    .filter_map(|(tick, e)| match e {
      Event::EndOfTrack => None,
      other => Some(TimedEvent {
        time: tick_to_seconds(tick),
        event: other,
      }),
    })
    .collect();

  let duration = timed.last().map(|e| e.time).unwrap_or(0.0);
  let end = end_tick.map_or(duration, |t| tick_to_seconds(t).max(duration));
  timed.shrink_to_fit();
  Ok(Sequence {
    events: timed,
    duration,
    end,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Build a tiny in-memory Format-0 MIDI: 1-quarter rest, then C4 note-on, 1 quarter
  /// later note-off. Default tempo 120 BPM ⇒ 0.5 s/quarter.
  fn tiny_smf() -> Vec<u8> {
    let mut bytes = Vec::new();
    // Header chunk
    bytes.extend_from_slice(b"MThd");
    bytes.extend_from_slice(&6u32.to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes()); // format 0
    bytes.extend_from_slice(&1u16.to_be_bytes()); // ntrks
    bytes.extend_from_slice(&480u16.to_be_bytes()); // PPQ
    // Track
    let mut track = Vec::new();
    // delta 0, note-on ch0 C4 vel 100
    track.extend_from_slice(&[0x00, 0x90, 60, 100]);
    // delta 480 (1 quarter), note-off
    track.extend_from_slice(&[0x83, 0x60, 0x80, 60, 0]);
    // delta 0 end-of-track
    track.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
    bytes.extend_from_slice(b"MTrk");
    bytes.extend_from_slice(&(track.len() as u32).to_be_bytes());
    bytes.extend(track);
    bytes
  }

  /// 480 PPQ, Set-Tempo to 1_000_000 µs/quarter (60 BPM) at tick 0,
  /// then note-on at 0 and note-off at 480. One quarter ⇒ 1.0 s.
  fn smf_with_tempo() -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"MThd");
    bytes.extend_from_slice(&6u32.to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes()); // format 0
    bytes.extend_from_slice(&1u16.to_be_bytes()); // ntrks
    bytes.extend_from_slice(&480u16.to_be_bytes()); // PPQ
    let mut tr = Vec::new();
    // delta 0, Set-Tempo 1_000_000 µs/q
    tr.extend_from_slice(&[0x00, 0xFF, 0x51, 0x03, 0x0F, 0x42, 0x40]);
    // delta 0 note-on
    tr.extend_from_slice(&[0x00, 0x90, 60, 100]);
    // delta 480 note-off
    tr.extend_from_slice(&[0x83, 0x60, 0x80, 60, 0]);
    tr.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
    bytes.extend_from_slice(b"MTrk");
    bytes.extend_from_slice(&(tr.len() as u32).to_be_bytes());
    bytes.extend(tr);
    bytes
  }

  /// One-track Format-0 file from raw track bytes (end-of-track appended).
  fn smf(track: &[u8]) -> Vec<u8> {
    let mut tr = track.to_vec();
    tr.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"MThd");
    bytes.extend_from_slice(&6u32.to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes());
    bytes.extend_from_slice(&1u16.to_be_bytes());
    bytes.extend_from_slice(&480u16.to_be_bytes());
    bytes.extend_from_slice(b"MTrk");
    bytes.extend_from_slice(&(tr.len() as u32).to_be_bytes());
    bytes.extend(tr);
    bytes
  }

  /// File with the given header format and division word, one `MTrk` per
  /// entry of raw track bytes (end-of-track appended to each).
  fn smf_tracks(format: u16, division: u16, tracks: &[&[u8]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"MThd");
    bytes.extend_from_slice(&6u32.to_be_bytes());
    bytes.extend_from_slice(&format.to_be_bytes());
    bytes.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
    bytes.extend_from_slice(&division.to_be_bytes());
    for track in tracks {
      let mut tr = track.to_vec();
      tr.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
      bytes.extend_from_slice(b"MTrk");
      bytes.extend_from_slice(&(tr.len() as u32).to_be_bytes());
      bytes.extend(tr);
    }
    bytes
  }

  fn note_on_times(seq: &Sequence) -> Vec<f64> {
    seq
      .events
      .iter()
      .filter(|e| matches!(e.event, Event::NoteOn { velocity: 1.., .. }))
      .map(|e| e.time)
      .collect()
  }

  #[test]
  fn format_2_tracks_play_one_after_another() {
    // Two one-quarter patterns at 480 PPQ: the first at 60 BPM (1 s), the
    // second without a tempo, so at the default 120 BPM (0.5 s).
    let first: &[u8] = &[
      0x00, 0xFF, 0x51, 0x03, 0x0F, 0x42, 0x40, // tempo 1_000_000 µs/q
      0x00, 0x90, 60, 100, //
      0x83, 0x60, 0x80, 60, 0,
    ];
    let second: &[u8] = &[0x00, 0x90, 64, 100, 0x83, 0x60, 0x80, 64, 0];
    let seq = parse(&smf_tracks(2, 480, &[first, second])).unwrap();
    let ons = note_on_times(&seq);
    assert_eq!(ons.len(), 2);
    assert!(ons[0].abs() < 1e-9, "first pattern at {}", ons[0]);
    assert!((ons[1] - 1.0).abs() < 1e-9, "second pattern at {}", ons[1]);
    assert!(
      (seq.duration - 1.5).abs() < 1e-9,
      "duration {}",
      seq.duration
    );

    // The same tracks as Format 1 play together, all at 60 BPM.
    let seq = parse(&smf_tracks(1, 480, &[first, second])).unwrap();
    assert_eq!(note_on_times(&seq), vec![0.0, 0.0]);
    assert!((seq.duration - 1.0).abs() < 1e-9);
  }

  #[test]
  fn smpte_timing_ignores_set_tempo() {
    // 25 fps × 40 ticks per frame = 1000 ticks per second. A Set-Tempo of
    // 60 BPM must not stretch it: 750 ticks are 0.75 s.
    let division = (((-25i8) as u8 as u16) << 8) | 40;
    let track: &[u8] = &[
      0x00, 0xFF, 0x51, 0x03, 0x0F, 0x42, 0x40, //
      0x00, 0x90, 60, 100, //
      0x85, 0x6E, 0x80, 60, 0, // delta 750
    ];
    let bytes = smf_tracks(0, division, &[track]);
    let seq = parse(&bytes).unwrap();
    assert!(
      (seq.duration - 0.75).abs() < 1e-9,
      "duration {}",
      seq.duration
    );
    let info = analyze(&bytes).unwrap();
    assert_eq!(info.ppq, None);
    assert!(info.tempos_bpm.is_empty());
  }

  #[test]
  fn parses_sysex_pressure_and_release_velocity() {
    let seq = parse(&smf(&[
      // GM System On as one packet.
      0x00, 0xF0, 0x05, 0x7E, 0x7F, 0x09, 0x01, 0xF7,
      // GS reset split into an F0 packet and an F7 continuation.
      0x00, 0xF0, 0x04, 0x41, 0x10, 0x42, 0x12, 0x00, 0xF7, 0x06, 0x40, 0x00,
      0x7F, 0x00, 0x41, 0xF7, 0x00, 0xD3, 0x50, // channel pressure
      0x00, 0xA3, 60, 0x20, // poly pressure
      0x00, 0x83, 60, 0x00, // note-off, release velocity 0 → 64
      0x00, 0x83, 61, 0x70, // note-off, release velocity 112
    ]))
    .expect("parse");
    let ev: Vec<&Event> = seq.events.iter().map(|e| &e.event).collect();
    assert!(matches!(ev[0], Event::SysEx(d) if d == &[0x7E, 0x7F, 0x09, 0x01]));
    assert!(matches!(
      ev[1],
      Event::SysEx(d) if d == &[0x41, 0x10, 0x42, 0x12, 0x40, 0x00, 0x7F, 0x00, 0x41]
    ));
    assert!(matches!(
      ev[2],
      Event::ChannelPressure {
        channel: 3,
        value: 0x50
      }
    ));
    assert!(matches!(
      ev[3],
      Event::PolyPressure {
        channel: 3,
        note: 60,
        value: 0x20
      }
    ));
    assert!(matches!(ev[4], Event::NoteOff { velocity: 64, .. }));
    assert!(matches!(ev[5], Event::NoteOff { velocity: 0x70, .. }));
  }

  #[test]
  fn honours_set_tempo_at_tick_zero() {
    let seq = parse(&smf_with_tempo()).expect("parse");
    assert_eq!(seq.events.len(), 2);
    let dt = seq.events[1].time - seq.events[0].time;
    // 60 BPM ⇒ 1 quarter = 1.0 s, not the 0.5 s of the default 120 BPM.
    assert!((dt - 1.0).abs() < 1e-3, "dt = {dt} (expected ≈ 1.0)");
  }

  #[test]
  fn analyze_reports_header_tempo_and_voices() {
    let info = analyze(&smf_with_tempo()).expect("analyze");
    assert_eq!(info.format, 0);
    assert_eq!(info.track_count, 1);
    assert_eq!(info.ppq, Some(480));
    assert_eq!(info.note_count, 1);
    // 60 BPM set at tick 0.
    assert_eq!(info.tempos_bpm.len(), 1);
    assert!((info.tempos_bpm[0] - 60.0).abs() < 1e-3);
    // Only channel 0 is used, and it is not the drum channel.
    assert_eq!(info.channels.len(), 1);
    assert_eq!(info.channels[0].channel, 0);
    assert!(!info.channels[0].is_drums);
    assert_eq!(info.channels[0].note_count, 1);
  }

  #[test]
  fn parses_a_simple_note() {
    let seq = parse(&tiny_smf()).expect("parse");
    assert_eq!(seq.events.len(), 2);
    assert!(matches!(
      seq.events[0].event,
      Event::NoteOn { note: 60, .. }
    ));
    assert!(matches!(
      seq.events[1].event,
      Event::NoteOff { note: 60, .. }
    ));
    // 480 ticks at 120 BPM = 0.5 s
    let dt = seq.events[1].time - seq.events[0].time;
    assert!((dt - 0.5).abs() < 1e-3, "dt = {dt}");
  }
}
