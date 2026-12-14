//! omnimatrix: three dials (codes L/R on crown or by swipe), choose, transform, time out, recharge.
#![cfg_attr(any(target_os = "none", wp2_sim), no_main)]
#![cfg_attr(target_os = "none", no_std)]

#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod scene;
#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod sound;

#[cfg(not(any(target_os = "none", wp2_sim)))]
fn main() {}

#[cfg(any(target_os = "none", wp2_sim))]
mod device {
    use crate::scene::{Dial, Input, PICTURE, Phase, Scratch, VIBRATION, VOLUME, draw, prepare, sideways};
    use crate::sound::{Cue, RATE_KHZ, Clip};
    use cmf_wp2_ui::Fb;
    use cmf_wp2_app::memory::Memory;
    use cmf_wp2_app::{Api, DisplayError, BUTTON, CROWN, PAUSE, RESUME, TOUCH_DOWN, TOUCH_UP};

    cmf_wp2_app::entry!(main);
    cmf_wp2_app::app_features!(cmf_wp2_app::WIDGET); // a card beside the watch face that opens the app

    const SWIPE: i32 = 45;
    const HOLD_MS: u32 = 550;
    /// One turn of the real crown sends several clicks: in a code they count once, while choosing one per redraw.
    const CODE_TURN_MS: u32 = 300;
    const CALM_TURN_MS: u32 = 180;
    const PICK_TURN_MS: u32 = 65;
    const QUIET_MS: u32 = 500;
    static mut SCRATCH: Scratch = Scratch::new();
    const HZ: u16 = 31; // the stock motor frequency
    const CHUNK: usize = 1024;
    static mut PCM: [u8; CHUNK] = [0; CHUNK]; // the loader takes samples from statics only

    static mut SYNTH: Clip = Clip::silent();

    struct Speaker {
        synth: &'static mut Clip,
        open: bool,
        left: usize, // bytes of PCM the loader has not taken yet
        level: i32,
    }

    impl Speaker {
        fn play(&mut self, api: &Api, cue: Cue, dial: usize) {
            if self.open {
                api.audio_close(); // drops what is still queued of the last sound
            }
            (self.open, self.left) = (false, 0);
            if !self.synth.play(cue, dial) { return; }
            self.open = api.audio_open(RATE_KHZ) == 0;
            api.audio_volume(100); // on the real watch the level is all or nothing: loudness is in the samples
        }

        fn stop(&mut self, api: &Api) {
            if self.open {
                api.audio_close();
            }
            (self.open, self.left) = (false, 0);
            self.synth.stop();
        }

        /// Tops up the loader's queue; closes the speaker once the sound has played out.
        fn pump(&mut self, api: &Api) {
            if !self.open {
                return;
            }
            let pcm = unsafe { &mut *&raw mut PCM };
            for _ in 0..8 {
                if self.left == 0 {
                    if !self.synth.busy() {
                        if api.audio_queued() <= 0 {
                            self.stop(api);
                        }
                        return;
                    }
                    self.synth.fill(pcm, self.level);
                    self.left = CHUNK;
                }
                match api.audio_write(&pcm[CHUNK - self.left..]) {
                    0 => return,
                    took if took > 0 => self.left -= (took as usize).min(self.left),
                    _ => return self.stop(api),
                }
            }
        }
    }

