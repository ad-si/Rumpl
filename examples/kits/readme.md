# Drum kit demos

One MIDI file per drum kit (`<program>-<slug>.mid`), selected by a program
change on channel 10 with GS / GM2 drum-set numbers:

| File | Kit |
|---|---|
| [`000-standard.mid`](000-standard.mid) | Standard (the GM kit) |
| [`008-room.mid`](008-room.mid) | Room: shorter, tighter kick, snare and toms |
| [`016-power.mid`](016-power.mid) | Power: big kick and snare, deep toms |
| [`024-electronic.mid`](024-electronic.mid) | Electronic: Simmons-style toms, electronic kick and snare |
| [`025-tr-808.mid`](025-tr-808.mid) | TR-808: analog drum-machine sounds |
| [`032-jazz.mid`](032-jazz.mid) | Jazz: open, higher-tuned toms, longer-ringing kick |
| [`040-brush.mid`](040-brush.mid) | Brush: brush tap, slap and swirl on 38–40 |
| [`048-orchestra.mid`](048-orchestra.mid) | Orchestra: concert bass drum and snare, timpani on 41–53, hand and concert cymbals |
| [`056-sfx.mid`](056-sfx.mid) | SFX: the GS sound-effect set on 39–84 |

Each plays the groove and tom fill of `../instruments/128-drum-kit.mid`, then
every key of the GM2 percussion map (27–87) in turn, one per beat. Like GS, a
kit only replaces the keys where its instruments differ; the other keys play
the Standard kit's sounds. Two kits differ:

- Orchestra plays an orchestral pattern instead of the groove (bass drum and
  timpani, a snare roll, a cymbal clash over a timpani roll), because its
  timpani sit where the groove's toms and hi-hats would be.
- SFX only sweeps its own keys (39–84); the others are silent in that kit.

Regenerate the MIDIs, render them to `.opus`, and produce FluidSynth
comparison renders (`<name>.fluidsynth.opus`, not tracked; Nix dev shell only)
with:

```sh
make instruments
make examples
make examples-fluidsynth
```
