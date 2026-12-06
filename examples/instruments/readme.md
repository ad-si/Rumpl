# Instrument demos

One MIDI file per General MIDI program (`<program>-<slug>.mid`), each playing a
short phrase chosen to suit how that instrument is typically used: pianos
arpeggiate a chord progression, basses walk a groove, strings sing a legato
line, brass stabs a fanfare, pads sustain, sound-effect "instruments" just
trigger the sound a few times, and so on. The phrase is shared within a GM
family, so the program (timbre) is what differs from file to file.

`128-drum-kit.mid` covers the GM percussion map on channel 10, which no
program demo reaches: two bars of a rock groove, a tom fill into a crash,
then every GM percussion key (35–81) in turn, one per beat. It is numbered 128
only so it sorts after the program demos. Each percussion sound also has its
own demo in [`../drums/`](../drums/readme.md), and each drum kit in
[`../kits/`](../kits/readme.md).

Both the `.mid` source and a compressed `.opus` render of each demo are tracked.
Opus is used because it is a royalty-free open standard (libopus is BSD) and
gives the smallest files — the whole set is a few MB rather than ~180 MB of WAV.

To regenerate the MIDIs with the current phrase definitions (`src/demo.rs`):

```sh
make instruments
```

To re-render every demo to `.opus` with the current synth (renders each `.mid`
to a temporary WAV, encodes it to mono Opus with `ffmpeg`, and removes the WAV):

```sh
make examples
```

For comparison, each demo also has a FluidSynth render
(`<program>-<slug>.fluidsynth.opus`) using the FluidR3_GM SoundFont, the
sample-based GM sound rumpl deliberately avoids. Gain is set so both renders
are at roughly the same loudness. The SoundFont is only used for these
reference files; rumpl never loads it. These renders are not tracked in git.
Generate them locally inside the Nix dev shell, which provides `fluidsynth` and
sets `$SOUNDFONT`:

```sh
make examples-fluidsynth
make examples-fluidsynth SOUNDFONT=/path/to/other-gm.sf2   # different SoundFont
```

Write or render a single instrument directly:

```sh
rumpl demo 56 .            # writes 056-trumpet.mid here
rumpl render 056-trumpet.mid 056-trumpet.wav
rumpl play 056-trumpet.mid
rumpl demo drums .         # writes 128-drum-kit.mid here
```
