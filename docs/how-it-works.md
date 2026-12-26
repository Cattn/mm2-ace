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

### 1. The opening (frames 0 to 10,009)

Menus, Flash Man, and Heat Man's stage up to the ladder on screen `$08`. These are the inputs of Shinryuu's published run [4410M](https://tasvideos.org/4410M), with changes in Flash Man's stage from frame 3,099 to 5,384. The first 10 frames are blank, because with the default power-on memory the game starts 10 frames later (see [testing](testing.md)). They were replayed per controller read, because that run was made in an emulator with different lag frames.

The changes take two frames out of the stage and one out of the fight. In the stage it's a slightly shorter path, and two extra shots on screen `$0B` that delay the hit on the Blocky by a frame. After the fight the game waits for a frame count that's a multiple of 8, and three frames are enough to reach the one before. So everything after it comes 8 frames sooner than with 4410M's own inputs.

### 2. Breaking the wall (frame 10,498)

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

This run hits the second switch. The interrupt lands at `F:C015`, the music returns X = `$00` and Y = `$09`, and `$14` becomes `$00 - $09` = `$F7`. The camera only stops when its screen number equals `$14`. That number is now nowhere near, so the left edge is gone.

The window is 22 CPU cycles wide. To hit it, the game's work for that frame has to run about 29,650 cycles, nearly a whole frame of 29,780. A normal busy frame here reaches about 20,000. The rest comes from sound and position:

- **The heavy music frame.** Every 768 frames Heat Man's music starts many notes at once. Every second one of those is about 1,000 cycles lighter than the other. This run uses a lighter one, 8,614 cycles, because it's the first he can reach.
- **The block sounds.** Screen `$08` has appearing blocks, and each queues sound `$3C`. That sound costs the most one frame after it starts, about 1,600 cycles. Opening the weapon menu stops the blocks but not the music, so pausing from frame 10,069 to 10,341 lines them up. In the run the sound is queued on frame 10,496, two before the crossing.
- **Item 3.** It is launched on frame 10,406 and is just landing on the floor at the crossing. That takes about 900 cycles more than when it crawls along.
- **The buttons.** On the crossing frame he also presses Start and B. The menu and a second Item 3 are both refused while one is out, but that still takes about 300 cycles. Facing right adds 80 more than facing left.

On the crossing frame, interrupt and sound code take 10,220 cycles and the lookup starts 29,654 cycles after the interrupt.

### 3. The walk back (frames 10,499 to 12,109)

He arrives on screen `$07`, the end of the first room, with full health. The way left needs Item 3 for a wall 96 pixels high and for two gaps. One more is thrown on the ladder, because jumping off it is quicker than climbing. At both gaps he jumps first and throws Item 3 in mid-air (frames 10,874 and 10,967), so he doesn't have to wait for it. On frame 12,109 the camera passes screen `$00` and wraps to `$FF`, still with full health.

### 4. What is left of the stage

The game spawns enemies by comparing the camera's screen number with a sorted table for the stage. Screen `$FF` is higher than every entry, so it reads on into the data after the table. Heat Man's stage and Wily's first stage share a bank, so the objects found there include parts of the Mecha Dragon, types `$63`, `$64` and `$67`.

He turns right for five frames there, which moves the game's place in the table past all of them, and the camera gets back to `$00`. When he turns left again on frame 12,117, the game goes back through the table and loads five parts at once. One of them, a `$64`, starts the dragon.

### 5. The hit (frame 12,236)

The dragon's code ends like this:

```
E:B998  JSR $EE98      ; check for contact with the player
        LDA $B3        ; boss ID
        CMP #$08       ; the Mecha Dragon?
        BEQ $B9B1
        LDA $0400,X    ; object type
        CMP #$69
        BEQ $B9B1
        LDA $0420,X
        ORA #$23
        STA $0420,X
        RTS
E:B9B1  LDA #$8B
        STA $0420,X    ; its own flags
        RTS
```

X is the object's slot. On contact, the hurt routine also creates the small effect shown when he is hurt, type `$24`, in slot `$0E`, and leaves X pointing at it. So the dragon part, a type `$63` in slot `$1D`, writes its flags onto the effect.

That part is a block that loads on frame 12,207 at x `$FF`. It moves right, so it comes around the left edge of the screen, where he is waiting at x `$28`. Its own flags are a copy of `$05A7`, a byte that keeps changing while the dragon starts. It's `$E5` at this point, and bit 0 is what makes the block hurt.

This run takes the first branch. The dragon's setup code already set the boss ID to `$08` on frame 12,119, so the effect's flags go from `$80` to `$8B`. The other path would do the same job, because `ORA #$23` sets bit 1 too.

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

### 6. Running the picture chip's registers (frame 12,237)

`$36A0` to `$36A7` are a mirror of the picture chip's registers, `$2000` to `$2007`. The CPU treats whatever it reads there as instructions. Most of these registers can't be read, and give back the last byte that went to or from the chip instead. At this point that is `$91`, from the game's last write.

| Address | Bytes read | Instruction | Effect |
|---|---|---|---|
| `$36A0` | `91 91` | `STA ($91),Y` | writes `$36` to `$00F5` |
| `$36A2` | `11 11` | `ORA ($11),Y` | none, A stays `$36` |
| `$36A4` | `20 20 20` | `JSR $2020` | |
| `$2020` | `20 20 00` | `JSR $0020` | |

- **`$36A0`:** `$91` and `$92` hold `$0000` and Y is still `$F5` from the table lookup, so the write lands on `$00F5`. The game overwrites that byte within a frame of the jump to the ending.
- **`$36A2`:** the first byte comes from the status register `$2002`. Its top three bits are vblank, sprite 0 hit and sprite overflow, and the lower five are left over from `$91`. All three flags are clear, so it reads `$11`.
- **`$36A4`:** this is `$2004`, the sprite memory port. It has to return **`$20`**, the opcode for `JSR`. The next two reads give the same leftover value.
- **`$2020`:** another mirror of `$2000`. The third byte comes from `$2002` again. The leftover `$20` has nothing in its lower five bits, so with the three flags clear it reads `$00`.

The flags are clear because the crash happens in line 65. Vblank ended before the picture started, and up to that line sprite 0 hasn't hit the background and no line has had more than eight sprites. With any of them set, the bytes would be different and the CPU would end up somewhere else.

Out of all 256 possible values, only `$20` gets to the buttons.

While the screen is being drawn, `$2004` returns the sprite byte the chip is looking at right then. The health bar is made of sprites at fixed heights, and one of them always sits at `$20`. This run reads it about 80 dots into line 65. There the chip is going through the sprite list to find the ones on that line, and it's just at the sixth sprite, the `$20` piece.

### 7. The buttons as code

RAM from `$0020` at that moment:

| Address | Value | What it is |
|---|---|---|
| `$0020` to `$0022` | `FF 00 00` | camera screen `$FF` and two zeros, run as `ISC $0000,X` |
| `$0023` | `4C` | controller 1 now: Left, Select, Start |
| `$0024` | `69` | controller 2 now: Left, Down, Start, A |
| `$0025` | `C2` | controller 1 one frame earlier: Right, Left, B |

`ISC` is an unofficial instruction that adds 1 to a byte and subtracts it from A. X is still `$0E`, so it changes `$000E` from `$00` to `$01`. Nothing in the ending uses that byte. Putting both `$000E` and `$00F5` back before the jump gives exactly the same ending and credits, checked over 11,200 frames.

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
