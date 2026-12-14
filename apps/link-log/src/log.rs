//! The log itself: no watch calls, so it is tested on the PC. Entries are 6 bytes: seconds u32, kind u8, battery u8.

pub const CAP: usize = 660;
pub const ENTRY: usize = 6;
pub const HEAD: usize = 6; // "LL", version, spare, count u16
pub const BLOB: usize = HEAD + CAP * ENTRY; // 3966, below the 4096-byte store

pub const START: u8 = 1; // the logger started (boot, or another app was open); link state follows
pub const UP: u8 = 2;
pub const DOWN: u8 = 3;
pub const BATTERY: u8 = 4;
pub const GAP: u8 = 5; // the logger did not run for a while (deep sleep or clock change)

pub const NO_BATTERY: u8 = 255;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Entry {
    pub at: u32,
    pub kind: u8,
    pub battery: u8,
}

const NONE: Entry = Entry { at: 0, kind: 0, battery: 0 };

pub struct Log {
    e: [Entry; CAP],
    n: usize,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Summary {
    pub drops: u32,
    /// Seconds of closed drops: total and longest. A drop cut by a restart has no known end and is left out.
    pub down_s: u32,
    pub longest_s: u32,
    pub last_drop: Option<Entry_>,
}

pub type Entry_ = (u32, u8);

impl Log {
    pub const fn new() -> Self {
        Log { e: [NONE; CAP], n: 0 }
    }

    pub fn items(&self) -> &[Entry] {
        &self.e[..self.n]
    }

    pub fn push(&mut self, at: u32, kind: u8, battery: u8) {
        if self.n == CAP {
            // full: drop the oldest battery sample first, so connection events live longest
            let i = self.e.iter().position(|e| e.kind == BATTERY).unwrap_or(0);
            self.e.copy_within(i + 1.., i);
            self.n -= 1;
        }
        self.e[self.n] = Entry { at, kind, battery };
        self.n += 1;
    }

    pub fn encode<'a>(&self, b: &'a mut [u8; BLOB]) -> &'a [u8] {
        b[..4].copy_from_slice(b"LL\x01\0");
        b[4..6].copy_from_slice(&(self.n as u16).to_le_bytes());
        for (e, o) in self.items().iter().zip(b[HEAD..].chunks_exact_mut(ENTRY)) {
            o[..4].copy_from_slice(&e.at.to_le_bytes());
            o[4] = e.kind;
            o[5] = e.battery;
        }
        &b[..HEAD + self.n * ENTRY]
    }

    /// Anything unreadable leaves the log empty.
    pub fn decode(&mut self, b: &[u8]) {
        self.n = 0;
        if b.len() < HEAD || &b[..3] != b"LL\x01" {
            return;
        }
        let n = u16::from_le_bytes([b[4], b[5]]) as usize;
        if n > CAP || b.len() != HEAD + n * ENTRY {
            return;
        }
        for (i, o) in b[HEAD..].chunks_exact(ENTRY).enumerate() {
            self.e[i] = Entry { at: u32::from_le_bytes([o[0], o[1], o[2], o[3]]), kind: o[4], battery: o[5] };
        }
        self.n = n;
    }

    pub fn summary(&self, since: u32) -> Summary {
        let mut s = Summary::default();
        let mut down: Option<u32> = None;
        for e in self.items() {
            match e.kind {
                DOWN => {
                    down = Some(e.at);
                    if e.at >= since {
                        s.drops += 1;
                        s.last_drop = Some((e.at, e.battery));
                    }
                }
                UP => {
                    if let Some(d) = down.take() {
                        if d >= since {
                            let len = e.at.saturating_sub(d);
                            s.down_s += len;
                            s.longest_s = s.longest_s.max(len);
                        }
                    }
                }
                START => down = None,
                _ => {}
            }
        }
        s
    }
}

/// Turns once-a-second readings into log entries.
pub struct Tracker {
    up: Option<bool>,
    last_seen: u32,
    last_battery: u32,
}

pub const BATTERY_EVERY: u32 = 15 * 60;
pub const GAP_AFTER: u32 = 120;

impl Tracker {
    pub const fn new() -> Self {
        Tracker { up: None, last_seen: 0, last_battery: 0 }
    }

