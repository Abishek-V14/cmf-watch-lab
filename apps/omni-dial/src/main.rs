//! omni-dial: a hero-watch toy. Tap or turn to open, crown to choose, tap to transform, 30 s, red, recharge.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[cfg_attr(not(target_os = "none"), allow(dead_code))]
mod scene;
#[cfg_attr(not(target_os = "none"), allow(dead_code))]
mod sound;

#[cfg(not(target_os = "none"))]
fn main() {}

#[cfg(target_os = "none")]
mod device {
    use crate::scene::{Dial, HOLD_MS, Input, Phase, draw};
    use crate::sound::{Note, RATE_KHZ, Synth};
    use cmf_wp2_app::{Api, BUTTON, CROWN, PAUSE, RESUME, TOUCH_DOWN, TOUCH_UP};

    cmf_wp2_app::entry!(main);

    const HZ: u16 = 31; // the stock motor frequency
    const POWER: u16 = 400;
    const CHUNK: usize = 1024;
    static mut PCM: [u8; CHUNK] = [0; CHUNK]; // the loader takes samples from statics only

    struct Speaker {
        synth: Synth,
        open: bool,
        left: usize, // bytes of PCM the loader has not taken yet
    }

    impl Speaker {
        fn play(&mut self, api: &Api, notes: &'static [Note]) {
            if self.open {
                api.audio_close(); // drops what is still queued of the last sound
            }
            self.open = api.audio_open(RATE_KHZ) == 0;
            api.audio_volume(100); // on the real watch the level is all or nothing: loudness is in the samples
            self.left = 0;
            self.synth.play(notes);
        }

        fn stop(&mut self, api: &Api) {
            if self.open {
                api.audio_close();
            }
            (self.open, self.left, self.synth) = (false, 0, Synth::silent());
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
                    self.synth.fill(pcm);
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
        let mut api_s = api;
        let mut b = [0u8; 2];
        let n = api.load(&mut b);
        let mut d = Dial::new(if n >= 1 { b[0] as usize } else { 0 }, api.now());
        d.mute = n == 2 && b[1] != 0;
        let mut saved = (d.alien, d.mute);
        let mut speaker = Speaker { synth: Synth::silent(), open: false, left: 0 };
        let (mut was, mut then) = (d, api.now());
        let mut shown = None;
        let mut motor_off: Option<u32> = None;
        let (mut paused, mut lit) = (false, false);
        let mut input = None;
        let mut finger: Option<(i32, i32, u32)> = None; // where and since when it is down
        loop {
            let now = api.now();
            if motor_off.is_some_and(|t| now.wrapping_sub(t) as i32 >= 0) {
                api.vibrate(0, HZ);
                motor_off = None;
            }
            if !paused {
                if finger.is_some_and(|f| now.wrapping_sub(f.2) >= HOLD_MS) {
                    (finger, input) = (None, Some(Input::Hold));
                }
                let mut buzz = input.take().map_or(0, |i| d.input(i, now));
                buzz = buzz.max(d.tick(now));
                if let Some(notes) = d.cue(&was, then, now) {
                    speaker.play(api, notes);
                } else if d.mute {
                    speaker.stop(api);
                }
                speaker.pump(api);
                (was, then) = (d, now);
                if buzz > 0 {
                    if api.vibrate(POWER, HZ) == 0 {
                        motor_off = Some(now.wrapping_add(buzz));
                    } else {
                        api.vibrate(0, HZ);
                    }
                }
                let want = (d.phase, d.alien, d.frame(now), d.random);
                if shown != Some(want) {
                    draw(&mut api_s, &d, now);
                    api.show();
                    speaker.pump(api);
                    shown = Some(want);
                }
                // while choosing, nothing is written: the choice is saved once it is used
                if d.phase != Phase::Select && saved != (d.alien, d.mute) && api.save(&[d.alien as u8, d.mute as u8]) == 0 {
                    saved = (d.alien, d.mute);
                }
            }
            let keep = !paused && d.phase != Phase::Idle;
            if keep != lit {
                api.keep_screen_on(keep);
                lit = keep;
            }
            let still = finger.is_none() && d.phase == Phase::Idle && motor_off.is_none() && !speaker.open;
            let Some(e) = api.event(if paused || still { u32::MAX } else { 30 }) else { continue };
            match e.kind {
                BUTTON => {
                    api.vibrate(0, HZ);
                    speaker.stop(api);
                    return 0;
                }
                PAUSE => {
                    api.vibrate(0, HZ);
                    speaker.stop(api);
                    (paused, motor_off, finger) = (true, None, None);
                }
                RESUME => (paused, shown) = (false, None),
                CROWN => input = Some(Input::Turn(e.delta as i32)),
                TOUCH_DOWN => finger = Some((e.x as i32, e.y as i32, api.now())),
                TOUCH_UP => input = finger.take().map(|f| Input::Tap(f.0, f.1)),
                _ => {}
            }
        }
    }
}
