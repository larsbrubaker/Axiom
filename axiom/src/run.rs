//! One sitting at a screen: the simulation, and whose hands fly which ship. What is seen of it
//! beyond that is `shown`; playing it with friends elsewhere is `net`.

use std::collections::BTreeMap;

use gfg_drive::{FixedTicks, Steer};
use gfg_net::online::Notice;
use gfg_net::{Player, Role};
use gfg_scene::Camera;
use glam::Vec2;

use crate::arena::Arena;
use crate::bot::Bots;
pub use crate::crew::Setup;
use crate::crew::{Crew, Pilot, SHIPS};
use crate::den::Den;
use crate::flight::DT;
use crate::hands::{Finger, Hands};
use crate::mode::Mode;
use crate::net::Start;
use crate::shown::{Boom, Looks, Seen, Spark};
use crate::sim::{Command, Event, Saved, Sim};
use crate::wire::Stage;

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
    /// Friends, once a game is over: back to the docks, to choose another.
    Docks,
    /// Opens a room for friends on their own screens; sends them the way in; and leaves it.
    Friends,
    Send,
    Leave,
}

pub struct Session {
    pub mode: Mode,
    pub arena: Arena,
    pub sim: Sim,
    pub setup: Setup,
    pub crew: Crew,
    /// Phones or friends are in, and it waits for one of them to start it.
    pub waiting: bool,
    /// Counts the games begun.
    pub round: u8,
    /// Counts those and every time all went back to the docks: friends' devices go by it.
    pub(crate) run: u8,
    /// What this device is in a game with friends elsewhere.
    pub net: Role<Command, Start>,
    /// Whether friends can be met from here, and whether the way in was just copied.
    pub meets: bool,
    pub sent: bool,
    /// What to say in place of the game while there is none to show.
    pub notice: Option<Notice>,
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
    pub(crate) bots: Bots,
    pub(crate) ticks: FixedTicks,
    pub(crate) seen: Vec<Seen>,
    /// What the camera looks at and half the height it sees; `None` until it has looked once.
    pub(crate) view: Option<(Vec2, f32)>,
    pub(crate) seed: u32,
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
            run: 0,
            net: Role::default(),
            meets: false,
            sent: false,
            notice: None,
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
    pub(crate) fn settle(&mut self) {
        let ships = self.sim.ships().len();
        self.looks = vec![Looks::STILL; ships];
        self.seen = (0..ships + self.sim.things())
            .map(|i| Seen::at(self.at_now(i)))
            .collect();
        self.sparks.clear();
        self.booms.clear();
        self.den = Den::new(&self.sim);
        self.said = None;
        self.view = None;
        self.age = 0.0;
    }

    pub(crate) fn at_now(&self, i: usize) -> Vec2 {
        let ships = self.sim.ships().len();
        match i {
            i if i < ships => self.sim.ship(i).at,
            i => self.sim.thing(i - ships).at,
        }
    }

