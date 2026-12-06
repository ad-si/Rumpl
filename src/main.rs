mod cli;
mod ui;

use anyhow::Result;
use clap::Parser;
use rumpl::synth::drums::gm_drum_name;
use rumpl::synth::patches::gm_program_name;
use rumpl::{demo, features, midi, output};

fn main() -> Result<()> {
  let args = cli::Cli::parse();
  match args.command {
    cli::Cmd::Play {
      file,
      gain,
      tail,
      start,
      looping,
      quiet,
      soundfont,
    } => {
      warn_soundfont(soundfont.as_deref());
      let seq = midi::load(&file)?;
      if start > seq.duration {
        anyhow::bail!(
          "--start {start:.1} s is past the end of the song ({:.1} s)",
          seq.duration
        );
      }
      let opts = output::play::PlayOptions {
        gain,
        tail_seconds: tail,
        start,
        looping,
      };
      ui::run(output::play::Player::start(seq, opts)?, quiet)?;
    }
    #[cfg(feature = "live")]
    cli::Cmd::Listen {
      port,
      virtual_port,
      list,
      gain,
      buffer,
    } => {
      use output::listen::{ListenOptions, Listener, Source, input_ports};
      if list {
        let ports = input_ports()?;
        if ports.is_empty() {
          eprintln!("no MIDI input ports");
        }
        for (i, name) in ports.iter().enumerate() {
          println!("{i:>3}  {name}");
        }
        return Ok(());
      }
      let source = match (port, virtual_port) {
        (Some(p), _) => Source::Port(p),
        (None, true) => Source::Virtual,
        (None, false) => Source::Auto,
      };
      let listener = Listener::start(&ListenOptions {
        source,
        gain,
        buffer_frames: Some(buffer),
      })?;
      eprintln!(
        "listening on {} at {} Hz — Ctrl-C to quit",
        listener.port(),
        listener.sample_rate()
      );
      loop {
        std::thread::park();
      }
    }
    cli::Cmd::Info { file } => {
      let info = midi::info(&file)?;
      print_info(&file, &info);
    }
    cli::Cmd::Instruments => {
      for program in 0..128u8 {
        println!("{:>3}  {}", program, gm_program_name(program));
      }
    }
    cli::Cmd::Demo { program, out } => match program {
      cli::DemoTarget::Program(program) => {
        let out = if out.is_dir() {
          out.join(demo::demo_filename(program))
        } else {
          out
        };
        demo::write_demo_midi(program, &out)?;
        eprintln!(
          "wrote demo of {} ({program}) → {}",
          gm_program_name(program),
          out.display()
        );
      }
      cli::DemoTarget::Drums => {
        let out = if out.is_dir() {
          out.join(demo::DRUM_DEMO_FILENAME)
        } else {
          out
        };
        demo::write_drum_demo_midi(&out)?;
        eprintln!("wrote demo of the drum kit → {}", out.display());
      }
      cli::DemoTarget::Kit(kit) => {
        let out = if out.is_dir() {
          out.join(demo::kit_demo_filename(kit))
        } else {
          out
        };
        demo::write_kit_demo_midi(kit, &out)?;
        eprintln!("wrote demo of drum kit {kit} → {}", out.display());
      }
      cli::DemoTarget::Features => {
        for path in features::write_all(&out)? {
          eprintln!("wrote {}", path.display());
        }
      }
      cli::DemoTarget::DrumSound(key) => {
        let out = if out.is_dir() {
          out.join(demo::drum_sound_demo_filename(key))
        } else {
          out
        };
        demo::write_drum_sound_demo_midi(key, &out)?;
        eprintln!(
          "wrote demo of {} (key {key}) → {}",
          gm_drum_name(key).unwrap_or("drum"),
          out.display()
        );
      }
    },
    cli::Cmd::Render {
      file,
      out,
      format,
      no_dither,
      gain,
      sample_rate,
      tail,
      soundfont,
    } => {
      use output::render::{RenderOptions, SampleFormat};
      warn_soundfont(soundfont.as_deref());
      let seq = midi::load(&file)?;
      let opts = RenderOptions {
        sample_rate,
        gain,
        tail_seconds: tail,
        format: match format {
          cli::Format::S16 => SampleFormat::S16,
          cli::Format::S24 => SampleFormat::S24,
          cli::Format::F32 => SampleFormat::F32,
        },
        dither: !no_dither,
      };
      let out = out.unwrap_or_else(|| file.with_extension("wav"));
      if out.as_os_str() == "-" {
        let mut stdout = std::io::BufWriter::new(std::io::stdout().lock());
        output::render::render_to_writer(&seq, &mut stdout, &opts)?;
        std::io::Write::flush(&mut stdout)?;
      } else {
        output::render::render_to_path(&seq, &out, &opts)?;
        eprintln!("rendered {} → {}", file.display(), out.display());
      }
    }
  }
  Ok(())
}

fn print_info(file: &std::path::Path, info: &midi::FileInfo) {
  let mins = (info.duration / 60.0).floor() as u64;
  let secs = info.duration - (mins as f64) * 60.0;

  println!("{}", file.display());
  println!("  format:   {}", info.format);
  println!("  tracks:   {}", info.track_count);
  match info.ppq {
    Some(ppq) => println!("  division: {ppq} PPQ"),
    None => println!("  division: SMPTE timecode"),
  }
  println!("  length:   {mins}:{secs:05.2} ({:.2} s)", info.duration);

  if !info.tempos_bpm.is_empty() {
    let tempos: Vec<String> =
      info.tempos_bpm.iter().map(|b| format!("{b:.1}")).collect();
    let label = if info.tempos_bpm.len() > 1 {
      "tempos"
    } else {
      "tempo"
    };
    println!("  {label}:    {} BPM", tempos.join(", "));
  }
  println!("  notes:    {}", info.note_count);

  println!("  voices:");
  for ch in &info.channels {
    let name = if ch.is_drums {
      "Drum Kit"
    } else {
      gm_program_name(ch.program)
    };
    println!(
      "    ch {:>2}: {name} ({} notes)",
      ch.channel + 1,
      ch.note_count
    );
  }
}

fn warn_soundfont(p: Option<&std::path::Path>) {
  if p.is_some() {
    eprintln!(
      "warning: --soundfont is ignored; rumpl synthesizes voices algorithmically"
    );
  }
}
