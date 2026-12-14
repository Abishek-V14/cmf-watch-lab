//! States and drawing of the dial. No watch calls: tested and rendered on the PC. Aliens are original shapes.
use crate::sound::{self, Note};
use cmf_wp2_ui::color::blend565;
use cmf_wp2_ui::motion::isqrt;
use cmf_wp2_ui::{C, ONE, SIZE, Surface, text};

pub const GREEN: u16 = 0x5FE4;
pub const RED: u16 = 0xF945;
pub const BLACK: u16 = 0x0000;
pub const WHITE: u16 = 0xFFFF;
const STEEL: u16 = 0x4A69;
const DARK: u16 = 0x18E3;
const LILAC: u16 = 0xCD1B;
const R: i32 = 196;

pub const FLASH_MS: u32 = 500;
pub const ACTIVE_MS: u32 = 10_000;
pub const RANDOM_MS: u32 = 15_000;
pub const HOLD_MS: u32 = 600;
pub const TIMEOUT_MS: u32 = 2_400;
pub const RECHARGE_MS: u32 = 10_000;
pub const SELECT_MS: u32 = 15_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Idle,
    Select,
    Flash,
    Active,
    Timeout,
    Recharge,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Input {
    Turn(i32),
    Tap(i32, i32),
    Hold,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dial {
    pub phase: Phase,
    pub alien: usize,
    pub since: u32,
    pub mute: bool,
    /// Life form lock: no time limit.
    pub lock: bool,
    /// Randomizer: a new alien every `RANDOM_MS`.
    pub random: bool,
}

/// Motor pulse in ms to play, 0 for none.
pub type Buzz = u32;

impl Dial {
    pub fn new(alien: usize, now: u32) -> Self {
        Dial { phase: Phase::Idle, alien: alien % NAMES.len(), since: now, mute: false, lock: false, random: false }
    }

    fn go(&mut self, phase: Phase, now: u32) {
        (self.phase, self.since) = (phase, now);
    }

    fn turn(&mut self, by: i32) {
        self.alien = (self.alien as i32 + by).rem_euclid(NAMES.len() as i32) as usize;
    }

    /// Another alien than now, picked by the clock.
    fn shuffle(&mut self, now: u32) {
        self.turn(1 + (now.wrapping_mul(0x9E37_79B1) >> 8) as i32 % (NAMES.len() as i32 - 1));
    }

    pub fn input(&mut self, i: Input, now: u32) -> Buzz {
        match (self.phase, i) {
            (Phase::Idle, Input::Hold) => {
                self.random = true;
                self.shuffle(now);
                self.go(Phase::Flash, now);
                200
            }
            (Phase::Idle, Input::Tap(_, y)) if y > 350 => {
                self.mute = !self.mute; // the speaker sign
                20
            }
            (Phase::Idle, _) => {
                self.go(Phase::Select, now);
                40
            }
            (Phase::Select, Input::Turn(d)) => {
                self.turn(d);
                self.since = now;
                20
            }
            (Phase::Select, Input::Tap(x, _)) => {
                if x < SIZE / 4 || x > SIZE * 3 / 4 {
                    self.turn(if x < C { -1 } else { 1 });
                    self.since = now;
                    20
                } else {
                    self.go(Phase::Flash, now);
                    200
                }
            }
            (Phase::Active, Input::Hold) => {
                (self.lock, self.random, self.since) = (!self.lock, false, now);
                120
            }
            (Phase::Active, Input::Tap(..)) if !self.lock => {
                self.random = false;
                self.go(Phase::Timeout, now);
                60
            }
            _ => 0, // the dial is locked while it flashes, times out and recharges
        }
    }

    pub fn tick(&mut self, now: u32) -> Buzz {
        let t = now.wrapping_sub(self.since);
        let (limit, next, buzz) = match self.phase {
            Phase::Idle => return 0,
            Phase::Select => (SELECT_MS, Phase::Idle, 0),
            Phase::Flash => (FLASH_MS, Phase::Active, 0),
            Phase::Active if self.lock => return 0,
            Phase::Active if self.random => {
                if t >= RANDOM_MS {
                    self.shuffle(now);
                    self.go(Phase::Flash, now);
                    return 200;
                }
                return 0;
            }
            Phase::Active => (ACTIVE_MS, Phase::Timeout, 60),
            Phase::Timeout => (TIMEOUT_MS, Phase::Recharge, 150),
            Phase::Recharge => (RECHARGE_MS, Phase::Idle, 60),
        };
        if t < limit {
            return 0;
        }
        self.go(next, now);
        buzz
    }

    /// The sound for what changed between `was` (at `then`) and now.
    pub fn cue(&self, was: &Dial, then: u32, now: u32) -> Option<&'static [Note]> {
        if self.mute {
            return None;
        }
        if self.phase != was.phase {
            return match self.phase {
                Phase::Select => Some(sound::OPEN),
                Phase::Flash => Some(sound::TRANSFORM),
                Phase::Timeout => Some(sound::TIMEOUT),
                Phase::Idle if was.phase == Phase::Recharge => Some(sound::READY),
                _ => None,
            };
        }
        if self.alien != was.alien {
            return Some(sound::TURN);
        }
        if was.mute {
            return Some(sound::READY);
        }
        if self.lock != was.lock {
            return Some(if self.lock { sound::READY } else { sound::OPEN });
        }
        // the last three seconds tick
        let second = self.frame(now);
        (self.phase == Phase::Active && !self.lock && !self.random && second >= ACTIVE_MS / 1000 - 3 && second != was.frame(then)).then_some(sound::WARNING)
    }

    /// Changes whenever the picture does; the app redraws only then.
    pub fn frame(&self, now: u32) -> u32 {
        let t = now.wrapping_sub(self.since);
        match self.phase {
            Phase::Idle => self.mute as u32,
            Phase::Select => 0,
            Phase::Flash => (t / 125).min(3),
            Phase::Active if self.lock => 1000,
            Phase::Active => t / 1000,
            Phase::Timeout => t / 300,
            Phase::Recharge => t / 500,
        }
    }
}

