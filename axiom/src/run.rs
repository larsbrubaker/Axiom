//! One sitting at a screen: the simulation, whose hands fly which ship, and everything seen that
//! the simulation does not need to know: where things are between ticks, sparks, flames, and the
//! camera, which keeps everyone who matters in the picture.

use agg_gui::color::Color;
use gfg_drive::{FixedTicks, Steer};
use gfg_scene::Camera;
use glam::{Vec2, Vec3};

use crate::arena::Arena;
use crate::bot::Bots;
pub use crate::crew::Setup;
use crate::crew::{Crew, Pilot, SHIPS};
use crate::flight::{DT, RADIUS};
use crate::grapple::Moving;
use crate::hands::{Finger, Hands};
use crate::mode::Mode;
use crate::rules::{blast, ring, What};
use crate::sim::{Command, Event, Saved, Sim};
use crate::wire::Stage;

pub const FOV: f32 = 0.5;
/// The nearest the camera comes: half the picture's shorter side, metres.
const CLOSE: f32 = 5.6;
/// Room kept round everyone.
const MARGIN: f32 = 2.6;
/// Room beside the outermost docks' middles, and on a picture taller than wide, which has none
/// to spare: half a dock.
const DOCK: f32 = 4.7;
const NARROW: f32 = 2.0;
/// How much of the picture's half height the scores along its top cover.
const PLATES: f32 = 0.24;
/// The most sparks there are at once.
const MOST_SPARKS: usize = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Everyone to the docks and off again.
    Again,
    /// Another game.
    Play(Mode),
    Bots,
    People,
    /// Whoever flies this ship goes over to the other side.
    Side(usize),
    /// How whoever is at a touch screen steers.
    Steer(Steer),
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
/// The nearest the camera comes where things fly at you.
const WARY: f32 = 7.6;

/// Where something is, now and a tick ago.
#[derive(Clone, Copy, Debug)]
struct Seen {
    was: Vec2,
    now: Vec2,
}

pub struct Session {
    pub mode: Mode,
    pub arena: Arena,
    pub sim: Sim,
    pub setup: Setup,
    pub crew: Crew,
    /// Phones are in, and it waits for one of them to start it.
    pub waiting: bool,
    /// Counts the games begun.
    pub round: u8,
    pub hands: Hands,
    /// Hands given by a tool, by seat, instead of those at the screen.
    pub given: Option<Vec<Command>>,
    pub looks: Vec<Looks>,
    pub sparks: Vec<Spark>,
    pub booms: Vec<Boom>,
    /// What was last scored, in whose colour, and seconds since.
    pub said: Option<(String, usize, f32)>,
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
        Session::new(Mode::default(), Setup::ALONE)
    }
}

