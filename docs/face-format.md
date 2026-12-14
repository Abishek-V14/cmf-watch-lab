# Watch face format notes

Found by comparing faces and trying them in the emulator, firmware 1.0.0.73. The parser is `fwkit/wfdl.py` in
cmf-watch-utils; `tools/firmware/dumpface.py` prints a face.

A `.wfc` file is a 36-byte header, a tree of tag-length-value nodes, then LZ4-packed pictures.

**Header byte 0x17** is a set of flags. Without flag 2 the gear for colours does not appear.

| Flag | Meaning |
|---|---|
| 2 | offers the Colour editor |
| 4 | has slots the user can change |
| 8 | has an always-on screen |

| Tag | Node |
|---|---|
| 0x21 / 0x22 | normal / always-on screen |
| 0x28 | preview |
| 0x30 | picture |
| 0x60 | number made of digit pictures |
| 0x70 | hand, turned by a value; 0x05 inside is its pivot |
| 0x68 | group |

| Source | Value |
|---|---|
| 0x08, 0x09 | hour digits |
| 0x0C, 0x0D | minute digits |
| 0x0B, 0x0E | minute, minute hand |
| 0x0F, 0x12 | second, second hand (moves smoothly) |
| 0x17, 0x18 | day, weekday (Sunday first) |

Lessons:

- A second *hand* sweeps while a second *value* jumps. Never mix them for things that must move together.
- Byte 11 of a picture item set to 4 tints it with the user's colour. Such pictures are format 13, two pixels to a
  byte: **an odd width comes out garbled**.
- Format 13 without the tint draws plain black. It is ideal for shadows at a sixth of the size.
- Colours in the editor: orange, blue (default), grey, white, red, yellow, green, light blue, purple, pink.
