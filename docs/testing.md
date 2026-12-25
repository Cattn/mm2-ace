# Testing

| Emulator | Result |
|---|---|
| BizHawk 2.11.1 (SubNESHawk) | reaches the ending and plays through the credits |
| Mesen 2.1.1 | same, with the same inputs |
| TriCNES (`d478528`) | 10 of 12 power-on timings with an earlier version, see below |

It hasn't been tested on a console.

## Settings

- Work RAM at power-on is the default of BizHawk and FCEUX: `00 00 00 00 FF FF FF FF`, repeating. Mesen has no setting for that, so `verify/mesen_run.lua` writes it before the first instruction.
- Two normal controllers. Controller 2 presses Start, which the built-in second controller on an original Famicom doesn't have.
- In Mesen, random power-on state and random CPU/PPU alignment were off.

## Power-on memory

The memory only changes how long the game takes to start. The first bank switch reads `$66` and `$67` before the game has set them, and if they aren't zero it plays up to 255 garbage sounds. After that it clears all of its RAM, so nothing else carries over.

With the default pattern that takes 10 frames, and with all `$00` it takes none. The inputs in the movie file are timed for the default. Other memory needs a different wait at the start.

## Power-on timing

On a console, the CPU and the picture chip don't start with the same offset every time, and the last step of the glitch depends on it. Out of 24 offsets tried in the emulator in `emu/`:

- the wall breaks on 21
- the ending starts on 16

Emulators don't agree on what `$2004` returns late in a line. Those numbers use BizHawk's behavior. With Mesen's, which is stricter, the ending starts on 6.

That shows how much room there is. It isn't the odds on a real console. Early picture chips can't read sprite data back from `$2004`, so the last step should fail on those.

## TriCNES

[TriCNES](https://github.com/100thCoin/TriCNES) emulates the picture chip in much more detail than the others, which makes it a good check for the `$2004` step.

The CPU's clock is the master clock divided by 12, and the picture chip's is divided by 4. That gives 12 CPU starting points for a fixed picture chip, which fall into the 4 alignments a console can power on with. The whole run was played on all 12, using an earlier version of the movie. It has the same route, but it's timed for work RAM that starts as all `$00`, and the last second is different.

| Alignment | CPU starting points | Wall breaks | Reaches the ending |
|---|---|---|---|
| 1 | 0, 4, 8 | 3 of 3 | 3 of 3 |
| 2 | 1, 5, 9 | 3 of 3 | 3 of 3 |
| 3 | 2, 6, 10 | 2 of 3 | 2 of 3 |
| 4 | 3, 7, 11 | 2 of 3 | 2 of 3 |

So it works on all 4 alignments. On points 10 and 11 the wall doesn't break. Everywhere it does, he gets back alive with 20 health and the jump works.

- **How it was judged:** by RAM. Camera, room edge, health and both controllers were logged on every frame from 13,340 to 13,460. On the 10 that work, they match a run that reaches the ending in the emulator in `emu/`. When the last step misses, the game resets and clears its RAM.
- **Settings:** work RAM all `$00`, and the inputs start one frame later than in the file.

## Running the checks

Run these from the main folder. Put the ROM at `rom/mm2.nes`, or set `MM2_ROM` to where it is.

```
cargo run --release --manifest-path emu/Cargo.toml --bin offsets -- movie/heat_ending.txt 89312 24
```

This plays the run at 24 offsets and prints how each one went. Add `strict` at the end for Mesen's `$2004` behavior.

For BizHawk without a window (Windows, PowerShell 7), set `MM2_THIRD_PARTY` to a folder that has BizHawk's `dll` and `gamedb` folders in a folder called `bizhawk`:

```
pwsh -File verify/build.ps1
cargo run --release --manifest-path emu/Cargo.toml --bin bizlog -- movie/heat_ending.txt work/log.txt 89323
work/bizharness.exe --movie work/log.txt --extra 28500 --every 500 --out work/out
```

`MM2_CSC` picks a different C# compiler. `verify/mesen_run.lua` does the same check in Mesen, and `verify/mkmovies.py` makes the movie files from `movie/heat_ending.txt`.
