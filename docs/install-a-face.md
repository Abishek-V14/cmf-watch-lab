# Install a face on a real watch

Tried on one CMF Watch Pro 2 with firmware 1.0.0.73. It uses `tools/cmf_watch.py` from cmf-watch-utils; read its help
first.

What to know before you start:

- The computer pairs with the watch and **replaces your phone's pairing key**. Nothing X may need to pair again. If it
  asks to reset the watch, that erases the watch.
- The watch held 6 faces for us. When it is full, delete one first. **Deleting cannot be undone from the computer.**
- A face cannot replace itself: delete the old copy, then install the new one.
- We saw our face gone and the deleted one back a little later. Nothing X restoring its own list is the likely reason;
  we have not confirmed it.

Steps, with the phone's Bluetooth off and the watch awake:

```sh
cd third_party/cmf-watch-utils
uv run python tools/cmf_watch.py scan
uv run python tools/cmf_watch.py --address <watch> wf-dials
uv run python tools/cmf_watch.py --address <watch> wf-delete --id <face id> --file <any file>
uv run python tools/cmf_watch.py --address <watch> wf-flash --file ../../faces/orbit/orbit.bin
```

`tools/.watch_state.json` then holds your pairing secret, and full logs can show it too. Never share either.