    /// `true` when something was logged.
    pub fn sample(&mut self, log: &mut Log, at: u32, up: bool, battery: u8) -> bool {
        let before = log.n;
        let mut wrote = false;
        let mut add = |log: &mut Log, kind| {
            log.push(at, kind, battery);
            wrote = true;
        };
        match self.up {
            None => {
                add(log, START);
                if up {
                    add(log, UP);
                }
                self.last_battery = at;
            }
            Some(was) => {
                if at < self.last_seen || at - self.last_seen > GAP_AFTER {
                    add(log, GAP);
                    self.last_battery = at;
                }
                if was != up {
                    add(log, if up { UP } else { DOWN });
                }
                if at - self.last_battery.min(at) >= BATTERY_EVERY {
                    add(log, BATTERY);
                    self.last_battery = at;
                }
            }
        }
        self.up = Some(up);
        self.last_seen = at;
        wrote || log.n != before
    }
}

/// Seconds since 2020-01-01 of a local date and time (good to 2099).
pub fn seconds(year: u16, month: u8, day: u8, h: u8, m: u8, s: u8) -> u32 {
    const BEFORE: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let y = (year.max(2020) - 2020) as u32;
    let leap = year % 4 == 0 && month > 2;
    let days = y * 365 + (y + 3) / 4 + BEFORE[(month.clamp(1, 12) - 1) as usize] + leap as u32 + day.max(1) as u32 - 1;
    days * 86400 + h as u32 * 3600 + m as u32 * 60 + s as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar() {
        assert_eq!(seconds(2020, 1, 1, 0, 0, 0), 0);
        assert_eq!(seconds(2020, 3, 1, 0, 0, 0), 60 * 86400);
        assert_eq!(seconds(2021, 1, 1, 0, 0, 0), 366 * 86400);
        // Unix 1797120000 = 2026-12-13 00:00:00, minus Unix 2020-01-01
        assert_eq!(seconds(2026, 12, 13, 0, 0, 0), 1_797_120_000 - 1_577_836_800);
    }

    #[test]
    fn a_drop_is_counted_and_timed() {
        let (mut l, mut t) = (Log::new(), Tracker::new());
        assert!(t.sample(&mut l, 100, true, 80));
        assert!(!t.sample(&mut l, 101, true, 80));
        assert!(t.sample(&mut l, 110, false, 79));
        assert!(t.sample(&mut l, 150, true, 79));
        let s = l.summary(0);
        assert_eq!((s.drops, s.down_s, s.longest_s, s.last_drop), (1, 40, 40, Some((110, 79))));
        assert_eq!(l.summary(111).drops, 0);
    }

    #[test]
    fn starting_disconnected_is_not_a_drop() {
        let (mut l, mut t) = (Log::new(), Tracker::new());
        t.sample(&mut l, 5, false, 50);
        assert_eq!(l.summary(0).drops, 0);
        assert_eq!(l.items().len(), 1);
    }

    #[test]
    fn battery_every_quarter_hour_and_gaps() {
        let (mut l, mut t) = (Log::new(), Tracker::new());
        for at in 0..=BATTERY_EVERY {
            t.sample(&mut l, at, true, 60);
        }
        assert_eq!(l.items().iter().filter(|e| e.kind == BATTERY).count(), 1);
        t.sample(&mut l, 5000, true, 58);
        assert_eq!(l.items().last().unwrap().kind, GAP);
        t.sample(&mut l, 4000, true, 58); // clock set back: no panic
        assert_eq!(l.items().last().unwrap().kind, GAP);
    }

    #[test]
    fn full_log_keeps_connection_events() {
        let mut l = Log::new();
        l.push(1, DOWN, 9);
        for i in 0..2 * CAP as u32 {
            l.push(2 + i, BATTERY, 9);
        }
        assert_eq!(l.items().len(), CAP);
        assert_eq!(l.items()[0].kind, DOWN);
        for i in 0..2 * CAP as u32 {
            l.push(5000 + i, UP, 9);
        }
        assert_eq!(l.items().len(), CAP);
    }

    #[test]
    fn survives_storage_and_rejects_rubbish() {
        let mut l = Log::new();
        for i in 0..CAP as u32 {
            l.push(i, UP, 3);
        }
        let mut b = [0; BLOB];
        let n = l.encode(&mut b).len();
        assert!(n <= 4096);
        let mut r = Log::new();
        r.decode(&b[..n]);
        assert_eq!(r.items(), l.items());
        r.decode(&b[..n - 1]);
        assert!(r.items().is_empty());
        r.decode(b"hello world");
        assert!(r.items().is_empty());
    }
}
