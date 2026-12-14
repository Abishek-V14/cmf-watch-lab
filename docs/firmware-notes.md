# Firmware notes, 1.0.0.73

Addresses are for the stock `app.bin`, loaded at 0x10000000.

## Opening a firmware file

First [get one](get-the-firmware.md).

`unpack_aota.py <image> <folder>` splits an update file; `unpack_sdfs.py` then opens `res.bin`, `fonts.bin` and
`sdfs.bin`. Both only read the file you give them.

## Why colours take so many turns

The Colour editor counts crown clicks and moves on **every 8th one, for every face**. The counters are at 0x101b3aac
and 0x101b3d08. A face cannot change that; a swipe on the dots moves one colour at once.

| 48 quick clicks (6 moves are perfect) | Moves |
|---|---|
| stock Dichotomy | 4 to 5 |
| Orbit, first version | 2 to 3 |
| Orbit, lighter version | 2 to 4 |

Clicks that arrive while the face is being drawn are lost, so heavy faces lose more. Asking for 4 clicks instead of 8
means changing four compare instructions. We made such a copy for the emulator, but never got a clear result from it.
Not tried on a watch.

## Disconnects

This project began with a watch that kept losing its phone. Taking Nothing X out of the phone's battery saving was the
first step; we have no proven cause. If you see drops, save the phone's Bluetooth log **before** restarting anything,
and tell us what it gives as the reason. Remove addresses first.
