# Video player

Plays a video with music inside Rockman 2, using only controller input from power-on. It uses the same crash as the main run, but goes on to run a small video player instead of jumping to the ending. The picture and sound data then come in through the two controllers.

`demo/shapes.bk2` is a short example, made from `demo/shapes.mp4`.

## Make a movie from a video

You need Rust, ffmpeg and the ROM. Run this from the main folder, with the ROM at `rom/mm2.nes` or `MM2_ROM` set to where it is. If ffmpeg isn't on your path, set `FFMPEG` too.

```
cargo run --release --manifest-path player/convert/Cargo.toml --bin convert -- video.mp4 work/video.bk2 --preset contrast
```

Play the result in BizHawk 2.11.1 with the SubNESHawk core. Other cores only take one input per frame, and the player reads the controllers about 210 times per frame.

| Option | What it does |
|---|---|
| `--preset contrast` | plain black and white, best for silhouettes and line art |
| no preset | uses dots for grey, better for normal video |
| `--threshold 0.5` | how bright a pixel has to be to count as white, 0 to 1 |
| `--invert` | swaps black and white |
| `--start 60 --seconds 10` | converts only a part |
| `--mute` | no music |

## What it can do

| | |
|---|---|
| Picture | 256x224, black and white |
| Data | 25.2 kB per second |
| Updates | 41 tiles of 8x8 pixels per frame, 60 frames per second |
| Sound | both square channels, triangle and noise |
| Setup | 34.5 seconds between the crash and the video |

Small movements are smooth. If the whole picture changes it takes up to 22 frames, so fast scenes look blocky for a moment. A full swap of black and white takes one frame.

The music is worked out from the video's audio, so some notes are wrong.

## How it works

1. **Crash.** The CPU ends up running the bytes at `$0020`. The buttons are stored at `$0023-$0028`, so they run as instructions.
2. **Loop.** 495 short steps made from button presses change the bytes after the buttons, one at a time, until they read the controllers and jump back to the buttons. `data/loop.txt` has these steps.
3. **Loader.** Each pass of the loop now puts one byte on the stack. 51 bytes make a small program, which reads the 1.5 KB player into `$0200-$07FF`.
4. **Player.** While the screen is drawn, it reads 420 bytes from the controllers. While the screen is dark, it copies 41 tiles to video memory and updates the sound.

A full picture needs 960 tiles and the game's video memory holds 512. So each tile holds two black and white pictures, and the palette picks which one shows.

For each frame, the converter sends the tiles that fix the most wrong pixels over the next 8 frames.

## Testing

The movies play from power-on in BizHawk's SubNESHawk core, and its memory at the end matches the emulator in `emu/` on every byte.

The setup is timed for that core. It isn't expected to work in other emulators or on a console, and hasn't been tried in Mesen.

To check a movie without a window (Windows, PowerShell 7, with `MM2_THIRD_PARTY` set as in [Testing](../docs/testing.md)):

```
pwsh -File player/verify/play.ps1 -Movie work/video.bk2 -Video work/video.mp4
```

`-Video` also records it, and needs ffmpeg.
