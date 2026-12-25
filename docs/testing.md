# Testing

| Emulator | Result |
|---|---|
| BizHawk 2.11.1 (SubNESHawk) | reaches the ending and plays through the credits |
| Mesen 2.1.1 | same, with the same inputs |
| TriCNES (`d478528`) | crashes into the ending on 10 of 12 power-on timings, see below |

It hasn't been tested on a console.

## Settings

- Work RAM has to start as all `$00`. With `$FF` it goes out of sync before the wall.
- Two normal controllers. Controller 2 presses Start, which the built-in second controller on an original Famicom doesn't have.
- In Mesen, random power-on state and random CPU/PPU alignment were off.

## Power-on timing

On a console, the CPU and the picture chip don't start with the same offset every time, and the last step of the glitch depends on it. Out of 24 offsets tried in the emulator in `emu/`:

- the wall breaks on 22
- the ending starts on 16

That shows how much room there is. It isn't the odds on a real console. Early picture chips can't read sprite data back from `$2004`, so the last step should fail on those.

## TriCNES

[TriCNES](https://github.com/100thCoin/TriCNES) emulates the picture chip in much more detail than the others, which makes it a good check for the `$2004` step.

The CPU's clock is the master clock divided by 12, and the picture chip's is divided by 4. That gives 12 CPU starting points for a fixed picture chip, which fall into the 4 alignments a console can power on with. The whole run was played on all 12:

| Alignment | CPU starting points | Wall breaks | Reaches the ending |
|---|---|---|---|
| 1 | 0, 4, 8 | 3 of 3 | 3 of 3 |
| 2 | 1, 5, 9 | 3 of 3 | 3 of 3 |
| 3 | 2, 6, 10 | 2 of 3 | 2 of 3 |
| 4 | 3, 7, 11 | 2 of 3 | 2 of 3 |

So it works on all 4 alignments. On points 10 and 11 the wall doesn't break. Everywhere it does, he gets back alive with 20 health and the jump works.

- **How it was judged:** by RAM. Camera, room edge, health and both controllers were logged on every frame from 13,340 to 13,460. On the 10 that work, they match a run that reaches the ending in the emulator in `emu/`. When the last step misses, the game resets and clears its RAM.
- **Settings:** work RAM all `$00`, and the inputs start one frame later than in the movie file.

## Running the checks

Run these from the main folder. Put the ROM at `rom/mm2.nes`, or set `MM2_ROM` to where it is.

```
cargo run --release --manifest-path emu/Cargo.toml --bin offsets -- movie/heat_ending.txt 89312 24
```

This plays the run at 24 offsets and prints how each one went.

For BizHawk without a window (Windows, PowerShell 7), set `MM2_THIRD_PARTY` to a folder that has BizHawk's `dll` and `gamedb` folders in a folder called `bizhawk`:

```
pwsh -File verify/build.ps1
cargo run --release --manifest-path emu/Cargo.toml --bin bizlog -- movie/heat_ending.txt work/log.txt 89323
work/bizharness.exe --ram 00 --movie work/log.txt --extra 28500 --every 500 --out work/out
```

`MM2_CSC` picks a different C# compiler. `verify/mesen_run.lua` does the same check in Mesen, and `verify/mkmovies.py` makes the movie files from `movie/heat_ending.txt`.
