//! Sounds made on the watch, note by note: nothing is recorded. 16 kHz, 16-bit, mono.
use cmf_wp2_ui::motion::{Q14, sin};

pub const RATE_KHZ: u8 = 16;

/// `from`..`to` Hz over `ms`; `buzz` 0 pure, 1 hard-edged, 2 with noise; `vol` 0..=100.
#[derive(Clone, Copy)]
pub struct Note {
    from: i32,
    to: i32,
    ms: i32,
    buzz: u8,
    vol: i32,
}
const fn n(from: i32, to: i32, ms: i32, buzz: u8, vol: i32) -> Note {
    Note { from, to, ms, buzz, vol }
}
const fn rest(ms: i32) -> Note {
    n(440, 440, ms, 0, 0)
}

pub static OPEN: &[Note] = &[n(520, 900, 70, 1, 55), n(900, 1500, 110, 0, 70), rest(30)];
pub static TURN: &[Note] = &[n(1900, 1300, 22, 1, 50), rest(20)];
pub static TRANSFORM: &[Note] = &[n(160, 2600, 480, 2, 85), n(2600, 700, 160, 1, 80), n(700, 1050, 260, 0, 75), n(1050, 1040, 220, 0, 45), rest(40)];
pub static WARNING: &[Note] = &[n(980, 980, 70, 1, 60), rest(30)];
pub static TIMEOUT: &[Note] = &[
    n(1100, 820, 150, 1, 80), rest(90), n(1100, 820, 150, 1, 80), rest(90), n(1100, 820, 150, 1, 80), rest(90),
    n(1200, 140, 900, 2, 80), rest(40),
];
pub static READY: &[Note] = &[n(880, 880, 90, 0, 65), n(1320, 1320, 180, 0, 70), rest(30)];

pub struct Synth {
    notes: &'static [Note],
    note: usize,
    at: i32,
    phase: u32,
    seed: u32,
}

impl Synth {
    pub const fn silent() -> Self {
        Synth { notes: &[], note: 0, at: 0, phase: 0, seed: 0x2545_F491 }
    }

    pub fn play(&mut self, notes: &'static [Note]) {
        (self.notes, self.note, self.at) = (notes, 0, 0);
    }

    pub fn busy(&self) -> bool {
        self.note < self.notes.len()
    }

    fn sample(&mut self) -> i16 {
        let Some(k) = self.notes.get(self.note) else { return 0 };
        let len = k.ms * RATE_KHZ as i32;
        let hz = k.from + (k.to - k.from) * (self.at >> 4) / (len >> 4).max(1);
        self.phase = self.phase.wrapping_add(hz as u32 * 268_435); // 2^32 / 16000
        let a = (self.phase >> 16) as u16;
        let mut v = sin(a);
        if k.buzz > 0 {
            v = (v * 2 + sin(a.wrapping_mul(3)) + sin(a.wrapping_mul(5)) / 2) / 3;
        }
        if k.buzz == 2 {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            v = (v * 4 + (self.seed as i32 >> 17)) / 5;
        }
        // 4 ms in and out, so notes do not click
        let edge = self.at.min(len - 1 - self.at).clamp(0, 64);
        self.at += 1;
        if self.at >= len {
            (self.note, self.at) = (self.note + 1, 0);
        }
        (v * 5 / 4 * k.vol / 100 * edge / 64).clamp(-Q14 * 2 + 1, Q14 * 2 - 1) as i16
    }

    /// Fills `b` with samples, silence after the last note.
    pub fn fill(&mut self, b: &mut [u8]) {
        for s in b.chunks_exact_mut(2) {
            s.copy_from_slice(&self.sample().to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_audible_ends_and_does_not_clip() {
        for (name, s) in [("open", OPEN), ("turn", TURN), ("transform", TRANSFORM), ("warning", WARNING), ("timeout", TIMEOUT), ("ready", READY)] {
            let mut y = Synth::silent();
            y.play(s);
            let (mut peak, mut count) = (0i32, 0i32);
            while y.busy() {
                peak = peak.max((y.sample() as i32).abs());
                count += 1;
            }
            assert_eq!(count, s.iter().map(|n| n.ms * 16).sum::<i32>(), "{name}");
            assert!((5000..32767).contains(&peak), "{name} peak {peak}");
            assert_eq!(y.sample(), 0);
        }
    }
}
