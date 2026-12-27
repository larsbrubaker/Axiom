//! Everything seen that the simulation does not need to know: where things are between ticks and
//! while a wrong guess is put right, sparks, flames, words over the picture, and the camera easing
//! after whoever matters.

use agg_gui::color::Color;
use glam::{Vec2, Vec3};

use crate::crew::Pilot;
use crate::flight::RADIUS;
use crate::mission::Job;
use crate::mode::Mode;
use crate::rules::{blast, What};
use crate::run::Session;
use crate::sim::Event;

/// The most sparks there are at once.
const MOST_SPARKS: usize = 90;

/// Something small, bright and brief.
#[derive(Clone, Copy, Debug)]
pub struct Spark {
    pub at: Vec3,
    pub v: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    /// Whose colour it is, or hot metal's.
    pub who: Option<usize>,
}

/// What a ship looks like that its physics does not say.
#[derive(Clone, Copy, Debug)]
pub struct Looks {
    /// Which way the engine pushes, eased.
    pub engine: Vec2,
    /// 0 to 1: the flame.
    pub burn: f32,
    /// How it leans, radians.
    pub lean: f32,
    /// Seconds since its beam reached for nothing.
    pub missed: f32,
}

impl Looks {
    pub const STILL: Looks = Looks {
        engine: Vec2::Y,
        burn: 0.0,
        lean: 0.0,
        missed: 9.0,
    };

    /// Eases on by `dt` seconds toward an engine pushing like this and a hull leaning so far.
    pub fn follow(&mut self, push: Vec2, lean: f32, dt: f32) {
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        if push != Vec2::ZERO {
            let next = self.engine.lerp(push.normalize(), ease(16.0));
            self.engine = next.try_normalize().unwrap_or(push.normalize());
        }
        self.burn += (push.length() - self.burn) * ease(18.0);
        self.lean += (lean - self.lean) * ease(7.0);
        self.missed += dt;
    }
}

/// Something that went off, still to be seen.
#[derive(Clone, Copy, Debug)]
pub struct Boom {
    pub at: Vec2,
    pub what: What,
    pub by: usize,
    /// Seconds.
    pub age: f32,
}

/// Seconds a blast is seen, and what was scored is written up.
pub const BOOM: f32 = 0.55;
const SAID: f32 = 1.8;
/// Nothing moves this far in a tick: it was put there.
const JUMP: f32 = 2.0;
/// How quickly what is drawn slides to where it is, a second.
const SLIDE: f32 = 9.0;

/// Where something is, now and a tick ago.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seen {
    pub was: Vec2,
    pub now: Vec2,
    /// How far from there it is drawn: it was thought to be somewhere else, and slides over.
    pub off: Vec2,
}

impl Seen {
    pub fn at(at: Vec2) -> Seen {
        Seen {
            was: at,
            now: at,
            off: Vec2::ZERO,
        }
    }

    /// It has gone on to `now` in a tick.
    pub fn go(&mut self, now: Vec2) {
        if self.now.distance(now) > JUMP {
            *self = Seen::at(now);
        } else {
            (self.was, self.now) = (self.now, now);
        }
    }

    /// It was at `now` all along, and is drawn where it was for the moment.
    pub fn correct(&mut self, now: Vec2) {
        let by = now - self.now;
        self.off -= by;
        if self.off.length() > JUMP {
            *self = Seen::at(now);
        } else {
            (self.was, self.now) = (self.was + by, now);
        }
    }
}

/// What a device that only hears of the game draws of a stretch of it.
#[derive(Clone, Debug, Default)]
pub struct Flashes {
    pub sparks: Vec<Spark>,
    pub booms: Vec<Boom>,
    pub said: Option<(String, usize, f32)>,
}

impl Session {
    /// The picture goes on to where the simulation has everything.
    pub(crate) fn moved(&mut self) {
        for i in 0..self.seen.len() {
            let now = self.at_now(i);
            self.seen[i].go(now);
        }
    }

    /// Takes what is seen of the last ticks out of the picture, for another session to show.
    pub(crate) fn flashes(&mut self) -> Flashes {
        Flashes {
            sparks: std::mem::take(&mut self.sparks),
            booms: std::mem::take(&mut self.booms),
            said: self.said.take(),
        }
    }