pub static NAMES: [&str; 10] = ["EMBER", "BOULDER", "STREAK", "SHARD", "SPROUT", "GLIDER", "VOLT", "HOPPER", "WISP", "TITAN"];

/// Silhouettes from art.py: `ART` x `ART` pixels, 2 bits of coverage each, lowest bits first.
static PIXELS: &[u8; 64_000] = include_bytes!("art.bin");
const ART: i32 = 160;

fn cover(n: usize, x: i32, y: i32) -> i32 {
    if !(0..ART).contains(&x) || !(0..ART).contains(&y) {
        return 0;
    }
    let i = (n as i32 * ART * ART + y * ART + x) as usize;
    (PIXELS[i / 4] >> (i % 4 * 2) & 3) as i32
}

fn disc<S: Surface>(s: &mut S, x: i32, y: i32, r: i32, c: u16) {
    for dy in -r..=r {
        let h = isqrt(r * r - dy * dy);
        s.rect(x - h, y + dy, 2 * h + 1, 1, c);
    }
}

/// Alien `n`, `size` px wide around (C, cy), smoothly scaled.
pub fn alien<S: Surface>(s: &mut S, n: usize, cy: i32, size: i32, body: u16, back: u16) {
    let shades: [u16; 9] = core::array::from_fn(|i| blend565(back, body, i as i32 * ONE / 8));
    for py in 0..size {
        let v = (py * 2 + 1) * ART * 128 / size - 128; // source row, 1/256 px
        let (y, fy) = (v >> 8, v & 255);
        let (mut from, mut last) = (0, 0);
        for px in 0..=size {
            let shade = if px == size {
                0
            } else {
                let u = (px * 2 + 1) * ART * 128 / size - 128;
                let (x, fx) = (u >> 8, u & 255);
                let top = cover(n, x, y) * (256 - fx) + cover(n, x + 1, y) * fx;
                let low = cover(n, x, y + 1) * (256 - fx) + cover(n, x + 1, y + 1) * fx;
                let c = (top * (256 - fy) + low * fy) >> 8; // 0..=768
                (((c - 192).clamp(0, 384) * 8 + 192) / 384) as usize // steeper edge: stays crisp when enlarged
            };
            if shade != last {
                if last > 0 {
                    s.rect(C - size / 2 + from, cy - size / 2 + py, px - from, 1, shades[last]);
                }
                (from, last) = (px, shade);
            }
        }
    }
}

