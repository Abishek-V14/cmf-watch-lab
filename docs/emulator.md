# Run it in the emulator (Windows)

cmf-watch-utils runs the real firmware in a patched QEMU. Follow its README and the SDK's `docs/emulator-windows.md` to
build QEMU and to add the [stock firmware](get-the-firmware.md). You also need [MSYS2](https://www.msys2.org) and `netsimd.exe` from the
Android emulator for Bluetooth.

Environment: `WP2_NETSIMD` = path of `netsimd.exe`; `CMF_MSYS` = MSYS2 folder if it is not `C:/msys64`. Run the scripts
with a Python that has Pillow, for example the SDK's `.venv`.

```sh
python tools/emulator/app_play.py omnimatrix          # an app, in a window
python tools/emulator/app_play.py omnimatrix test     # headless, pictures in out/shots
python tools/emulator/face_drive.py demo faces/orbit/orbit.bin head shot hold:233,233 shot
```

Good to know:

- The virtual screen falls asleep quickly and then ignores input. `face_drive.py` switches that off through the debugger.
- The emulator has no always-on screen.
- There are no finger-move events, and after a short tap the lift is reported too near the top left corner, by the same
  share in x and y. `sideways` in `apps/omnimatrix/src/scene.rs` takes that out.
- The SDK also has a much faster simulator, `scripts/sim`, for apps that draw on the canvas.
- In the window the mouse is the finger, and the crown command `r -80` is one click that apps see as `+1`.
