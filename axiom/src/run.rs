//! One sitting at a screen: the simulation, whose hands fly which ship, and everything seen that
//! the simulation does not need to know: where things are between ticks, sparks, flames, and the
//! camera, which keeps everyone who matters in the picture.

use std::collections::BTreeMap;

use agg_gui::color::Color;
use gfg_drive::{FixedTicks, Steer};
use gfg_scene::Camera;
use glam::{Vec2, Vec3};

use crate::arena::Arena;
use crate::bot::Bots;
pub use crate::crew::Setup;
use crate::crew::{Crew, Pilot, SHIPS};
use crate::den::Den;
use crate::flight::{DT, RADIUS};
use crate::hands::{Finger, Hands};
use crate::mission::Job;
use crate::mode::Mode;
use crate::rules::{blast, What};
use crate::sim::{Command, Event, Saved, Sim};
use crate::wire::Stage;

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
    /// The arms of what lives here.
    pub(crate) den: Den,
    /// What was last scored, in whose colour, and seconds since.
    pub said: Option<(String, usize, f32)>,
    /// The fewest ticks each mission has been done in, by its game's number.
    pub best: BTreeMap<u8, u32>,
    /// Seconds since the game began, or ended.
    pub age: f32,
    /// A camera a tool has put somewhere.
    pub eye: Option<Camera>,
    bots: Bots,
    ticks: FixedTicks,
    seen: Vec<Seen>,
    /// What the camera looks at and half the height it sees; `None` until it has looked once.
    pub(crate) view: Option<(Vec2, f32)>,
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
        let den = Den::new(&sim);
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
            den,
            said: None,
            best: BTreeMap::new(),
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
        self.den = Den::new(&self.sim);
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
                    // A mission has no rivals; the others are nothing without.
                    self.setup = self.setup.with_people(self.setup.people);
                }
                if self.is_party() && !self.waiting {
                    // It begins at once, and phones level themselves for it.
                    self.round = self.round.wrapping_add(1);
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
    pub(crate) fn is_show(&self) -> bool {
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
            if self.sim.rules().won {
                let took = self.sim.rules().took;
                let best = self.best.entry(self.mode.number()).or_insert(took);
                *best = took.min(*best);
            }
        }
        events
    }

    /// The best times as text, to be kept: `mission:ticks`, with spaces between.
    pub fn kept(&self) -> String {
        let all = self.best.iter();
        let all: Vec<_> = all.map(|(mode, took)| format!("{mode}:{took}")).collect();
        all.join(" ")
    }

    /// Takes back what `kept` gave. Whatever makes no sense is left out.
    pub fn remember(&mut self, kept: &str) {
        let best = kept.split_whitespace().filter_map(|word| {
            let (mode, took) = word.split_once(':')?;
            let (mode, took): (u8, u32) = (mode.parse().ok()?, took.parse().ok()?);
            Mode::of(mode)?.mission()?;
            (took > 0).then_some((mode, took))
        });
        self.best.extend(best);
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
            Event::Out { who, .. } => self.burst(self.seen[who].was, 34, 7.0, Some(who)),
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

/// Sides are always full: bots make up what people do not. Missions have none.
fn filled(mode: Mode, setup: Setup) -> Setup {
    match mode {
        Mode::Flag => Setup {
            bots: SHIPS - setup.people.min(SHIPS),
            ..setup
        },
        // Everyone is on the same side, and it is theirs to do.
        Mode::Mine(_) if setup.people > 0 => Setup { bots: 0, ..setup },
        _ => setup,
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
    fn best_times_are_kept_and_nonsense_is_not() {
        let (mut s, mut again) = (Session::default(), Session::default());
        s.best = BTreeMap::from([(16, 2700), (27, 1800)]);
        again.remember(&s.kept());
        assert_eq!(again.best, s.best);
        again.remember("16 x:3 17:-4 18:0 0:50 200:9 19:77");
        assert_eq!(again.best.len(), 3);
        assert_eq!(again.best.get(&19), Some(&77));
    }

    #[test]
    fn a_mission_is_done_alone_or_together_and_leads_to_the_next() {
        let mut s = Session::default();
        s.act(Action::Play(Mode::Mine(0)));
        assert_eq!((s.setup.bots, s.sim.ships().len()), (0, 1));
        s.act(Action::People);
        assert_eq!((s.sim.ships().len(), s.sim.rules().scores.len()), (2, 1));
        // Every crystal straight into the furnace.
        s.given = Some(vec![Command::default(); 2]);
        let furnace = s.arena.drop.unwrap();
        let ships = s.sim.ships().len();
        for i in 0..s.sim.things() {
            let at = s.sim.thing(i).at;
            s.sim.place(0, at + Vec2::X * 1.9, Vec2::ZERO);
            for button in [false, true, false] {
                s.given = Some(vec![Command::new(Vec2::ZERO, button)]);
                s.step();
            }
            // Put down there, off the beam.
            s.sim.place(0, furnace + Vec2::X * 3.0, Vec2::ZERO);
            s.sim.place(ships + i, furnace, Vec2::ZERO);
            s.step();
        }
        assert!(
            s.stage() == Stage::Over && s.sim.rules().won,
            "{:?}",
            s.sim.rules()
        );
        assert_eq!(s.best.get(&s.mode.number()), Some(&s.sim.rules().took));
        s.act(Action::Play(s.mode.next()));
        assert_eq!((s.mode, s.stage()), (Mode::Mine(1), Stage::Lobby));
        // Back among the games there is somebody to play against.
        s.act(Action::People);
        s.act(Action::Play(Mode::KeepAway));
        assert_eq!((s.setup.people, s.setup.bots), (1, 1));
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
