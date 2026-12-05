# Drum demos

One MIDI file per percussion sound of the GM2 drum map (`<key>-<slug>.mid`,
keys 27–87: GM's 35–81 plus the GS/GM2 additions High Q … Metronome Bell and
Shaker … Open Surdo), all on channel 10. Each plays the sound four times from
soft to hard (velocity 40, 70, 100, 127) with room to decay, then eight
sixteenths to show how it retriggers. Notes are gated short (0.1 beat), as in
most real drum tracks.

The whole kit in context — a groove, a fill and a sweep through every GM key —
is `../instruments/128-drum-kit.mid`.

Regenerate the MIDIs, render them to `.opus`, and produce the FluidSynth
comparison renders (`<key>-<slug>.fluidsynth.opus`, not tracked; Nix dev shell
only) with the same targets as the instrument demos:

```sh
make instruments
make examples
make examples-fluidsynth
```

Write a single drum demo directly:

```sh
rumpl demo drum:38 .       # writes 038-acoustic-snare.mid here
```
