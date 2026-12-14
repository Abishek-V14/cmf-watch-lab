//! link-log: records when the phone link drops and how the battery runs down. Meant to live as a page next to the
//! watch face ("Add page"), where it keeps running behind the face. Three views: summary, 24 h battery, events.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[cfg_attr(not(target_os = "none"), allow(dead_code))]
mod log;

#[cfg(not(target_os = "none"))]
fn main() {}

#[cfg(target_os = "none")]
mod device {
    use crate::log::{self, BATTERY, BLOB, DOWN, GAP, Log, NO_BATTERY, START, Tracker, UP, seconds};
    use cmf_wp2_app::{Api, BUTTON, CROWN, PAUSE, RESUME, TOUCH_DOWN};
    use core::fmt::Write;

    cmf_wp2_app::entry!(main);
    cmf_wp2_app::app_features!(cmf_wp2_app::PAGE);

    const WHITE: u16 = 0xFFFF;
    const DIM: u16 = 0x8C71;
    const GREEN: u16 = 0x3EEB;
    const RED: u16 = 0xFA8A;
    const ORANGE: u16 = 0xFD20;
    const LINE: u16 = 0x2124;
    const DAY: u32 = 86400;
    const SAVE_GAP_MS: u32 = 30_000; // flash writes at most this often, link changes excepted
    const VIEWS: i16 = 3;
    const ROWS: usize = 7;

    static mut LOG: Log = Log::new();
    static mut RAW: [u8; BLOB] = [0; BLOB];

    /// Is the stock phone link up? Firmware 1.0.0.73 only: the `wewear` context pointer at 0x3801A658, bit 0 of its
    /// byte 4 (SDK docs/abi-1.1.md). There is no API call for it. Read-only; the pointer is checked to be in PSRAM.
    fn linked() -> bool {
        unsafe {
            let ctx = (0x3801_A658 as *const u32).read_volatile();
            (0x3800_0000..0x387F_FFF0).contains(&ctx) && ((ctx + 4) as *const u8).read_volatile() & 1 != 0
        }
    }

