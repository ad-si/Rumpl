use std::io::{BufWriter, Write};
use std::path::Path;

use anyhow::{Context, Result};

use crate::midi::Sequence;
use crate::sequencer::Sequencer;
use crate::synth::Synth;

const BLOCK_FRAMES: usize = 512;

/// Sample format of a rendered WAV file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SampleFormat {
  /// 16-bit integer PCM.
  #[default]
  S16,
  /// 24-bit integer PCM.
  S24,
  /// 32-bit IEEE float.
  F32,
}

impl SampleFormat {
  fn bytes(self) -> u16 {
    match self {
      SampleFormat::S16 => 2,
      SampleFormat::S24 => 3,
      SampleFormat::F32 => 4,
    }
  }
}

/// Settings for an offline render.
#[derive(Clone, Copy, Debug)]
pub struct RenderOptions {
  pub sample_rate: u32,
  /// Master gain (the CLI uses `0.8`).
  pub gain: f32,
  /// Seconds rendered after the last event so released notes ring out.
  pub tail_seconds: f32,
  pub format: SampleFormat,
  /// Add triangular (TPDF) dither of ±1 LSB before quantising to an
  /// integer format. Ignored for `F32`. The noise is from a fixed-seed
  /// generator, so renders stay reproducible.
  pub dither: bool,
}

impl Default for RenderOptions {
  fn default() -> Self {
    Self {
      sample_rate: 44_100,
      gain: 0.8,
      tail_seconds: 3.0,
      format: SampleFormat::S16,
      dither: true,
    }
  }
}

/// Render `seq` offline to a dithered 16-bit stereo WAV file at `out_path`.
///
/// `gain` scales the master output (the CLI uses `0.8`), and `tail_seconds`
/// of audio are rendered after the sequence ends so released notes can ring
/// out. See [`render_to_path`] for other sample formats.
pub fn render_to_wav(
  seq: &Sequence,
  out_path: &Path,
  sample_rate: u32,
  gain: f32,
  tail_seconds: f32,
) -> Result<()> {
  let opts = RenderOptions {
    sample_rate,
    gain,
    tail_seconds,
    ..RenderOptions::default()
  };
  render_to_path(seq, out_path, &opts)
}

/// Render `seq` to a stereo WAV file at `out_path`.
pub fn render_to_path(
  seq: &Sequence,
  out_path: &Path,
  opts: &RenderOptions,
) -> Result<()> {
  let file = std::fs::File::create(out_path)
    .with_context(|| format!("opening {}", out_path.display()))?;
  let mut w = BufWriter::new(file);
  render_to_writer(seq, &mut w, opts)?;
  w.flush()
    .with_context(|| format!("writing {}", out_path.display()))?;
  Ok(())
}

/// Render `seq` as a stereo WAV stream into `w`. The length is known before
/// rendering, so the header is written first and `w` need not be seekable
/// (a pipe or stdout works).
pub fn render_to_writer<W: Write>(
  seq: &Sequence,
  w: &mut W,
  opts: &RenderOptions,
) -> Result<()> {
  let mut synth = Synth::new(opts.sample_rate as f32);
  synth.master_gain = opts.gain;
  let mut seqr = Sequencer::new(seq, opts.sample_rate, opts.tail_seconds);
  let total = seqr.total_samples();

  write_header(w, opts.format, opts.sample_rate, total)?;

  let mut q = Quantizer::new(opts.format, opts.dither);
  let mut buf = vec![0.0f32; BLOCK_FRAMES * 2];
  let mut bytes = Vec::with_capacity(BLOCK_FRAMES * 2 * 4);
  let mut written: u64 = 0;
  while written < total {
    let frames = ((total - written) as usize).min(BLOCK_FRAMES);
    let slice = &mut buf[..frames * 2];
    seqr.render_block(&mut synth, slice);
    bytes.clear();
    for &s in slice.iter() {
      q.push(s, &mut bytes);
    }
    w.write_all(&bytes).context("writing samples")?;
    written += frames as u64;
  }
  Ok(())
}

/// GUIDs of `WAVE_FORMAT_EXTENSIBLE` sub-formats: PCM and IEEE float.
const KSDATAFORMAT_TAIL: [u8; 14] = [
  0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B,
  0x71,
];

