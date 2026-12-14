"""Extract files from an SDFS image. Usage: python -I unpack_sdfs.py IMAGE OUTDIR (offline only)

Header: "sdfs.bin", 0, file count, image size, 0, sum32(table), sum32(data).
Entry (32 bytes): name[12], offset, size, 0, 0, sum32(file, whole words only).
"""
import struct, sys
from collections import Counter
from pathlib import Path

def sum32(b):
    n = len(b) // 4  # trailing 1-3 bytes are NOT covered by the checksum
    return sum(struct.unpack(f"<{n}I", b[:n * 4])) & 0xFFFFFFFF

def main():
    d, outdir = Path(sys.argv[1]).read_bytes(), Path(sys.argv[2])
    if d[:8] != b"sdfs.bin":
        raise SystemExit("not an SDFS image")
    count = struct.unpack_from("<I", d, 12)[0]
    outdir.mkdir(parents=True, exist_ok=True)
    table_ok = sum32(d[32:32 + 32 * count]) == struct.unpack_from("<I", d, 24)[0]
    bad, seen, kinds = [], set(), Counter()
    for i in range(count):
        o = 32 + 32 * i
        name = d[o:o + 12].split(b"\0")[0].decode("ascii")
        off, size, _, _, want = struct.unpack_from("<5I", d, o + 12)
        if not name or name.startswith(".") or not all(c.isalnum() or c in "._-" for c in name):
            raise SystemExit(f"unsafe name {name!r}")
        if name.lower() in seen or off + size > len(d):
            raise SystemExit(f"duplicate or out-of-range entry {name!r}")
        seen.add(name.lower())
        b = d[off:off + size]
        if sum32(b) != want:
            bad.append((name, size, hex(want), hex(sum32(b))))
        (outdir / name).write_bytes(b)
        kinds[Path(name).suffix] += 1
    print(f"{Path(sys.argv[1]).name}: {count} files, {count - len(bad)} checksums OK, table OK: {table_ok}", dict(kinds))
    for x in bad: print("   MISMATCH", x)

if __name__ == "__main__":
    main()
