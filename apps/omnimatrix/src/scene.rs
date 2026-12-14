//! States and drawing. Shapes and timings were measured from videos of Omnimatrix on a Galaxy Watch. No watch calls.
use crate::sound::{Bits, Cue};
use cmf_wp2_ui::color::blend565;
use cmf_wp2_ui::motion::{Q14, cos, isqrt, sin};
use cmf_wp2_ui::{C, Fb, ONE, Rgb, SIZE, Surface, font};

const GREEN: u16 = 0x47E0;
const RED: u16 = 0xF900;
const BLUE: u16 = 0x019F;
const SLATE: u16 = 0x39CA;
const BLACK: u16 = 0;
const WHITE: u16 = 0xFFFF;
const R: i32 = C;

/// Master Control's choices; the middle one is the default.
const IN_USE: [(u32, &str); 3] = [(60_000, "1 min"), (120_000, "2 min"), (300_000, "5 min")];
/// How much of each sample is played, in 256ths: about half as loud from step to step.
pub const VOLUME: [(i32, &str); 4] = [(0, "Off"), (40, "Low"), (100, "Medium"), (256, "High")];
/// How hard the motor runs, in thousandths; in the order they are saved, and the order a tap goes through them.
pub const VIBRATION: [(u16, &str, u8); 3] = [(400, "On", 2), (0, "Off", 0), (240, "Reduced", 1)];
/// Which of the first two dials have all the aliens.
const EVERY: [&str; 3] = ["Off", "Prototype", "Both dials"];
const RECHARGE: [(u32, &str); 3] = [(10_000, "10 s"), (30_000, "30 s"), (60_000, "1 min")];
// per dial: the dial opening, the transformation, the end of the time in use
pub const OPEN_MS: [u32; 3] = [500, 420, 240];
pub const FLASH_MS: [u32; 3] = [1_060, 800, 1_360];
pub const TIMEOUT_MS: [u32; 3] = [4_100, 430, 1_000];
/// The next alien coming in: how long the old one takes to go, and all of it. The third dial just changes.
const MOVE_MS: [(u32, u32); 3] = [(150, 300), (250, 420), (0, 0)];
pub const SELECT_MS: u32 = 20_000;
pub const SWITCH_MS: u32 = 2_600;
/// Completed only: the chosen alien's dial unfolding, before the tap that transforms.
pub const ARMED_MS: u32 = 900;
pub const DOUBLE_MS: u32 = 500;
const TAP_MS: u32 = 20;

/// Every alien of the three series; the Completed dial has them all. Then the ultimate forms.
pub static NAMES: [&str; 73] = [
    "Heatblast", "Wildmutt", "Diamondhead", "XLR8", "Grey Matter", "Four Arms", "Stinkfly", "Ripjaws", "Upgrade", "Ghostfreak",
    "Cannonbolt", "Wildvine", "Blitzwolfer", "Snare-oh", "Frankenstrike", "Upchuck", "Ditto", "Eye Guy", "Way Big", "Spitter",
    "Buzzshock", "Arctiguana",
    "Swampfire", "Echo Echo", "Humungousaur", "Jetray", "Big Chill", "Chromastone", "Brainstorm", "Spidermonkey", "Goop", "Alien X",
    "Lodestar", "Rath", "Nanomech", "Water Hazard", "Terraspin", "NRG", "Armodrillo", "AmpFibian", "Fasttrack", "Clockwork",
    "ChamAlien", "Eatle", "Jury Rigg",
    "Feedback", "Bloxx", "Gravattack", "Crashhopper", "Ball Weevil", "Walkatrout", "Pesky Dust", "Mole-Stache", "The Worst",
    "Kickin Hawk", "Toepick", "Astrodactyl", "Bullfrag", "Atomix", "Gutrot", "Whampire", "Shocksquatch",
    "Ultimate Swampfire", "Ultimate Echo Echo", "Ultimate Humungousaur", "Ultimate Big Chill", "Ultimate Spidermonkey", "Ultimate Cannonbolt",
    "Ultimate Wildmutt", "Ultimate Way Big", "Ultimate Gravattack", "Ultimate Rath", "Ultimate Arctiguana",
];
const ALIENS: usize = 62;
/// First alien and how many, per dial.
const SETS: [(usize, usize); 3] = [(0, 22), (22, 23), (0, ALIENS)];

/// The ultimate form of an alien, if it has one.
fn ultimate(n: usize) -> Option<usize> { (ALIENS..NAMES.len()).find(|&u| NAMES[u].ends_with(NAMES[n])) }

