# Testing

| Emulator | `heat_ending` | `heat_ending_safer` |
|---|---|---|
| BizHawk 2.11.1 (SubNESHawk) | reaches the ending and plays through the credits | same |
| Mesen 2.1.1 | same, with the same inputs | crashes without the ending |
| TriCNES (`d478528`) | not tested, only an earlier version, see below | not tested |

It hasn't been tested on a console.

## Settings

- Work RAM at power-on is the default of BizHawk and FCEUX: `00 00 00 00 FF FF FF FF`, repeating. Mesen has no setting for that, so `verify/mesen_run.lua` writes it before the first instruction.
- Two normal controllers. Controller 2 presses Start, which the built-in second controller on an original Famicom doesn't have.
- In Mesen, random power-on state and random CPU/PPU alignment were off.

## Power-on memory

The memory only changes how long the game takes to start. The first bank switch reads `$66` and `$67` before the game has set them, and if they aren't zero it plays up to 255 garbage sounds. After that it clears all of its RAM, so nothing else carries over.

With the default pattern that takes 10 frames, and with all `$00` it takes none. The inputs in the movie files are timed for the default. Other memory needs a different wait at the start.

## Power-on timing

On a console, the CPU and the picture chip don't start with the same offset every time, and the last step of the glitch depends on it. These are the results for 24 offsets, tried in the emulator in `emu/`:

| | `heat_ending` | `heat_ending_safer` |
|---|---|---|
| the wall breaks | 21 | 21 |
| the ending starts | 5 | 15 |
| the ending starts, with Mesen's `$2004` | 5 | 2 |

Both files are the same up to frame 12,212. The safer one crashes one frame later and further into the line, where the chip has gone through all 64 sprites. Emulators don't agree on what `$2004` returns there. BizHawk keeps repeating a sprite's height, and here that's often the `$20` piece. Mesen doesn't.

That shows how much room there is. It isn't the odds on a real console. Early picture chips can't read sprite data back from `$2004`, so the last step should fail on those.

## TriCNES

[TriCNES](https://github.com/100thCoin/TriCNES) emulates the picture chip in much more detail than the others, which makes it a good check for the `$2004` step.

The CPU's clock is the master clock divided by 12, and the picture chip's is divided by 4. That gives 12 CPU starting points for a fixed picture chip, which fall into the 4 alignments a console can power on with. This was only done with an earlier version of the movie, which isn't in this repo anymore. It breaks the wall on a later music frame, walks back more slowly, gets hit by a different dragon part, and is timed for work RAM that starts as all `$00`. The whole run was played on all 12.

| Alignment | CPU starting points | Wall breaks | Reaches the ending |
|---|---|---|---|
| 1 | 0, 4, 8 | 3 of 3 | 3 of 3 |
| 2 | 1, 5, 9 | 3 of 3 | 3 of 3 |
| 3 | 2, 6, 10 | 2 of 3 | 2 of 3 |
| 4 | 3, 7, 11 | 2 of 3 | 2 of 3 |

So it works on all 4 alignments. On points 10 and 11 the wall doesn't break. Everywhere it does, he gets back alive with 20 health and the jump works.

- **How it was judged:** by watching the CPU. On all 10, the read at `$36A4` gives `$20` in line 62, dots 243 to 245, and the CPU then runs `$C269`. Points 0, 4 and 7 were also played on with screenshots, and all three reach clean staff credits.
- **Settings:** work RAM all `$00`, and the inputs start one frame later than in that file.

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
work/bizharness.exe --movie work/log.txt --extra 24000 --every 500 --out work/out
```

For Mesen, turn on file access for scripts in its settings. This writes a log and screenshots to `work/mesen` (PowerShell):

```
mkdir work/mesen
copy movie/heat_ending.txt work/mesen/pads.txt
$env:MESEN_RUN = "$pwd/work/mesen/"
Mesen.exe --testrunner --timeout=900 rom/mm2.nes verify/mesen_run.lua
```

To check the safer file, use `movie/heat_ending_safer.txt` instead. This makes the movie files from the inputs and the log:

```
python verify/mkmovies.py movie/heat_ending.txt work/log.txt movie/heat_ending
```

`MM2_CSC` picks a different C# compiler.
