//! One sitting at a screen: the simulation, whose hands fly which ship, and everything seen that
//! the simulation does not need to know: where things are between ticks, sparks, flames, and the
//! camera, which keeps everyone who matters in the picture.

use agg_gui::color::Color;
use gfg_drive::FixedTicks;
use gfg_scene::Camera;
use glam::{Vec2, Vec3};

use crate::arena::Arena;
use crate::bot::Bots;
use crate::flight::{DT, RADIUS};
use crate::hands::{Finger, Hands};
use crate::sim::{Command, Event, Saved, Sim};

/// The ships' colours, sRGB, by seat.
pub const COLORS: [u32; 4] = [0x3F8CFF, 0xFF3B26, 0xFFC81A, 0xC24BFF];
pub const NAMES: [&str; 4] = ["Blue", "Red", "Gold", "Violet"];

pub const FOV: f32 = 0.5;
/// The nearest the camera comes: half the picture's shorter side, metres.
const CLOSE: f32 = 5.6;
/// Room kept round everyone.
const MARGIN: f32 = 2.6;
/// Room beside the outermost docks' middles, and on a picture taller than wide, which has none
/// to spare: half a dock.
const DOCK: f32 = 4.7;
const NARROW: f32 = 2.0;
/// The most sparks there are at once.
const MOST_SPARKS: usize = 90;

/// How a game is set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    /// People at this screen: one or two (or whoever a tool plays for).
    pub people: usize,
    pub bots: usize,
}

impl Setup {
    pub fn ships(self) -> usize {
        self.people + self.bots
    }

    /// The next number of rivals to offer.
    pub fn more_bots(self) -> Setup {
        let least = usize::from(self.people < 2);
        let most = COLORS.len() - self.people;
        let bots = if self.bots >= most {
            least
        } else {
            self.bots + 1
        };
        Setup { bots, ..self }
    }

    pub fn with_people(self, people: usize) -> Setup {
        let least = usize::from(people < 2);
        let bots = self.bots.clamp(least, COLORS.len() - people);
        Setup { people, bots }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// The same again.
    Again,
    Bots,
    People,
}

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

/// Where something is, now and a tick ago.
#[derive(Clone, Copy, Debug)]
struct Seen {
    was: Vec2,
    now: Vec2,
}

pub struct Session {
    pub arena: Arena,
    pub sim: Sim,
    pub setup: Setup,
    pub hands: Hands,
    /// Hands given by a tool, by seat, instead of those at the screen.
    pub given: Option<Vec<Command>>,
    pub looks: Vec<Looks>,
    pub sparks: Vec<Spark>,
    /// Seconds since the game began, or ended.
    pub age: f32,
    /// A camera a tool has put somewhere.
    pub eye: Option<Camera>,
    bots: Bots,
    ticks: FixedTicks,
    seen: Vec<Seen>,
    /// What the camera looks at and half the height it sees; `None` until it has looked once.
    view: Option<(Vec2, f32)>,
    seed: u32,
}

impl Default for Session {
    fn default() -> Session {
        Session::new(Setup { people: 1, bots: 1 })
    }
}

impl Session {
    pub fn new(setup: Setup) -> Session {
        let arena = Arena::round_one();
        let bots = Bots::new(&arena);
        let sim = Sim::new(&arena, setup.ships());
        let mut session = Session {
            arena,
            sim,
            setup,
            hands: Hands::default(),
            given: None,
            looks: Vec::new(),
            sparks: Vec::new(),
            age: 0.0,
            eye: None,
            bots,
            ticks: FixedTicks::new(DT.into(), 5),
            seen: Vec::new(),
            view: None,
            seed: 1,
        };
        session.settle();
        session
    }

    /// Everything seen, put where the simulation has it.
    fn settle(&mut self) {
        let ships = self.sim.ships().len();
        self.looks = vec![
            Looks {
                engine: Vec2::Y,
                burn: 0.0,
                lean: 0.0,
                missed: 9.0,
            };
            ships
        ];
        self.seen = (0..=ships)
            .map(|i| Seen {
                was: self.at_now(i),
                now: self.at_now(i),
            })
            .collect();
        self.sparks.clear();
        self.view = None;
        self.age = 0.0;
    }

    fn at_now(&self, i: usize) -> Vec2 {
        let ships = self.sim.ships().len();
        match i {
            i if i < ships => self.sim.ship(i).at,
            i => self.sim.thing(i - ships).at,
        }
    }

