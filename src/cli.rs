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
  Play {
    /// Input .mid file
    file: PathBuf,
    /// Master gain (0..1)
    #[arg(long, default_value_t = 0.8)]
    gain: f32,
    /// Seconds of tail rendered after the last event
    #[arg(long, default_value_t = 3.0)]
    tail: f32,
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
