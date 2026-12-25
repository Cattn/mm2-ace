# How it works

## Simple version

1. Every stage is split into rooms, and the game remembers where each room's left and right edges are. If the game lags at one exact moment while Mega Man climbs a ladder, it writes down a nonsense left edge. So the wall at the start of Heat Man's stage is gone.
2. Mega Man walks left, out of the stage. There's nothing real out there, so the game reads whatever data comes next and loads pieces of the dragon boss from Wily's first stage.
3. One of the pieces hits him. The game mixes up the little hit effect with one of his own shots, looks up what that "shot" should do, and jumps to an address that isn't code.
4. From there it lands on the part of memory that holds the buttons being pressed, and runs those as code.
5. The buttons held on that frame are the instruction "jump to the ending". So it does.

Flash Man is beaten first because he gives Item 3, which is needed for the lag and for getting back to the start of the stage.

## Technical version

Addresses are for the Japanese version. `F:` is the fixed bank at `$C000`, `E:` is bank `$0E` at `$8000`. Frame numbers count from 0 at power-on, as Mesen shows them.

### 1. The opening (frames 0 to 10,031)

These are the inputs of Shinryuu's published run [4410M](https://tasvideos.org/4410M): menus, Flash Man, and Heat Man's stage up to the ladder on screen `$08`. They were replayed per controller read, because that run was made in an emulator with different lag frames.

### 2. Breaking the wall (frame 11,264)

The room's first and last screen are kept in `$14` and `$15`. When he climbs back to an earlier room, the game works out a new `$14`:

```
E:8EE0  LDX $14
        DEX
        STX $15        ; last screen of the room above
        DEC $38        ; room number
        LDY $38
E:8EE9  JSR $C7A1      ; look up the room, answer in Y
        TYA
        AND #$1F       ; how many screens it has
        STA $14
        TXA
        SEC
        SBC $14        ; first = last - length
        STA $14
```

The lookup has to switch banks twice:

```
F:C7A5  JSR $C000      ; to the stage's bank
        LDA $B400,Y
        TAY
        LDA #$0E
F:C7AE  JSR $C000      ; and back
        RTS
```

The bank switch at `$C000` sets a flag, `$68`, while it works. If the once-a-frame interrupt arrives in that time, the interrupt sees the flag, skips the music and leaves a note in `$67`. The bank switch then plays the music itself before returning. **It does not save X and Y.** The caller gets garbage back.

This run hits the second switch. The interrupt lands at `F:C011`, the music returns X = `$00` and Y = `$09`, and `$14` becomes `$00 - $09` = `$F7`. The camera only stops when its screen number equals `$14`. That number is now nowhere near, so the left edge is gone.

The window is 22 CPU cycles wide. To hit it, the game's work for that frame has to run about 29,650 cycles, nearly a whole frame of 29,780. A normal busy frame here reaches about 20,000. The rest comes from sound and position:

- **The heavy music frame.** Every 768 frames Heat Man's music starts many notes at once. Every second one of those is about 1,000 cycles heavier than the other: 9,658 against 8,615.
- **The block sounds.** Screen `$08` has appearing blocks. Two of them appear on the same frame and each queues sound `$3C`. Opening the weapon menu stops the blocks but not the music, so pausing (frames 10,130 and 10,233) lines the pair up. In the run both sounds are queued on frame 11,263, one before the crossing.
- **Item 3.** It is launched on frame 11,172 and is still alive at the crossing. In the earlier normal-shot tests the best crossing fell about 500 cycles short.

On the crossing frame, interrupt and sound code take 11,460 cycles and the lookup starts 29,660 cycles after the interrupt.

### 3. The walk back (frames 11,265 to 13,175)

He arrives on screen `$07`, the end of the first room, with full health. The way left needs Item 3 for a wall 96 pixels high and for two gaps. He loses 4 health on the way. On frame 13,175 the camera passes screen `$00` and wraps to `$FF`.

### 4. What is left of the stage

The game spawns enemies by comparing the camera's screen number with a sorted table for the stage. Screen `$FF` is higher than every entry, so it reads on into the data after the table. Heat Man's stage and Wily's first stage share a bank, so the objects found there include parts of the Mecha Dragon, types `$63`, `$64` and `$67`.

### 5. The hit (frame 13,355)

The dragon's code ends like this:

```
E:B998  JSR $EE98      ; check for contact with the player
        ...
E:B9B1  LDA #$8B
        STA $0420,X    ; its own flags
```

X is the object's slot. On contact, the hurt routine also creates the small effect shown when he is hurt, type `$24`, in slot `$0E`, and leaves X pointing at it. The dragon part then writes its flags `$8B` onto the effect.

Bit 1 of that byte means "this is a weapon shot". On the next frame the shot loop finds it:

```
F:DCD1  LDA $0420,X
        BPL next
        AND #$02
        BNE $DCEE
...
F:DCFE  LDA $0400,X    ; type, $24
        SBC #$2F       ; weapon types start at $2F
        TAY            ; $24 - $2F = $F5
        LDA $DD11,Y
        STA $08
        LDA $DD21,Y
        STA $09
        JMP ($0008)
```

Index `$F5` reads far past both tables and gives **`$36A0`**.

### 6. Running the picture chip's registers (frame 13,356)

`$36A0` is a mirror of the picture chip's registers at `$2000`. The CPU treats whatever it reads there as instructions. The first two are harmless. The third is read from `$36A4`, a mirror of `$2004`, the sprite memory port.

If `$2004` returns **`$20`**, that is the opcode for `JSR`. The next two reads return the same leftover value, so the CPU sees `20 20 20` = `JSR $2020`. At `$2020` the same thing happens, except that the third byte now comes from the status register `$2002`, which reads `$00` there. That gives `20 20 00` = **`JSR $0020`**.

Out of all 256 possible values, only `$20` gets to the buttons.

While the screen is being drawn, `$2004` returns the sprite byte the chip is looking at right then. The health bar is made of sprites at fixed heights, and one of them always sits at `$20`. This run crashes late in line 62. By then the chip has gone through all 64 sprites, and on every second dot it returns the height of the last one in the list, the `$20` piece. That is wider than earlier versions, which had to hit one sprite during the scan.

### 7. The buttons as code

RAM from `$0020` at that moment:

| Address | Value | What it is |
|---|---|---|
| `$0020` to `$0022` | `FF 00 00` | camera screen `$FF` and two zeros. An unofficial instruction that does no harm |
| `$0023` | `4C` | controller 1 now: Left, Select, Start |
| `$0024` | `69` | controller 2 now: Left, Down, Start, A |
| `$0025` | `C2` | controller 1 one frame earlier: Right, Left, B |

`4C 69 C2` is `JMP $C269`:

```
F:C269  LDA #$0D
        JSR $C000      ; ending's bank
        JSR $800F      ; ending
        LDA #$0E
        JMP $F290      ; restart
```

The game stores what it reads from the pads and filters nothing, so Left and Right together pass through.

This is arbitrary code execution in the plain sense: the buttons decide which instruction runs, and any address would work the same way. It is a small one, one jump. No bigger program has been loaded through it.

## Why the ending is garbled but the credits aren't

Normally the game turns the picture off before it calls the ending. Here it is still on, so the ending's graphics are sent to the picture chip while it is drawing, and they land in the wrong places. The credits set up their own screen again, so they are clean. Calling the ending from a test state with the picture turned off first gives a clean scene.
