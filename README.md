# cmf-watch-lab

Apps, a watch face, tools and notes for the **CMF Watch Pro 2**, made by owners. Everything can be tried in an
emulator first, without touching a watch. Developers, designers and curious owners are all welcome.

Unofficial. Not connected with Nothing / CMF, Cartoon Network, Samsung or Google.

| ![Orbit](faces/orbit/orbit.png) | ![Omnimatrix](docs/images/omnimatrix.png) |
|---|---|
| **Orbit** watch face, runs on a real watch | **Omnimatrix** app, runs on a real watch |
<img width="2160" height="1440" alt="image" src="https://github.com/user-attachments/assets/88d185de-12f2-4494-b7c3-d3c986d5633b" />

## What is here

| Folder | What | State |
|---|---|---|
| [faces/orbit](faces/orbit) | Face with turning rings; the passing minute and second read straight across. 10 colours. | Installed on a real watch |
| [apps/omnimatrix](apps/omnimatrix) | Fan-made hero dial: three dials, 62 aliens, codes, sound. [How to use it, all codes](apps/omnimatrix/README.md#how-to-use-it) | Runs on a real watch |
| [apps/omni-dial](apps/omni-dial) | Its simpler ancestor, with original shapes | Emulator only |
| [apps/link-log](apps/link-log) | Logs when the phone connection drops, with battery level | Emulator only |
| [tools/firmware](tools/firmware) | Unpack a firmware file, read faces, disassemble | Works offline |
| [tools/emulator](tools/emulator) | Drive a face or an app in the emulator, take pictures | Windows |
| [docs](docs) | What we learned about the watch | Growing |

It stands on two excellent projects by [fmctools](https://github.com/fmctools), linked here as submodules:
[cmf-watch-sdk](https://github.com/fmctools/cmf-watch-sdk) (apps in Rust) and
[cmf-watch-utils](https://github.com/fmctools/cmf-watch-utils) (emulator, firmware and Bluetooth tools). Their own
guides are the reference; start with the SDK's `docs/app-guide.md`.

There is already a lively CMF community with an app store and many tools: see
[related projects](docs/related-projects.md).

## Before you touch a real watch

- **Watch faces** use the watch's normal face installer. Pairing a computer replaces your phone's pairing, and Nothing X
  may later put its own list of faces back. See [docs/install-a-face.md](docs/install-a-face.md).
- **Apps need modified firmware.** Other owners run it on this model, but no recovery is proven for every failure. Use the
  emulator unless you accept that you may lose the watch.
- **Bluetooth is open.** Any device in Bluetooth range can read this watch's pairing key and install an app without a tap on the
  watch ([details](https://github.com/fmctools/cmf-watch-sdk/blob/main/docs/recon.md)). The factory firmware hands out that key
  too. Install only apps you trust, and do not let them show or store anything secret.

## Start

You need [git](https://git-scm.com), [uv](https://docs.astral.sh/uv/) and [Rust](https://rustup.rs). On Windows, run
these in Git Bash.

```sh
git clone https://github.com/Abishek-V14/cmf-watch-lab
cd cmf-watch-lab
scripts/setup.sh
scripts/build.sh omnimatrix
```

The package lands in `third_party/cmf-watch-sdk/target/`. To see it run, follow [docs/emulator.md](docs/emulator.md).

## What is not here

- **CMF firmware.** It belongs to Nothing. It is not ours to share.
  [How to get it](docs/get-the-firmware.md).
- **Ben 10 pictures and sounds.** They belong to their owners. Without pictures the Omnimatrix shows names; the sounds
  are our own. [How to add yours](docs/pictures-and-sounds.md).

## Help us

Much of this was made with the help of an AI assistant (Claude), then tested as described. Corrections are welcome.

Read [CONTRIBUTING.md](CONTRIBUTING.md) and pick something from [docs/roadmap.md](docs/roadmap.md).

Our code is [MIT](LICENSE). The submodules keep their own licences: cmf-watch-sdk is MIT, cmf-watch-utils is AGPL-3.0.