/// Bezel and face; `inner(|y|)` is the half-width of the lit shape on that row.
fn face<S: Surface>(s: &mut S, lit: u16, back: u16, inner: impl Fn(i32) -> i32) {
    for y in 0..SIZE {
        let d = y - C;
        let chord = |r: i32| if d.abs() <= r { isqrt(r * r - d * d) } else { -1 };
        s.rect(0, y, SIZE, 1, BLACK);
        for (r, c) in [(228, STEEL), (R + 6, DARK), (R, back)] {
            let h = chord(r);
            if h >= 0 {
                s.rect(C - h, y, 2 * h + 1, 1, c);
            }
        }
        let h = chord(R).min(inner(d.abs()));
        if h >= 0 && back != BLACK {
            let e = (h + 9).min(chord(R)); // black rim of the diamond
            s.rect(C - e, y, 2 * e + 1, 1, BLACK);
        }
        if h >= 0 {
            s.rect(C - h, y, 2 * h + 1, 1, lit);
        }
    }
    // no marker at the top: the loader draws the clock there
    for (x, y) in [(C, SIZE - 18), (17, C), (SIZE - 18, C)] {
        disc(s, x, y, 7, lit);
    }
}

/// Dots round the bezel: `on` of 60, clockwise from the top.
fn dots<S: Surface>(s: &mut S, on: u32, c: u16) {
    for i in 0..60u32 {
        if !(3..=57).contains(&i) {
            continue; // behind the clock
        }
        let a = (i * 65536 / 60) as u16;
        let x = C + 215 * cmf_wp2_ui::motion::sin(a) / cmf_wp2_ui::motion::Q14;
        let y = C - 215 * cmf_wp2_ui::motion::cos(a) / cmf_wp2_ui::motion::Q14;
        disc(s, x, y, 5, if i < on { c } else { DARK });
    }
}

const HOURGLASS: fn(i32) -> i32 = |d| 26 + d * 3 / 4;