impl Session {
    pub fn new(mode: Mode, setup: Setup) -> Session {
        let setup = filled(mode, setup);
        let arena = Arena::of(mode);
        let bots = Bots::new(&arena);
        let sim = Sim::new(&arena, mode, setup.ships());
        let mut crew = Crew::default();
        crew.board(setup);
        let mut session = Session {
            mode,
            arena,
            sim,
            setup,
            crew,
            waiting: false,
            round: 0,
            hands: Hands::default(),
            given: None,
            looks: Vec::new(),
            sparks: Vec::new(),
            booms: Vec::new(),
            said: None,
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
        self.looks = vec![Looks::STILL; ships];
        self.seen = (0..ships + self.sim.things())
            .map(|i| Seen {
                was: self.at_now(i),
                now: self.at_now(i),
            })
            .collect();
        self.sparks.clear();
        self.booms.clear();
        self.said = None;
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
        match action {
            Action::Steer(steer) => return self.hands.use_steer(steer),
            Action::Again if self.crew.phones.is_empty() => {
                // The phones have gone: whoever is at this screen plays.
                if self
                    .crew
                    .pilots
                    .iter()
                    .any(|p| matches!(p, Pilot::Phone(_)))
                {
                    self.setup = Setup::ALONE;
                }
            }
            Action::Again => {
                self.setup = self.setup.with_people(self.crew.phones.len().min(SHIPS));
                self.waiting = false;
                self.round = self.round.wrapping_add(1);
            }
            Action::Play(mode) => {
                if self.mode != mode {
                    self.mode = mode;
                    self.arena = Arena::of(mode);
                }
            }
            Action::Side(ship) => self.crew.change_sides(ship),
            Action::Bots => self.setup = self.setup.more_bots(),
            Action::People => {
                self.setup = self.setup.with_people(3 - self.setup.people.min(2));
            }
        }
        self.dock();
    }

    /// A new game, everyone in the docks.
    fn dock(&mut self) {
        self.setup = filled(self.mode, self.setup);
        self.sim = Sim::new(&self.arena, self.mode, self.setup.ships());
        self.bots = Bots::new(&self.arena);
        self.crew.board(self.setup);
        self.hands.level();
        self.settle();
    }

    pub fn stage(&self) -> Stage {
        if self.sim.rules().is_over() {
            Stage::Over
        } else if self.waiting || !(self.sim.rules().running || self.is_party()) {
            Stage::Lobby
        } else {
            Stage::Play
        }
    }

    /// Whether a phone flies any of the ships.
    pub fn is_party(&self) -> bool {
        let mut pilots = self.crew.pilots.iter();
        pilots.any(|p| matches!(p, Pilot::Phone(_)))
    }

    /// The phones that are here now.
    pub fn gather(&mut self, here: &[usize]) {
        let stage = self.stage();
        let alone = self.crew.phones.is_empty();
        let changed = self.crew.gather(here, stage == Stage::Play);
        match stage {
            Stage::Play => self.crew.take_over(),
            Stage::Lobby if changed => {
                let people = self.crew.phones.len().min(SHIPS);
                self.waiting = people > 0;
                self.setup = match people {
                    0 => Setup::ALONE,
                    // The first phone finds a full game waiting.
                    _ if alone => Setup {
                        people,
                        bots: SHIPS - people,
                    },
                    _ => self.setup.with_people(people),
                };
                self.dock();
            }
            Stage::Lobby | Stage::Over => {}
        }
    }

    pub fn restore(&mut self, saved: &Saved) -> bool {
        let done = self.sim.restore(saved);
        if done {
            self.settle();
        }
        done
    }

    /// Whether nobody's hands are on this ship.
    pub fn is_bot(&self, who: usize) -> bool {
        self.crew.is_unmanned(who)
    }

    /// Whether nobody plays: a show of bots.
    fn is_show(&self) -> bool {
        self.crew.pilots.iter().all(|p| *p == Pilot::Bot)
    }

    /// Runs on by a frame of `dt` seconds, and says what happened in it.
    pub fn advance(&mut self, dt: f32, fingers: &[Finger], size: Vec2) -> Vec<Event> {
        self.hands
            .touch(fingers, agg_gui::tilt::reading(), size, dt);
        let mut heard = Vec::new();
        for _ in 0..self.ticks.advance(dt.into()) {
            heard.append(&mut self.step());
        }
        self.look(dt, size.x / size.y.max(1.0));
        heard
    }

    /// Runs exactly one tick. The camera and sparks wait for `look`.
    pub fn step(&mut self) -> Vec<Event> {
        let here = self.hands.commands(self.setup.people);
        let over = self.sim.rules().is_over();
        let off = self.sim.rules().running || self.is_show() || self.is_party();
        let mut hands = vec![Command::default(); self.sim.ships().len()];
        for (who, hand) in hands.iter_mut().enumerate() {
            let own = match (self.crew.pilots[who], &self.given) {
                _ if over || self.waiting => None,
                _ if self.crew.is_unmanned(who) => {
                    if off {
                        *hand = self.bots.fly(&self.sim, who);
                    }
                    continue;
                }
                (_, Some(given)) => given.get(who),
                (Pilot::Phone(phone), None) => self.crew.hands.get(phone),
                (Pilot::Here(i), None) => here.get(i),
                (Pilot::Bot, None) => None,
            };
            *hand = own.copied().unwrap_or_default();
        }
        self.sim.step(&hands);
        for i in 0..self.seen.len() {
            let (was, now) = (self.seen[i].now, self.at_now(i));
            let jumped = was.distance(now) > JUMP;
            self.seen[i] = Seen {
                was: if jumped { now } else { was },
                now,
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
                let base = self
                    .sim
                    .rules()
                    .lots
                    .iter()
                    .find(|l| l.side() == Some(side));
                let at = base.map(|l| l.home).or(self.arena.hoop);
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
            Event::Out { who, .. } => self.burst(self.seen[who].was, 34, 7.0, Some(who)),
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

    /// Before anyone flies: the docks, low in the picture, the game's name over them.
    fn docked(&self, aspect: f32) -> (Vec2, f32) {
        if let Some(middle) = self.arena.circle {
            // The whole ring, below the words.
            const SHARE: f32 = 0.54;
            let half = ring(0) / SHARE.min(aspect * 0.96);
            let up = (half - ring(0)).max(0.0) - half * 0.03;
            return (middle + Vec2::Y * up.min(half * (1.0 - SHARE)), half);
        }
        // An upright picture has no room for both sides of a wide arena: there it is the side of
        // whoever is here.
        let mine = (0..self.sim.ships().len()).find(|i| !self.is_bot(*i));
        let side = mine.filter(|_| self.mode.is_teams() && aspect < 1.0);
        let starts = (self.arena.starts.iter().enumerate())
            .filter(|(i, _)| side.is_none_or(|s| i % 2 == s % 2))
            .map(|(_, at)| at);
        let (low, high) = starts.fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(l, h), p| {
            (l.min(*p), h.max(*p))
        });
        let half = ((high.x - low.x) / 2.0 + if aspect < 1.0 { NARROW } else { DOCK }) / aspect;
        let half = half.max(CLOSE * 0.95);
        ((low + high) / 2.0 + Vec2::Y * half * 0.37, half)
    }

    /// The middle and half height of the picture that has everyone in it: what is loose, and
    /// whoever a person flies, and a little of where each is going.
    fn frame(&self, aspect: f32) -> (Vec2, f32) {
        if let (Some(middle), true) = (self.arena.circle, self.stage() != Stage::Lobby) {
            // The whole ring, from first to last, under the scores.
            let half = (ring(0) + 0.7) / aspect.min(1.0 - PLATES / 2.0);
            let up = if aspect < 1.0 { 0.0 } else { PLATES / 2.0 };
            return (middle + Vec2::Y * half * up, half);
        }
        if self.stage() == Stage::Lobby {
            return self.docked(aspect);
        }
        let ships = self.sim.ships().len();
        let flown = |i: &usize| !self.is_bot(*i) || self.is_show();
        let there = |i: &usize| self.sim.rules().is_in(*i);
        let people = (0..ships).filter(|i| flown(i) && there(i));
        let lots = self.sim.rules().lots.iter().enumerate();
        let loose = lots
            .filter(|(_, l)| l.is_loose())
            .map(|(i, _)| self.sim.thing(i));
        let fixed = self.arena.hoop.map(|at| Moving { at, v: Vec2::ZERO });
        let mut all = (people.map(|i| self.sim.ship(i)))
            .chain(loose)
            .chain(fixed)
            .peekable();
        if let (None, Some(view)) = (all.peek(), self.view) {
            // Whoever it follows is out for a moment.
            return view;
        }
        let (low, high) = all
            .flat_map(|m| [m.at, m.at + m.v * 0.3])
            .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(l, h), p| {
                (l.min(p), h.max(p))
            });
        let half = (high - low) / 2.0 + MARGIN;
        let close = if self.mode == Mode::Bombs {
            WARY
        } else {
            CLOSE
        };
        let least = close / aspect.min(1.0);
        let half = (half.y * (1.0 + PLATES / 2.0))
            .max(half.x / aspect)
            .max(least);
        // Never further than the whole arena.
        let (floor, mut top) = self.arena.bounds();
        let whole = (top - floor) / 2.0 - 1.5;
        let half = half.min(whole.y.max(whole.x / aspect));
        // Nor past its edge, where there is nothing to see.
        let room = ((top - floor) / 2.0 - Vec2::new(half * aspect, half)).max(Vec2::ZERO);
        // The scores are along the top: what is up there is seen under them.
        top.y += half * PLATES;
        let middle = (top + floor) / 2.0;
        let room = room + Vec2::Y * half * PLATES / 2.0;
        let at = ((low + high) / 2.0 + Vec2::Y * half * PLATES / 2.0)
            .clamp(middle - room, middle + room);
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

/// Sides are always full: bots make up what people do not.
fn filled(mode: Mode, setup: Setup) -> Setup {
    match mode.is_teams() {
        true => Setup {
            bots: SHIPS - setup.people.min(SHIPS),
            ..setup
        },
        false => setup,
    }
}

/// A seat's colour for lettering.
pub fn ink(mode: Mode, who: usize) -> Color {
    let c = mode.rgb(who);
    let part = |shift: u32| ((c >> shift) & 255) as f32 / 255.0;
    Color::rgba(part(16), part(8), part(0), 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Session, ticks: usize) {
        (0..ticks).for_each(|_| drop(s.step()));
    }

    #[test]
    fn phones_gather_in_the_docks_and_one_of_them_starts_it() {
        let mut s = Session::default();
        s.gather(&[3]);
        assert_eq!((s.stage(), s.sim.ships().len()), (Stage::Lobby, SHIPS));
        s.crew.hands[3] = Command::new(Vec2::Y, false);
        run(&mut s, 120);
        assert_eq!(s.stage(), Stage::Lobby, "it waits, whatever they push");
        // One more takes a rival's place; one who leaves gives it back.
        s.gather(&[3, 5]);
        assert_eq!(
            (s.crew.ship(3), s.crew.ship(5), s.setup.bots),
            (Some(0), Some(1), 2)
        );
        s.act(Action::Again);
        let from = s.sim.ship(0).at;
        run(&mut s, 60);
        assert!(s.stage() == Stage::Play && s.sim.ship(0).at.y > from.y + 1.0);
        // A late one takes a bot's ship, and the game goes on.
        let tick = s.sim.tick();
        s.gather(&[3, 5, 0]);
        assert_eq!((s.crew.ship(0), s.sim.tick()), (Some(2), tick));
        assert!(!s.is_bot(2) && s.is_bot(3));
    }

    #[test]
    fn a_bot_flies_for_a_phone_that_goes_quiet() {
        let mut s = Session::default();
        s.gather(&[1]);
        s.act(Action::Again);
        s.crew.away[1] = true;
        s.gather(&[]);
        let from = s.sim.ship(0).at;
        run(&mut s, 180);
        assert!(s.sim.ship(0).at.distance(from) > 2.0);
        assert_eq!(s.crew.ship(1), Some(0), "it is kept for it");
        // Over, with nobody there, this screen's own hands play again.
        while s.stage() != Stage::Over {
            run(&mut s, 60);
        }
        s.gather(&[]);
        s.act(Action::Again);
        assert_eq!((s.setup, s.is_party()), (Setup::ALONE, false));
    }

    #[test]
    fn another_game_has_its_own_ground_and_full_sides() {
        let mut s = Session::default();
        s.act(Action::Play(Mode::Flag));
        assert_eq!((s.setup.bots, s.sim.ships().len()), (3, 4));
        assert_eq!((s.sim.things(), s.sim.rules().scores.len()), (2, 2));
        // It goes over to the other side, and is there again in the next game.
        s.act(Action::Side(0));
        s.act(Action::Again);
        assert!(s.is_bot(0) && !s.is_bot(1));
        run(&mut s, 200);
        assert_eq!(s.stage(), Stage::Lobby);
        s.act(Action::Play(Mode::KeepAway));
        assert_eq!((s.sim.things(), s.sim.rules().scores.len()), (1, 4));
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
            for at in [s.ship_at(0), s.thing_at(0)] {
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
