"""Unpack a CMF Watch Pro 2 AOTA image. Usage: python -I unpack_aota.py IMAGE OUTDIR
Only reads the image and writes files on this PC; it never talks to a watch."""
import hashlib, lzma, struct, sys, zlib
from pathlib import Path

def decompress(b):
    """Sections are runs of 16-byte headers (magic, header size, stored size, raw size) + data."""
    if b[:4] != b"LZMA":
        return b
    out, pos = bytearray(), 0
    while b[pos:pos + 4] == b"LZMA":
        hdr, stored, raw = struct.unpack_from("<3I", b, pos + 4)
        chunk = b[pos + hdr:pos + hdr + stored]
        if len(chunk) != stored:
            raise ValueError(f"truncated chunk at {pos:#x}")
        if stored == raw and chunk[:6] != b"\xfd7zXZ\0":
            data = chunk
        else:
            data = lzma.decompress(chunk)
        if len(data) != raw:
            raise ValueError(f"chunk at {pos:#x}: got {len(data)}, expected {raw}")
        out += data
        pos += hdr + stored
    if b[pos:].strip(b"\0"):
        raise ValueError(f"unparsed data at {pos:#x}: {b[pos:pos+32].hex()}")
    return bytes(out)

def main():
    d, outdir = Path(sys.argv[1]).read_bytes(), Path(sys.argv[2])
    if d[:4] != b"AOTA":
        raise SystemExit("not an AOTA image")
    outdir.mkdir(parents=True, exist_ok=True)
    for o in range(0x200, 0x400, 32):
        name = d[o:o + 12].split(b"\0")[0].decode("ascii")
        if not name:
            break
        if not all(c.isalnum() or c in "._" for c in name) or name.startswith("."):
            raise SystemExit(f"unsafe name {name!r}")
        off, size, _, crc = struct.unpack_from("<4I", d, o + 16)
        b = d[off:off + size]
        if zlib.crc32(b) != crc:
            raise SystemExit(f"{name}: CRC mismatch")
        raw = decompress(b)
        (outdir / name).write_bytes(raw)
        print(name, size, "->", len(raw), hashlib.sha256(raw).hexdigest(), raw[:16].hex())

if __name__ == "__main__":
    main()
