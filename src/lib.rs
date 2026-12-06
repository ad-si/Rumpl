//! Sample-free General MIDI synthesizer.
//!
//! `rumpl` renders Standard MIDI Files without any SoundFont or sample
//! library: every instrument is synthesized — from oscillators, envelopes,
//! filters and FM for the synth sounds, and from physical models for the
//! acoustic ones: Karplus-Strong plucked strings, modal pianos, bars, bells
//! and membranes, and digital waveguides for bowed strings and winds.
//!
//! The library entry points are:
//!
//! - [`midi::load`] — parse a `.mid` file into a [`midi::Sequence`].
//! - [`output::render::render_to_wav`] — render a sequence offline to a
//!   dithered 16-bit WAV; [`output::render::render_to_path`] and
//!   [`output::render::render_to_writer`] take [`output::render::RenderOptions`]
//!   for 24-bit or float output and write to any file or `Write` (stdout).
//! - `output::play::play` — play a sequence in real time, and
//!   `output::play::Player` for background playback with pause, seek, loop
//!   and position. Only available with the `play` feature, which uses
//!   [cpal](https://crates.io/crates/cpal) and on Linux needs the ALSA
//!   development headers (`libasound2-dev`).
//! - `output::listen::Listener` — play the synth live from a MIDI input
//!   port. Needs the `live` feature ([midir](https://crates.io/crates/midir)).
//! - [`sequencer::Sequencer`] and [`synth::Synth`] — drive the synth
//!   yourself, block by block, with seek and loop.
//!
//! To use it as a library without the CLI dependencies:
//!
//! ```toml
//! rumpl = { version = "0.4", default-features = false, features = ["play"] }
//! ```
//!
//! ```no_run
//! # fn main() -> anyhow::Result<()> {
//! let seq = rumpl::midi::load(std::path::Path::new("song.mid"))?;
//! rumpl::output::render::render_to_wav(
//!   &seq,
//!   std::path::Path::new("song.wav"),
//!   44_100,
//!   0.8,
//!   3.0,
//! )?;
//! # Ok(())
//! # }
//! ```

pub mod demo;
pub mod features;
pub mod midi;
pub mod output;
pub mod sequencer;
pub mod synth;
