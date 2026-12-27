//! Axiom's sounds, on gfg-page's speaker: engines are a rush of noise, a beam two buzzing waves
//! that climb as it winds, the bonus a slow chord, and what happens is short.

use axiom::heard::{Heard, Tone};
use gfg_page::{buzz, Hum, Source, Speaker, Wave};
use wasm_bindgen::JsValue;

pub struct Voice {
    speaker: Speaker,
    engine: Hum,
    beam: Hum,
    bonus: Hum,
}

impl Voice {
    /// Call it inside a tap, or the browser keeps it silent.
    pub fn new() -> Result<Voice, JsValue> {
        let speaker = Speaker::new(0.7)?;
        Ok(Voice {
            engine: speaker.hum(Source::Noise)?,
            beam: speaker.hum(Source::Waves(Wave::Saw, 3.5))?,
            bonus: speaker.hum(Source::Waves(Wave::Triangle, 5.0))?,
            speaker,
        })
    }

    pub fn wake(&self) {
        self.speaker.wake();
    }

    pub fn play(&self, h: &Heard) {
        self.engine
            .set(h.engine.powf(1.2) * 0.42, 0.0, 180.0 + 900.0 * h.engine);
        let beam = if h.beam { 0.05 + 0.07 * h.winding } else { 0.0 };
        self.beam
            .set(beam, 92.0 + 130.0 * h.winding, 500.0 + 1500.0 * h.winding);
        let bonus = if h.bonus { 0.10 } else { 0.0 };
        self.bonus.set(bonus, 440.0, 1600.0);
        h.tones.iter().for_each(|t| self.tone(*t));
    }

    fn tone(&self, tone: Tone) {
        let s = &self.speaker;
        let chime = |all: &[f32], apart: f64, long: f64, loud: f32| {
            for (i, hz) in all.iter().enumerate() {
                let after = apart * i as f64;
                s.note(Wave::Triangle, after, (*hz, *hz), long, loud);
            }
        };
        match tone {
            // Hull on rock: a clang over a thud.
            Tone::Knock(hard) => {
                s.note(Wave::Sine, 0.0, (150.0, 60.0), 0.16, 0.2 + 0.6 * hard);
                s.note(
                    Wave::Triangle,
                    0.0,
                    (610.0, 540.0),
                    0.18,
                    0.03 + 0.12 * hard,
                );
                s.puff(0.0, (1500.0, 500.0), 0.07, 0.15 + 0.5 * hard);
            }
            Tone::Grab => {
                s.note(Wave::Saw, 0.0, (180.0, 720.0), 0.16, 0.13);
                s.puff(0.0, (900.0, 3600.0), 0.14, 0.18);
            }
            Tone::Steal => {
                s.note(Wave::Saw, 0.0, (900.0, 220.0), 0.12, 0.15);
                s.note(Wave::Saw, 0.10, (220.0, 980.0), 0.18, 0.15);
                s.puff(0.0, (3600.0, 900.0), 0.22, 0.25);
            }
            Tone::Throw(fast) => {
                let top = 1400.0 + 2200.0 * fast;
                s.puff(0.0, (400.0, top), 0.26, 0.2 + 0.5 * fast);
                s.note(Wave::Sine, 0.0, (260.0, 90.0), 0.2, 0.15 + 0.3 * fast);
            }
            Tone::Miss => s.note(Wave::Saw, 0.0, (420.0, 140.0), 0.12, 0.06),
            Tone::Bonus => chime(&[659.0, 880.0, 1319.0], 0.06, 0.4, 0.14),
            Tone::Go => {
                chime(&[392.0, 392.0, 784.0], 0.13, 0.3, 0.2);
                s.puff(0.26, (300.0, 2600.0), 0.6, 0.3);
            }
            Tone::Taken => {
                for at in [0.0, 0.22] {
                    s.note(Wave::Saw, at, (330.0, 220.0), 0.2, 0.12);
                }
            }
            Tone::Home => chime(&[523.0, 784.0], 0.1, 0.5, 0.15),
            Tone::Point => chime(&[523.0, 659.0, 784.0, 1047.0], 0.09, 0.8, 0.22),
            Tone::Lost => chime(&[523.0, 440.0, 349.0], 0.13, 0.5, 0.15),
            Tone::Blast(big) => {
                s.note(
                    Wave::Sine,
                    0.0,
                    (120.0, 28.0),
                    0.5 + 0.5 * f64::from(big),
                    0.7,
                );
                s.puff(
                    0.0,
                    (2400.0, 90.0),
                    0.45 + 0.6 * f64::from(big),
                    0.6 + 0.3 * big,
                );
            }
            Tone::Out => {
                s.note(Wave::Saw, 0.0, (520.0, 60.0), 0.5, 0.16);
                s.puff(0.05, (1800.0, 200.0), 0.4, 0.3);
            }
            // Something big and slow, from below.
            Tone::Growl => {
                s.note(Wave::Saw, 0.0, (58.0, 41.0), 1.1, 0.24);
                s.note(Wave::Saw, 0.08, (87.0, 55.0), 0.9, 0.14);
                s.puff(0.0, (240.0, 90.0), 1.0, 0.35);
            }
            Tone::Lash => {
                s.puff(0.0, (3200.0, 500.0), 0.14, 0.5);
                s.note(Wave::Saw, 0.03, (1200.0, 70.0), 0.4, 0.18);
            }
            Tone::Yelp => {
                s.note(Wave::Triangle, 0.0, (900.0, 300.0), 0.25, 0.22);
                s.note(Wave::Triangle, 0.16, (620.0, 180.0), 0.35, 0.18);
            }
            Tone::Bell => chime(&[988.0, 988.0], 0.22, 0.9, 0.2),
            Tone::Beep => s.note(Wave::Triangle, 0.0, (880.0, 880.0), 0.1, 0.22),
            Tone::Over => chime(&[784.0, 659.0, 523.0, 1047.0], 0.15, 0.7, 0.2),
        }
    }
}

/// Shakes a phone for the longest of `tones`.
pub fn felt(tones: &[Tone]) {
    let long = |t: &Tone| match *t {
        Tone::Knock(hard) => 8.0 + 40.0 * hard,
        Tone::Throw(fast) => 15.0 + 25.0 * fast,
        Tone::Grab => 30.0,
        Tone::Steal | Tone::Taken | Tone::Point => 120.0,
        Tone::Bonus | Tone::Go | Tone::Bell | Tone::Home | Tone::Lost => 60.0,
        Tone::Miss | Tone::Beep => 0.0,
        Tone::Over => 250.0,
        Tone::Blast(big) => 60.0 + 120.0 * big,
        Tone::Out | Tone::Lash => 200.0,
        Tone::Growl => 90.0,
        Tone::Yelp => 60.0,
    };
    buzz(tones.iter().map(long).fold(0.0, f32::max) as u32);
}