    struct Text {
        b: [u8; 32],
        n: usize,
    }
    impl Write for Text {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let k = s.len().min(32 - self.n);
            self.b[self.n..self.n + k].copy_from_slice(&s.as_bytes()[..k]);
            self.n += k;
            Ok(())
        }
    }

    fn centre(api: &Api, y: i16, c: u16, a: core::fmt::Arguments) {
        let mut t = Text { b: [0; 32], n: 0 };
        let _ = t.write_fmt(a);
        let s = core::str::from_utf8(&t.b[..t.n]).unwrap_or("?");
        api.text(233 - 8 * s.len() as i16, y, s, c);
    }

    fn span(t: &mut Text, s: u32) {
        let _ = if s < 60 {
            write!(t, "{}s", s)
        } else if s < 3600 {
            write!(t, "{}m {}s", s / 60, s % 60)
        } else {
            write!(t, "{}h {}m", s / 3600, s / 60 % 60)
        };
    }

    fn span_line(api: &Api, y: i16, c: u16, label: &str, s: u32) {
        let mut t = Text { b: [0; 32], n: 0 };
        let _ = t.write_str(label);
        span(&mut t, s);
        centre(api, y, c, format_args!("{}", core::str::from_utf8(&t.b[..t.n]).unwrap_or("?")));
    }

    fn draw(api: &Api, log: &Log, view: i16, scroll: usize, now: u32, up: bool, battery: u8) {
        api.rect(0, 0, api.width, api.height, 0);
        let since = now.saturating_sub(DAY);
        match view {
            0 => {
                let s = log.summary(since);
                centre(api, 62, DIM, format_args!("PHONE LINK"));
                let (word, c) = if up { ("CONNECTED", GREEN) } else { ("NO LINK", RED) };
                centre(api, 92, c, format_args!("{}", word));
                centre(api, 140, WHITE, format_args!("Drops in 24h: {}", s.drops));
                if s.longest_s > 0 {
                    span_line(api, 176, WHITE, "Time lost: ", s.down_s);
                    span_line(api, 212, WHITE, "Longest: ", s.longest_s);
                }
                if let Some((at, b)) = s.last_drop {
                    centre(api, 248, ORANGE, format_args!("Last {:02}:{:02} at {}%", at / 3600 % 24, at / 60 % 60, b));
                }
                if battery == NO_BATTERY {
                    centre(api, 300, DIM, format_args!("Battery ?"));
                } else {
                    centre(api, 300, if battery <= 20 { RED } else { GREEN }, format_args!("Battery {}%", battery));
                }
            }
            1 => {
                centre(api, 70, DIM, format_args!("BATTERY 24H"));
                let (x0, y0, w, h) = (73i32, 120i32, 320i32, 200i32);
                for k in 0..=4 {
                    api.rect(x0 as i16, (y0 + h * k / 4) as i16, w as u16, 1, LINE);
                }
                let x_of = |at: u32| x0 + ((at - since) as i32 / 60 * w / 1440).clamp(0, w - 1);
                for e in log.items().iter().filter(|e| e.at >= since && e.at <= now) {
                    if e.kind == DOWN {
                        api.rect(x_of(e.at) as i16, y0 as i16, 2, h as u16, RED);
                    }
                }
                for e in log.items().iter().filter(|e| e.at >= since && e.at <= now && e.battery <= 100) {
                    let y = y0 + h - h * e.battery as i32 / 100;
                    api.rect((x_of(e.at) - 2) as i16, (y - 2) as i16, 5, 5, GREEN);
                }
                centre(api, 336, DIM, format_args!("red = link drop"));
            }
            _ => {
                centre(api, 62, DIM, format_args!("EVENTS"));
                let shown = log.items().iter().rev().filter(|e| e.kind != BATTERY).skip(scroll).take(ROWS);
                for (i, e) in shown.enumerate() {
                    let (word, c) = match e.kind {
                        UP => ("linked", GREEN),
                        DOWN => ("DROPPED", RED),
                        START => ("started", DIM),
                        GAP => ("slept", DIM),
                        _ => ("?", DIM),
                    };
                    centre(api, 100 + 36 * i as i16, c,
                        format_args!("{:02}:{:02}:{:02} {} {}%", e.at / 3600 % 24, e.at / 60 % 60, e.at % 60, word, e.battery));
                }
            }
        }
        // the only touch target, low enough that a sideways swipe in the middle does not hit it
        api.rect(163, 376, 140, 44, LINE);
        centre(api, 390, WHITE, format_args!("NEXT"));
        api.show();
    }

    fn main(api: &'static Api) -> i32 {
        let (log, raw) = unsafe { (&mut *&raw mut LOG, &mut *&raw mut RAW) };
        let n = api.load(&mut raw[..]);
        log.decode(if n > 0 { &raw[..n as usize] } else { &[] });

        let mut track = Tracker::new();
        let (mut view, mut scroll, mut paused) = (0i16, 0usize, false);
        // `urgent`: a link change, saved at once (the watch can end the app without warning)
        let (mut unsaved, mut urgent, mut saved_at) = (false, false, api.now().wrapping_sub(SAVE_GAP_MS));
        let (mut next, mut redraw) = (api.now(), true);
        let (mut now, mut up, mut battery) = (0, false, NO_BATTERY);
        loop {
            if next.wrapping_sub(api.now()) as i32 <= 0 {
                next = api.now().wrapping_add(1000);
                if let Some(t) = api.time() {
                    now = seconds(t.year, t.month, t.day, t.hour, t.minute, t.second);
                    let (was_up, was_battery) = (up, battery);
                    up = linked();
                    battery = api.battery().map_or(NO_BATTERY, |b| b.percent);
                    let wrote = track.sample(log, now, up, battery);
                    unsaved |= wrote;
                    urgent |= up != was_up;
                    redraw |= wrote || up != was_up || battery != was_battery;
                }
                if unsaved && (urgent || api.now().wrapping_sub(saved_at) >= SAVE_GAP_MS) {
                    unsaved = api.save(log.encode(raw)) != 0;
                    saved_at = api.now();
                    urgent = false;
                }
            }
            if redraw && !paused {
                draw(api, log, view, scroll, now, up, battery);
                redraw = false;
            }
            let wait = (next.wrapping_sub(api.now()) as i32).max(0) as u32;
            let Some(e) = api.event(wait) else { continue };
            match e.kind {
                BUTTON => {
                    if unsaved {
                        api.save(log.encode(raw));
                    }
                    return 0;
                }
                PAUSE => paused = true,
                RESUME => (paused, redraw) = (false, true),
                TOUCH_DOWN if e.y >= 366 => (view, scroll, redraw) = ((view + 1) % VIEWS, 0, true),
                CROWN if view == 2 => {
                    let total = log.items().iter().filter(|e| e.kind != BATTERY).count();
                    let to = scroll as i32 + e.delta as i32;
                    scroll = to.clamp(0, total.saturating_sub(ROWS) as i32) as usize;
                    redraw = true;
                }
                CROWN => (view, redraw) = ((view + e.delta).rem_euclid(VIEWS), true),
                _ => {}
            }
        }
    }
    // keeps the module's constants referenced from one place
    const _: () = assert!(log::BLOB <= 4096);
}
