"""Draws the ten aliens and packs them for the watch: art.py [folder with your own 1.png .. 10.png]
Your own picture: transparent background, or a dark figure on white. It becomes a one-colour silhouette.
Output: src/art.bin, 10 x 160x160 pixels, 2 bits each (coverage 0..3), and art.png to look at."""
import sys
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageOps
HERE = Path(__file__).resolve().parent
N, SS = 160, 6
W = N * SS

class Pen:
    def __init__(s):
        s.im = Image.new("L", (W, W), 0); s.d = ImageDraw.Draw(s.im); s.c = 255
    def xy(s, x, y): return (W / 2 + x * W / 218, W / 2 + y * W / 218)
    def spline(s, p, closed):
        out, n = [], len(p)
        for i in range(n if closed else n - 1):
            q = [p[(i + k) % n] if closed else p[max(0, min(n - 1, i + k))] for k in (-1, 0, 1, 2)]
            for t in (j / 16 for j in range(16)):
                out.append(tuple(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3) for a, b, c, d in zip(*q)))
        return out if closed else out + [p[-1]]
    def poly(s, *p, both=False, cut=False):
        for m in ((1, -1) if both else (1,)): s.d.polygon([s.xy(m * x, y) for x, y in p], fill=0 if cut else 255)
    def blob(s, *p, both=False, cut=False): s.poly(*s.spline(p, True), both=both, cut=cut)
    def limb(s, *p, both=False, cut=False):
        for m in ((1, -1) if both else (1,)):
            q = s.spline(p, False)
            for a, b in zip(q, q[1:]):
                for t in (k / 6 for k in range(7)):
                    x, y, w = (u + (v - u) * t for u, v in zip(a, b)); (cx, cy), r = s.xy(m * x, y), w * W / 436
                    s.d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=0 if cut else 255)
    def dot(s, x, y, r, **k): s.limb((x, y, 2 * r), (x, y, 2 * r), **k)

def ember(p):
    p.limb((-9, 12, 21), (-17, 48, 17), (-15, 84, 12), both=True); p.blob((-22, 94), (-20, 82), (-10, 82), (-6, 94), both=True)
    p.blob((-35, -36), (-14, -42), (14, -42), (35, -36), (25, -4), (15, 20), (-15, 20), (-25, -4))
    p.limb((-34, -30, 20), (-52, -6, 16), (-58, 18, 14), both=True)
    p.blob((-68, 20), (-74, 4), (-82, -14), (-66, -6), (-62, -26), (-52, -2), (-46, 18), (-56, 32), both=True)
    p.blob((-17, -56), (-27, -74), (-19, -74), (-23, -94), (-9, -82), (-3, -102), (7, -82), (19, -96), (17, -76), (27, -80), (17, -56), (9, -42), (-9, -42))
    p.poly((-13, -63), (-3, -57), (-11, -53), both=True, cut=True)
    for q in (((0, -32, 3), (-5, -20, 3), (3, -8, 3), (-2, 8, 2)), ((-5, -20, 3), (-18, -24, 2)), ((3, -8, 3), (16, -14, 2)), ((-17, 34, 3), (-11, 46, 2)), ((17, 40, 3), (11, 52, 2))): p.limb(*q, cut=True)

def boulder(p):
    p.poly((-34, 28), (-4, 28), (-8, 62), (-6, 94), (-44, 94), (-40, 60), both=True)
    p.poly((-66, -44), (-34, -66), (34, -66), (66, -44), (48, 0), (34, 38), (-34, 38), (-48, 0))
    p.poly((-58, -52), (-88, -38), (-94, -8), (-74, 4), (-56, -14), both=True)
    p.poly((-92, 2), (-74, 8), (-64, 30), (-62, 62), (-84, 72), (-100, 54), (-98, 22), both=True)
    p.poly((-18, -62), (-16, -86), (-4, -94), (10, -92), (18, -82), (18, -62))
    p.poly((-12, -80), (-3, -76), (-11, -72), both=True, cut=True)
    for a in ((-64, -40, -20, -30), (-20, -30, -8, 4), (-8, 4, -34, 22), (-20, -30, 20, -38), (20, -38, 44, -10), (44, -10, 14, 14), (14, 14, -8, 4), (14, 14, 18, 38), (-98, 26, -66, 34), (98, 20, 68, 38), (-40, 62, -10, 58), (40, 66, 10, 60), (-94, -8, -66, -22), (94, -8, 66, -22)):
        p.limb((a[0], a[1], 4), (a[2], a[3], 3), cut=True)