/// How far a finger went sideways. After a short press the watch reports the lift too near to (0, 0), by the same share
/// in x and y; that share is taken out, or a quick tap would count as a swipe to the left.
pub fn sideways(down: (i32, i32), up: (i32, i32)) -> i32 {
    let y = down.1.max(1);
    up.0 - down.0 * up.1.clamp(0, y) / y
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase { Idle, Select, Armed, Flash, InUse, Timeout, Recharge, Switch, Master }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Input {
    /// +1 clockwise or a swipe to the right, -1 the other way.
    Turn(i32),
    Tap(i32),
    /// Held on the glass: the ultimate form of the alien shown, if it has one.
    Hold,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dial {
    pub phase: Phase,
    pub model: usize, // 0 Prototype, 1 Recalibrated, 2 Completed
    pub pick: [u8; 3],
    pub since: u32,
    /// Which of `VOLUME`.
    pub volume: u8,
    /// Which of `VIBRATION`.
    pub buzz: u8,
    /// Aliens in full colour; otherwise as the original shows them: a black shape, or drawn in green.
    pub colour: bool,
    /// Which of `IN_USE` and `RECHARGE`.
    pub timers: [u8; 2],
    /// The crown moves one alien per slow turn, not one per click.
    pub calm: bool,
    /// Which of `EVERY`.
    pub every: u8,
    code: u32, // the last turns, 1 = right, under a marker bit
    tapped: Option<u32>,
    from: u8, // the dial before a code
    /// The alien shown is in its ultimate form.
    pub evolved: bool,
    moved: Option<(u32, i32, u8)>, // the last change of alien: when, which way, from which
}

fn set(model: usize, every: u8) -> (usize, usize) { if model < every as usize { SETS[2] } else { SETS[model] } }

// L = 0, R = 1, first turn highest
const CODES: [(u32, Phase, usize); 4] =
    [(0b0010_0101, Phase::Switch, 0), (0b1101_1010, Phase::Switch, 1), (0b1100_1100, Phase::Switch, 2), (0b0101_0011, Phase::Master, 0)];

impl Dial {
    pub fn new(b: &[u8], now: u32) -> Self {
        let g = |i: usize| b.get(i).copied().unwrap_or(0);
        let every = g(10) % 3;
        let pick = core::array::from_fn(|i| if (g(i + 1) as usize) < set(i, every).1 { g(i + 1) } else { 0 });
        Dial { phase: Phase::Idle, model: g(0) as usize % 3, pick, since: now, volume: (g(4) % 4 + 3) % 4, buzz: g(5) % 3, colour: g(6) == 1,
            timers: [7, 8].map(|i| if (1..=3).contains(&g(i)) { g(i) - 1 } else { 1 }), calm: g(9) == 1, every, code: 1, tapped: None, from: 0, evolved: false, moved: None }
    }

    pub fn bytes(&self) -> [u8; 11] {
        [self.model as u8, self.pick[0], self.pick[1], self.pick[2], (self.volume + 1) % 4, self.buzz, self.colour as u8,
            self.timers[0] + 1, self.timers[1] + 1, self.calm as u8, self.every]
    }

    fn in_use(&self) -> u32 { IN_USE[self.timers[0] as usize].0 }
    fn recharge(&self) -> u32 { RECHARGE[self.timers[1] as usize].0
    }

    /// First alien and how many, on this dial.
    fn set(&self) -> (usize, usize) { set(self.model, self.every) }

    pub fn alien(&self) -> usize { let n = self.beside(0); if self.evolved { ultimate(n).unwrap_or(n) } else { n } }

    /// Holding does something now.
    pub fn can_evolve(&self) -> bool { self.phase == Phase::Select && !self.evolved && ultimate(self.beside(0)).is_some() }

    /// Goes to the next of `EVERY`; the dials keep the alien they are on if it is still there.
    fn next_every(&mut self) {
        let was = self.every;
        self.every = (was + 1) % 3;
        for (i, p) in self.pick.iter_mut().enumerate() {
            let (n, (first, many)) = (set(i, was).0 + *p as usize, set(i, self.every));
            *p = if (first..first + many).contains(&n) { (n - first) as u8 } else { 0 };
        }
    }

    fn beside(&self, by: i32) -> usize {
        let (first, n) = self.set();
        first + (self.pick[self.model] as i32 + by).rem_euclid(n as i32) as usize
    }

    fn go(&mut self, phase: Phase, now: u32) { (self.phase, self.since, self.code, self.tapped, self.evolved, self.moved) = (phase, now, 1, None, false, None); }

    /// Crown press on a sub-screen; false: leave the app.
    pub fn back(&mut self, now: u32) -> bool {
        let sub = matches!(self.phase, Phase::Master | Phase::Select | Phase::Armed);
        if sub { self.go(Phase::Idle, now); }
        sub
    }

    /// Returns the motor pulse in ms.
    pub fn input(&mut self, i: Input, now: u32) -> u32 {
        match (self.phase, i) {
            (Phase::Idle, Input::Turn(by)) => {
                self.code = (self.code << 1 | (by > 0) as u32) & 0x1FF | if self.code >= 0x80 { 0x100 } else { 0 };
                if let Some(c) = CODES.iter().find(|c| self.code == 0x100 | c.0) {
                    if c.1 == Phase::Switch { (self.from, self.model) = (self.model as u8, c.2); }
                    self.go(c.1, now);
                    return 150;
                }
                15
            }
            (Phase::Idle, Input::Tap(_)) => { self.go(Phase::Select, now); 40 }
            (Phase::Select, Input::Turn(_) | Input::Hold) => {
                let by = if let Input::Turn(by) = i { by } else { 0 };
                if by == 0 && !self.can_evolve() { return 0; }
                let (go, all) = MOVE_MS[self.model];
                // turned again before it was there: no second way out
                let busy = self.opening(now).is_some() || self.moved.is_some_and(|m| now.wrapping_sub(m.0) < all);
                self.moved = Some((if busy { now.wrapping_sub(go) } else { now }, if by == 0 { 1 } else { by }, self.alien() as u8));
                self.evolved = by == 0;
                self.pick[self.model] = (self.beside(by) - self.set().0) as u8;
                self.since = now.wrapping_sub(OPEN_MS[self.model]); // it is open now
                if by == 0 { 80 } else { 20 }
            }
            (Phase::Select, Input::Tap(_)) if self.model == 2 => { self.go(Phase::Armed, now); 40 }
            (Phase::Select | Phase::Armed, Input::Tap(_)) => { self.go(Phase::Flash, now); 200 }
            (Phase::InUse, Input::Tap(_)) => { self.go(Phase::Timeout, now); 60 }
            (Phase::Recharge | Phase::Timeout, Input::Tap(_)) => {
                if self.tapped.is_some_and(|t| now.wrapping_sub(t) <= DOUBLE_MS) {
                    self.go(Phase::Idle, now);
                    return 60;
                }
                self.tapped = Some(now);
                0
            }
            (Phase::Master, Input::Turn(by)) => { self.volume = (self.volume as i32 + by).clamp(0, 3) as u8; 15 }
            (Phase::Master, Input::Tap(y)) => {
                match (y - ROW_Y).div_euclid(ROW_H) {
                    0 => self.volume = (self.volume + 1) % 4,
                    1 => self.buzz = VIBRATION[self.buzz as usize].2,
                    2 => self.calm = !self.calm,
                    i @ 3..=4 => { let t = &mut self.timers[i as usize - 3]; *t = (*t + 1) % 3; }
                    5 => self.colour = !self.colour,
                    6 => self.next_every(),
                    7.. => self.go(Phase::Idle, now),
                    _ => return 0,
                }
                20
            }
            _ => 0,
        }
    }

    /// How long the motor runs for a pulse of `ms`: on the Completed dial everything is one short tap.
    pub fn pulse(&self, ms: u32) -> u32 { if self.model == 2 { ms.min(TAP_MS) } else { ms } }

    pub fn tick(&mut self, now: u32) -> u32 {
        let (limit, next, buzz) = match self.phase {
            Phase::Idle | Phase::Master => return 0,
            Phase::Select | Phase::Armed => (SELECT_MS, Phase::Idle, 0),
            Phase::Flash => (FLASH_MS[self.model], Phase::InUse, 0),
            Phase::InUse => (self.in_use(), Phase::Timeout, 60),
            Phase::Timeout if self.model == 2 => (TIMEOUT_MS[2], Phase::Idle, 0), // the Completed one needs no recharge
            Phase::Timeout => (TIMEOUT_MS[self.model], Phase::Recharge, 150),
            Phase::Recharge => (self.recharge(), Phase::Idle, 60),
            Phase::Switch => (SWITCH_MS, Phase::Idle, 40),
        };
        if now.wrapping_sub(self.since) < limit { return 0; }
        self.go(next, now);
        buzz
    }

    /// ms until the picture or the phase changes by itself, `None` if it does not.
    pub fn wait(&self, now: u32) -> Option<u32> {
        let left = |ms: u32| Some(ms.saturating_sub(now.wrapping_sub(self.since)).max(1));
        match self.phase {
            Phase::Idle | Phase::Master => None,
            Phase::InUse => left(self.in_use()),
            Phase::Recharge => left(self.recharge()),
            Phase::Select if self.opening(now).is_none() && self.moving(now).is_none() => left(SELECT_MS),
            Phase::Armed if now.wrapping_sub(self.since) > ARMED_MS => left(SELECT_MS),
            _ => Some(10), // an animation: as fast as it can be drawn
        }
    }

    /// How long the dial has been opening, while it does.
    fn opening(&self, now: u32) -> Option<u32> {
        let t = now.wrapping_sub(self.since);
        (self.phase == Phase::Select && t < OPEN_MS[self.model]).then_some(t)
    }

    /// How long the next alien has been coming in, while it does.
    fn moving(&self, now: u32) -> Option<u32> {
        let t = now.wrapping_sub(self.moved?.0);
        (self.phase == Phase::Select && t < MOVE_MS[self.model].1).then_some(t)
    }

    pub fn cue(&self, was: &Dial) -> Option<Cue> {
        if self.volume == 0 { return None; }
        if self.phase != was.phase {
            return match self.phase {
                Phase::Select => Some(Cue::Open),
                Phase::Flash => Some(Cue::Transform),
                Phase::Timeout => Some(Cue::Timeout),
                Phase::Switch => Some(Cue::Switch),
                Phase::Armed => Some(Cue::Turn),
                Phase::Idle if was.phase == Phase::Switch => Some(Cue::New),
                Phase::Idle if matches!(was.phase, Phase::Recharge | Phase::Timeout) => Some(Cue::Ready),
                _ => None,
            };
        }
        if self.code != was.code { return Some(Cue::Code); }
        if self.evolved && !was.evolved { return Some(Cue::Open); }
        (self.pick != was.pick || self.volume != was.volume).then_some(Cue::Turn)
    }

    /// Changes whenever the picture does.
    pub fn frame(&self, now: u32) -> u32 {
        let t = now.wrapping_sub(self.since);
        // the stretches of time in which something moves
        let parts: &[(u32, u32)] = match (self.phase, self.model) {
            (Phase::Select, _) => return self.opening(now).map_or(1 << 20, |t| t) + ((self.evolved as u32) << 21) + self.moving(now).map_or(0, |t| t + 1),
            (Phase::Armed, _) => &[(0, ARMED_MS)],
            (Phase::Flash, 0) => &[(0, 80), (780, 1_060)],
            (Phase::Flash, 1) => &[(0, 200), (530, 800)],
            (Phase::Flash, _) => &[(0, 460), (1_130, 1_360)],
            (Phase::Timeout, 0) => &[(0, GLOW_MS + 1), (GLOW_MS + 950, 4_100)],
            (Phase::Switch, _) => &[(0, 200), (700, 1_250), (1_650, 2_500)],
            _ => &[],
        };
        parts.iter().map(|&(a, b)| t.clamp(a, b) - a).sum()
    }
}

/// Prototype, time over: the red glow pulses this long, then all is red.
const GLOW_MS: u32 = 3_000;

static ART: &[u8] = include_bytes!("art.bin");
const MODEL: usize = 640;
/// Pictures are this wide and high: one stored pixel per screen pixel on the first dial.
const N: i32 = 212;

/// The picture being unpacked (4 bits per pixel) and the aliens drawn so far, ready to be copied to the screen. Both lie
/// in memory that the watch lends while the app runs; without it there are names instead of pictures.
pub struct Scratch {
    px: &'static mut [u8],
    p: [u16; MODEL],
    kept: Option<(usize, [Rgb; 16])>, // the alien in px, and its colours
    pool: &'static mut [u16],
    sums: [[u16; 4]; N as usize], // one row being drawn: each column of the picture, its rows added up
    cell: usize, // the pool is divided into pieces of this size
    sprites: [(u32, u32); 128], // which alien and size, 0: none; when last used
    clock: u32,
    /// The watch's two pictures, and the dial whose open state is on each, so that only its aliens need drawing.
    screens: [(usize, Option<usize>); 2],
}

pub const PICTURE: usize = (N * N / 2) as usize;

impl Scratch {
    pub const fn new() -> Self {
        Scratch { px: &mut [], p: [0; MODEL], kept: None, pool: &mut [], sums: [[0; 4]; N as usize], cell: 1, sprites: [(0, 0); 128], clock: 0, screens: [(0, None); 2] }
    }
    /// `px`: `PICTURE` bytes. `pool`: the more the better; the second dial needs 305,000 bytes for each alien.
    pub fn lend(&mut self, px: &'static mut [u8], pool: &'static mut [u16]) { (self.px, self.pool) = (px, pool); }
    /// What is on the screens is not known any more.
    pub fn forget(&mut self) { self.screens = [(0, None); 2]; }
    fn get(&self, x: i32, y: i32) -> usize {
        if !(0..N).contains(&x) || !(0..N).contains(&y) { return 0; }
        let i = (y * N + x) as usize;
        (self.px[i / 2] >> (i % 2 * 4) & 15) as usize
    }
}

fn at(i: usize) -> usize {
    let i = MODEL + i * 4;
    MODEL + u32::from_le_bytes([ART[i], ART[i + 1], ART[i + 2], ART[i + 3]]) as usize
}

/// Unpacks alien `n` (range coder, see pack.py) and returns its colours; `None` if it has no picture.
fn unpack(n: usize, b: &mut Scratch) -> Option<[Rgb; 16]> {
    if let Some((was, colours)) = b.kept { if was == n { return Some(colours); } }
    b.kept = None;
    if b.px.is_empty() { return None; }
    let data = &ART[at(n)..at(n + 1)];
    let used = *data.first()? as usize; // colours, then the packed pixels
    let colours = core::array::from_fn(|i| if i == 0 || i > used { Rgb::from565(0) } else { Rgb::from565(u16::from_le_bytes([data[i * 2 - 1], data[i * 2]])) });
    let mut bits = Bits::new(&data[1 + used * 2..]);
    b.px.fill(0);
    for (p, &m) in b.p.iter_mut().zip(ART) { *p = m as u16 * 8; }
    const W: usize = N as usize;
    // this row and the two above, with a clear margin: [x + 2]
    let mut lines = [[0u8; W + 3]; 3];
    for out in b.px.chunks_exact_mut(W / 2) {
        let [line, up, up2] = &mut lines;
        let (mut w, mut ww) = (0, 0);
        for x in 2..W + 2 {
            let (n, nw, ne, nn) = (up[x], up[x - 1], up[x + 1], up2[x]);
            let k = 3 * ((w == n) as usize | ((n == ne) as usize) << 1 | ((w == nw) as usize) << 2 | ((n == nw) as usize) << 3
                | ((w == ww) as usize) << 4 | ((n == nn) as usize) << 5 | ((w == 0) as usize) << 6);
            let mut bit = |i: usize| bits.bit(&mut b.p[i], 5);
            let v = if !bit(k) { w }
                else if n != w && !bit(k + 1) { n }
                else if ne != w && ne != n && !bit(k + 2) { ne }
                else {
                    let mut t = 1;
                    for _ in 0..4 { t = t * 2 + bit(384 + w as usize * 16 + t) as usize; }
                    t as u8 & 15
                };
            line[x] = v;
            (ww, w) = (w, v);
        }
        for (o, v) in out.iter_mut().zip(line[2..].chunks_exact(2)) { *o = v[0] | v[1] << 4; }
        lines.rotate_right(1);
        lines[0][W + 2] = 0;
    }
    b.kept = Some((n, colours));
    Some(colours)
}

/// How an alien is shown: its colours, one dark shape, or its lines alone in one colour.
#[derive(Clone, Copy, PartialEq)]
enum Look { Colour, Shape, Lines(Rgb) }

/// Where an alien goes: its middle and its width (at most 400).
type Spot = (i32, i32, i32);
/// The size of a piece of the pool: the pixels, and for each row where they begin and end.
fn cell(size: i32) -> usize { let n = if size < 100 { 94 } else { size }; (n * n + 2 * n) as usize }

/// Finds alien `n` in the pool, or draws it there, smoothly scaled. `back(y)`: what is behind it, as half a width, the
/// colour within that and the colour outside. Returns its place, and whether it was drawn just now.
#[inline(never)]
fn sprite(b: &mut Scratch, n: usize, (cx, cy, size): Spot, look: Look, back: &dyn Fn(i32) -> (i32, u16, u16)) -> Option<(usize, bool)> {
    let many = (b.pool.len() / cell(size)).min(b.sprites.len());
    if b.cell != cell(size) { (b.cell, b.sprites) = (cell(size), [(0, 0); 128]); }
    b.clock += 1;
    let key = (n as u32) << 1 | (look == Look::Colour) as u32 | (size as u32) << 16;
    if let Some(i) = b.sprites[..many].iter().position(|p| p.0 == key) {
        b.sprites[i].1 = b.clock;
        return Some((i * b.cell, false));
    }
    let i = (0..many).min_by_key(|&i| b.sprites[i].1)?; // the one not used for longest
    let colours = unpack(n, b)?;
    b.sprites[i] = (key, b.clock);
    let place = i * b.cell;
    // red, green, blue and weight of each stored value
    let tone: [[i32; 4]; 16] = core::array::from_fn(|i| {
        let c = colours[i];
        let (r, g, u) = (c.0 as i32, c.1 as i32, c.2 as i32);
        match look {
            _ if i == 0 => [0; 4],
            Look::Colour => [r, g, u, 64],
            Look::Shape => [0, 0, 0, 64],
            Look::Lines(ink) => [ink.0 as i32, ink.1 as i32, ink.2 as i32, ((190 - (r * 3 + g * 6 + u) / 10) * 64 / 130).clamp(6, 64)],
        }
    });
    let added = tone.map(|t| [t[0] * t[3] / 64, t[1] * t[3] / 64, t[2] * t[3] / 64, t[3]]);
    let half = (N * 128 / size).max(200);
    const MIXED: u8 = 255;
    let mut column = [0u8; N as usize]; // the one value each column has in the stored rows behind this row, or MIXED
    let (mut first, mut last) = (N, -1); // the columns that are not clear
    let mut seen = (0, -1);
    let left = cx - size / 2;
    for py in 0..size {
        let v = (py * 2 + 1) * N * 128 / size;
        let sy = cy - size / 2 + py;
        let line = place + (py * size) as usize;
        let (middle, inner, outer) = back(sy);
        let unders = [Rgb::from565(inner), Rgb::from565(outer)];
        let (u0, u1) = (v - half, v + half);
        let (mut from, mut to) = (size, 0); // the part of the row the alien touches
        let span = (u0 >> 8, (u1 - 1) >> 8);
        if span != seen {
            seen = span;
            const W: usize = N as usize / 2;
            let stored = |y: i32| if (0..N).contains(&y) { &b.px[y as usize * W..][..W] } else { &[0; W][..] };
            let top = stored(span.0);
            for (c, &v) in column.chunks_exact_mut(2).zip(top) { (c[0], c[1]) = (v & 15, v >> 4); }
            for y in span.0 + 1..=span.1 {
                for ((c, &v), &t) in column.chunks_exact_mut(2).zip(stored(y)).zip(top) {
                    if v == t { continue; }
                    if (v ^ t) & 15 != 0 { c[0] = MIXED; }
                    if (v ^ t) >> 4 != 0 { c[1] = MIXED; }
                }
            }
            first = column.iter().position(|&c| c != 0).map_or(N, |x| x as i32);
            last = column.iter().rposition(|&c| c != 0).map_or(-1, |x| x as i32);
        }
        let ends = place + (size * size + 2 * py) as usize;
        (b.pool[ends], b.pool[ends + 1]) = (0, 0);
        if first > last { continue; }
        // how much of each stored row is in this one
        let parts: [i32; 4] = core::array::from_fn(|i| { let y = span.0 + i as i32; ((u1.min((y + 1) * 256) - u0.max(y * 256)) >> 4).max(0) });
        let high: i32 = parts.iter().sum();
        for x in first..=last {
            if column[x as usize] != MIXED { continue; }
            let mut sum = [0i32; 4];
            for (i, &w) in parts.iter().enumerate() {
                if w == 0 { continue; }
                let t = &added[b.get(x, span.0 + i as i32)];
                for (s, c) in sum.iter_mut().zip(t) { *s += w * c; }
            }
            b.sums[x as usize] = sum.map(|s| s as u16);
        }
        let flat = unders.map(|under| tone.map(|t| {
            let mix = |ink: i32, under: u8| (ink * t[3] / 64 + under as i32 * (64 - t[3]) / 64).clamp(0, 255) as u8;
            Rgb(mix(t[0], under.0), mix(t[1], under.1), mix(t[2], under.2)).rgb565()
        }));
        // only where the alien can be: nothing else is ever copied
        for px in (first * size / N - 2).max(0)..((last + 1) * size / N + 3).min(size) {
            let side = ((left + px - C).abs() >= middle) as usize;
            let u = (px * 2 + 1) * N * 128 / size;
            let (x0, x1) = (u - half, u + half);
            let (l, r) = (x0 >> 8, (x1 - 1) >> 8);
            let behind = &column[l.clamp(0, N - 1) as usize..=r.clamp(0, N - 1) as usize]; // the pictures' edges are clear
            let v = behind[0];
            if v != MIXED && behind[1..].iter().all(|&x| x == v) {
                if v > 0 { (from, to) = (from.min(px), px + 1); }
                b.pool[line + px as usize] = flat[side][v as usize];
                continue;
            }
            let (mut sum, mut wide) = ([0i32; 4], 0);
            for x in l..=r {
                let w = (x1.min((x + 1) * 256) - x0.max(x * 256)) >> 4;
                wide += w;
                match column.get(x as usize) {
                    None | Some(0) => {}
                    Some(&MIXED) => for (s, &c) in sum.iter_mut().zip(&b.sums[x as usize]) { *s += w * c as i32; },
                    Some(&v) => for (s, &c) in sum.iter_mut().zip(&added[v as usize]) { *s += w * c * high; },
                }
            }
            let area = (wide * high).max(1);
            if sum[3] > 0 { (from, to) = (from.min(px), px + 1); }
            let clear = 64 - sum[3] / area;
            let under = unders[side];
            let mix = |ink: i32, under: u8| (ink / area + under as i32 * clear / 64).clamp(0, 255) as u8;
            b.pool[line + px as usize] = Rgb(mix(sum[0], under.0), mix(sum[1], under.1), mix(sum[2], under.2)).rgb565();
        }
        (b.pool[ends], b.pool[ends + 1]) = (from as u16, to as u16);
    }
    Some((place, true))
}

/// Copies an alien to the screen. Nothing is drawn further than `clip(y)` from the middle.
#[inline(never)]
fn alien(s: &mut Fb, b: &mut Scratch, n: usize, spot: Spot, look: Look, back: &dyn Fn(i32) -> (i32, u16, u16), clip: &dyn Fn(i32) -> i32) -> bool {
    let Some((place, _)) = sprite(b, n, spot, look, back) else { return false };
    let (left, top, size) = (spot.0 - spot.2 / 2, spot.1 - spot.2 / 2, spot.2);
    for py in 0..size {
        let sy = top + py;
        if !(0..SIZE).contains(&sy) { continue; }
        let ends = place + (size * size + 2 * py) as usize;
        let reach = clip(sy).min(chord(sy - C, R)); // nothing outside the round screen: it would never be cleared
        let (lo, hi) = ((C - reach - left).max(b.pool[ends] as i32), (C + reach - left).min(b.pool[ends + 1] as i32));
        if lo >= hi { continue; }
        let (from, to) = (place + (py * size) as usize, (sy * SIZE + left) as usize);
        s.px[to + lo as usize..to + hi as usize].copy_from_slice(&b.pool[from + lo as usize..from + hi as usize]);
    }
    true
}

fn chord(d: i32, r: i32) -> i32 { if d.abs() <= r { isqrt(r * r - d * d) } else { 0 } }

/// Colours between `a` and `b`; `k` 0..256.
#[inline(never)]
fn mix(a: u16, b: u16, k: i32) -> u16 { blend565(a, b, k * ONE / 256) }
fn between(a: i32, b: i32, k: i32) -> i32 { a + (b - a) * k / 256 }
/// How far `t` is from `a` to `b`, 0..256, starting and ending softly.
#[inline(never)]
fn along(t: u32, a: u32, b: u32) -> i32 {
    let k = ((t.clamp(a, b) - a) * 256 / (b - a)) as i32;
    k * k * (768 - 2 * k) >> 16
}

/// One row of the round screen: each entry a half width and its colour, the later ones on top. No pixel is drawn twice.
#[inline(never)]
fn row_of(s: &mut Fb, y: i32, h: i32, parts: &[(i32, u16)]) {
    let mut done = 0;
    for &(w, c) in parts.iter().rev() {
        let w = w.min(h);
        if w <= done { continue; }
        if done == 0 { s.rect(C - w, y, 2 * w, 1, c); } else {
            s.rect(C - w, y, w - done, 1, c);
            s.rect(C + done, y, w - done, 1, c);
        }
        done = w;
    }
}

/// `parts(y, |y - C|)` for every row from `a` to `b`.
fn rows<const K: usize>(s: &mut Fb, (a, b): (i32, i32), parts: impl Fn(i32, i32) -> [(i32, u16); K]) {
    for y in a..b { row_of(s, y, chord(y - C, R), &parts(y, (y - C).abs())); }
}
const ALL: (i32, i32) = (0, SIZE);

/// A resting dial `d` rows from the middle: where its green ends and, on the third, begins.
#[inline(never)]
fn rest(model: usize, d: i32) -> (i32, i32) { if model == 2 { (56 + d * 17 / 20, 34 + d / 2) } else { (36 + d * 18 / 25, 0) } }
fn behind(model: usize) -> u16 { if model == 0 { SLATE } else { BLACK } }

/// The resting dial in other colours: lit part, outline (first dial), and what is behind.
#[inline(never)]
fn face(s: &mut Fb, model: usize, lit: u16, line: u16, back: u16) {
    rows(s, ALL, |_, d| { let (o, i) = rest(model, d); [(R, back), (if model == 0 { o + 23 } else { 0 }, line), (o, lit), (i, back)] });
}

/// The third dial's small picture, `r` px in radius with a white rim; `k` 0..256 from its X to an hourglass.
#[inline(never)]
fn badge(d: i32, r: i32, k: i32) -> [(i32, u16); 4] {
    let e = d * R / r.max(1);
    let (x, h, inside) = (rest(2, e), rest(1, e).0, chord(d, r - 9));
    [(chord(d, r), WHITE), (inside, BLACK), ((between(x.0, h, k) * r / R).min(inside), GREEN), ((between(x.1, 0, k) * r / R).min(inside), BLACK)]
}

/// Four corners, filled.
#[inline(never)]
fn quad(s: &mut Fb, p: [(i32, i32); 4], c: u16) {
    let (top, end) = (p.iter().map(|q| q.1).min().unwrap_or(0), p.iter().map(|q| q.1).max().unwrap_or(0));
    for y in top..=end {
        let (mut a, mut b) = (SIZE, 0);
        for i in 0..4 {
            let ((x0, y0), (x1, y1)) = (p[i], p[(i + 1) % 4]);
            if y < y0.min(y1) || y > y0.max(y1) { continue; }
            let x = if y0 == y1 { x0 } else { x0 + (x1 - x0) * (y - y0) / (y1 - y0) };
            (a, b) = (a.min(x), b.max(x + 1));
            if y0 == y1 { (a, b) = (a.min(x1), b.max(x1 + 1)); }
        }
        if a < b { s.rect(a, y, b - a, 1, c); }
    }
}

#[inline(never)]
fn label(s: &mut Fb, n: usize, y: i32, c: u16) { font::centre(s, C, y, NAMES[n], c); }

const ROW_Y: i32 = 76;
const ROW_H: i32 = 45;

fn option(s: &mut Fb, i: i32, text: &str) -> i32 {
    let y = ROW_Y + i * ROW_H;
    for (cut, at, h) in [(6, 0, 2), (2, 2, 4), (0, 6, ROW_H - 18), (2, ROW_H - 12, 4), (6, ROW_H - 8, 2)] { s.rect(60 + cut, y + at, 346 - 2 * cut, h, 0x2945); }
    font::draw(s, 80, y + 10, text, WHITE);
    y
}

fn toggle(s: &mut Fb, i: i32, text: &str, on: bool) {
    let y = option(s, i, text);
    s.rect(324, y + 7, 62, 30, if on { 0x03DF } else { 0x4A69 });
    s.rect(if on { 358 } else { 327 }, y + 10, 25, 24, WHITE);
}

fn choice(s: &mut Fb, i: i32, text: &str, value: &str) {
    let y = option(s, i, text);
    font::centre(s, 350, y + 10, value, 0x5DFF);
}

/// Alien `n` of a dial at its place; `i`: which of the five on the third dial, 0 the chosen one.
fn place(model: usize, i: i32, colour: bool) -> (Spot, Look) {
    let lines = |c| if colour { Look::Colour } else { Look::Lines(c) };
    match model {
        0 => ((C, C, 212), if colour { Look::Colour } else { Look::Shape }),
        1 => ((C, C + 8, if colour { 330 } else { 390 }), lines(Rgb(190, 255, 150))),
        _ => { let (x, y) = corner(i, 0, 157); ((x, y, if i == 0 { 94 } else { 78 }), lines(Rgb(0, 56, 0))) }
    }
}
/// A corner of slot `i` of the third dial: `side` 65536ths of a turn off its middle, `r` from the centre.
fn corner(i: i32, side: i32, r: i32) -> (i32, i32) { let a = (i * 65536 / 10 + side) as u16; (C + r * sin(a) / Q14, C - r * cos(a) / Q14) }
fn chosen() -> u16 { mix(BLACK, GREEN, 150) }
fn glow(y: i32) -> u16 { mix(BLACK, GREEN, (y + 90).clamp(150, 440) * 150 / 440) } // the projection, brightest at the bottom
fn lit(y: i32) -> i32 { rest(1, (y - C).abs()).0 }
/// What is behind the aliens of a dial.
fn backing(model: usize, i: i32, y: i32) -> (i32, u16, u16) {
    match model {
        1 => (lit(y), mix(glow(y), GREEN, 60), glow(y)),
        2 if i == 0 => (R, chosen(), chosen()),
        _ => (R, GREEN, GREEN),
    }
}

/// Draws one more alien that may be needed soon into the pool, the nearest first; false: nothing is left to do.
pub fn prepare(b: &mut Scratch, d: &Dial) -> bool {
    let sizes = if d.model == 2 { 2 } else { 1 };
    let way = d.moved.map_or(1, |m| m.1.signum());
    let room = b.pool.len() / cell(place(d.model, 0, d.colour).0.2);
    let many = if d.phase == Phase::Select { d.set().1 } else { 3 }.min(room.min(b.sprites.len()).saturating_sub(1) / sizes);
    let mut ready = |n: usize, i: i32| {
        let (spot, look) = place(d.model, i, d.colour);
        sprite(b, n, spot, look, &|y| backing(d.model, i, y)).is_some_and(|s| s.1)
    };
    if many > 0 && d.phase == Phase::Select && (ready(d.beside(0), 0) || ultimate(d.beside(0)).is_some_and(|u| ready(u, 0))) { return true; }
    (0..many as i32).any(|k| {
        let by = (k + 1) / 2 * if k % 2 == 1 { way } else { -way };
        (0..sizes as i32).any(|i| ready(d.beside(by), i))
    })
}

/// The first dial's alien: in the diamond, `by` px aside.
#[inline(never)]
fn in_diamond(s: &mut Fb, b: &mut Scratch, n: usize, by: i32, colour: bool) {
    let ((x, y, size), look) = place(0, 0, colour);
    if !alien(s, b, n, (x + by, y, size), look, &|y| backing(0, 0, y), &|y| ((R - 10 - (y - C).abs()) * 3 / 4).max(0)) { label(s, n, C - 12, BLACK); }
}

/// The second dial: dimmed, with the projection risen to row `edge`; the alien `n` is in it.
#[inline(never)]
fn projection(s: &mut Fb, b: &mut Scratch, n: usize, edge: i32, colour: bool) {
    let wide = |y: i32| if y >= edge { 100 + (SIZE - y) / 4 } else { 0 };
    let dim = mix(BLACK, GREEN, 100);
    rows(s, ALL, |y, _| { let (w, l) = (wide(y), lit(y)); [(R, BLACK), (l, dim), (w, glow(y)), (l.min(w), mix(glow(y), GREEN, 60))] });
    if edge >= SIZE { return; }
    let (spot, look) = place(1, 0, colour);
    if !alien(s, b, n, spot, look, &|y| backing(1, 0, y), &wide) { label(s, n, C - 12, WHITE); }
}

pub fn draw(s: &mut Fb, b: &mut Scratch, d: &Dial, now: u32) {
    let t = now.wrapping_sub(d.since);
    let m = d.model;
    let id = s.px.as_ptr() as usize;
    let screen = b.screens.iter().position(|p| p.0 == id).unwrap_or_else(|| {
        s.px.fill(BLACK); // not seen before: whatever the menu left in its corners
        let i = (b.screens[0].0 != 0) as usize;
        b.screens[i] = (id, None);
        i
    });
    let was_open = b.screens[screen].1.take() == Some(m);
    match (d.phase, m) {
        (Phase::Idle, _) => face(s, m, GREEN, BLACK, behind(m)),
        (Phase::Select, 0) => {
            if let Some(t) = d.opening(now) {
                // the green draws back to the rim while the diamond grows
                let k = along(t, 0, OPEN_MS[0]);
                let (gone, tall) = (R * k / 256, (R - 10) * k / 256);
                return rows(s, ALL, |_, e| {
                    let w = if e >= gone { rest(0, e).0 } else { 0 };
                    let q = (tall - e) * 3 / 4;
                    [(R, SLATE), (if w > 0 { w + 23 } else { 0 }, BLACK), (w, GREEN), (if tall > e { q + 12 } else { 0 }, BLACK), (q, GREEN)]
                });
            }
            let part = if was_open { (C - 106, C + 106) } else { ALL };
            rows(s, part, |_, e| [(R, SLATE), ((R - e) * 3 / 4 + 12, BLACK), ((R - 10 - e) * 3 / 4, GREEN)]);
            let (n, by) = match (d.moving(now), d.moved) {
                (Some(t), Some((_, by, old))) if t < MOVE_MS[0].0 => (old as usize, -by * 190 * along(t, 0, MOVE_MS[0].0 * 2) / 128),
                (Some(t), Some((_, by, _))) => (d.alien(), by * 190 * (256 - along(t, 0, MOVE_MS[0].1)) / 128),
                _ => (d.alien(), 0),
            };
            in_diamond(s, b, n, by, d.colour);
            b.screens[screen].1 = Some(0);
        }
        (Phase::Select, 1) => {
            let t = d.opening(now).or(d.moving(now)).unwrap_or(MOVE_MS[1].1);
            let k = along(t, MOVE_MS[1].0, MOVE_MS[1].1);
            projection(s, b, d.alien(), SIZE - SIZE * k / 256, d.colour);
        }
        (Phase::Select, _) => {
            if let Some(t) = d.opening(now) {
                let k = along(t, 0, OPEN_MS[2]);
                return rows(s, ALL, |_, e| { let (o, i) = rest(2, e); [(R, BLACK), (between(o, chord(e, 186), k), GREEN), (between(i, chord(e, 98), k), BLACK), (0, BLACK)] });
            }
            rows(s, if was_open { (0, C + 24) } else { ALL }, |_, e| {
                let x = badge(e, 62, 0);
                [(R, BLACK), (chord(e, 186), GREEN), (chord(e, 98), BLACK), if e < 62 { (x[2].0, GREEN) } else { (0, BLACK) }, if e < 62 { (x[3].0, BLACK) } else { (0, BLACK) }]
            });
            let slot = |i: i32, w: i32, r0: i32, r1: i32| [corner(i, -w, r0), corner(i, -w, r1), corner(i, w, r1), corner(i, w, r0)];
            for i in [0, -1, 1, -2, 2] {
                if i == 0 { quad(s, slot(0, 2_900, 100, 218), WHITE); quad(s, slot(0, 2_740, 103, 215), chosen()); } else { quad(s, slot(i, 2_800, 150, 214), GREEN); }
                let (spot, look) = place(2, i, d.colour);
                let drawn = alien(s, b, if i == 0 { d.alien() } else { d.beside(i) }, spot, look, &|y| backing(2, i, y), &|_| R);
                if i == 0 && !drawn { // no picture: its name in the middle
                    s.rect(C - 84, C - 16, 168, 34, BLACK);
                    label(s, d.alien(), C - 12, GREEN);
                }
            }
            b.screens[screen].1 = Some(2);
        }
        (Phase::Armed, _) => {
            if t < 200 { let c = mix(GREEN, BLACK, along(t, 0, 200)); return rows(s, ALL, |_, e| { let x = badge(e, 62, 0); let on = e < 62; [(R, BLACK), (chord(e, 186), c), (chord(e, 98), BLACK), (if on { x[2].0 } else { 0 }, GREEN), (if on { x[3].0 } else { 0 }, BLACK)] }); }
            let (k, r) = (along(t, 200, 520), between(62, R, along(t, 200, ARMED_MS)));
            rows(s, ALL, |_, e| { let x = badge(e, r, k); let o = e < r; [(R, BLACK), (x[0].0, WHITE), (if o { x[1].0 } else { 0 }, BLACK), (if o { x[2].0 } else { 0 }, GREEN), (if o { x[3].0 } else { 0 }, BLACK)] });
        }
        (Phase::Flash, 2) => {
            if t < 260 { let r = between(R, R * 3 / 5, along(t, 0, 260)); return rows(s, ALL, |_, e| { let x = badge(e, r, 256); let o = e < r; [(R, BLACK), (x[0].0, WHITE), (if o { x[1].0 } else { 0 }, BLACK), (if o { x[2].0 } else { 0 }, GREEN)] }); }
            if t < 460 { let r = between(R * 3 / 5, R, along(t, 260, 460)); return rows(s, ALL, |_, e| [(R, BLACK), (chord(e, r), GREEN)]); }
            face(s, 1, GREEN, BLACK, mix(GREEN, BLACK, along(t, 1_130, 1_360)));
        }
        (Phase::Flash, _) => {
            let (full, fade, end) = if m == 0 { (80, 780, 1_060) } else { (200, 530, 800) };
            if t < full { let k = along(t, 0, full); return rows(s, ALL, |_, e| { let o = between(rest(m, e).0, R, k); [(R, behind(m)), (if m == 0 { o + 23 } else { 0 }, BLACK), (o, GREEN)] }); }
            let k = along(t, fade, end);
            face(s, m, if m == 0 { mix(GREEN, WHITE, k) } else { GREEN }, mix(GREEN, BLACK, k), mix(GREEN, behind(m), k));
        }
        (Phase::InUse, 0) => face(s, 0, WHITE, BLACK, SLATE),
        (Phase::InUse, _) => face(s, 1, GREEN, BLACK, BLACK),
        (Phase::Timeout, 0) if t < GLOW_MS => {
            let wave = 128 - cos((t % 630 * 65536 / 630) as u16) * 128 / Q14;
            rows(s, ALL, |_, e| {
                let ring = |i: i32| (chord(e, R - i * 11), mix(SLATE, RED, wave * (6 - i) / 6));
                let o = rest(0, e).0;
                [ring(0), ring(1), ring(2), ring(3), ring(4), ring(5), (chord(e, R - 66), SLATE), (o + 23, BLACK), (o, WHITE)]
            });
        }
        (Phase::Timeout, 0) => { let k = along(t, GLOW_MS + 950, 4_100); face(s, 0, RED, mix(RED, BLACK, k), mix(RED, SLATE, k)); }
        (Phase::Timeout, 1) => rows(s, ALL, |_, e| { let o = rest(1, e).0; [(R, BLACK), (o + 12, RED), (o, GREEN)] }),
        (Phase::Timeout, _) => rows(s, ALL, |_, _| [(R, GREEN)]),
        (Phase::Recharge, _) => face(s, m, RED, BLACK, behind(m)),
        (Phase::Switch, _) => {
            // blue, wide, and back as the new dial
            let (model, k) = if t < 1_400 { (d.from as usize, along(t, 700, 1_250)) } else { (m, 256 - along(t, 1_650, 2_200)) };
            let lit = if t < 1_400 { mix(GREEN, BLUE, along(t, 0, 200)) } else { mix(BLUE, GREEN, along(t, 2_200, 2_500)) };
            rows(s, ALL, |_, e| {
                let (o, i) = rest(model, e);
                let o = between(o, R, k);
                [(R, behind(model)), (if model == 0 { o + 23 } else { 0 }, BLACK), (o, lit), (between(i, 0, k), BLACK)]
            });
        }
        (Phase::Master, _) => {
            rows(s, ALL, |_, _| [(R, BLACK)]);
            font::centre(s, C, 38, "Master Control", WHITE);
            choice(s, 0, "Volume", VOLUME[d.volume as usize & 3].1);
            choice(s, 1, "Vibration", VIBRATION[d.buzz as usize].1);
            choice(s, 2, "Wheel", if d.calm { "Slow" } else { "Fast" });
            choice(s, 3, "In-Use Timer", IN_USE[d.timers[0] as usize].1);
            choice(s, 4, "Recharge Timer", RECHARGE[d.timers[1] as usize].1);
            toggle(s, 5, "Alien colour", d.colour);
            choice(s, 6, "All 62 aliens", EVERY[d.every as usize]);
            font::centre(s, C, 404, "Back", WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch() -> Scratch {
        let mut b = Scratch::new();
        b.lend(vec![0; PICTURE].leak(), vec![0; 500_000].leak());
        b
    }

    fn enter(d: &mut Dial, code: &str) { for c in code.chars().filter(|c| *c != '-') { d.input(Input::Turn(if c == 'R' { 1 } else { -1 }), 5); } }

    #[test]
    fn published_codes() {
        let mut d = Dial::new(&[], 0);
        for (code, model) in [("R-R-L-R-R-L-R-L", 1), ("R-R-L-L-R-R-L-L", 2), ("L-L-R-L-L-R-L-R", 0)] {
            enter(&mut d, &code[..13]);
            assert_eq!(d.phase, Phase::Idle);
            enter(&mut d, &code[13..]);
            assert_eq!((d.phase, d.model), (Phase::Switch, model));
            d.tick(5 + SWITCH_MS);
            assert_eq!(d.phase, Phase::Idle);
        }
        enter(&mut d, "RRL"); // a slip before the code does not spoil it
        enter(&mut d, "L-R-L-R-L-L-R-R");
        assert_eq!(d.phase, Phase::Master);
        for row in [0, 2, 3, 5] { d.input(Input::Tap(ROW_Y + row * ROW_H + 20), 6); }
        assert!(d.in_use() == 300_000 && d.recharge() == 30_000 && d.colour);
        assert!(d.volume == 0 && d.calm && d.buzz == 0 && d.back(7) && d.phase == Phase::Idle && !d.back(8));
        assert_eq!(Dial::new(&d.bytes(), 0).bytes(), d.bytes());
    }

    #[test]
    fn volume() {
        use crate::sound::{Clip, Cue};
        assert_eq!([0, 1, 2, 3].map(|b| Dial::new(&[0, 0, 0, 0, b], 0).volume), [3, 0, 1, 2]); // as saved by older versions: 0 on, 1 off
        let mut d = Dial { phase: Phase::Master, ..Dial::new(&[], 0) };
        let mut last = 1 << 20;
        for v in [3u8, 2, 1] {
            assert_eq!(d.volume, v);
            let (mut c, mut pcm, mut peak) = (Clip::silent(), [0u8; 1024], 0);
            c.play(Cue::Turn, 0);
            while c.busy() {
                c.fill(&mut pcm, VOLUME[v as usize].0);
                peak = pcm.chunks(2).map(|s| (i16::from_le_bytes([s[0], s[1]]) as i32).abs()).fold(peak, i32::max);
            }
            assert!(peak > 2_000 && peak < last * 2 / 3, "{v}: {peak}");
            last = peak;
            let was = d;
            d.input(Input::Turn(-1), 1);
            assert_eq!(d.cue(&was), (v > 1).then_some(Cue::Turn)); // heard at the new level
        }
        d.input(Input::Turn(-1), 1);
        assert!(d.volume == 0 && Dial::new(&d.bytes(), 0).volume == 0);
        for v in [1, 2, 3, 0] { d.input(Input::Tap(ROW_Y + 5), 1); assert_eq!(d.volume, v); }
    }

    #[test]
    fn quick_taps_are_not_swipes() {
        for up in [(216, 216), (120, 120), (233, 233), (0, 0)] { assert!(sideways((233, 233), up).abs() < 5, "{up:?}"); }
        assert_eq!(sideways((360, 233), (97, 233)), -263);
        assert_eq!(sideways((100, 233), (360, 240)), 260);
    }

    #[test]
    fn whole_cycle() {
        for model in 0..3 {
            let mut d = Dial::new(&[model], 0);
            d.input(Input::Tap(233), 1); // a tap opens every dial
            assert_eq!(d.phase, Phase::Select);
            let n = SETS[model as usize].1;
            d.input(Input::Turn(-1), 2);
            assert_eq!(d.alien(), SETS[model as usize].0 + n - 1);
            d.input(Input::Turn(1), 2);
            let mut now = 10;
            d.input(Input::Tap(233), now);
            if model == 2 {
                assert_eq!(d.phase, Phase::Armed);
                d.input(Input::Tap(233), now);
            }
            let m = model as usize;
            for (ms, p) in [(FLASH_MS[m], Phase::InUse), (d.in_use(), Phase::Timeout), (TIMEOUT_MS[m], if m == 2 { Phase::Idle } else { Phase::Recharge })] {
                now += ms;
                d.tick(now - 1);
                assert_ne!(d.phase, p);
                d.tick(now);
                assert_eq!(d.phase, p);
            }
            if m == 2 { continue; }
            d.input(Input::Tap(1), now + 10);
            d.input(Input::Tap(1), now + 900);
            assert_eq!(d.phase, Phase::Recharge);
            d.input(Input::Tap(1), now + 1200);
            assert_eq!(d.phase, Phase::Idle);
        }
    }

    #[test]
    fn every_alien_on_the_first_dials() {
        let row = |i: i32| Input::Tap(ROW_Y + i * ROW_H + 20);
        let mut d = Dial { phase: Phase::Master, ..Dial::new(&[0, 21, 4, 60], 0) };
        assert_eq!((d.set().1, d.alien()), (22, 21));
        d.input(row(6), 1);
        assert_eq!((d.set(), d.alien(), d.pick), ((0, 62), 21, [21, 4, 60]));
        d.input(row(6), 1);
        d.model = 1;
        assert_eq!((d.set(), d.alien()), ((0, 62), 26)); // the same alien as before
        assert_eq!(Dial::new(&d.bytes(), 0).bytes(), d.bytes());
        d.pick[0] = 50;
        d.input(row(6), 1);
        assert_eq!((d.alien(), d.pick[0]), (26, 0)); // one that is gone: the first
        for v in [2, 1, 0] { d.input(row(1), 1); assert_eq!(d.buzz, v); }
        d.input(row(7), 1);
        assert_eq!(d.phase, Phase::Idle);
    }

    #[test]
    fn completed_only_taps() {
        let mut d = Dial::new(&[2], 0);
        let taps = [40, 40, 200, 60].map(|ms| { assert_eq!(d.input(Input::Tap(200), 1), ms); if d.phase == Phase::Flash { d.phase = Phase::InUse; } d.pulse(ms) });
        assert_eq!((taps, d.tick(1 + TIMEOUT_MS[2]), d.phase), ([TAP_MS; 4], 0, Phase::Idle)); // ending it is felt once
        assert_eq!(Dial::new(&[1], 0).pulse(200), 200);
    }

    #[test]
    fn ultimate_forms() {
        assert_eq!((0..ALIENS).filter(|&n| ultimate(n).is_some()).count(), NAMES.len() - ALIENS);
        for (model, pick, want) in [(1, 0, true), (1, 4, true), (1, 3, false), (0, 10, true), (2, 22, true), (2, 0, false)] {
            let mut d = Dial::new(&[model], 0);
            d.pick[model as usize] = pick;
            assert_eq!((d.input(Input::Hold, 1), d.evolved), (0, false)); // not while the dial rests
            d.input(Input::Tap(200), 2);
            let n = d.alien();
            assert_eq!((d.can_evolve(), d.input(Input::Hold, 3_000) > 0, d.evolved), (want, want, want), "{model} {pick}");
            if !want { assert_eq!(d.alien(), n); continue; }
            assert!(NAMES[d.alien()].starts_with("Ultimate") && !d.can_evolve() && d.phase == Phase::Select);
            let mut other = d;
            other.input(Input::Turn(1), 4_000);
            other.input(Input::Turn(-1), 5_000);
            assert_eq!(other.alien(), n); // turning away and back: as it was
            d.input(Input::Tap(200), 4_000);
            assert_eq!(d.phase, if model == 2 { Phase::Armed } else { Phase::Flash });
        }
    }

    /// A prepared alien and the two screens show the same as drawing afresh, however little memory there is.
    #[test]
    fn prepared_is_the_same() {
        let shot = |b: &mut Scratch, d: &Dial, px: &mut [u16]| draw(&mut Fb::new(px), b, d, 5_000);
        for (model, pool) in [(0, 46_000), (0, 900_000), (1, 160_000), (1, 900_000), (2, 10_000), (2, 900_000)] {
            let mut b = Scratch::new();
            b.lend(vec![0; PICTURE].leak(), vec![0; pool].leak());
            let mut screens = [vec![7u16; (SIZE * SIZE) as usize], vec![9; (SIZE * SIZE) as usize]];
            let mut d = Dial { phase: Phase::Select, ..Dial::new(&[model], 0) };
            for step in 0..12 {
                d.input(if step % 4 == 3 { Input::Hold } else { Input::Turn(if step % 5 == 4 { -1 } else { 1 }) }, 10);
                let mut n = 0;
                while prepare(&mut b, &d) { n += 1; assert!(n <= 128, "never done"); }
                shot(&mut b, &d, &mut screens[step % 2]);
                let mut fresh = vec![0; (SIZE * SIZE) as usize];
                shot(&mut scratch(), &d, &mut fresh);
                assert!(screens[step % 2] == fresh, "dial {model}, {pool}, step {step}");
            }
        }
    }

    /// Random use, with any saved settings and with the clock running over: nothing may panic or get stuck.
    #[test]
    fn random_use_is_safe() {
        let mut b = scratch();
        let mut px = vec![0u16; (SIZE * SIZE) as usize];
        let mut seed = 7u32;
        let mut r = |n: u32| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed % n };
        let mut clip = crate::sound::Clip::silent();
        let mut pcm = [0u8; 1024];
        for round in 0..60 {
            let mut now = u32::MAX - 60_000 * (round % 3);
            let saved: [u8; 11] = core::array::from_fn(|i| if i == 0 { (round % 3) as u8 } else { r(256) as u8 });
            let mut d = Dial::new(&saved, now);
            for step in 0..400 {
                let was = d;
                match r(13) {
                    12 => { d.input(Input::Hold, now); }
                    0..=5 => { d.input(Input::Turn(if r(2) == 0 { 1 } else { -1 }), now); }
                    6..=8 => { d.input(Input::Tap(r(600) as i32 - 60), now); }
                    9 => { d.input(Input::Tap(233), now); }
                    10 => { d.back(now); }
                    _ => { let c = CODES[r(4) as usize].0; for i in (0..8).rev() { d.input(Input::Turn((c >> i & 1) as i32 * 2 - 1), now); } }
                }
                now = now.wrapping_add([1, 30, 250, 700, 4_000, 30_000][r(6) as usize]);
                d.tick(now);
                assert!(d.alien() < NAMES.len() && d.wait(now) != Some(0));
                if let Some(c) = d.cue(&was) { clip.play(c, d.model); }
                clip.fill(&mut pcm, VOLUME[d.volume as usize].0);
                if step % 20 == 0 { draw(&mut Fb::new(&mut px), &mut b, &d, now); }
            }
            for _ in 0..8 { now = now.wrapping_add(700_000); d.tick(now); }
            assert!(matches!(d.phase, Phase::Idle | Phase::Master), "stuck in {:?}", d.phase);
        }
    }

    // OMNI_OUT=<dir>: writes the screens as .ppm
    #[test]
    fn renders() {
        use Phase::*;
        let mut b = scratch();
        for (model, colour) in (0..6).map(|i| (i % 3, i as u8 / 3)) {
            for (i, phase) in [Idle, Select, Flash, InUse, Timeout, Recharge, Switch, Master, Armed, Select].into_iter().enumerate() {
                let mut px = vec![0u16; (SIZE * SIZE) as usize];
                let mut fb = Fb::new(&mut px);
                b.forget();
                let d = Dial { phase, ..Dial::new(&[model as u8, 5, 2, 8, 0, 0, colour], 0) };
                let d = if i == 9 { Dial { evolved: true, pick: [10, 2, 18], ..d } } else { d };
                draw(&mut fb, &mut b, &d, 950);
                assert!(fb.rects < 9_000, "{phase:?}: {}", fb.rects);
                let outside = (0..SIZE * SIZE).filter(|i| { let (x, y) = (i % SIZE - C, i / SIZE - C); x * x + y * y > (R + 3) * (R + 3) && px[*i as usize] != 0 }).count();
                assert_eq!(outside, 0, "{phase:?} drew outside the round screen");
                if let Ok(dir) = std::env::var("OMNI_OUT") {
                    let mut o = format!("P6\n{SIZE} {SIZE}\n255\n").into_bytes();
                    for p in &px { o.extend([(p >> 11 << 3) as u8, ((p >> 5 & 63) << 2) as u8, ((p & 31) << 3) as u8]); }
                    std::fs::write(format!("{dir}/m{}_{i}.ppm", model + colour as usize * 3), o).unwrap();
                }
            }
        }
    }
}