    fn main(api: &'static Api) -> i32 {
        // two pictures, one shown while the other is drawn: nothing half done is ever seen
        let mut wait = 0;
        let mut display = loop {
            match api.display() {
                Ok(d) => break d,
                Err(DisplayError::Paused) => wait = 50,
                Err(_) => return -1,
            }
            if api.event(wait).is_some_and(|e| e.kind == BUTTON) { return 0; }
        };
        let scratch = unsafe { &mut *&raw mut SCRATCH };
        if let Ok(m) = Memory::open(api).and_then(|m| m.take(130_000..=2_400_000)) {
            // the loader takes it back when the app ends
            let (p, n) = m.into_raw_parts();
            let room = PICTURE.next_multiple_of(64);
            unsafe { scratch.lend(core::slice::from_raw_parts_mut(p, PICTURE), core::slice::from_raw_parts_mut(p.add(room).cast(), (n - room) / 2)) };
        }
        api.own_back(true); // a right swipe is a turn of the dial here, not "back"
        let mut b = [0u8; 11];
        let n = api.load(&mut b);
        let mut d = Dial::new(&b[..(n.max(0) as usize).min(11)], api.now());
        let mut saved = d.bytes();
        let mut speaker = Speaker { synth: unsafe { &mut *&raw mut SYNTH }, open: false, left: 0, level: 0 };
        let mut was = d;
        let mut shown = None;
        let mut motor_off: Option<u32> = None;
        let (mut paused, mut lit) = (false, false);
        let mut input = None;
        let mut finger: Option<(i32, i32, u32)> = None; // where it went down, and when. No move events: a hold may still turn out a slow swipe
        let mut held = false; // this touch has been a hold already
        let mut lifted: Option<(u32, bool)> = None; // when it last went up, and whether that was a right swipe
        let mut turned: Option<(i32, u32)> = None; // the crown: which way and when
        let mut next = None; // an event that came while drawing was due
        let mut skipped = 0; // turns drawn together
        loop {
            let now = api.now();
            let mut late = false;
            if motor_off.is_some_and(|t| now.wrapping_sub(t) as i32 >= 0) {
                api.vibrate(0, HZ);
                motor_off = None;
            }
            if !paused && !held && d.can_evolve() && finger.is_some_and(|f| now.wrapping_sub(f.2) >= HOLD_MS) {
                (held, input) = (true, Some(Input::Hold));
            }
            if !paused {
                let acted = input.is_some();
                let buzz = input.take().map_or(0, |i| d.input(i, now)).max(d.tick(now));
                let buzz = d.pulse(buzz);
                speaker.level = VOLUME[d.volume as usize & 3].0;
                match d.cue(&was) {
                    Some(cue) => speaker.play(api, cue, d.model),
                    None if d.volume == 0 => speaker.stop(api),
                    None => {}
                }
                speaker.pump(api);
                // starting a sound can take a while: the other clicks of this turn must not count as a second one
                if let (true, Some(l)) = (acted, &mut turned) { l.1 = api.now(); }
                was = d;
                let power = VIBRATION[d.buzz as usize].0;
                if buzz > 0 && power > 0 {
                    if api.vibrate(power, HZ) == 0 {
                        motor_off = Some(now.wrapping_add(buzz));
                    } else {
                        api.vibrate(0, HZ);
                    }
                }
                let want = (d.phase, d.model, d.pick, d.frame(now), d.volume, d.buzz, d.colour, d.timers, (d.calm, d.every));
                // turned on already: take that turn first, or the dial would lag behind the crown
                if next.is_none() && d.phase == Phase::Select && skipped < 3 { next = api.event(0); }
                skipped = if next.is_some() { skipped + 1 } else { 0 };
                if shown != Some(want) && next.is_none() {
                    // the watch may be covered just now: then it is tried again
                    let drawn = display.acquire().and_then(|mut f| {
                        draw(&mut Fb::new(f.pixels()), scratch, &d, now);
                        f.present()
                    });
                    speaker.pump(api);
                    if drawn.is_ok() { shown = Some(want); } else { late = true; }
                }
                // while choosing, nothing is written: the choice is saved once it is used
                if d.phase != Phase::Select && saved != d.bytes() && api.save(&d.bytes()) == 0 {
                    saved = d.bytes();
                }
            }
            // not for the minutes in use: the screen may sleep then
            let keep = !paused && !matches!(d.phase, Phase::Idle | Phase::InUse | Phase::Master);
            if keep != lit {
                api.keep_screen_on(keep);
                lit = keep;
            }
            let wait = if paused { u32::MAX } else { d.wait(now).unwrap_or(u32::MAX).min(if speaker.open || motor_off.is_some() { 30 } else { u32::MAX }).min(if late { 50 } else { u32::MAX }) };
            let wait = match finger { Some(f) if !paused && !held && d.can_evolve() => wait.min(HOLD_MS.saturating_sub(now.wrapping_sub(f.2)).max(1)), _ => wait };
            // not between the clicks of one turn: the delay would make them count as two
            let busy = turned.map_or(0, |l| QUIET_MS.saturating_sub(api.now().wrapping_sub(l.1)));
            let (wait, quiet) = if busy > 0 && (d.calm || d.phase == Phase::Idle) { (wait.min(busy), false) } else { (wait, true) };
            // time to spare: draw the aliens that may come next, one at a time
            let wait = if quiet && wait > 10 && !late && next.is_none() && matches!(d.phase, Phase::Idle | Phase::Select) && prepare(scratch, &d) { 0 } else { wait };
            let Some(e) = next.take().or_else(|| api.event(wait)) else { continue };
            match e.kind {
                BUTTON => {
                    // the loader reports a right swipe as "back" too; with a finger on the glass it is one
                    let t = api.now();
                    let swipe = finger.take().is_some() || lifted.is_some_and(|l| t.wrapping_sub(l.0) < 400);
                    if swipe {
                        if !lifted.take().is_some_and(|l| l.1) {
                            input = Some(Input::Turn(1));
                        }
                    } else if !d.back(t) {
                        api.vibrate(0, HZ);
                        speaker.stop(api);
                        return 0;
                    }
                }
                PAUSE => {
                    api.vibrate(0, HZ);
                    speaker.stop(api);
                    (paused, motor_off, finger) = (true, None, None);
                }
                RESUME => {
                    (paused, shown) = (false, None);
                    scratch.forget();
                }
                CROWN if e.delta != 0 => {
                    let (by, t) = (e.delta.signum() as i32, api.now());
                    let idle = matches!(d.phase, Phase::Idle | Phase::Master); // one step for each turn
                    let same = turned.is_some_and(|l| l.0 == by && t.wrapping_sub(l.1) < if idle { CODE_TURN_MS } else if d.calm { CALM_TURN_MS } else { PICK_TURN_MS });
                    if !same { input = Some(Input::Turn(by)); }
                    if idle || !same { turned = Some((by, t)); }
                }
                TOUCH_DOWN => (finger, lifted, held) = (Some((e.x as i32, e.y as i32, api.now())), None, false),
                TOUCH_UP => {
                    if let Some(f) = finger.take() {
                        let dx = sideways((f.0, f.1), (e.x as i32, e.y as i32));
                        if dx.abs() > SWIPE { input = Some(Input::Turn(dx.signum())); } else if !held { input = Some(Input::Tap(f.1)); }
                        lifted = Some((api.now(), dx > SWIPE));
                    }
                }
                _ => {}
            }
        }
    }
}
