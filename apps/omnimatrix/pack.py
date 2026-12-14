"""Packs your own pictures and sounds: pack.py <pictures folder> <sounds folder>
Pictures: heatblast.png, four-arms.png ... (names as in src/scene.rs; case, spaces and dashes do not matter).
Sounds: open.wav turn.wav transform.wav timeout.wav ready.wav code.wav switch.wav new.wav (16-bit); open-1.wav for the first dial only, and so on. Anything missing: the name, or ours from sounds/ (make_sounds.py)."""
import math, operator, re, struct, sys, wave
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
from PIL import Image, ImageOps
HERE = Path(__file__).resolve().parent; N = 212; COLOURS = 15; MODEL = 640; LIMIT = 85_000
key = lambda s: re.sub(r"[^a-z0-9]", "", s.lower())
src = (HERE / "src/scene.rs").read_text(encoding="utf-8")
names = re.findall(r'"([^"]+)"', src[src.index("NAMES:"):src.index("];", src.index("NAMES:"))])

ZOOM = 3       # colours are picked at this many times the final size, then each pixel takes a vote
INK = 1.6      # what a dark pixel counts for in that vote, so thin outlines survive
ALIKE = 16     # colours closer than this become one
SPECK = 5      # smaller spots are painted over

def picture(path):
    """(palette, pixels): 0 outside, 1..15 this alien's own colours, dark to light."""
    im = Image.open(path).convert("RGBA"); a = im.getchannel("A")
    if a.getextrema()[0] >= 128: im.putalpha(ImageOps.invert(im.convert("L")).point(lambda v: 255 if v > 20 else 0))  # no transparency: cut off white
    im = im.crop(im.getchannel("A").point(lambda v: 255 if v > 24 else 0).getbbox())
    s = min((N - 2) / im.width, (N - 2) / im.height); w, h = max(1, round(im.width * s)), max(1, round(im.height * s)); W = w * ZOOM
    big = im.convert("RGBa").resize((W, h * ZOOM), Image.LANCZOS).convert("RGBA")
    A = big.getchannel("A").tobytes(); px = list(zip(*[iter(big.convert("RGB").tobytes())] * 3))
    same = lambda p, q: abs(p[0] - q[0]) + abs(p[1] - q[1]) + abs(p[2] - q[2]) < 24
    body = [px[i] for i in range(len(px) - W - 1) if A[i] > 200 and same(px[i], px[i + 1]) and same(px[i], px[i + W])]  # flat areas, not soft edges
    if len(body) < 500: body = [v for v, k in zip(px, A) if k > 150]
    strip = Image.new("RGB", (len(body), 1)); strip.putdata(body)
    raw = (strip.quantize(COLOURS, Image.Quantize.MEDIANCUT, kmeans=4).getpalette() + [0] * 48)[:COLOURS * 3]
    pal = [(0, 0, 0)] + [tuple(raw[i:i + 3]) for i in range(0, len(raw), 3)]
    far = lambda p, q: 2 * (p[0] - q[0]) ** 2 + 4 * (p[1] - q[1]) ** 2 + 3 * (p[2] - q[2]) ** 2
    memo = {}
    def pick(v):
        k = (v[0] >> 2, v[1] >> 2, v[2] >> 2)
        if k not in memo: memo[k] = min(range(1, COLOURS + 1), key=lambda i: far(v, pal[i]))
        return memo[k]
    ix = bytes(pick(v) if k >= 128 else 0 for v, k in zip(px, A))
    weight = [1] + [INK if (c[0] * 3 + c[1] * 6 + c[2]) / 10 < 50 else 1 for c in pal[1:]]
    out = Image.new("L", (N, N)); dx, dy = (N - w) // 2, (N - h) // 2
    for y in range(h):
        for x in range(w):
            votes = {}
            for j in range(ZOOM):
                at = (y * ZOOM + j) * W + x * ZOOM
                for v in ix[at:at + ZOOM]: votes[v] = votes.get(v, 0) + weight[v]
            out.putpixel((x + dx, y + dy), max(votes, key=votes.get))
    v = bytearray(out.tobytes())
    n = [v.count(i) for i in range(COLOURS + 1)]; to = list(range(COLOURS + 1)); live = [i for i in to[1:] if n[i]]
    while len(live) > 3:
        d, i, j = min((far(pal[i], pal[j]), i, j) for i in live for j in live if i < j)
        if d >= 9 * ALIKE ** 2: break
        t = n[i] + n[j]; pal[i] = tuple((p * n[i] + q * n[j]) // t for p, q in zip(pal[i], pal[j])); n[i] = t; live.remove(j); to = [i if k == j else k for k in to]
    v = bytearray(to[x] for x in v)
    for _ in range(2):
        seen = bytearray(N * N)
        for start in range(N * N):
            if seen[start]: continue
            c = v[start]; todo = [start]; seen[start] = 1; spot = []; beside = {}
            while todo:
                p = todo.pop(); spot.append(p); x, y = p % N, p // N
                for q, inside in ((p - 1, x > 0), (p + 1, x < N - 1), (p - N, y > 0), (p + N, y < N - 1)):
                    if not inside: continue
                    if v[q] != c: beside[v[q]] = beside.get(v[q], 0) + 1
                    elif not seen[q]: seen[q] = 1; todo.append(q)
            if len(spot) < SPECK and beside:
                for p in spot: v[p] = max(beside, key=beside.get)
    live = sorted((i for i in live if i in v), key=lambda i: far(pal[i], (0, 0, 0))); new = {0: 0, **{i: k + 1 for k, i in enumerate(live)}}
    colours = b"".join(struct.pack("<H", r >> 3 << 11 | g >> 2 << 5 | b >> 3) for r, g, b in (pal[i] for i in live))
    return bytes([len(live)]) + colours, bytes(new[x] for x in v)

def steps(v):
    """The yes/no questions the decoder asks, as (model cell, answer): like the left one? the one above? above right? else which."""
    for i, x in enumerate(v):
        c, up = i % N, i >= N
        w = v[i - 1] if c else 0; n = v[i - N] if up else 0; nw = v[i - N - 1] if up and c else 0; ne = v[i - N + 1] if up and c < N - 1 else 0
        ww = v[i - 2] if c > 1 else 0; nn = v[i - 2 * N] if i >= 2 * N else 0
        k = ((w == n) | (n == ne) << 1 | (w == nw) << 2 | (n == nw) << 3 | (w == ww) << 4 | (n == nn) << 5 | (w == 0) << 6) * 3
        yield k, int(x != w)
        if x == w: continue
        if n != w:
            yield k + 1, int(x != n)
            if x == n: continue
        if ne != w and ne != n:
            yield k + 2, int(x != ne)
            if x == ne: continue
        t = 1
        for s in (3, 2, 1, 0): b = x >> s & 1; yield 384 + w * 16 + t, b; t = t * 2 + b

def model(pics):
    n = [[1, 1] for _ in range(MODEL)]
    for v in pics:
        for k, b in steps(v): n[k][b] += 1
    return bytes(max(2, min(253, round(256 * z / (z + o)))) for z, o in n)

def squeeze(bits, p, rate=5):
    """Adaptive binary range coder (as in LZMA) for (cell of p, bit); cell None: an even chance."""
    p = list(p); low, rng, cache, pending, out = 0, 0xFFFFFFFF, 0, 1, bytearray()
    def shift():
        nonlocal low, cache, pending
        if low < 0xFF000000 or low > 0xFFFFFFFF:
            t = cache
            while pending: out.append((t + (low >> 32)) & 255); t = 255; pending -= 1
            cache = low >> 24 & 255
        pending += 1; low = (low & 0x00FFFFFF) << 8
    for i, b in bits:
        m = (rng >> 11) * (1024 if i is None else p[i])
        if b: low += m; rng -= m
        else: rng = m
        if i is not None: p[i] += -(p[i] >> rate) if b else (2048 - p[i]) >> rate
        while rng < 1 << 24: rng = rng << 8 & 0xFFFFFFFF; shift()
    for _ in range(5): shift()
    return bytes(out[1:])

# Sounds: a small transform codec (src/sound.rs plays it). Each frame of N samples becomes N frequencies (MDCT); per band
# its loudness, then the frequencies in steps that grow with it; what is too fine for a step is played as noise.
RATE = 16000; EDGE = (0, 4, 8, 12, 16, 20, 24, 32, 40, 48, 64, 80, 96, 128, 160, 192, 224, 256); CELLS = 134
SOUND_BYTES = 14_000  # for all together; the steps are chosen to fit

def load(path):
    with wave.open(str(path)) as w:
        assert w.getsampwidth() == 2, f"{path.name}: save it as a 16-bit WAV"
        ch, rate, raw = w.getnchannels(), w.getframerate(), w.readframes(w.getnframes())
    s = struct.unpack(f"<{len(raw) // 2}h", raw); s = [sum(s[i:i + ch]) / ch for i in range(0, len(s) - ch + 1, ch)]
    if rate != RATE:
        r = rate / RATE; m = max(1, round(r)); s = [sum(s[int(i * r):int(i * r) + m]) / m for i in range(int((len(s) - m) / r))]
    k = math.exp(-2 * math.pi * 120 / RATE)  # the tiny speaker has no bass: leave it out
    for _ in range(2):
        y = last = 0.0; o = []
        for x in s: y = k * (y + x - last); last = x; o.append(y)
        s = o
    top = max(map(abs, s)); loud = [i for i, x in enumerate(s) if abs(x) > top * .03]
    return [x * 28000 / top for x in s[max(0, loud[0] - 40):loud[-1] + 400]]

def spectrum(x, N):
    """MDCT, sine window, orthonormal."""
    win = [math.sin(math.pi * (i + .5) / (2 * N)) for i in range(2 * N)]; H = N // 2; g = math.sqrt(2 / N)
    cos = [[g * math.cos(math.pi / N * (n + .5) * (k + .5)) for n in range(N)] for k in range(N)]
    x = [0.0] * N + x + [0.0] * (2 * N); out = []
    for at in range(0, len(x) - 2 * N, N):
        v = [p * q for p, q in zip(x[at:], win)]
        f = [-v[3 * H - 1 - n] - v[3 * H + n] for n in range(H)] + [v[n] - v[N - 1 - n] for n in range(H)]
        out.append([sum(map(operator.mul, row, f)) for row in cos])
    return out

size = lambda s: (181 if s & 1 else 128) * 2 ** (s >> 1) / 128
def sound_bits(frames, N, q):
    """What the decoder asks, in its order."""
    edge = [e * N // 256 for e in EDGE]; was = [0] * 17; mags = [0] * (N + 2)
    for f in frames:
        now, d = [], 0
        for b in range(17):  # loudness in 3 dB steps, against the last frame
            part = f[edge[b]:edge[b + 1]]; rms = math.sqrt(sum(v * v for v in part) / len(part)); e = max(0, min(40, round(2 * math.log2(rms)))) if rms > 1 else 0
            guess = max(0, min(40, was[b] + (d // 2 if b else 0))); c = min(2, abs(d)) * 10; d = e - was[b]; r = e - guess
            yield c, int(r != 0)
            if r:
                yield c + 1, int(r < 0); m = abs(r)
                for i in range(1, 41):
                    yield c + 1 + min(i, 8), int(m > i)
                    if m <= i: break
            now.append(e)
        new = [0] * (N + 2); m1 = m2 = 0
        for b in range(17):
            s = (now[b] * 5 >> 3) + q + (b >> 3)
            if now[b] == 0 or s > now[b] + 1: m1 = m2 = 0; continue
            step = size(s)
            for k in range(edge[b], edge[b + 1]):
                m = int(abs(f[k]) / step + .36); near = 2 * m1 + m2 + mags[k] + 2 * mags[k + 1] + mags[k + 2]
                c = 30 + 13 * (near if near < 3 else 3 if near < 5 else 4 if near < 7 else 5 if near < 10 else 6 if near < 15 else 7)
                for i in range(60):
                    yield c + min(i, 12), int(m > i)
                    if m <= i: break
                m = min(m, 60)
                if m: yield None, int(f[k] < 0)
                m1, m2 = min(m, 15), m1; new[k + 1] = m1
        was, mags = now, new

def sounds(files):
    """Every recording in the frame length that packs it smaller, in the finest steps that fit."""
    both = [[(N, spectrum(x, N)) for N in (128, 256)] if x else None for x in (load(f) if f else None for f in files)]
    memo = {}
    def part(i, q):
        if (i, q) not in memo:
            memo[i, q] = min((struct.pack("<HBB", len(f), N // 128, q) + squeeze(sound_bits(f, N, q), [1024] * CELLS, 4) for N, f in both[i]), key=len) if both[i] else b""
        return memo[i, q]
    q = [23] * len(both); fits = lambda t: sum(len(part(i, v)) for i, v in enumerate(t)) <= SOUND_BYTES
    while True:  # finer steps, the coarsest first, as long as all fit
        for i in sorted(range(len(q)), key=lambda i: (-q[i], len(part(i, q[i])))):
            t = q[:i] + [q[i] - 1] + q[i + 1:]
            if q[i] > 4 and both[i] and fits(t): q = t; break
        else: break
    parts = [part(i, v) for i, v in enumerate(q)]
    return parts, q

def table(parts):
    at, off = 4 * (len(parts) + 1), []
    for p in parts: off.append(at); at += len(p)
    return struct.pack(f"<{len(parts) + 1}I", *off, at) + b"".join(parts)

def main():
    pics, snds = (Path(p) for p in sys.argv[1:3])
    have = {key(f.stem): f for f in pics.iterdir() if f.suffix.lower() in (".png", ".jpg", ".jpeg", ".webp")}
    known = {key(n) for n in names}
    todo = [n for n in names if key(n) in have]
    with ProcessPoolExecutor() as pool: pix = dict(zip(todo, pool.map(picture, [have[key(n)] for n in todo])))
    prior = model([v for _, v in pix.values()])
    art = prior + table([pix[n][0] + squeeze(steps(pix[n][1]), [x * 8 for x in prior]) if n in pix else b"" for n in names])
    # a sound without a file of yours is played live from src/synth.bin (make_sounds.py)
    files, slots = [], []  # each dial may have its own: open-1.wav, else open.wav
    for n, other in (("open", ""), ("turn", ""), ("transform", ""), ("timeout", ""), ("ready", ""), ("code", "turn"), ("switch", "ready"), ("new", "ready")):
        for dial in "123":
            f = next((f for k in (n, other) if k for f in (snds / f"{k}-{dial}.wav", snds / f"{k}.wav") if f.is_file()), None)
            if f and f not in files: files.append(f)
            slots.append(files.index(f) if f else 255)
    parts, q = sounds(files); snd = bytes([255 not in slots, *slots]) + table(parts)  # all there: the recipe player is left out of the app
    if len(art) + len(snd) > LIMIT: sys.exit(f"too big: pictures {len(art)} + sounds {len(snd)} bytes, at most {LIMIT}. Lower SOUND_BYTES.")
    (HERE / "src/art.bin").write_bytes(art); (HERE / "src/sounds.bin").write_bytes(snd)
    print(f"{len(names)} aliens, {sum(key(n) in have for n in names)} with a picture ({len(art)} bytes); sounds {len(snd)} bytes {[len(p) for p in parts]}, steps {q}")
    for k in have.keys() - known: print("no alien called", have[k].name)

if __name__ == "__main__": main()
