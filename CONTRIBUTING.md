# Contributing

Open an issue to say what you are working on, then a pull request. Small ones are best.

## Rules that protect people

1. **Emulator first.** Say in the pull request what you ran and what you saw.
2. **Say which hardware you tested on**, or "emulator only". Never call something safe for a real watch without proof.
3. **No firmware, no ripped artwork or recordings.** Nothing you do not have the right to share.
4. **No personal data.** Watch addresses, phone serials, pairing keys, `.watch_state.json`, Bluetooth logs and
   screenshots with your name stay on your computer. A pairing key lets someone else talk to your watch.

## Working on an app

Edit it in `apps/`, then `scripts/build.sh <app>`: it runs the tests and builds. Logic and drawing live in `scene.rs`
or `log.rs` with no watch calls, so they are tested on the computer; `main.rs` is only the watch side.
`OMNI_OUT=<folder>` makes the omnimatrix tests write every screen as a picture.

An app may be 128 KiB at most, including its empty buffers. Check the size after adding pictures or sounds.

## Never made something for a watch?

A face is the easiest start: `faces/orbit/build_orbit.py` is one file that draws everything. Change a number, build,
look at the picture.
