//! Build a tiny in-memory MIDI file, render it through the full pipeline, and
//! sanity-check the resulting WAV.

use std::path::PathBuf;

fn tiny_smf() -> Vec<u8> {
  // Format 0, 480 PPQ, default 120 BPM (no Set-Tempo meta) → 0.5 s per quarter.
  // Plays a C-major chord (60, 64, 67) for one quarter, then a kick (note 36)
  // on channel 10 (index 9) at the same instant.
  let mut bytes = Vec::new();
  bytes.extend_from_slice(b"MThd");
  bytes.extend_from_slice(&6u32.to_be_bytes());
  bytes.extend_from_slice(&0u16.to_be_bytes()); // format 0
  bytes.extend_from_slice(&1u16.to_be_bytes()); // ntrks
  bytes.extend_from_slice(&480u16.to_be_bytes()); // PPQ

  let mut tr = Vec::new();
  // delta 0, program change ch0 → 0 (acoustic grand)
  tr.extend_from_slice(&[0x00, 0xC0, 0]);
  // delta 0, note-on ch0 60 vel 100
  tr.extend_from_slice(&[0x00, 0x90, 60, 100]);
  // delta 0, note-on ch0 64 vel 100
  tr.extend_from_slice(&[0x00, 0x90, 64, 100]);
  // delta 0, note-on ch0 67 vel 100
  tr.extend_from_slice(&[0x00, 0x90, 67, 100]);
  // delta 0, note-on ch9 36 vel 110 (drum)
  tr.extend_from_slice(&[0x00, 0x99, 36, 110]);
  // delta 480 (1 quarter), note-offs
  tr.extend_from_slice(&[0x83, 0x60, 0x80, 60, 0]); // var-len 480 = 0x83 0x60
  tr.extend_from_slice(&[0x00, 0x80, 64, 0]);
  tr.extend_from_slice(&[0x00, 0x80, 67, 0]);
  tr.extend_from_slice(&[0x00, 0x89, 36, 0]);
  // delta 0 end-of-track
  tr.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);

  bytes.extend_from_slice(b"MTrk");
  bytes.extend_from_slice(&(tr.len() as u32).to_be_bytes());
  bytes.extend(tr);
  bytes
}

#[test]
fn renders_non_silent_wav_of_expected_length() {
  let smf_bytes = tiny_smf();
  // Write to a temp dir.
  let dir =
    std::env::temp_dir().join(format!("rumpl-test-{}", std::process::id()));
  std::fs::create_dir_all(&dir).unwrap();
  let mid_path: PathBuf = dir.join("a.mid");
  let wav_path: PathBuf = dir.join("a.wav");
  std::fs::write(&mid_path, &smf_bytes).unwrap();

  // Drive the public render pipeline through `cargo run`'s binary? No — call
  // the library API by re-importing the modules from the binary crate. Since
  // this is a binary crate, we instead invoke the rendered binary.
  let bin = env!("CARGO_BIN_EXE_rumpl");
  let status = std::process::Command::new(bin)
    .args(["render"])
    .arg(&mid_path)
    .arg(&wav_path)
    .arg("--tail")
    .arg("0.5")
    .status()
    .expect("run rumpl render");
  assert!(status.success(), "rumpl render exited with {status}");

  // Check WAV with hound.
  let reader = hound::WavReader::open(&wav_path).expect("open wav");
  let spec = reader.spec();
  assert_eq!(spec.channels, 2);
  assert_eq!(spec.sample_rate, 44_100);
  assert_eq!(spec.bits_per_sample, 16);

  // Expected length: 0.5 s of held notes + 0.5 s tail = 1.0 s = 44_100 frames.
  let frames = reader.duration() as f32;
  let expected = 44_100.0;
  assert!(
    (frames - expected).abs() < 200.0,
    "duration mismatch: got {frames} frames, expected ~{expected}"
  );

  // Peak amplitude > -30 dBFS (i.e. > 1037 in i16).
  let mut reader = hound::WavReader::open(&wav_path).expect("reopen wav");
  let mut peak: i16 = 0;
  for s in reader.samples::<i16>() {
    let s = s.unwrap();
    if s.unsigned_abs() as i32 > peak.unsigned_abs() as i32 {
      peak = s;
    }
  }
  let peak_abs = peak.unsigned_abs() as i32;
  assert!(peak_abs > 1_000, "WAV is silent (peak = {peak_abs})");
  assert!(peak_abs < 32_700, "WAV is clipping at peak = {peak_abs}");

  let _ = std::fs::remove_file(&mid_path);
  let _ = std::fs::remove_file(&wav_path);
}