def streak(p):
    p.limb((6, 6, 18), (34, 26, 15), (22, 54, 9), (40, 84, 6)); p.blob((34, 80), (46, 78), (64, 92), (38, 94))
    p.limb((0, 8, 18), (-22, 30, 15), (-46, 24, 9), (-72, 44, 6)); p.blob((-70, 38), (-86, 30), (-92, 48), (-74, 52))
    p.blob((-12, 16), (-6, -10), (12, -40), (34, -44), (34, -22), (16, 14), (2, 22))
    p.limb((28, -36, 13), (52, -20, 10), (72, -36, 7)); p.poly((68, -42), (92, -54), (78, -30))
    p.limb((20, -36, 13), (-6, -38, 10), (-22, -18, 7)); p.poly((-18, -24), (-34, 0), (-28, -22))
    p.limb((28, -42, 12), (36, -56, 14)); p.blob((22, -60), (30, -76), (52, -74), (82, -54), (56, -50), (34, -46))
    p.poly((30, -70), (-20, -86), (24, -60)); p.poly((26, -62), (-14, -66), (28, -54))
    p.poly((42, -66), (62, -59), (44, -57), cut=True); p.limb((-6, 10, 12), (-40, 2, 8), (-64, -14, 5), (-96, -12, 2))
    p.limb((14, -30, 3), (4, -8, 3), (4, 10, 2), cut=True); p.limb((30, -18, 3), (16, 6, 2), cut=True)
    for x, y, l in ((-60, -44, 34), (-74, 8, 22), (-56, 66, 30)): p.limb((x, y, 3), (x - l, y, 1))

def shard(p):
    p.poly((-4, 10), (-26, 14), (-30, 54), (-20, 96), (-8, 94), (-10, 54), both=True)
    p.poly((0, -50), (-32, -44), (-30, -8), (-18, 20), (0, 30), (18, 20), (30, -8), (32, -44))
    p.poly((-26, -46), (-46, -100), (-50, -46), (-76, -66), (-58, -26), (-34, -22), both=True)
    p.poly((-52, -32), (-68, 0), (-62, 30), (-82, 62), (-50, 40), (-46, 4), (-34, -22), both=True)
    p.poly((-16, -60), (-12, -84), (0, -104), (12, -84), (16, -60), (0, -42))
    p.poly((-12, -72), (-2, -62), (-10, -62), both=True, cut=True)
    for a in ((0, -42, 0, 30), (0, -24, -30, -42), (0, -24, 30, -42), (0, 2, -27, -8), (0, 2, 27, -8), (-26, 22, -12, 52), (26, 22, 12, 52), (-60, -2, -48, 8), (60, -2, 48, 8), (-46, -90, -40, -34), (46, -90, 40, -34)): p.limb((a[0], a[1], 3), (a[2], a[3], 2.5), cut=True)

def sprout(p):
    for e in ((-14, 74), (-40, 94)), ((-4, 78), (-10, 98)): p.limb((-4, 50, 12), (*e[0], 9), (*e[1], 3), both=True)
    p.blob((-16, 56), (-12, 20), (-22, -14), (0, -30), (22, -14), (12, 20), (16, 56), (0, 66))
    p.limb((-16, -12, 13), (-44, -4, 10), (-62, -26, 9), (-64, -44, 7), both=True)
    for q in ((-76, -70), (-62, -74), (-48, -62)): p.limb((-64, -42, 7), (*q, 2), both=True)
    p.blob((-40, -4), (-60, 14), (-84, 12), (-66, 26), (-46, 18), both=True)
    p.limb((0, -40, 12), (0, -24, 16))
    p.blob((0, -84), (-20, -70), (-18, -48), (0, -34), (18, -48), (20, -70))
    p.blob((-14, -70), (-40, -66), (-52, -92), (-28, -92), both=True); p.blob((-8, -76), (-18, -100), (0, -106), (18, -100), (8, -76))
    p.blob((-13, -60), (0, -70), (13, -60), (0, -50), cut=True); p.dot(0, -60, 5)
    p.limb((0, -24, 3), (2, 10, 3), (0, 54, 2), cut=True)
    for y in (-8, 14, 34): p.limb((1, y + 8, 3), (-10, y, 2), cut=True); p.limb((1, y + 8, 3), (12, y, 2), cut=True)

