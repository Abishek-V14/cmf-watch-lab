//! The sounds, 16 kHz, 16-bit, mono. Ours are played live from a recipe (make_sounds.py, 4 KB instead of 41 KB of
//! recordings); your own recordings (pack.py, about 1.4 KB a second) take their place.
use cmf_wp2_ui::motion::sin;
pub const RATE_KHZ: u8 = 16;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Open, Turn, Transform, Timeout, Ready,
    /// A turn of a code, a code accepted, and the new dial after it.
    Code, Switch, New,
}

const CLIPS: &[u8] = include_bytes!("sounds.bin");
/// Some cue has no recording: the recipe player is needed. Otherwise the compiler leaves it out, with its recipe.
const LIVE: bool = CLIPS[0] == 0;
/// Which recording each cue has on each of the three dials (255: none); then their places.
const SLOTS: usize = 24;
fn at(i: usize) -> usize { let i = 1 + SLOTS + i * 4; 1 + SLOTS + u32::from_le_bytes([CLIPS[i], CLIPS[i + 1], CLIPS[i + 2], CLIPS[i + 3]]) as usize }

/// Range decoder for adaptive bits (as in LZMA), for the pictures and the recordings.
#[derive(Clone, Copy)]
pub struct Bits { data: &'static [u8], at: usize, range: u32, code: u32 }

impl Bits {
    pub fn new(data: &'static [u8]) -> Self {
        let mut b = Bits { data, at: 0, range: u32::MAX, code: 0 };
        for _ in 0..4 { b.code = b.code << 8 | b.next(); }
        b
    }
    fn next(&mut self) -> u32 { self.at += 1; self.data.get(self.at - 1).copied().unwrap_or(0) as u32 }
    pub fn bit(&mut self, p: &mut u16, rate: u32) -> bool {
        let m = (self.range >> 11) * *p as u32;
        let one = self.code >= m;
        if one { self.code -= m; self.range -= m; *p -= *p >> rate; } else { self.range = m; *p += (2048 - *p) >> rate; }
        while self.range < 1 << 24 { self.range <<= 8; self.code = self.code << 8 | self.next(); }
        one
    }
}

const FRAME: usize = 256;
const EDGE: [u16; 18] = [0, 4, 8, 12, 16, 20, 24, 32, 40, 48, 64, 80, 96, 128, 160, 192, 224, 256];

/// Plays a recording: a small transform codec, see pack.py.
struct Tape {
    bits: Bits,
    cells: [u16; 134],
    n: usize, // frame length, 128 or 256
    q: i32,
    rand: u32,
    loud: [i8; 17],
    near: [u8; FRAME + 2],
    f: [i32; FRAME],
    tail: [i16; FRAME],
    out: [i16; FRAME],
}

/// The size of step `s`: 3 dB each.
fn size(s: i32) -> i32 { (if s & 1 == 1 { 181 } else { 128 } << (s >> 1)) >> 7 }
fn turn(re: i32, im: i32, phase: usize) -> (i32, i32) {
    // (re, im) turned back by `phase` (65536 = full circle)
    let (s, c) = (sin(phase as u16) as i64, sin((phase as u16).wrapping_add(16384)) as i64);
    (((re as i64 * c + im as i64 * s) >> 14) as i32, ((im as i64 * c - re as i64 * s) >> 14) as i32)
}

impl Tape {
    const fn new() -> Self {
        Tape { bits: Bits { data: &[], at: 0, range: 0, code: 0 }, cells: [0; 134], n: 0, q: 0, rand: 0, loud: [0; 17], near: [0; FRAME + 2],
            f: [0; FRAME], tail: [0; FRAME], out: [0; FRAME] }
    }

    /// Returns its length in samples.
    fn start(&mut self, data: &'static [u8]) -> usize {
        (self.n, self.q, self.bits, self.rand) = (data[2] as usize * 128, data[3] as i32, Bits::new(&data[4..]), 10);
        self.cells.fill(1024);
        self.loud.fill(0);
        self.near.fill(0);
        self.tail.fill(0);
        u16::from_le_bytes([data[0], data[1]]) as usize * self.n
    }

    fn noise(&mut self, level: i32) -> i32 {
        self.rand = self.rand.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (level as i64 * ((self.rand >> 16) as i64 - 32768) >> 15) as i32
    }