/// Render `tiny_smf` with `args` in a fresh directory; returns the
/// directory and the process output.
fn render(args: &[&str]) -> (PathBuf, std::process::Output) {
  let dir = std::env::temp_dir().join(format!(
    "rumpl-test-fmt-{}-{}",
    std::process::id(),
    args.join("_")
  ));
  std::fs::create_dir_all(&dir).unwrap();
  let mid_path = dir.join("a.mid");
  std::fs::write(&mid_path, tiny_smf()).unwrap();
  let out = std::process::Command::new(env!("CARGO_BIN_EXE_rumpl"))
    .arg("render")
    .arg(&mid_path)
    .args(args)
    .current_dir(&dir)
    .output()
    .expect("run rumpl render");
  assert!(out.status.success(), "rumpl render {args:?}: {out:?}");
  (dir, out)
}

/// Peak of the samples as a fraction of full scale, and the frame count.
fn peak_and_frames<R: std::io::Read>(
  reader: hound::WavReader<R>,
) -> (f32, u32) {
  let spec = reader.spec();
  let frames = reader.duration();
  let peak = match spec.sample_format {
    hound::SampleFormat::Float => reader
      .into_samples::<f32>()
      .map(|s| s.unwrap().abs())
      .fold(0.0, f32::max),
    hound::SampleFormat::Int => {
      let full = (1i64 << (spec.bits_per_sample - 1)) as f32;
      reader
        .into_samples::<i32>()
        .map(|s| s.unwrap().unsigned_abs() as f32 / full)
        .fold(0.0, f32::max)
    }
  };
  (peak, frames)
}

#[test]
fn renders_24_bit_and_float_and_to_stdout() {
  let mut peaks = Vec::new();
  for (format, bits, float) in
    [("s16", 16, false), ("s24", 24, false), ("f32", 32, true)]
  {
    let out = format!("{format}.wav");
    let (dir, _) = render(&[&out, "--tail", "0.5", "--format", format]);
    let reader = hound::WavReader::open(dir.join(&out)).expect("open wav");
    let spec = reader.spec();
    assert_eq!(spec.bits_per_sample, bits, "{format}");
    assert_eq!(spec.sample_format == hound::SampleFormat::Float, float);
    assert_eq!(spec.channels, 2);
    let (peak, frames) = peak_and_frames(reader);
    assert!(
      (frames as f32 - 44_100.0).abs() < 200.0,
      "{format}: {frames}"
    );
    peaks.push(peak);
  }
  // Same audio in every format.
  for p in &peaks[1..] {
    assert!((p - peaks[0]).abs() < 1e-3, "peaks differ: {peaks:?}");
  }

  // `-` streams the WAV to stdout.
  let (_, out) = render(&["-", "--tail", "0.5", "--format", "s24"]);
  let reader = hound::WavReader::new(std::io::Cursor::new(out.stdout))
    .expect("parse WAV from stdout");
  assert_eq!(reader.spec().bits_per_sample, 24);
  let (peak, frames) = peak_and_frames(reader);
  assert!((frames as f32 - 44_100.0).abs() < 200.0);
  assert!((peak - peaks[0]).abs() < 1e-3);
}
