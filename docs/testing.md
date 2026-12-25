# Testing

| Emulator | Result |
|---|---|
| BizHawk 2.11.1 (SubNESHawk) | reaches the ending and plays through the credits |
| Mesen 2.1.1 | same, with the same inputs |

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