    pub fn act(&mut self, action: Action) {
        self.setup = match action {
            Action::Again => self.setup,
            Action::Bots => self.setup.more_bots(),
            Action::People => self.setup.with_people(3 - self.setup.people.min(2)),
        };
        self.sim = Sim::new(&self.arena, self.setup.ships());
        self.bots = Bots::new(&self.arena);
        self.settle();
    }

    pub fn restore(&mut self, saved: &Saved) -> bool {
        let done = self.sim.restore(saved);
        if done {
            self.settle();
        }
        done
    }

    /// Whether a seat is one nobody sits in.
    pub fn is_bot(&self, who: usize) -> bool {
        who >= self.setup.people
    }

    /// Runs on by a frame of `dt` seconds, and says what happened in it.
    pub fn advance(&mut self, dt: f32, fingers: &[Finger], size: Vec2) -> Vec<Event> {
        self.hands.touch(fingers, size);
        let mut heard = Vec::new();
        for _ in 0..self.ticks.advance(dt.into()) {
            heard.append(&mut self.step());
        }
        self.look(dt, size.x / size.y.max(1.0));
        heard
    }

    /// Runs exactly one tick. The camera and sparks wait for `look`.
    pub fn step(&mut self) -> Vec<Event> {
        let mut hands = match &self.given {
            Some(given) => given.clone(),
            None => self.hands.commands(self.setup.people),
        };
        hands.resize(self.sim.ships().len(), Command::default());
        let over = self.sim.rules().is_over();
        for (who, hand) in hands.iter_mut().enumerate() {
            if over {
                *hand = Command::default();
            } else if self.is_bot(who) && (self.sim.rules().running || self.setup.people == 0) {
                *hand = self.bots.fly(&self.sim, who);
            }
        }
        self.sim.step(&hands);
        for i in 0..self.seen.len() {
            self.seen[i] = Seen {
                was: self.seen[i].now,
                now: self.at_now(i),
            };
        }
        let events = std::mem::take(&mut self.sim.events);
        events.iter().for_each(|e| self.show(e));
        if self.sim.rules().is_over() && !over {
            self.age = 0.0;
        }
        events
    }

    fn show(&mut self, event: &Event) {
        let ships = self.sim.ships().len();
        match *event {
            Event::Knock { at, hard } => {
                let n = (hard * 1.2).min(14.0) as usize;
                self.burst(at, n, hard.min(8.0) * 0.55, None);
            }
            Event::Grab { who, from } => {
                let n = if from.is_some() { 16 } else { 6 };
                self.burst(self.at_now(ships), n, 3.0, Some(who));
            }
            Event::Throw { who, speed } => {
                self.burst(
                    self.at_now(ships),
                    (speed * 0.8) as usize,
                    speed * 0.25,
                    Some(who),
                );
            }
            Event::Miss(who) => self.looks[who].missed = 0.0,
            Event::Call(_) => {}
        }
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
            let push = if winding { Vec2::ZERO } else { ship.push };
            if push != Vec2::ZERO {
                let next = looks.engine.lerp(push.normalize(), ease(16.0));
                looks.engine = next.try_normalize().unwrap_or(push.normalize());
            }
            looks.burn += (push.length() - looks.burn) * ease(18.0);
            let lean = (-self.sim.ship(i).v.x * 0.045).clamp(-0.6, 0.6);
            looks.lean += (lean - looks.lean) * ease(7.0);
            looks.missed += dt;
        }
        for s in &mut self.sparks {
            s.age += dt;
            s.v.y -= 6.0 * dt;
            s.v *= 1.0 - 1.5 * dt.min(0.1);
            s.at += s.v * dt;
        }
        self.sparks.retain(|s| s.age < s.life);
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

    /// Before anyone flies: the docks, low in the picture, the game's name over them.
    fn docked(&self, aspect: f32) -> (Vec2, f32) {
        let starts = self.arena.starts.iter();
        let (low, high) = starts.fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(l, h), p| {
            (l.min(*p), h.max(*p))
        });
        let half = ((high.x - low.x) / 2.0 + if aspect < 1.0 { NARROW } else { DOCK }) / aspect;
        let half = half.max(CLOSE * 0.95);
        ((low + high) / 2.0 + Vec2::Y * half * 0.37, half)
    }

