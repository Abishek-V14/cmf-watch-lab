# Get the stock firmware

The emulator and the tools in `tools/firmware` need the watch's stock firmware, `JX402_V1.0.0.73.bin` (about 57 MB).
It belongs to Nothing, so this repository does not contain it and pull requests must not add it.
[cmf-watch-utils](https://github.com/fmctools/cmf-watch-utils), which we link as a submodule, keeps a reference copy
for research.

Follow its [setup guide](https://cmf.arnv.dev/getting-started/setup/). In short, after `scripts/setup.sh` and with
[Git LFS](https://git-lfs.com) installed:

```sh
cd third_party/cmf-watch-utils
git lfs install --local
git lfs pull --include=dumps/binaries/firmware/JX402_V1.0.0.73.bin --exclude=""
sha256sum dumps/binaries/firmware/JX402_V1.0.0.73.bin
```

The result must be:

```
30903fc8ce6db4f8860bb554366635db3d2bcbb2d43827b3b50fbbac22b59353
```

To look inside it, from the top of this repository:

```sh
python -I tools/firmware/unpack_aota.py third_party/cmf-watch-utils/dumps/binaries/firmware/JX402_V1.0.0.73.bin firmware/parts
python -I tools/firmware/unpack_sdfs.py firmware/parts/res.bin firmware/res
```

Git ignores the `firmware/` folder, so your copy stays on your computer.

**You do not need this file to own or use the watch, and downloading it does not change the watch.** Sending firmware to
a watch is a different matter: it can leave the watch unable to start, and there is no recovery proven for every case.