    /// The next frame into `out`.
    fn frame(&mut self) {
        let mut d = 0i32;
        for b in 0..17 {
            let was = self.loud[b] as i32;
            let c = d.abs().min(2) as usize * 10;
            let mut e = (was + (d >> 1)).clamp(0, 40);
            if self.bits.bit(&mut self.cells[c], 4) {
                let less = self.bits.bit(&mut self.cells[c + 1], 4);
                let mut m = 1;
                while m < 41 && self.bits.bit(&mut self.cells[c + 1 + m.min(8)], 4) { m += 1; }
                e = (e + if less { -(m as i32) } else { m as i32 }).clamp(0, 40);
            }
            d = e - was;
            self.loud[b] = e as i8;
        }
        let (mut m1, mut m2) = (0usize, 0usize);
        let mut before = 0usize; // what `near` held at k, before this frame's value went in
        for b in 0..17 {
            let e = self.loud[b] as i32;
            let s = (e * 5 >> 3) + self.q + (b as i32 >> 3);
            let coded = e > 0 && s <= e + 1;
            let (step, hiss) = (size(s), if e == 0 { 0 } else if coded { size(s) / 2 } else { size(e) * 7 / 4 });
            if !coded { (m1, m2) = (0, 0); }
            for k in EDGE[b] as usize * self.n / FRAME..EDGE[b + 1] as usize * self.n / FRAME {
                let old = self.near[k + 1] as usize;
                let mut m = 0;
                if coded {
                    let near = 2 * m1 + m2 + before + 2 * old + self.near[k + 2] as usize;
                    let c = 30 + 13 * match near { 0..3 => near, 3..5 => 3, 5..7 => 4, 7..10 => 5, 10..15 => 6, _ => 7 };
                    while m < 60 && self.bits.bit(&mut self.cells[c + m.min(12)], 4) { m += 1; }
                    (m1, m2) = (m.min(15), m1);
                }
                self.f[k] = if m == 0 { self.noise(hiss) } else {
                    let v = m as i32 * step;
                    if self.bits.bit(&mut 1024, 15) { -v } else { v }
                };
                before = old;
                self.near[k + 1] = m.min(15) as u8;
            }
        }
        self.wave();
    }

