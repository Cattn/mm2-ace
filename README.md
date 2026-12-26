# mm2-ace

A TAS of Rockman 2 (Japanese Mega Man 2) that jumps from Heat Man's stage straight to the ending. It gets there 3:23 after power-on, with only controller input. The current published TAS is 23:39.

- [How it works](docs/how-it-works.md)
- [Testing](docs/testing.md)
- [Credits](docs/credits.md)
- [Video player](player/README.md), built on the same crash

## Watch it

Use a Rockman 2 (Japan) ROM and one of these:

- **BizHawk:** `movie/heat_ending_subneshawk.bk2` with the SubNESHawk core.
- **Other accurate emulators:** `movie/heat_ending.fm2`. FCEUX goes out of sync.

`movie/heat_ending_safer` is one frame longer and works on more power-on timings, but only in BizHawk (see [testing](docs/testing.md)).

At 3:23 the screen turns into garbage for about a minute. That's the ending. The credits after it are clean.

Made by Cattn. The first 2:46 is based on [Shinryuu's published TAS](https://tasvideos.org/4410M).