    /// The middle and half height of the picture that has everyone in it: the ball, and whoever a
    /// person flies, and a little of where each is going.
    fn frame(&self, aspect: f32) -> (Vec2, f32) {
        if !self.sim.rules().running {
            return self.docked(aspect);
        }
        let ships = self.sim.ships().len();
        let people = (0..ships).filter(|i| !self.is_bot(*i) || self.setup.people == 0);
        let all = people.map(|i| self.sim.ship(i)).chain([self.sim.thing(0)]);
        let (low, high) = all
            .flat_map(|m| [m.at, m.at + m.v * 0.3])
            .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(l, h), p| {
                (l.min(p), h.max(p))
            });
        let half = (high - low) / 2.0 + MARGIN;
        let least = CLOSE / aspect.min(1.0);
        let half = half.y.max(half.x / aspect).max(least);
        // Never further than the whole arena.
        let (floor, top) = self.arena.bounds();
        let whole = (top - floor) / 2.0 - 1.5;
        let half = half.min(whole.y.max(whole.x / aspect));
        // Nor past its edge, where there is nothing to see.
        let room = ((top - floor) / 2.0 - Vec2::new(half * aspect, half)).max(Vec2::ZERO);
        let middle = (top + floor) / 2.0;
        let at = ((low + high) / 2.0).clamp(middle - room, middle + room);
        (at, half)
    }

    pub fn camera(&self) -> Camera {
        if let Some(eye) = self.eye {
            return eye;
        }
        let (at, half) = self.view.unwrap_or((Vec2::ZERO, 18.0));
        let far = half / (FOV / 2.0).tan();
        // A little from below, so that up the screen is up, and rock has a side to it.
        let away = Vec3::new(0.0, -0.09, 1.0).normalize() * far;
        Camera {
            eye: at.extend(0.0) + away,
            target: at.extend(0.0),
            fov_y: FOV,
            near: far * 0.3,
            far: far + 30.0,
        }
    }

    /// How far into the next tick the picture is.
    fn between(&self, i: usize) -> Vec2 {
        let s = self.seen[i];
        // A tick behind, which is what lets it be smooth. A tool stepping by hand has no carry.
        match self.ticks.alpha() as f32 {
            0.0 => s.now,
            a => s.was.lerp(s.now, a),
        }
    }

    pub fn ship_at(&self, who: usize) -> Vec2 {
        self.between(who)
    }

    pub fn ball_at(&self) -> Vec2 {
        self.between(self.sim.ships().len())
    }

    /// How tight a ship's beam is drawn: where it leaves the hull.
    pub fn beam_from(&self, who: usize) -> Vec2 {
        let (at, to) = (self.ship_at(who), self.ball_at());
        at + (to - at).normalize_or_zero() * RADIUS * 0.7
    }
}

/// A seat's colour for lettering.
pub fn ink(who: usize) -> Color {
    let c = COLORS[who % COLORS.len()];
    let part = |shift: u32| ((c >> shift) & 255) as f32 / 255.0;
    Color::rgba(part(16), part(8), part(0), 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rivals_go_round_and_nobody_plays_alone() {
        let mut s = Setup { people: 1, bots: 1 };
        let mut seen = Vec::new();
        for _ in 0..4 {
            seen.push(s.bots);
            s = s.more_bots();
        }
        assert_eq!(seen, [1, 2, 3, 1]);
        let two = Setup { people: 1, bots: 3 }.with_people(2);
        assert_eq!(two, Setup { people: 2, bots: 2 });
        assert_eq!(two.more_bots().bots, 0);
    }

    #[test]
    fn bots_wait_for_the_first_move() {
        let mut s = Session::default();
        (0..200).for_each(|_| drop(s.step()));
        assert!(!s.sim.rules().running);
        s.given = Some(vec![Command::new(Vec2::Y, false)]);
        (0..200).for_each(|_| drop(s.step()));
        assert!(s.sim.rules().running && s.sim.ship(1).v.length() > 0.5);
    }

    #[test]
    fn the_picture_holds_the_ball_and_the_player() {
        for aspect in [0.46, 1.0, 1.78] {
            let mut s = Session::default();
            s.look(1.0 / 60.0, aspect);
            // First the docks, every one of them.
            let m = s.camera().view_proj(aspect);
            for at in &s.arena.starts {
                let p = m.project_point3(at.extend(0.0));
                assert!(p.x.abs() < 0.9 && p.y.abs() < 0.9, "{aspect}: {p}");
            }
            // Then, once somebody flies, them and the ball.
            s.given = Some(vec![Command::new(Vec2::Y, false)]);
            for _ in 0..90 {
                s.step();
                s.look(1.0 / 60.0, aspect);
            }
            let m = s.camera().view_proj(aspect);
            for at in [s.ship_at(0), s.ball_at()] {
                let p = m.project_point3(at.extend(0.0));
                assert!(p.x.abs() < 1.0 && p.y.abs() < 1.0, "{aspect}: {p}");
            }
            assert!(
                m.project_point3(Vec3::new(-1.0, 6.0, 0.0)).y > 0.0,
                "up is up"
            );
        }
    }
}
