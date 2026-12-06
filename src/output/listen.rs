//! Live MIDI input: play the synth from a MIDI port in real time.
//!
//! The synth runs inside the audio callback, so a note sounds within one
//! device buffer of arriving. Incoming messages are queued by the MIDI
//! thread and applied at the start of the next buffer.

use std::sync::mpsc;

use anyhow::{Context, Result, anyhow, bail};
use midir::{Ignore, MidiInput, MidiInputConnection, MidiInputPort};

use super::device::OutputDevice;
use crate::midi::{self, Event};
use crate::sequencer::apply;
use crate::synth::Synth;

const CLIENT: &str = "rumpl";

/// Where to take MIDI input from.
#[derive(Clone, Debug, Default)]
pub enum Source {
  /// The first available input port, or a virtual port if there is none
  /// (on platforms that have virtual ports).
  #[default]
  Auto,
  /// A port by index (as listed by [`input_ports`]) or by a
  /// case-insensitive part of its name.
  Port(String),
  /// A new virtual input port named `rumpl` that other programs can
  /// connect to (not on Windows).
  Virtual,
}

/// Settings for live input.
#[derive(Clone, Debug)]
pub struct ListenOptions {
  pub source: Source,
  /// Master gain (the CLI uses `0.8`).
  pub gain: f32,
  /// Requested device buffer size in frames (latency); clamped to what the
  /// device supports. `None` = device default.
  pub buffer_frames: Option<u32>,
}

impl Default for ListenOptions {
  fn default() -> Self {
    Self {
      source: Source::Auto,
      gain: 0.8,
      buffer_frames: Some(256),
    }
  }
}

/// Names of the available MIDI input ports, in index order.
pub fn input_ports() -> Result<Vec<String>> {
  let input = MidiInput::new(CLIENT).context("opening MIDI input")?;
  Ok(
    input
      .ports()
      .iter()
      .map(|p| input.port_name(p).unwrap_or_else(|_| "?".into()))
      .collect(),
  )
}

/// A running live synth. Dropping it closes the port and the audio stream.
pub struct Listener {
  _conn: MidiInputConnection<()>,
  _stream: cpal::Stream,
  port: String,
  sample_rate: u32,
}

impl Listener {
  /// Open the MIDI input and the audio output and start playing.
  pub fn start(opts: &ListenOptions) -> Result<Self> {
    let device = OutputDevice::default_output(opts.buffer_frames)?;
    let sample_rate = device.sample_rate();
    let (tx, rx) = mpsc::channel::<Event>();

    let mut input = MidiInput::new(CLIENT).context("opening MIDI input")?;
    // Keep SysEx (GM/GS/XG resets, effects); drop clock and active sensing.
    input.ignore(Ignore::TimeAndActiveSense);
    let on_message = move |_: u64, bytes: &[u8], _: &mut ()| {
      if let Some(ev) = midi::parse_live(bytes) {
        let _ = tx.send(ev);
      }
    };
    let (conn, port) = match &opts.source {
      Source::Virtual => virtual_port(input, on_message)?,
      Source::Port(sel) => {
        let (p, name) = find_port(&input, sel)?;
        (connect(input, &p, &name, on_message)?, name)
      }
      Source::Auto => match input.ports().first().cloned() {
        Some(p) => {
          let name = input.port_name(&p).unwrap_or_else(|_| "?".into());
          (connect(input, &p, &name, on_message)?, name)
        }
        None if cfg!(unix) => virtual_port(input, on_message)?,
        None => bail!("no MIDI input ports found"),
      },
    };

    let mut synth = Synth::new(sample_rate as f32);
    synth.master_gain = opts.gain;
    let stream = device.start(move |out: &mut [f32]| {
      while let Ok(ev) = rx.try_recv() {
        apply(&mut synth, &ev);
      }
      synth.render(out);
    })?;

    Ok(Self {
      _conn: conn,
      _stream: stream,
      port,
      sample_rate,
    })
  }

  /// Name of the connected (or created) MIDI port.
  pub fn port(&self) -> &str {
    &self.port
  }

  pub fn sample_rate(&self) -> u32 {
    self.sample_rate
  }
}

fn find_port(input: &MidiInput, sel: &str) -> Result<(MidiInputPort, String)> {
  let ports = input.ports();
  let named: Vec<(MidiInputPort, String)> = ports
    .iter()
    .map(|p| (p.clone(), input.port_name(p).unwrap_or_else(|_| "?".into())))
    .collect();
  if let Ok(i) = sel.parse::<usize>() {
    return named.get(i).cloned().ok_or_else(|| {
      anyhow!("no MIDI input port {i} ({} available)", named.len())
    });
  }
  let needle = sel.to_lowercase();
  let mut hits = named
    .into_iter()
    .filter(|(_, n)| n.to_lowercase().contains(&needle));
  match (hits.next(), hits.next()) {
    (Some(hit), None) => Ok(hit),
    (Some(_), Some(_)) => {
      bail!("more than one MIDI input port matches `{sel}`")
    }
    (None, _) => bail!("no MIDI input port matches `{sel}`"),
  }
}

fn connect<F>(
  input: MidiInput,
  port: &MidiInputPort,
  name: &str,
  callback: F,
) -> Result<MidiInputConnection<()>>
where
  F: FnMut(u64, &[u8], &mut ()) + Send + 'static,
{
  input
    .connect(port, "rumpl-in", callback, ())
    .map_err(|e| anyhow!("connecting to MIDI port `{name}`: {}", e.kind()))
}

#[cfg(unix)]
fn virtual_port<F>(
  input: MidiInput,
  callback: F,
) -> Result<(MidiInputConnection<()>, String)>
where
  F: FnMut(u64, &[u8], &mut ()) + Send + 'static,
{
  use midir::os::unix::VirtualInput;
  let conn = input
    .create_virtual(CLIENT, callback, ())
    .map_err(|e| anyhow!("creating a virtual MIDI port: {}", e.kind()))?;
  Ok((conn, format!("{CLIENT} (virtual)")))
}

#[cfg(not(unix))]
fn virtual_port<F>(
  _input: MidiInput,
  _callback: F,
) -> Result<(MidiInputConnection<()>, String)>
where
  F: FnMut(u64, &[u8], &mut ()) + Send + 'static,
{
  bail!("virtual MIDI ports are not available on this platform")
}