    /// Frequencies to samples: DCT-IV by way of a half-length FFT, then the overlap with the last frame.
    fn wave(&mut self) {
        let (n, h) = (self.n, self.n / 2);
        let unit = 8192 / n; // 65536 / 8n
        let (mut re, mut im) = ([0i32; FRAME / 2], [0i32; FRAME / 2]);
        let shift = 32 - h.trailing_zeros();
        for i in 0..h {
            let j = ((i as u32).reverse_bits() >> shift) as usize;
            (re[j], im[j]) = turn(self.f[2 * i], self.f[n - 1 - 2 * i], (4 * i + 1) * unit);
        }
        let (mut len, mut stage) = (1, 0);
        while len < h {
            for j in 0..len {
                let phase = j * 32768 / len;
                for a in (j..h).step_by(2 * len) {
                    let (r, i) = turn(re[a + len], im[a + len], phase);
                    let half = stage & 1; // halved every other time: the sum stays as loud as its parts
                    (re[a + len], im[a + len]) = ((re[a] - r) >> half, (im[a] - i) >> half);
                    (re[a], im[a]) = ((re[a] + r) >> half, (im[a] + i) >> half);
                }
            }
            (len, stage) = (len * 2, stage + 1);
        }
        for i in 0..h {
            let (r, m) = turn(re[i], im[i], (4 * i + 1) * unit);
            let fit = |v: i32| if stage & 1 == 1 { (v as i64 * 11585 >> 14) as i32 } else { v };
            (self.f[2 * i], self.f[n - 1 - 2 * i]) = (fit(r), fit(-m));
        }
        let y = &self.f;
        let window = |i: usize, v: i32| ((v as i64 * sin(((2 * i + 1) * unit) as u16) as i64) >> 14) as i32;
        for i in 0..n {
            let v = if i < h { y[h + i] } else { -y[h + n - 1 - i] };
            self.out[i] = (window(i, v) + self.tail[i] as i32).clamp(-30500, 30500) as i16;
        }
        for i in 0..n {
            let v = if i < h { -y[h - 1 - i] } else { -y[i - h] };
            self.tail[i] = window(n - 1 - i, v).clamp(-32768, 32767) as i16;
        }
    }
}

static RECIPE: &[u8] = include_bytes!("synth.bin");
fn word(i: usize) -> usize { u16::from_le_bytes([RECIPE[i], RECIPE[i + 1]]) as usize }
/// Length of each cue in samples, echo included.
const LENGTH: [usize; 5] = [9920, 1360, 23200, 36800, 10560];
const VOICES: usize = 20;
const BLOCK: usize = 64;
const DELAY: usize = if LIVE { 1344 } else { 1 };
const NOISE: u8 = 4;

/// One layer of a sound. `a`, `b`: two phases for a tone, the two filter states for noise.
#[derive(Clone, Copy)]
struct Voice { at: usize, a: u32, b: u32 }

pub struct Clip {
    taped: bool, // a recording, else the recipe
    tape: Tape,
    pos: usize,          // in samples
    len: usize,
    voices: [Voice; VOICES],
    count: usize,
    echo: (usize, i32),
    drive: i32,
    gain: i32,
    rand: u32,
    high: (i32, i32),
    past: [i16; DELAY],
    block: [i16; BLOCK],
}

/// tanh(x), both Q14.
fn limit(x: i32) -> i32 {
    const T: [i32; 18] = [0, 4013, 7571, 10406, 12478, 13898, 14830, 15424, 15795, 16024, 16163, 16249, 16302, 16333, 16353, 16365, 16373, 16377];
    let m = x.abs().min(16 * 4096);
    let i = (m >> 12) as usize;
    let y = T[i] + ((T[i + 1] - T[i]) * (m & 4095) >> 12);
    if x < 0 { -y } else { y }
}

impl Clip {
    pub const fn silent() -> Self {
        Clip {
            taped: false, tape: Tape::new(), pos: 0, len: 0, voices: [Voice { at: 0, a: 0, b: 0 }; VOICES], count: 0, echo: (1, 0), drive: 16, gain: 16,
            rand: 1, high: (0, 0), past: [0; DELAY], block: [0; BLOCK],
        }
    }

    pub fn stop(&mut self) { (self.pos, self.len) = (0, 0); }

    /// False if this cue has no sound.
    pub fn play(&mut self, cue: Cue, dial: usize) -> bool {
        let slot = CLIPS[1 + cue as usize * 3 + dial % 3];
        (self.pos, self.taped) = (0, slot != 255);
        if self.taped || !LIVE {
            let c = slot as usize;
            self.len = self.tape.start(&CLIPS[at(c)..at(c + 1)]);
            return true;
        }
        let c = match cue { Cue::Code => 1, Cue::Switch => 4, Cue::New => { self.len = 0; return false; } c => c as usize };
        (self.len, self.high, self.rand) = (LENGTH[c], (0, 0), 10);
        self.past.fill(0);
        let mut i = word(c * 2);
        self.echo = (word(i).clamp(1, DELAY), RECIPE[i + 2] as i32);
        (self.drive, self.gain) = (RECIPE[i + 3] as i32, RECIPE[i + 4] as i32);
        self.count = (RECIPE[i + 5] as usize).min(VOICES);
        i += 6;
        for v in &mut self.voices[..self.count] {
            *v = Voice { at: i, a: 0, b: 0 };
            i += 6 + RECIPE[i + 3] as usize * 3;
        }
        true
    }

    pub fn busy(&self) -> bool { self.pos < self.len }