def glider(p):
    p.limb((0, 20, 18), (4, 56, 10), (-6, 84, 5), (10, 102, 2)); p.poly((4, 92), (26, 104), (8, 102))
    p.blob((0, -46), (-18, -30), (-18, 4), (0, 34), (18, 4), (18, -30))
    p.poly(*p.spline([(-12, -34), (-40, -66), (-72, -60), (-100, -26)], False), *p.spline([(-100, -26), (-78, -22), (-70, 8)], False), *p.spline([(-70, 8), (-54, 0), (-42, 30)], False), *p.spline([(-42, 30), (-28, 12), (-10, 22)], False), both=True)
    p.blob((0, -84), (-17, -68), (-13, -48), (0, -38), (13, -48), (17, -68)); p.poly((-15, -62), (-34, -98), (-4, -78), both=True)
    p.poly((-13, -66), (-3, -57), (-11, -56), both=True, cut=True)
    for e in ((-92, -26), (-70, 0), (-42, 22)): p.limb((-18, -34, 4), ((e[0] - 22) / 2, e[1] / 2 - 26, 3), (*e, 2), both=True, cut=True)
    p.limb((-8, 26, 8), (-18, 48, 6), (-14, 62, 3), both=True)

def volt(p):
    for q in (((-16, 12, 10), (-42, 22, 8), (-50, 60, 6), (-60, 92, 3)), ((-18, 0, 10), (-58, -4, 8), (-76, 28, 6), (-92, 52, 3)), ((-16, -16, 10), (-50, -38, 8), (-76, -24, 6), (-98, -38, 3))): p.limb(*q, both=True)
    p.blob((0, -36), (-26, -24), (-30, 8), (-18, 42), (0, 60), (18, 42), (30, 8), (26, -24))
    p.blob((0, -72), (-24, -62), (-24, -40), (0, -26), (24, -40), (24, -62))
    p.limb((-12, -64, 7), (-28, -84, 5), (-46, -88, 4), both=True); p.dot(-50, -89, 7, both=True)
    p.blob((-20, -56), (-8, -52), (-6, -42), (-18, -42), both=True, cut=True)
    p.poly((6, -20), (-16, 10), (-3, 10), (-8, 40), (16, 4), (3, 4), (12, -20), cut=True)

def hopper(p):
    p.limb((-22, 30, 26), (-62, 14, 24), (-78, 48, 15), (-52, 80, 11), both=True)
    p.blob((-42, 78), (-64, 80), (-92, 94), (-70, 96), (-44, 96), (-36, 90), both=True)
    p.blob((-38, -18), (0, -26), (38, -18), (44, 22), (28, 56), (0, 64), (-28, 56), (-44, 22))
    p.limb((-30, 8, 18), (-34, 44, 14), (-24, 76, 10), both=True); p.blob((-18, 74), (-34, 80), (-38, 94), (-10, 94), both=True)
    p.blob((-48, -30), (-38, -54), (0, -56), (38, -54), (48, -30), (28, -8), (0, -2), (-28, -8)); p.dot(-27, -60, 18, both=True)
    p.dot(-27, -61, 12, both=True, cut=True); p.limb((-27, -69, 5), (-27, -53, 5), both=True)
    p.limb((-38, -28, 3), (0, -18, 4), (38, -28, 3), cut=True)
    p.blob((0, 6), (-18, 16), (-14, 42), (0, 50), (14, 42), (18, 16), cut=True); p.blob((0, 11), (-13, 19), (-10, 39), (0, 45), (10, 39), (13, 19))

