# Your own pictures and sounds in Omnimatrix

Use files you have the right to use, and keep them out of pull requests; `.gitignore` already skips these folders.

1. Put pictures in `apps/omnimatrix/my-pictures`, named after the alien: `four-arms.png`, `xlr8.png`. The names are in
   `src/scene.rs`; capitals, spaces and dashes do not matter. A see-through background is best, 300 pixels or more.
2. Put 16-bit WAV files in `apps/omnimatrix/my-sounds`:

   | File | Plays when |
   |---|---|
   | `open` `turn` `transform` `timeout` `ready` | the dial opens, the alien changes, you transform, the time is over, it is charged again |
   | `code` | you turn while entering a code; without it, `turn` plays |
   | `switch` | a code is accepted; without it, `ready` plays |
   | `new` | the new dial is there; without it, `ready` plays |

   Add `-1`, `-2` or `-3` for one dial only (Prototype, Recalibrated, Completed): `open-1.wav` beats `open.wav`. All of them
   together are squeezed into about 14 KB, over 20 times smaller than plain 8-bit sound, so short clips sound better.
   A sound without a file is made live on the watch.
3. Pack and build:

```sh
uv run --with pillow python apps/omnimatrix/pack.py apps/omnimatrix/my-pictures apps/omnimatrix/my-sounds
scripts/build.sh omnimatrix
```

`src/art.bin` and `src/sounds.bin` now contain your files. **Do not commit them.** To go back:
`git checkout apps/omnimatrix/src`.

Each picture becomes 212 by 212 pixels in up to 15 of its own colours, about 900 bytes. The black look is worked out from
the same data while drawing.
