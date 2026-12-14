"""Our five sounds, designed from scratch (nothing sampled): layers of tones and noise, an echo, a soft limiter.
Writes src/synth.bin, the recipe the watch plays them from (src/sound.rs). 16 kHz.

Recipe: 5 x u16 offset of each cue, + end. A cue: echo delay u16, echo level u8, drive u8 (1/16), output gain u8 (1/16),
layers u8, then the layers: kind u8, attack u8 (1/4 ms), step u8 (log2 samples between points), points u8,
start u16 (1/16 ms units of samples/16), points x (pitch u16, level u8). Pitch: Hz x 4, or the filter's f in 1/65536."""
import math, struct
from pathlib import Path
R = 16000
SINE, SAW, SQUARE, FM, NOISE = range(5)
layers = []
def points(s, at_t, step):
    n = math.ceil(s * R / (1 << step)) + 1
    return [at_t(min(s, i * (1 << step) / R)) for i in range(n)]
def add(kind, at, s, a, step, pts):
    assert len(pts) < 256
    layers.append(struct.pack("<BBBBH", kind, max(1, min(255, round(a * 4000))), step, len(pts), round(at * R / 16)) +
                  b"".join(struct.pack("<HB", min(65535, round(p)), max(0, min(255, round(v * 128)))) for p, v in pts))
def tone(at, s, f0, f1, vol, kind=SINE, a=.004, curve=1.0, decay=0.0, vib=0.0, detune=(0,)):
    step = 7 if vib or s < .1 else 8
    if s < .04: step = 5
    for d in detune:
        def p(t):
            return (4 * f0 * (f1 / f0) ** ((t / s) ** curve) * (1 + d) * (1 + vib * math.sin(2 * math.pi * 31 * t)),
                    vol / len(detune) * math.exp(-decay * t) if t < s else 0)
        add(kind, at, s, a, step, points(s, p, step))
def noise(at, s, f0, f1, vol, decay=0.0, a=.002):
    step = 5 if s < .04 else 8
    add(NOISE, at, s, a, step, points(s, lambda t: (65536 * 2 * math.sin(math.pi * min(.15, f0 * (f1 / f0) ** (t / s) / R)), vol * math.exp(-decay * t) if t < s else 0), step))
def click(at, f, vol):
    noise(at, .018, f, f * .6, vol, 160, .0004); tone(at, .03, f * .55, f * .4, vol * .7, SINE, .0005, decay=110)
cues = []
def cue(echo, level, drive, gain):
    global layers
    cues.append(struct.pack("<HBBBB", round(echo * R), round(level * 256), round(drive * 16), round(gain * 16), len(layers)) + b"".join(layers)); layers = []

# open: the dial springs up, a clack, then a rising two-part hum
click(0, 2600, 1.0); click(.055, 1700, .9)
tone(.07, .34, 330, 990, .5, FM, .02, .7, detune=(-.006, .006)); tone(.2, .3, 1320, 1980, .35, SINE, .03, decay=5); noise(.07, .3, 900, 4200, .25, 3)
cue(.061, .22, 1.6, .94)
# turn: a ratchet
click(0, 3200, 1.0); click(.026, 2100, .6)
cue(.011, .15, 1.2, 1.12)
# transform: slam, surge, flash, shimmer
click(0, 1500, 1.4); tone(0, .16, 420, 120, 1.0, FM, .001, decay=14)
tone(.06, .5, 180, 2100, .55, SAW, .05, 1.6, detune=(-.012, 0, .012)); noise(.06, .52, 500, 5200, .55, 0, .06)
noise(.56, .5, 5200, 700, .9, 6); tone(.56, .55, 1500, 420, .6, FM, .002, .6, 4, .02, (-.008, .008))
for i, f in enumerate((1180, 1480, 1770, 2360)): tone(.62 + i * .05, .7 - i * .05, f, f * .985, .2, SINE, .01, decay=4.5)
cue(.083, .33, 1.8, .75)
# timeout: four falling warnings, then it runs down
for i in range(4): tone(i * .3, .2, 1250, 860, .7, SQUARE, .004, .8, 2, 0, (-.005, .005)); tone(i * .3, .2, 2500, 1720, .25, SINE, .004, .8, 4)
tone(1.2, 1.0, 1300, 130, .7, SAW, .01, 1.3, .6, .03, (-.01, .01)); noise(1.2, .95, 3800, 350, .4, 1.5)
cue(.071, .2, 1.5, .88)
# ready: charged again
click(0, 2200, .7); tone(.03, .16, 700, 1400, .5, FM, .006, decay=4); tone(.17, .42, 1400, 1420, .5, FM, .004, decay=6, detune=(-.004, .004)); tone(.17, .42, 2100, 2120, .25, SINE, .004, decay=6)
cue(.061, .22, 1.6, .94)

at, head = 12, []
for c in cues: head.append(at); at += len(c)
out = struct.pack("<6H", *head, at) + b"".join(cues)
(Path(__file__).resolve().parent / "src/synth.bin").write_bytes(out); print(len(out), "bytes")