    /// Shows what a session that was only told of the game made of it.
    pub(crate) fn flash(&mut self, mut flashes: Flashes, events: &[Event]) {
        self.sparks.append(&mut flashes.sparks);
        self.sparks.truncate(MOST_SPARKS);
        self.booms.append(&mut flashes.booms);
        self.said = flashes.said.or(self.said.take());
        for event in events {
            match *event {
                Event::Miss(who) => self.looks[who].missed = 0.0,
                Event::Lashed { who } => self.den.strike(&self.sim, self.at_now(who)),
                _ => {}
            }
        }
    }

    pub(crate) fn show(&mut self, event: &Event) {
        match *event {
            Event::Knock { at, hard } => {
                let n = (hard * 1.2).min(14.0) as usize;
                self.burst(at, n, hard.min(8.0) * 0.55, None);
            }
            Event::Grab { who, from } => {
                let n = if from.is_some() { 16 } else { 6 };
                self.burst(self.reached(who), n, 3.0, Some(who));
            }
            Event::Throw { who, speed } => {
                self.burst(
                    self.reached(who),
                    (speed * 0.8) as usize,
                    speed * 0.25,
                    Some(who),
                );
            }
            Event::Miss(who) => self.looks[who].missed = 0.0,
            Event::Home(side) => {
                let at = self
                    .sim
                    .rules()
                    .lots
                    .iter()
                    .find(|l| l.side() == Some(side));
                if let Some(at) = at.map(|l| l.home) {
                    self.burst(at, 20, 4.0, Some(side));
                }
            }
            Event::Point { side, by, points } => {
                self.said = Some((self.praise(side, points), side, 0.0));
                let drop = self.arena.drop.filter(|_| self.arena.gates.is_empty());
                let base = self
                    .sim
                    .rules()
                    .lots
                    .iter()
                    .find(|l| l.side() == Some(side));
                let at = base.map(|l| l.home).or(self.arena.hoop).or(drop);
                let at = at.unwrap_or(self.at_now(by));
                self.burst(at, 40, 7.0, Some(side));
            }
            Event::Blast { at, what, by } => {
                let big = blast(what).reach;
                self.burst(at, (big * 11.0) as usize, big * 3.4, None);
                self.booms.push(Boom {
                    at,
                    what,
                    by,
                    age: 0.0,
                });
            }
            // Where it was: the simulation has put it aside.
            Event::Out { who, .. } => self.burst(self.seen[who].now, 34, 7.0, Some(who)),
            // Where it was: it may be put aside already.
            Event::Broke { at, what } => {
                self.burst(at, 26, 5.0, None);
                let words = match what {
                    What::Ember => "One landed",
                    _ => "It broke!",
                };
                self.said = Some((words.into(), 1, 0.0));
            }
            Event::Burst(gate) => {
                let gate = self.arena.gates[gate].at;
                for up in [-2.0, -1.0, 0.0, 1.0, 2.0] {
                    self.burst(gate + Vec2::Y * up, 14, 8.0, None);
                }
            }
            Event::Woke(at) => {
                self.burst(at, 12, 3.0, None);
                self.said = Some(("Something stirs...".into(), 1, 0.0));
            }
            Event::Lashed { who } => {
                let at = self.at_now(who);
                self.den.strike(&self.sim, at);
                self.burst(at, 30, 7.0, Some(who));
            }
            Event::Dazed(at) => {
                self.burst(at, 34, 7.0, None);
                let words = match self.mode.mission().map(|m| m.job) {
                    Some(Job::Hunt) => "Hit!",
                    _ => "That stopped it",
                };
                self.said = Some((words.into(), 0, 0.0));
            }
            Event::Taken(_) | Event::Call(_) => {}
        }
    }

    /// What a point is told as.
    fn praise(&self, side: usize, points: u32) -> String {
        let name = self.mode.name(side);
        match self.mode {
            Mode::Hoops if points > 1 => format!("{name} for {points}!"),
            Mode::Hoops => format!("{name} scores"),
            Mode::Sumo => format!("{name} takes the round"),
            Mode::Bombs => format!("{name} got one"),
            Mode::Flag | Mode::KeepAway => format!("Point to {name}"),
            Mode::Mine(_) => {
                let done = self.sim.rules().scores[0];
                let goal = self.mode.mission().map_or(0, |m| m.goal);
                match goal.saturating_sub(done) {
                    0 => "All done!".into(),
                    1 => "One to go!".into(),
                    n => format!("{n} to go"),
                }
            }
        }
    }

