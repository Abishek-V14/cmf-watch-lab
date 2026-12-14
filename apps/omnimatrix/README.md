# Omnimatrix for the CMF Watch Pro 2

A fan-made hero dial. Its behaviour follows the published description and demo videos of
[Omnimatrix for Wear OS by ionz Interactive](https://play.google.com/store/apps/details?id=com.ionz.omnimatrix); if you
have a Wear OS watch, get the original. None of its code, pictures or sounds are used here, and we are not connected
with ionz Interactive.

## How to use it

| To | On the watch | In the emulator window |
|---|---|---|
| Open the dial (all three) | Tap | Click |
| Change the alien | Turn the crown, or swipe | Mouse wheel, or drag |
| Transform | Tap. On Completed tap twice: the first tap picks the alien, the second transforms | Click |
| Ultimate form | Open the dial, choose an alien that has one, and **hold your finger on it** until the watch buzzes. Then tap to transform | Hold the button, then click |
| End it early | Tap | Click |
| Change the volume | Open Master Control (code below), then turn the crown: clockwise is louder | Mouse wheel |
| Skip the recharge | Double-tap while it is red | Double-click |
| Close the open dial, or leave Master Control | Crown button | Space |
| Leave the app | Crown button on the resting dial | Space |

Left alone, an open dial closes after 20 seconds. Completed needs no recharge. A long press anywhere else works like a tap.

**Ultimate forms** work on every dial, for all eleven aliens of these 62 that have one in the series: Swampfire, Echo Echo,
Humungousaur, Big Chill, Spidermonkey, Cannonbolt, Wildmutt, Way Big, Gravattack, Rath and Arctiguana. Turn to another alien to
go back.

**Open it faster:** on the watch, hold the app's row in Apps and choose **Add widget**. A card beside the watch face then opens it
with one tap. An app cannot start from a button press: the buttons belong to the watch's own software.

## Codes: change the dial, open Master Control

Enter a code on the **resting** dial. Nothing shows on the screen while you do; each turn clicks. If you lose count, just
start again: only the last eight turns matter.

- **R** = crown clockwise, or swipe right (emulator: wheel up)
- **L** = crown the other way, or swipe left (emulator: wheel down)

| Code | Opens |
|---|---|
| L L R L L R L R | **Prototype**, 22 aliens |
| R R L R R L R L | **Recalibrated**, 23 aliens |
| R R L L R R L L | **Completed**, all 62 aliens |
| L R L R L L R R | **Master Control** |

Turn one small step at a time and **pause for half a second between two equal turns**: one turn of the real crown sends several
clicks, so a quick burst in one direction counts as one turn (learned from [anujgith/omnitrix](https://github.com/anujgith/omnitrix)).
Swipes always count one by one. After a dial code the screen goes blue and turns into the new dial.

## Master Control

Tap a row to change it, then **Back** or the crown button. Settings and the last alien of each dial are remembered.

| Row | Choices |
|---|---|
| Volume | Off, Low, Medium, High. Tap the row or turn the crown; you hear a click at the new level |
| Vibration | On, Reduced (a weaker motor), Off. On the Completed dial everything is one short tap |
| Wheel | Fast, or Slow: one alien per slow turn |
| In-Use Timer | 1, 2 or 5 minutes |
| Recharge Timer | 10 s, 30 s or 1 minute |
| Alien colour | Off: as in the original, a black shape (Prototype) or green drawing. On: full colours |
| All 62 aliens | Off: each dial has its own. Prototype, or Both dials (Prototype and Recalibrated): all 62 there too |

## Try it in the emulator

```sh
scripts/build.sh omnimatrix
python tools/emulator/app_play.py omnimatrix
```

[docs/emulator.md](../../docs/emulator.md) lists what it needs. The emulated watch used to restart after 8 minutes, which looked
like a crash of the app: its firmware asks the Bluetooth chip a question that the emulator never answers.
`tools/emulator/bt_proxy.py` now answers it.

## On a real watch

Runs on a CMF Watch Pro 2 with fmctools' patched firmware (stub 13) and App Loader of 11 December 2026 or newer (ABI 1.3):
it opens and plays its sounds.
Read [the warnings](../../README.md#before-you-touch-a-real-watch) first. Build the package, copy
`third_party/cmf-watch-sdk/target/omnimatrix.wp2app` to the phone, and send it with
[WP2 Sideloader](https://github.com/MrMontic/wp2-sideloader): **Connect**, choose the file, **Install to Watch**. Keep that
app open until it says Installed; closing it cancels the transfer. Its delete button removes the app again.

## Files

`src/scene.rs` states and drawing · `src/sound.rs` plays the sounds, live from a 4 KB recipe or from your packed files ·
`src/main.rs` the watch side · `pack.py` packs [your pictures and sounds](../../docs/pictures-and-sounds.md) ·
`make_sounds.py` writes the recipe, `src/synth.bin` · `tools/cut_grid.py` example for cutting up one picture.

## Size

An app's whole package sits in the watch's memory while it runs; the limit is 128 KiB. This repository's version is
about 55 KB. With 73 pictures and a recording for every sound it is 127 KB. A menu icon would add 28 KB, so there is none.

## Smooth drawing

The app draws into a hidden picture and shows it when it is complete. Unpacking and scaling an alien is slow (45 to 160 ms in the
emulator), so it is done once, ahead of time, for the aliens next to the chosen one; an animation then only copies them, under
10 ms a frame. They are kept in up to 2.4 MB that the loader lends to an app while it runs. If the watch has no memory to
spare, there are names instead of pictures.

## Known gaps

- Shapes, timings and steps were measured from videos of the original, so they are close, not exact. Colours are judged by eye.
- Which way the crown counts as "right" has not been checked on a real watch yet. Drawing times were measured in the emulator only.
- Ultimate Form: the original has it on Recalibrated only, by a double tap. How it looks there we have not seen, so here the
  dial shows the ultimate form the same way as the aliens.
- The original's randomizer, self-destruct, playlist, clock settings, always-on display and themes are not here.
