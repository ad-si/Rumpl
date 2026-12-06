use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
  name = "rumpl",
  version,
  about = "Sample-free General MIDI player and renderer"
)]
pub struct Cli {
  #[command(subcommand)]
  pub command: Cmd,
}

#[derive(Subcommand, Debug)]
pub enum Cmd {
  /// Play a MIDI file in real time.
  ///
  /// In a terminal: space pauses, ←/→ seek 5 s, ↑/↓ seek 30 s, Home (or 0)
  /// restarts, l toggles looping, q quits.
  Play {
    /// Input .mid file
    file: PathBuf,
    /// Master gain (0..1)
    #[arg(long, default_value_t = 0.8)]
    gain: f32,
    /// Seconds of tail rendered after the last event
    #[arg(long, default_value_t = 3.0)]
    tail: f32,
    /// Start position: seconds (`75.5`), `m:ss` or `h:mm:ss`
    #[arg(long, value_parser = parse_time, default_value = "0")]
    start: f64,
    /// Loop from the start position to the end of the song until quit
    #[arg(long = "loop")]
    looping: bool,
    /// Don't show the position and the key help
    #[arg(long, short)]
    quiet: bool,
    /// Accepted but ignored — rumpl does not use SoundFonts.
    #[arg(long, hide = true)]
    soundfont: Option<PathBuf>,
  },
  /// Show information about a MIDI file (length, tempo, voices).
  Info {
    /// Input .mid file
    file: PathBuf,
  },
  /// List all available General MIDI instruments.
  Instruments,
  /// Write an idiomatic demo phrase for a single GM program, or the GM drum
  /// kit, to a MIDI file — or the MIDI feature demos to a directory.
  Demo {
    /// GM program number (0..127), `drums` for the channel-10 drum kit,
    /// `drum:<key>` (27..87) for a single percussion sound, `kit:<program>`
    /// for a drum kit (0, 8, 16, 24, 25, 32, 40, 48, 56), or `features` for
    /// one demo per MIDI feature (`out` is then a directory)
    #[arg(value_parser = parse_demo_target)]
    program: DemoTarget,
    /// Output .mid file, or a directory to name the file(s) automatically
    out: PathBuf,
  },
  /// Render a MIDI file to a stereo WAV.
  Render {
    /// Input .mid file
    file: PathBuf,
    /// Output .wav file (defaults to the input path with a .wav extension);
    /// `-` writes the WAV to stdout
    out: Option<PathBuf>,
    /// Sample format
    #[arg(long, value_enum, default_value_t = Format::S16)]
    format: Format,
    /// Quantise without dither (integer formats are TPDF-dithered by
    /// default)
    #[arg(long)]
    no_dither: bool,
    /// Master gain (0..1)
    #[arg(long, default_value_t = 0.8)]
    gain: f32,
    /// Output sample rate (Hz)
    #[arg(long, default_value_t = 44_100)]
    sample_rate: u32,
    /// Seconds of tail rendered after the last event
    #[arg(long, default_value_t = 3.0)]
    tail: f32,
    /// Accepted but ignored — rumpl does not use SoundFonts.
    #[arg(long, hide = true)]
    soundfont: Option<PathBuf>,
  },
  /// Play the synth live from a MIDI input port.
  #[cfg(feature = "live")]
  Listen {
    /// Input port: an index or part of a name (see `--list`). Defaults to
    /// the first port, or a virtual port `rumpl` if there is none.
    #[arg(long, short, conflicts_with = "virtual_port")]
    port: Option<String>,
    /// Create a virtual MIDI input port `rumpl` for other programs to
    /// connect to (not on Windows)
    #[arg(long = "virtual")]
    virtual_port: bool,
    /// List the MIDI input ports and exit
    #[arg(long, short)]
    list: bool,
    /// Master gain (0..1)
    #[arg(long, default_value_t = 0.8)]
    gain: f32,
    /// Audio buffer size in frames (lower = less latency, more risk of
    /// dropouts); clamped to what the device supports
    #[arg(long, default_value_t = 256)]
    buffer: u32,
  },
}

/// Sample format of rendered WAV files.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Format {
  /// 16-bit integer
  S16,
  /// 24-bit integer
  S24,
  /// 32-bit float
  F32,
}

/// Parse `75.5`, `1:15.5` or `1:01:15.5` as seconds.
fn parse_time(s: &str) -> Result<f64, String> {
  let err = || format!("expected seconds, `m:ss` or `h:mm:ss`, got `{s}`");
  let mut secs = 0.0;
  for (i, part) in s.split(':').enumerate() {
    if i > 2 {
      return Err(err());
    }
    let v: f64 = part.trim().parse().map_err(|_| err())?;
    if !v.is_finite() || v < 0.0 {
      return Err(err());
    }
    secs = secs * 60.0 + v;
  }
  Ok(secs)
}

#[derive(Clone, Copy, Debug)]
pub enum DemoTarget {
  Program(u8),
  Drums,
  DrumSound(u8),
  Kit(u8),
  Features,
}

fn parse_demo_target(s: &str) -> Result<DemoTarget, String> {
  if s.eq_ignore_ascii_case("drums") {
    return Ok(DemoTarget::Drums);
  }
  if s.eq_ignore_ascii_case("features") {
    return Ok(DemoTarget::Features);
  }
  if let Some(kit) = s.strip_prefix("kit:") {
    let kits = rumpl::synth::drums::KITS;
    return match kit.parse::<u8>() {
      Ok(k) if kits.iter().any(|x| x.0 == k) => Ok(DemoTarget::Kit(k)),
      _ => Err(format!(
        "expected a drum kit program ({}) after `kit:`, got `{kit}`",
        kits.map(|x| x.0.to_string()).join(", ")
      )),
    };
  }
  if let Some(key) = s.strip_prefix("drum:") {
    let keys = rumpl::synth::drums::DRUM_KEYS;
    return match key.parse::<u8>() {
      Ok(k) if keys.contains(&k) => Ok(DemoTarget::DrumSound(k)),
      _ => Err(format!(
        "expected a percussion key ({}..{}) after `drum:`, got `{key}`",
        keys.start(),
        keys.end()
      )),
    };
  }
  match s.parse::<u8>() {
    Ok(p) if p < 128 => Ok(DemoTarget::Program(p)),
    _ => Err(format!(
      "expected a GM program number (0..127), `drums`, `drum:<key>`, `kit:<program>` or `features`, got `{s}`"
    )),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn parses_times() {
    assert_eq!(parse_time("75.5"), Ok(75.5));
    assert_eq!(parse_time("1:15.5"), Ok(75.5));
    assert_eq!(parse_time("1:01:15"), Ok(3675.0));
    assert!(parse_time("1:2:3:4").is_err());
    assert!(parse_time("-3").is_err());
    assert!(parse_time("x").is_err());
  }
}