    /// The thing a ship's beam has, or has just let go of: the nearest.
    fn reached(&self, who: usize) -> Vec2 {
        let (me, ships) = (self.at_now(who), self.sim.ships().len());
        // With nothing loose about, it is another ship.
        let from = if ships < self.seen.len() { ships } else { 0 };
        let all = (from..self.seen.len()).filter(|i| *i != who);
        let all = all.map(|i| self.at_now(i));
        all.min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)))
            .unwrap_or(me)
    }

    /// Anything between 0 and 1; only for show.
    fn any(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    fn burst(&mut self, at: Vec2, n: usize, speed: f32, who: Option<usize>) {
        for _ in 0..n.min(MOST_SPARKS.saturating_sub(self.sparks.len())) {
            let way = Vec2::from_angle(self.any() * std::f32::consts::TAU);
            let fast = speed * (0.4 + self.any());
            let toward = self.any() * 2.5;
            let spark = Spark {
                at: at.extend(0.35),
                v: (way * fast).extend(toward),
                age: 0.0,
                life: 0.25 + self.any() * 0.45,
                size: 0.02 + self.any() * 0.03,
                who,
            };
            self.sparks.push(spark);
        }
    }

    /// Eases what is only seen on by `dt` seconds.
    pub fn look(&mut self, dt: f32, aspect: f32) {
        self.age += dt;
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        for (i, looks) in self.looks.iter_mut().enumerate() {
            let ship = &self.sim.ships()[i];
            let winding = ship.hold.is_some_and(|h| h.winding != 0.0);
            let push = match self.crew.pilots[i] {
                // In the dock an engine still answers its phone, so everyone finds their own.
                Pilot::Phone(phone) if self.waiting => self.crew.hands[phone].push() * 0.6,
                _ if winding => Vec2::ZERO,
                _ => ship.push,
            };
            let lean = (-self.sim.ship(i).v.x * 0.045).clamp(-0.6, 0.6);
            looks.follow(push, lean, dt);
        }
        for seen in &mut self.seen {
            seen.off *= (-SLIDE * dt).exp();
        }
        self.den.follow(&self.sim, dt);
        for s in &mut self.sparks {
            s.age += dt;
            s.v.y -= 6.0 * dt;
            s.v *= 1.0 - 1.5 * dt.min(0.1);
            s.at += s.v * dt;
        }
        self.sparks.retain(|s| s.age < s.life);
        self.booms.iter_mut().for_each(|b| b.age += dt);
        self.booms.retain(|b| b.age < BOOM);
        let said = self.said.take().map(|(s, who, age)| (s, who, age + dt));
        self.said = said.filter(|s| s.2 < SAID);
        let want = self.frame(aspect);
        self.view = Some(match self.view {
            Some((at, half)) => (
                at.lerp(want.0, ease(3.2)),
                // Backs off quickly, comes in slowly.
                half + (want.1 - half) * ease(if want.1 > half { 4.0 } else { 0.9 }),
            ),
            None => want,
        });
    }

    /// How far into the next tick the picture is.
    fn between(&self, i: usize) -> Vec2 {
        let s = self.seen[i];
        // A tick behind, which is what lets it be smooth. A tool stepping by hand has no carry.
        let at = match self.ticks.alpha() as f32 {
            0.0 => s.now,
            a => s.was.lerp(s.now, a),
        };
        at + s.off
    }

    pub fn ship_at(&self, who: usize) -> Vec2 {
        self.between(who)
    }

    pub fn thing_at(&self, thing: usize) -> Vec2 {
        self.between(match self.sim.as_ship(thing) {
            Some(ship) => ship,
            None => self.sim.ships().len() + thing,
        })
    }

    /// How tight a ship's beam is drawn: where it leaves the hull.
    pub fn beam_from(&self, who: usize, to: Vec2) -> Vec2 {
        let at = self.ship_at(who);
        at + (to - at).normalize_or_zero() * RADIUS * 0.7
    }
}

/// A seat's colour for lettering.
pub fn ink(mode: Mode, who: usize) -> Color {
    let c = mode.rgb(who);
    let part = |shift: u32| ((c >> shift) & 255) as f32 / 255.0;
    Color::rgba(part(16), part(8), part(0), 1.0)
}
