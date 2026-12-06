# Examples

- [`instruments/`](instruments/readme.md) — a short, idiomatic demo MIDI for
  each of the 128 General MIDI programs. The `.mid` files are tracked; their
  renders are produced by `make examples`.
- [`drums/`](drums/readme.md) — one demo MIDI per percussion sound of the GM2
  drum map (keys 27–87, channel 10). Tracked and rendered like `instruments/`.
- [`kits/`](kits/readme.md) — one demo MIDI per drum kit (GS / GM2 drum-set
  programs: Standard, Room, Power, Electronic, TR-808, Jazz, Brush,
  Orchestra, SFX). Tracked and rendered like `instruments/`.
- [`features/`](features/readme.md) — one demo MIDI per MIDI feature
  (velocity, pedals, pitch bend and RPNs, controllers, pressure, portamento,
  effect sends, drum kits and NRPNs, SysEx), each with the feature off and on.
  Tracked and rendered like `instruments/`.
- [`songs/`](songs/readme.md) — third-party song MIDIs (and some renders) used
  for ad-hoc testing, with FluidSynth comparison renders from
  `make examples-fluidsynth`. Not tracked in the repo.
