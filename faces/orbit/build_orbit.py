"""Builds orbit.bin, a CMF Watch Pro 2 face: hour, minute capsule and passing seconds read straight across.
Each ring is one solid picture turned by the watch, so its numbers and lines can never drift apart.
Usage: build_orbit.py <stock face used for its header> <font.ttf> <output folder>"""
import math, struct, sys
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageFont
from fwkit import lz4, wfdl
src, font, out = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3])
S, K = 466, 4                       # screen, supersampling
ACCENT = (255, 98, 20)              # preview only: on the watch, hold the face > gear > turn the crown to pick a colour
TINT = {"capsule", "needle", "week"}   # plain shapes the watch fills with that colour
def face(px): return ImageFont.truetype(font, round(px * K))
def blank(w, h): return Image.new("L", (w * K, h * K), 0)
def small(im): return im.resize((im.width // K, im.height // K), Image.LANCZOS)
def paint(mask, rgb=(255, 255, 255)):
    im = Image.new("RGBA", mask.size, (*rgb, 0)); im.putalpha(mask); return im

def ring(size, r_tick, long, short, r_num, px, tick, strong, num):
    """Values grow anticlockwise from the right; turning clockwise brings the current one to the pointer."""
    im, c, f = blank(size, size), size * K / 2, face(px)
    d = ImageDraw.Draw(im)
    for v in range(60):
        a, five = math.radians(-6 * v), v % 5 == 0
        d.line([(c + math.cos(a) * r * K, c + math.sin(a) * r * K) for r in (r_tick, r_tick - (long if five else short))],
               fill=strong if five else tick, width=round((3 if five else 2) * K))
        if five:
            t = Image.new("L", (80 * K, 80 * K), 0)
            ImageDraw.Draw(t).text((40 * K, 40 * K), f"{v:02}", font=f, fill=num, anchor="mm")
            t = t.rotate(6 * v, Image.BICUBIC); layer = Image.new("L", im.size, 0)
            layer.paste(t, (round(c + math.cos(a) * r_num * K) - 40 * K, round(c + math.sin(a) * r_num * K) - 40 * K))
            im = ImageChops.lighter(im, layer); d = ImageDraw.Draw(im)
    return paint(small(im))

def glyphs(texts, px, w, h, rgb=(255, 255, 255), tone=255):
    res, f = [], face(px)
    for s in texts:
        im = blank(w, h); ImageDraw.Draw(im).text((w * K / 2, h * K / 2), s, font=f, fill=tone, anchor="mm"); res.append(paint(small(im), rgb))
    return res

def shade():                        # darkens the rings away from the pointer; clear over the middle
    m = Image.new("L", (S, S), 0); px = m.load()
    for y in range(S):
        for x in range(S):
            dx, dy = x - 232.5, y - 232.5; r = math.hypot(dx, dy)
            if 104 < r < 236:
                t = min(1, max(0, (abs(math.degrees(math.atan2(dy, dx))) - 22) / 120)); t = t * t * (3 - 2 * t)
                px[x, y] = round(200 * t)
    return paint(m, (0, 0, 0))

outer = ring(466, 232, 14, 8, 197, 31, 120, 230, 255)
inner = ring(336, 166, 12, 7, 133, 23, 80, 130, 140)
veil = shade()
CX, CY, CW, CH, CR = 301, 189, 98, 88, 22
def box(w, h, inset, r, line=0):
    p = blank(w, h); ImageDraw.Draw(p).rounded_rectangle((inset * K, inset * K, (w - inset) * K - 1, (h - inset) * K - 1), r * K, fill=0 if line else 255, outline=255, width=line * K); return small(p)
gap = paint(box(CW, CH, 0, CR), (0, 0, 0))                  # numbers pass behind the box cleanly
NX, NW, NH = 448, S - 448, 6
capsule = paint(box(CW - 12, CH - 12, 0, CR - 6), ACCENT)
needle = paint(box(NW + 8, NH, 0, 3).crop((0, 0, NW, NH)), ACCENT)
WEEK = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"]
week = glyphs(WEEK, 23, 54, 26, ACCENT)
big, mins, days = glyphs("0123456789", 112, 62, 96), glyphs("0123456789", 50, 30, 44, (0, 0, 0)), glyphs("0123456789", 23, 14, 26, tone=215)
HX, HY, MX, MY, WX, DX, DY = 166, 185, 320, 211, 185, 243, 146

def mock(h, m, s, wd, day):
    im = Image.new("RGBA", (S, S), "black")
    def put(pic, x, y): im.alpha_composite(pic, (x, y))
    put(outer.rotate(-6 * s, Image.BICUBIC), 0, 0); put(inner.rotate(-6 * m, Image.BICUBIC), 65, 65); put(veil, 0, 0)
    put(gap, CX, CY); put(capsule, CX + 6, CY + 6); put(needle, NX, 230); put(week[wd], WX, DY)
    for pics, v, x, y, w in ((big, h, HX, HY, 62), (mins, m, MX, MY, 29), (days, day, DX, DY, 14)): put(pics[v // 10], x, y); put(pics[v % 10], x + w, y)
    return im
shot = mock(7, 43, 58, 0, 13); shot.convert("RGB").save(out / "orbit.png")

res, refs = [], {}
def add(key, ims, cf=5):
    refs[key] = (len(res), len(ims))
    for im in ims:
        assert cf != 13 or im.width % 2 == 0, f"{key}: two pixels share a byte, so tinted pictures need an even width"
        raw = wfdl.encode_pixels(im.convert("RGBA").tobytes(), cf, *im.size); blk = lz4.compress(raw)
        assert lz4.decompress(blk, len(raw)) == raw
        res.append(wfdl.Resource(cf, *im.size, blk))
add("preview", [shot.resize((270, 270), Image.LANCZOS)], 4)
for k, v in dict(outer=[outer], inner=[inner], veil=[veil], big=big, mins=mins, days=days, gap=[gap], capsule=[capsule], needle=[needle], week=week).items(): add(k, v, 13 if k in TINT | {"veil"} else 5)   # untinted, format 13 draws plain black: ideal for the fade, at a sixth of the size

def tlv(tag, body): return bytes([tag]) + struct.pack("<H", len(body)) + body
def tree(base):
    offs, o = [], base
    for r in res: offs.append(o); o += 8 + len(r.data)
    def ref(k):
        i, n = refs[k]
        if n == 1 and len(res[i].data) + 8 > 0xFFFF: return struct.pack("<BHI", 1, 1, offs[i])
        return struct.pack("<BHI", 0x61, n, offs[i]) + b"".join(struct.pack("<H", len(r.data) + 8) for r in res[i:i + n])
    def item(x, y, k, source=0, top=0): return tlv(1, struct.pack("<hh7xBxBB", x, y, 4 * (k in TINT), source, 0) + top.to_bytes(3, "little") + ref(k))
    def image(x, y, k, source=0, top=0): return tlv(0x30, item(x, y, k, source, top))
    def hand(x, y, k, source, c): return tlv(0x70, item(x, y, k, source, 60) + tlv(5, struct.pack("<BHH", 1, c, c)))
    def number(x, y, k, source, fmt=0x81): return tlv(0x60, item(x, y, k, source) + tlv(0x40, bytes([fmt])))
    preview = tlv(0x28, tlv(8, bytes(5) + ref("preview")))
    return tlv(0x20, tlv(0x21, preview + hand(0, 0, "outer", 0x12, 233) + hand(65, 65, "inner", 0x0E, 168) + image(0, 0, "veil")
        + image(CX, CY, "gap") + image(CX + 6, CY + 6, "capsule") + image(NX, 230, "needle")
        + number(HX, HY, "big", 8) + number(HX + 62, HY, "big", 9) + number(MX, MY, "mins", 12) + number(MX + 29, MY, "mins", 13)
        + image(WX, DY, "week", 0x18, 7) + number(DX, DY, "days", 0x17, 0x82)))
t = tree(36 + len(tree(0)))
head = bytearray(src.read_bytes()[:36]); head[8:23] = b"Orbit".ljust(15, b"\0"); head[23] = 2   # 2: offer the Colour editor
w = wfdl.Watchface(bytes(head), [], t, res); o = 36 + len(t)
for r in res: r.offset = o; o += 8 + len(r.data)
blob = w.build(); back = wfdl.parse(blob)
assert len(back.resources) == len(res) and sum(1 for n in back.nodes() if n.ref) == 13
(out / "orbit.bin").write_bytes(blob); print(len(blob), "bytes,", sum(r.raw_size for r in res) // 1024, "KB unpacked")