    /// The next `BLOCK` samples of the recipe.
    fn render(&mut self) {
        let mut mix = [0i32; BLOCK];
        for v in &mut self.voices[..self.count] {
            let r = &RECIPE[v.at..];
            let (kind, attack, shift, points) = (r[0], r[1] as i32 * 4, r[2] as usize, r[3] as usize);
            let start = u16::from_le_bytes([r[4], r[5]]) as usize * 16;
            let point = |k: usize| (u16::from_le_bytes([r[6 + k * 3], r[7 + k * 3]]) as i32, r[8 + k * 3] as i32);
            for (n, out) in mix.iter_mut().enumerate() {
                let Some(t) = (self.pos + n).checked_sub(start) else { continue };
                let (k, part) = (t >> shift, (t & ((1 << shift) - 1)) as i32);
                if k + 1 >= points { break; }
                let ((p0, l0), (p1, l1)) = (point(k), point(k + 1));
                let pitch = p0 + ((p1 - p0) * part >> shift);
                let mut level = (l0 << 8) + ((l1 - l0) * 256 * part >> shift); // Q15
                if (t as i32) < attack { level = level * t as i32 / attack; }
                let wave = if kind == NOISE {
                    self.rand ^= self.rand << 13;
                    self.rand ^= self.rand >> 17;
                    self.rand ^= self.rand << 5;
                    let (mut lo, mut band) = (v.a as i32, v.b as i32);
                    lo += (pitch * (band >> 2)) >> 14;
                    let hi = (self.rand >> 17) as i32 - 16384 - lo - (band * 77 >> 8);
                    band += (pitch * (hi >> 2)) >> 14;
                    (v.a, v.b) = (lo as u32, band as u32);
                    band
                } else {
                    let turn = pitch as u32 * 67_109; // Hz * 4 to 2^32 per second at 16 kHz
                    v.a = v.a.wrapping_add(turn);
                    v.b = v.b.wrapping_add(turn + turn / 2);
                    let x = (v.a >> 16) as u16;
                    match kind {
                        0 => sin(x),
                        1 => (v.a >> 17) as i32 - 16384,
                        2 => if x < 32768 { 16384 } else { -16384 },
                        _ => sin(x.wrapping_add((sin((v.b >> 16) as u16) * 31291 >> 14) as u16)),
                    }
                };
                *out += (wave >> 2) * (level >> 2) >> 11;
            }
        }
        for (n, &x) in mix.iter().enumerate() {
            let slot = (self.pos + n) % self.echo.0;
            let x = x + (self.past[slot] as i32 * 2 * self.echo.1 >> 8);
            self.past[slot] = (x >> 1).clamp(-32768, 32767) as i16;
            let x = limit(x * self.drive >> 4);
            // the tiny speaker has no bass: give that room to the rest
            self.high = (x, (self.high.1 + x - self.high.0) * 238 >> 8);
            self.block[n] = (self.high.1 * self.gain >> 3).clamp(-30500, 30500) as i16;
        }
    }

    fn sample(&mut self) -> i16 {
        if !self.busy() { return 0; }
        let s = if self.taped || !LIVE {
            let i = self.pos % self.tape.n;
            if i == 0 { self.tape.frame(); }
            self.tape.out[i]
        } else {
            if self.pos % BLOCK == 0 { self.render(); }
            self.block[self.pos % BLOCK]
        };
        self.pos += 1;
        s
    }

    /// Fills `b` with samples, silence after the end.
    /// `level`: 256 is full loudness.
    pub fn fill(&mut self, b: &mut [u8], level: i32) {
        for s in b.chunks_exact_mut(2) { s.copy_from_slice(&((self.sample() as i32 * level >> 8) as i16).to_le_bytes()); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // OMNI_OUT=<dir>: writes the sounds as raw 16-bit samples
    #[test]
    fn cues_play_and_end() {
        let mut c = Clip::silent();
        for (cue, dial) in [Cue::Open, Cue::Turn, Cue::Transform, Cue::Timeout, Cue::Ready, Cue::Code, Cue::Switch, Cue::New].into_iter().flat_map(|c| (0..3).map(move |d| (c, d))) {
            if !c.play(cue, dial) { continue; }
            let mut raw = Vec::new();
            while c.busy() { raw.push(c.sample()); }
            let peak = raw.iter().map(|s| s.unsigned_abs()).max().unwrap();
            println!("{cue:?}-{} {:.2} s peak {peak} clipped {}", dial + 1, raw.len() as f32 / 16000.0, raw.iter().filter(|s| s.unsigned_abs() >= 30500).count());
            assert!(peak > 20_000 && c.sample() == 0, "{cue:?} {peak}");
            if let Ok(dir) = std::env::var("OMNI_OUT") { std::fs::write(format!("{dir}/{cue:?}-{}.raw", dial + 1), raw.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<_>>()).unwrap(); }
        }
    }
}