def wisp(p):
    p.blob((0, -96), (-30, -80), (-36, -44), (-44, -6), (-40, 40), (-30, 78), (-24, 50), (-12, 98), (-2, 56), (12, 104), (20, 52), (34, 84), (40, 40), (44, -6), (36, -44), (30, -80))
    p.limb((-34, -26, 18), (-66, -8, 13), (-76, -36, 9), both=True)
    for q in ((-98, -56), (-84, -68), (-68, -62)): p.limb((-76, -34, 8), (*q, 2), both=True)
    p.blob((0, -80), (-22, -66), (-22, -44), (0, -28), (22, -44), (22, -66), cut=True)
    p.blob((0, -68), (-13, -54), (0, -40), (13, -54)); p.dot(4, -57, 4, cut=True)
    for x in (-22, -8, 8, 22): p.limb((x * .7, -16, 2.5), (x, 14, 3.5), (x * 1.1, 46, 1), cut=True)

def titan(p):
    p.poly((-32, 22), (-3, 22), (-8, 58), (-6, 96), (-42, 96), (-36, 58), both=True)
    p.poly((-44, -48), (44, -48), (34, 2), (28, 34), (-28, 34), (-34, 2))
    p.blob((-40, -64), (-66, -62), (-80, -40), (-70, -22), (-44, -28), both=True)
    p.limb((-64, -28, 20), (-72, 4, 18), both=True); p.poly((-88, 4), (-58, 0), (-52, 36), (-60, 56), (-82, 56), (-92, 36), both=True)
    p.blob((-18, -52), (-20, -76), (0, -90), (20, -76), (18, -52), (0, -44)); p.poly((-16, -78), (-46, -82), (-58, -104), (-30, -98), (-8, -88), both=True)
    p.poly((-15, -70), (-3, -64), (-5, -59), (-14, -62), both=True, cut=True)
    p.dot(0, -18, 12, cut=True); p.dot(0, -18, 7)
    for a in ((-40, -38, -14, -26), (-32, 4, -10, -6), (-28, 20, 28, 20), (-36, 56, -8, 56), (-34, 72, -8, 72), (-76, -44, -50, -42), (-86, 14, -56, 12), (-84, 40, -56, 40), (-71, 40, -71, 56)):
        for m in (1, -1): p.limb((m * a[0], a[1], 3.5), (m * a[2], a[3], 3), cut=True)

def own(path):
    im = Image.open(path).convert("RGBA")
    a = im.getchannel("A")
    ink = ImageOps.invert(Image.alpha_composite(Image.new("RGBA", im.size, "white"), im).convert("L")).point(lambda v: min(255, v * 2))
    ink = ImageChops.multiply(ink, a) if a.getextrema()[0] < 128 else ink
    if a.getextrema()[0] < 128 and sum(ink.histogram()[128:]) < 0.15 * sum(a.histogram()[128:]): ink = a  # a light figure: its outline
    im = ink.crop(ink.getbbox() or (0, 0, *ink.size)); im.thumbnail((N - 4, N - 4), Image.LANCZOS)
    out = Image.new("L", (N, N), 0); out.paste(im, ((N - im.width) // 2, (N - im.height) // 2)); return out

folder = Path(sys.argv[1]) if len(sys.argv) > 1 else None
raw, sheet = bytearray(), Image.new("RGB", (5 * 320, 2 * 320), (0x5F, 0xFF, 0x20))
for i, f in enumerate((ember, boulder, streak, shard, sprout, glider, volt, hopper, wisp, titan)):
    mine = next((q for e in ("png", "jpg", "jpeg", "webp") if folder and (q := folder / f"{i + 1}.{e}").is_file()), None)
    if mine: im = own(mine); print(f"{i + 1}: your {mine.name}")
    else: p = Pen(); f(p); im = p.im.resize((N, N), Image.BOX)
    v = [min(3, (x * 3 + 127) // 255) for x in im.tobytes()]
    raw += bytes(v[k] | v[k + 1] << 2 | v[k + 2] << 4 | v[k + 3] << 6 for k in range(0, len(v), 4))
    sheet.paste((0, 0, 0), (i % 5 * 320, i // 5 * 320), Image.frombytes("L", (N, N), bytes(x * 85 for x in v)).resize((320, 320), Image.BICUBIC))
(HERE / "src/art.bin").write_bytes(raw); sheet.save(HERE / "art.png"); print(len(raw), "bytes")