/// RIFF/WAVE header for `frames` stereo frames. 16-bit PCM uses the plain
/// `fmt ` chunk; 24-bit and float use `WAVE_FORMAT_EXTENSIBLE`, as the spec
/// asks for anything beyond 16-bit PCM.
fn write_header<W: Write>(
  w: &mut W,
  format: SampleFormat,
  sample_rate: u32,
  frames: u64,
) -> Result<()> {
  let channels: u16 = 2;
  let bytes = format.bytes();
  let block_align = channels * bytes;
  let data_len = frames * block_align as u64;
  let extensible = format != SampleFormat::S16;
  let fmt_len: u32 = if extensible { 40 } else { 16 };
  // Float data needs a `fact` chunk with the frame count.
  let fact_len: u32 = if format == SampleFormat::F32 { 12 } else { 0 };
  // `data_len` is always even (block_align is 4, 6 or 8): no pad byte.
  let riff_len = 4 + (8 + fmt_len) as u64 + fact_len as u64 + 8 + data_len;
  anyhow::ensure!(
    riff_len <= u32::MAX as u64,
    "render too long for a WAV file ({frames} frames)"
  );

  let mut h = Vec::with_capacity(80);
  h.extend_from_slice(b"RIFF");
  h.extend_from_slice(&(riff_len as u32).to_le_bytes());
  h.extend_from_slice(b"WAVEfmt ");
  h.extend_from_slice(&fmt_len.to_le_bytes());
  h.extend_from_slice(&(if extensible { 0xFFFEu16 } else { 1 }).to_le_bytes());
  h.extend_from_slice(&channels.to_le_bytes());
  h.extend_from_slice(&sample_rate.to_le_bytes());
  h.extend_from_slice(&(sample_rate * block_align as u32).to_le_bytes());
  h.extend_from_slice(&block_align.to_le_bytes());
  h.extend_from_slice(&(bytes * 8).to_le_bytes());
  if extensible {
    h.extend_from_slice(&22u16.to_le_bytes()); // cbSize
    h.extend_from_slice(&(bytes * 8).to_le_bytes()); // valid bits
    h.extend_from_slice(&3u32.to_le_bytes()); // front left | front right
    let sub: u16 = if format == SampleFormat::F32 { 3 } else { 1 };
    h.extend_from_slice(&sub.to_le_bytes());
    h.extend_from_slice(&KSDATAFORMAT_TAIL);
  }
  if fact_len > 0 {
    h.extend_from_slice(b"fact");
    h.extend_from_slice(&4u32.to_le_bytes());
    h.extend_from_slice(&(frames.min(u32::MAX as u64) as u32).to_le_bytes());
  }
  h.extend_from_slice(b"data");
  h.extend_from_slice(&(data_len as u32).to_le_bytes());
  w.write_all(&h).context("writing WAV header")?;
  Ok(())
}

/// Converts float samples to the output format, with optional TPDF dither.
struct Quantizer {
  format: SampleFormat,
  dither: bool,
  rng: u64,
}

impl Quantizer {
  fn new(format: SampleFormat, dither: bool) -> Self {
    Self {
      format,
      dither: dither && format != SampleFormat::F32,
      rng: 0x2545_F491_4F6C_DD1D,
    }
  }

  /// Uniform in [0, 1) (xorshift64*).
  fn uniform(&mut self) -> f32 {
    self.rng ^= self.rng >> 12;
    self.rng ^= self.rng << 25;
    self.rng ^= self.rng >> 27;
    let x = self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D);
    (x >> 40) as f32 / (1u64 << 24) as f32
  }

  /// Triangular noise in (−1, 1) LSB.
  fn tpdf(&mut self) -> f32 {
    if self.dither {
      self.uniform() - self.uniform()
    } else {
      0.0
    }
  }

  fn push(&mut self, s: f32, out: &mut Vec<u8>) {
    match self.format {
      SampleFormat::F32 => out.extend_from_slice(&s.to_le_bytes()),
      SampleFormat::S16 => {
        let full = 32_767.0;
        let v = (s * full + self.tpdf()).round().clamp(-full - 1.0, full);
        out.extend_from_slice(&(v as i16).to_le_bytes());
      }
      SampleFormat::S24 => {
        let full = 8_388_607.0;
        let v = (s as f64 * full + self.tpdf() as f64)
          .round()
          .clamp(-full - 1.0, full) as i32;
        out.extend_from_slice(&v.to_le_bytes()[..3]);
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn dither_is_triangular_and_one_lsb_wide() {
    let mut q = Quantizer::new(SampleFormat::S16, true);
    let n = 200_000;
    let xs: Vec<f32> = (0..n).map(|_| q.tpdf()).collect();
    assert!(xs.iter().all(|x| x.abs() < 1.0));
    let mean = xs.iter().sum::<f32>() / n as f32;
    let var = xs.iter().map(|x| x * x).sum::<f32>() / n as f32;
    assert!(mean.abs() < 0.01, "mean {mean}");
    // TPDF over ±1 LSB has variance 1/6.
    assert!((var - 1.0 / 6.0).abs() < 0.01, "variance {var}");
  }

  #[test]
  fn dither_decorrelates_quiet_signals() {
    // A sine at a quarter of an LSB vanishes without dither and survives,
    // on average, with it.
    let render = |dither: bool| {
      let mut q = Quantizer::new(SampleFormat::S16, dither);
      let mut bytes = Vec::new();
      let n = 44_100;
      let mut corr = 0.0f64;
      for i in 0..n {
        let x = (i as f32 * 0.05).sin() * 0.25 / 32_767.0;
        bytes.clear();
        q.push(x, &mut bytes);
        let v = i16::from_le_bytes([bytes[0], bytes[1]]) as f64;
        corr += v * (i as f64 * 0.05).sin();
      }
      corr / n as f64
    };
    assert_eq!(render(false), 0.0);
    let c = render(true);
    assert!((c - 0.125).abs() < 0.03, "correlation {c}");
  }

  #[test]
  fn formats_encode_full_scale() {
    for (format, expected) in [
      (SampleFormat::S16, vec![0xFF, 0x7F]),
      (SampleFormat::S24, vec![0xFF, 0xFF, 0x7F]),
      (SampleFormat::F32, 1.0f32.to_le_bytes().to_vec()),
    ] {
      let mut q = Quantizer::new(format, false);
      let mut out = Vec::new();
      q.push(1.0, &mut out);
      assert_eq!(out, expected, "{format:?}");
    }
  }
}
