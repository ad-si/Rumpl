//! The default audio output device, driven by a stereo render callback.

use anyhow::{Context, Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SizedSample, StreamConfig};

/// The default output device and the configuration rumpl will open it with.
pub struct OutputDevice {
  device: cpal::Device,
  config: StreamConfig,
  format: SampleFormat,
}

impl OutputDevice {
  /// The host's default output device at its default configuration.
  /// `buffer_frames` requests a fixed device buffer size (lower latency for
  /// live playing); `None` keeps the device default.
  pub fn default_output(buffer_frames: Option<u32>) -> Result<Self> {
    let host = cpal::default_host();
    let device = host
      .default_output_device()
      .ok_or_else(|| anyhow!("no default output device"))?;
    let supported = device
      .default_output_config()
      .context("default output config")?;
    let format = supported.sample_format();
    // Only ask for a fixed size the device says it supports.
    let buffer_size = match (buffer_frames, supported.buffer_size()) {
      (Some(n), cpal::SupportedBufferSize::Range { min, max }) => {
        cpal::BufferSize::Fixed(n.clamp(*min, *max))
      }
      _ => cpal::BufferSize::Default,
    };
    let mut config: StreamConfig = supported.into();
    if config.channels == 0 {
      return Err(anyhow!("audio device has no output channels"));
    }
    config.buffer_size = buffer_size;
    Ok(Self {
      device,
      config,
      format,
    })
  }

  pub fn sample_rate(&self) -> u32 {
    self.config.sample_rate.0
  }

  /// Open and start a stream that calls `render` for interleaved stereo
  /// `f32` frames. The stereo signal is downmixed for mono devices and fanned
  /// out (L, R, then the mono sum) to devices with more channels, and
  /// converted to the device's sample format.
  pub fn start<F>(self, render: F) -> Result<cpal::Stream>
  where
    F: FnMut(&mut [f32]) + Send + 'static,
  {
    let stream = match self.format {
      SampleFormat::F32 => self.build::<f32, _>(render, |x| x),
      SampleFormat::I16 => {
        self.build::<i16, _>(render, |x| (x.clamp(-1.0, 1.0) * 32_767.0) as i16)
      }
      SampleFormat::U16 => self.build::<u16, _>(render, |x| {
        ((x.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16
      }),
      SampleFormat::I32 => self.build::<i32, _>(render, |x| {
        (x.clamp(-1.0, 1.0) as f64 * i32::MAX as f64) as i32
      }),
      other => return Err(anyhow!("unsupported sample format: {other:?}")),
    }
    .context("building output stream")?;
    stream.play().context("starting output stream")?;
    Ok(stream)
  }

  fn build<T, F>(
    &self,
    mut render: F,
    convert: fn(f32) -> T,
  ) -> Result<cpal::Stream, cpal::BuildStreamError>
  where
    T: SizedSample + Send + 'static,
    F: FnMut(&mut [f32]) + Send + 'static,
  {
    let channels = self.config.channels as usize;
    let mut stereo: Vec<f32> = Vec::new();
    self.device.build_output_stream(
      &self.config,
      move |data: &mut [T], _| {
        let frames = data.len() / channels;
        if stereo.len() < frames * 2 {
          stereo.resize(frames * 2, 0.0);
        }
        let buf = &mut stereo[..frames * 2];
        render(buf);
        for (out, s) in data.chunks_exact_mut(channels).zip(buf.chunks_exact(2))
        {
          let (l, r) = (s[0], s[1]);
          let mono = 0.5 * (l + r);
          for (c, o) in out.iter_mut().enumerate() {
            *o = convert(match (channels, c) {
              (1, _) => mono,
              (_, 0) => l,
              (_, 1) => r,
              _ => mono,
            });
          }
        }
      },
      |e| eprintln!("audio stream error: {e}"),
      None,
    )
  }
}