    pub fn act(&mut self, action: Action) {
        match action {
            Action::Steer(steer) => return self.hands.use_steer(steer),
            // Those of a room of friends (`net`, `view`).
            Action::Docks | Action::Friends | Action::Send | Action::Leave => return,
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
        self.crew.board(self.setup);
        self.run = self.run.wrapping_add(1);
        self.launch();
        let colors: Vec<usize> = self.fliers().iter().map(|p| p.color).collect();
        let start = Start::of(self);
        self.net.begins(self.run, start, &colors);
    }

    /// The game itself anew, for whoever is on board.
    pub(crate) fn launch(&mut self) {
        self.sim = Sim::new(&self.arena, self.mode, self.setup.ships());
        self.bots = Bots::new(&self.arena);
        self.hands.level();
        self.settle();
    }

    /// Everyone goes to the docks to play together: phones, or friends elsewhere.
    pub(crate) fn assemble(&mut self) {
        let people = self.crew.phones.len().min(SHIPS);
        self.waiting = people > 0;
        self.setup = self.setup.with_people(people);
        self.dock();
    }

    /// Whoever flies a ship from a phone or from another screen, in the order of the ships.
    pub(crate) fn fliers(&self) -> Vec<Player> {
        let player = |p: &Pilot| match p {
            Pilot::Phone(color) => Some(Player {
                color: *color,
                away: self.crew.away[*color],
            }),
            _ => None,
        };
        self.crew.pilots.iter().filter_map(player).collect()
    }

    /// The ship of the player on this device in a game with friends, unless they look on.
    pub fn mine(&self) -> Option<usize> {
        let own = self.net.online.filter(|_| !self.net.watching)?;
        self.crew.ship(own)
    }

    /// Back to playing alone, out of any room.
    pub fn alone(&mut self) {
        self.net.leave();
        self.crew = Crew::default();
        self.setup = Setup::ALONE;
        self.waiting = false;
        (self.notice, self.sent) = (None, false);
        self.dock();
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

    /// Whether someone flies from this screen by tilt and can't have it. Where phones do the flying,
    /// nobody does.
    pub fn is_without_tilt(&self) -> bool {
        let phones = self.waiting || self.is_party();
        self.hands.tilt_refused() && (self.net.online.is_some() || !phones)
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
                if people == 0 {
                    self.waiting = false;
                    self.setup = Setup::ALONE;
                    return self.dock();
                }
                if alone {
                    // The first phone finds a full game waiting.
                    self.setup.bots = SHIPS - people;
                }
                self.assemble();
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
        let mut heard = Vec::new();
        for _ in 0..self.read(dt, fingers, size) {
            heard.append(&mut self.step());
        }
        self.look(dt, size.x / size.y.max(1.0));
        heard
    }

    /// Reads this screen's hands for a frame, and says how many ticks it has.
    pub(crate) fn read(&mut self, dt: f32, fingers: &[Finger], size: Vec2) -> u32 {
        let tilt = agg_gui::tilt::reading();
        self.hands.touch(fingers, tilt, size, dt);
        self.ticks.advance(dt.into())
    }

    /// Runs exactly one tick. The camera and sparks wait for `look`.
    pub fn step(&mut self) -> Vec<Event> {
        let said = self.hands_now();
        self.net.ticks(&said, &self.fliers());
        let events = self.run_tick(&said);
        self.net.ticked(self.sum());
        events
    }

    /// Whether nobody's hands count: it waits in the docks, or it is over.
    fn is_still(&self) -> bool {
        self.waiting || self.sim.rules().is_over()
    }

    /// What every ship's pilot does now.
    fn hands_now(&mut self) -> Vec<Command> {
        let here = self.hands.commands(self.setup.people);
        let still = self.is_still();
        let off = self.sim.rules().running || self.is_show() || self.is_party();
        let mut hands = vec![Command::default(); self.sim.ships().len()];
        for (who, hand) in hands.iter_mut().enumerate() {
            let pilot = self.crew.pilots[who];
            if let (Pilot::Phone(color), Some(_)) = (pilot, self.net.online) {
                let away = self.crew.away[color];
                // Asked even of one who is away: what they sent before is of no use later.
                let far = self.net.hand(Player { color, away });
                if !away {
                    *hand = far.unwrap_or_else(|| self.own_hand());
                    continue;
                }
            }
            let own = match (pilot, &self.given) {
                _ if still => None,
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
        hands
    }

    /// What the player on this device does, in a game with friends.
    pub(crate) fn own_hand(&self) -> Command {
        let given = self.given.as_ref().and_then(|g| g.first());
        given.copied().unwrap_or_else(|| self.hands.commands(1)[0])
    }

    /// Runs a tick of what every ship's pilot does, whoever knew it.
    pub(crate) fn run_tick(&mut self, said: &[Command]) -> Vec<Event> {
        let over = self.sim.rules().is_over();
        let events = self.fly(said);
        // Before anything is moved in the picture: some of it is put aside by now.
        events.iter().for_each(|e| self.show(e));
        self.moved();
        if self.sim.rules().is_over() && !over {
            self.age = 0.0;
        }
        self.keep_best();
        events
    }

    /// The simulation's tick.
    pub(crate) fn fly(&mut self, said: &[Command]) -> Vec<Event> {
        if self.net.online.is_some() {
            // In the docks an engine answers its player, though nothing moves.
            for (pilot, hand) in self.crew.pilots.iter().zip(said) {
                if let Pilot::Phone(color) = pilot {
                    self.crew.hands[*color] = *hand;
                }
            }
        }
        let nothing = [Command::default(); SHIPS];
        let still = self.is_still();
        self.sim.step(if still { &nothing } else { said });
        std::mem::take(&mut self.sim.events)
    }

    /// Writes down how long a mission took, if it is done and was never done sooner. Looking on is
    /// not doing it.
    pub(crate) fn keep_best(&mut self) {
        let rules = self.sim.rules();
        if rules.is_over() && rules.won && !self.net.watching {
            let took = rules.took;
            let best = self.best.entry(self.mode.number()).or_insert(took);
            *best = took.min(*best);
        }
    }

    /// A sum over the whole game, once a second: friends' devices compare it.
    pub(crate) fn sum(&self) -> Option<u32> {
        let due = self.sim.tick().is_multiple_of(crate::flight::HZ);
        due.then(|| self.sim.hash() as u32)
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

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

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