pub fn draw<S: Surface>(s: &mut S, d: &Dial, now: u32) {
    let t = now.wrapping_sub(d.since);
    match d.phase {
        Phase::Idle => {
            face(s, GREEN, BLACK, HOURGLASS);
            let (x, y) = (C - 8, 392); // speaker sign, tap to mute
            s.rect(x - 12, y - 5, 8, 11, BLACK);
            for i in 0..10 {
                s.rect(x - 4 + i, y - 4 - i, 1, 9 + 2 * i, BLACK);
            }
            for i in 0..15 {
                if d.mute {
                    s.rect(x + 13 + i, y - 7 + i, 3, 1, BLACK);
                    s.rect(x + 13 + i, y + 7 - i, 3, 1, BLACK);
                } else {
                    let bow = |h: i32| 4 - (i - 7) * (i - 7) * 4 / h;
                    s.rect(x + 10 + bow(49), y - 7 + i, 3, 1, BLACK);
                    s.rect(x + 18 + bow(49), y - 7 + i, 3, 1, BLACK);
                }
            }
        }
        Phase::Select => {
            face(s, GREEN, LILAC, |y| R - y);
            alien(s, d.alien, C, 232, BLACK, GREEN);
        }
        Phase::Flash => face(s, if d.frame(now) % 2 == 0 { WHITE } else { GREEN }, BLACK, |_| R),
        Phase::Active => {
            face(s, GREEN, BLACK, |_| R);
            alien(s, d.alien, C - 18, if d.lock { 200 } else { 270 }, BLACK, GREEN); // locked: it shrinks
            text::centre(s, C, 380, if d.lock { "LOCKED" } else if d.random { "RANDOM" } else { NAMES[d.alien] }, BLACK);
            let limit = if d.random { RANDOM_MS } else { ACTIVE_MS };
            dots(s, if d.lock { 60 } else { 60 - t.min(limit) * 60 / limit }, GREEN);
        }
        Phase::Timeout => face(s, if d.frame(now) % 2 == 0 { RED } else { DARK }, BLACK, HOURGLASS),
        Phase::Recharge => {
            face(s, RED, BLACK, HOURGLASS);
            dots(s, t.min(RECHARGE_MS) * 60 / RECHARGE_MS, RED);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cmf_wp2_ui::Fb;

    #[test]
    fn whole_cycle() {
        let mut d = Dial::new(9, 0);
        assert!(d.input(Input::Turn(1), 10) > 0);
        assert_eq!((d.phase, d.alien), (Phase::Select, 9)); // the first turn only opens the dial
        d.input(Input::Turn(1), 20);
        assert_eq!(d.alien, 0);
        d.input(Input::Tap(20, 233), 30);
        assert_eq!(d.alien, 9);
        d.input(Input::Tap(233, 233), 100);
        assert_eq!(d.phase, Phase::Flash);
        let mut now = 100;
        for (ms, p) in [(FLASH_MS, Phase::Active), (ACTIVE_MS, Phase::Timeout), (TIMEOUT_MS, Phase::Recharge), (RECHARGE_MS, Phase::Idle)] {
            d.tick(now + ms - 1);
            assert_ne!(d.phase, p);
            if p != Phase::Active { d.input(Input::Turn(1), now); } // ignored while locked
            now += ms;
            d.tick(now);
            assert_eq!(d.phase, p);
        }
        assert_eq!(d.alien, 9);
    }

    #[test]
    fn lock_and_randomizer() {
        let mut d = Dial::new(3, 0);
        d.input(Input::Hold, 5);
        assert!(d.random && d.phase == Phase::Flash && d.alien != 3);
        d.tick(5 + FLASH_MS);
        let (first, at) = (d.alien, 5 + FLASH_MS);
        d.tick(at + RANDOM_MS);
        assert!(d.phase == Phase::Flash && d.alien != first);
        d.tick(at + RANDOM_MS + FLASH_MS);
        d.input(Input::Hold, 40_000);
        assert!(d.lock && !d.random);
        d.tick(4_000_000);
        d.input(Input::Tap(233, 233), 4_000_000);
        assert_eq!(d.phase, Phase::Active);
        d.input(Input::Hold, 4_000_000);
        d.tick(4_000_000 + ACTIVE_MS);
        assert_eq!(d.phase, Phase::Timeout);
    }

    #[test]
    fn sounds_follow_the_dial() {
        let was = Dial::new(0, 0);
        let mut d = was;
        d.input(Input::Turn(1), 10);
        assert!(core::ptr::eq(d.cue(&was, 0, 10).unwrap(), sound::OPEN));
        d.input(Input::Tap(233, 233), 20);
        let active = Dial { phase: Phase::Active, since: 0, ..d };
        assert!(active.cue(&active, 5_990, 6_010).is_none());
        assert!(active.cue(&active, 6_990, 7_010).is_some());
        assert!(active.cue(&active, 7_010, 7_050).is_none());
        let mut m = Dial::new(0, 0);
        m.input(Input::Tap(233, 392), 5);
        assert!(m.mute && m.phase == Phase::Idle && m.cue(&was, 0, 5).is_none());
    }

    #[test]
    fn clock_wraps() {
        let mut d = Dial::new(0, u32::MAX - 10);
        d.phase = Phase::Active;
        d.tick(5);
        assert_eq!(d.phase, Phase::Active);
        d.tick(ACTIVE_MS);
        assert_eq!(d.phase, Phase::Timeout);
    }

    // OMNI_OUT=<dir>: writes every screen as a .ppm
    #[test]
    fn renders() {
        let mut shots = vec![(Phase::Idle, 0, 0), (Phase::Flash, 0, 0), (Phase::Active, 1, 4_000), (Phase::Timeout, 0, 0), (Phase::Recharge, 0, 4_000)];
        shots.extend((0..NAMES.len()).map(|i| (Phase::Select, i, 0)));
        for (n, (phase, alien, t)) in shots.into_iter().enumerate() {
            let mut px = vec![0u16; (SIZE * SIZE) as usize];
            let mut fb = Fb::new(&mut px);
            draw(&mut fb, &Dial { phase, alien, since: 0, mute: alien == 1, lock: false, random: false }, t);
            assert!(fb.rects < 12_000, "{phase:?} {alien}: {} rects", fb.rects);
            assert!(px.iter().any(|&p| p != 0));
            if let Ok(dir) = std::env::var("OMNI_OUT") {
                let mut o = format!("P6\n{SIZE} {SIZE}\n255\n").into_bytes();
                for p in &px {
                    o.extend([(p >> 11 << 3) as u8, ((p >> 5 & 63) << 2) as u8, ((p & 31) << 3) as u8]);
                }
                std::fs::write(format!("{dir}/omni_{n:02}.ppm"), o).unwrap();
            }
        }
    }
}
