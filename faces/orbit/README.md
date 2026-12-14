# Orbit

Hour, minute in a rounded box, and the passing second, read straight across. Both rings turn behind it. Every ring is a
single picture, so its numbers and lines cannot drift apart.

`orbit.bin` (88 KB) is ready to install: [how](../../docs/install-a-face.md). To change the colour on the watch, hold
the face, tap the gear, then swipe up or down on the colour dots.

## Build it

```sh
cd third_party/cmf-watch-utils
uv run --with pillow python ../../faces/orbit/build_orbit.py <a stock .wfc face> <font.ttf> ../../faces/orbit
```

The stock face is only used for its 36-byte header; take one from the [stock firmware](../../docs/get-the-firmware.md) with
`tools/firmware/unpack_aota.py` and `unpack_sdfs.py`. Ours used Century Gothic Bold.
