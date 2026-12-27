//! Friends each on their own screen: what gfg-net asks of a game, as the session does it. The room,
//! the messages, running ahead and going on without the host are gfg-net's; here is what every
//! device must know to run the same ships, how a picture that was wrong slides right, and what a
//! friend may ask for.
//!
//! The host says every tick what each ship's pilot did, bots too, so a friend's device never has to
//! think as they do. Up to four play, one to a ship. One whose connection goes quiet has a bot fly
//! for them until they are back.

use gfg_net::words::{Begin, Turn};
use gfg_net::{Game, Hand, Phase, Player, Role, Say};

use crate::arena::Arena;
use crate::crew::{Crew, Pilot, SHIPS};
use crate::mode::Mode;
use crate::run::{Action, Session, Setup};
use crate::shown::Flashes;
use crate::sim::{Command, Event};
use crate::wire::{Stage, ToGame};

/// The most that is heard at once of a stretch of the game that came late.
const HEARD: usize = 10;

impl Hand for Command {
    fn parts(self) -> ([i8; 2], bool) {
        (self.push, self.button)
    }
    fn of(push: [i8; 2], button: bool) -> Command {
        Command { push, button }
    }
}

/// How a game, or its wait in the docks, begins.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub mode: Mode,
    pub waiting: bool,
    /// Whose each ship is, by colour; None for a bot's.
    pub ships: Vec<Option<usize>>,
}

impl Start {
    pub(crate) fn of(session: &Session) -> Start {
        let color = |p: &Pilot| match p {
            Pilot::Phone(color) => Some(*color),
            _ => None,
        };
        Start {
            mode: session.mode,
            waiting: session.waiting,
            ships: session.crew.pilots.iter().map(color).collect(),
        }
    }
}

impl Say for Start {
    fn write(&self, out: &mut Vec<u8>) {
        out.extend([self.mode.number(), u8::from(self.waiting)]);
        out.extend(self.ships.iter().map(|s| s.map_or(255, |c| c as u8)));
    }
    fn read(bytes: &[u8]) -> Option<Start> {
        let [mode, waiting @ (0 | 1), ships @ ..] = bytes else {
            return None;
        };
        let color = |b: &u8| match *b {
            255 => Some(None),
            c if usize::from(c) < SHIPS => Some(Some(usize::from(c))),
            _ => None,
        };
        let ships = ships.iter().map(color).collect::<Option<Vec<_>>>()?;
        (1..=SHIPS).contains(&ships.len()).then_some(Start {
            mode: Mode::of(*mode)?,
            waiting: *waiting == 1,
            ships,
        })
    }
}

/// Would you press this for everyone: start, another game, more or fewer rivals, or the other side
/// for whoever asks.
impl Say for Action {
    fn write(&self, out: &mut Vec<u8>) {
        match self {
            Action::Play(mode) => out.extend([1, mode.number()]),
            Action::Bots => out.push(2),
            Action::Side(_) => out.push(3),
            Action::Docks => out.push(4),
            _ => out.push(0),
        }
    }
    fn read(bytes: &[u8]) -> Option<Action> {
        match *bytes {
            [0] => Some(Action::Again),
            [1, mode] => Mode::of(mode).map(Action::Play),
            [2] => Some(Action::Bots),
            // Whose ship it is, the host knows.
            [3] => Some(Action::Side(0)),
            [4] => Some(Action::Docks),
            _ => None,
        }
    }
}

/// What happened in some ticks, and what a device that was only told of them draws of it.
#[derive(Default)]
pub struct Sound {
    pub events: Vec<Event>,
    pub(crate) flashes: Flashes,
}

impl Game for Session {
    type Hand = Command;
    type Start = Start;
    type Ask = Action;
    type News = ();
    type Sound = Sound;

    const PLACES: usize = SHIPS;

    fn build() -> u32 {
        gfg_stamp::read(env!("AXIOM_BUILD"))
    }

    fn role(&self) -> &Role<Command, Start> {
        &self.net
    }

    fn role_mut(&mut self) -> &mut Role<Command, Start> {
        &mut self.net
    }

    fn run(&self) -> u8 {
        self.run
    }

    fn phase(&self) -> Phase {
        match self.stage() {
            Stage::Lobby => Phase::Lobby,
            Stage::Play => Phase::Play,
            Stage::Over => Phase::Done,
        }
    }

    /// Never: behind the result the ships drift on.
    fn is_over(&self) -> bool {
        false
    }

    fn players(&self) -> Vec<Player> {
        self.fliers()
    }

    fn set_away(&mut self, color: usize, away: bool) {
        self.crew.away[color] = away;
    }

    fn begin(&mut self, begin: &Begin<Start>) {
        let start = &begin.start;
        if self.mode != start.mode {
            self.mode = start.mode;
            self.arena = Arena::of(start.mode);
        }
        let pilot = |color: &Option<usize>| color.map_or(Pilot::Bot, Pilot::Phone);
        self.crew = Crew {
            pilots: start.ships.iter().map(pilot).collect(),
            phones: begin.colors.clone(),
            ..Crew::default()
        };
        let people = start.ships.iter().flatten().count();
        self.setup = Setup {
            people,
            bots: start.ships.len() - people,
        };
        self.waiting = start.waiting;
        self.run = begin.run;
        if !self.waiting {
            self.round = self.round.wrapping_add(1);
        }
        self.launch();
    }

    fn play(&mut self, turn: &Turn<Command>, sound: &mut Sound) {
        for (i, player) in self.fliers().into_iter().enumerate() {
            self.crew.away[player.color] = turn.away >> i & 1 == 1;
        }
        sound.events.append(&mut self.run_tick(&turn.said));
        let Flashes {
            mut sparks,
            mut booms,
            said,
        } = self.flashes();
        sound.flashes.sparks.append(&mut sparks);
        sound.flashes.booms.append(&mut booms);
        sound.flashes.said = said.or(sound.flashes.said.take());
    }

    fn sum(&self) -> Option<u32> {
        Session::sum(self)
    }

    fn own(&self) -> Command {
        self.own_hand()
    }

    fn guess(&mut self, said: &[Command], own: Command) {
        self.foresee(said, own);
        self.moved();
    }

    fn follow(&mut self, truth: &Session, said: &[Command], since: &[Command]) {
        let was_over = self.sim.rules().is_over();
        if !self.sim.restore(&truth.sim.save()) {
            return;
        }
        self.crew.away = truth.crew.away;
        self.crew.hands = truth.crew.hands;
        self.keep_best();
        for own in since {
            self.foresee(said, *own);
        }
        if self.sim.rules().is_over() != was_over {
            self.age = 0.0;
        }
        for i in 0..self.seen.len() {
            let now = self.at_now(i);
            self.seen[i].correct(now);
        }
    }

    fn hush(sound: &mut Sound) {
        let over = sound.events.len().saturating_sub(HEARD);
        sound.events.drain(..over);
    }

    fn adopt(&mut self, game: Session) {
        // The game as it was told has no picture: that goes on from this device's own. All else
        // began the same on both.
        self.follow(&game, &[], &[]);
    }

    fn lobby(&mut self, colors: &[usize]) {
        let first = self.crew.phones.is_empty();
        self.crew.gather(colors, false);
        self.crew.away = Default::default();
        self.crew.hands = Default::default();
        if first {
            // Whoever opens the room finds a full game waiting.
            self.setup.bots = SHIPS;
        }
        self.assemble();
    }

    fn tick(&mut self, sound: &mut Sound) {
        sound.events.append(&mut self.step());
    }

    fn ask(&mut self, color: usize, ask: &Action, here: &[usize], _now: f64) {
        // Whoever came too late for the last game is in this one.
        self.crew.gather(here, false);
        self.setup = self.setup.with_people(self.crew.phones.len().min(SHIPS));
        match ask {
            Action::Side(_) if self.waiting => {
                if let Some(ship) = self.crew.ship(color) {
                    self.act(Action::Side(ship));
                }
            }
            Action::Bots if self.waiting => self.act(*ask),
            Action::Again | Action::Play(_) => self.act(*ask),
            Action::Docks => self.lobby(here),
            _ => {}
        }
    }

    fn is_controller(bytes: &[u8]) -> bool {
        ToGame::read(bytes).is_some()
    }
}

impl Session {
    /// Runs the ships on by a tick, everyone doing as they last did but the player here.
    fn foresee(&mut self, said: &[Command], own: Command) {
        // Before the first word of a game there is one hand for each player, not each ship.
        let mut said = said.to_vec();
        said.resize(self.sim.ships().len(), Command::default());
        if let Some(mine) = self.mine() {
            said[mine] = own;
        }
        // Only the host says what has happened.
        drop(self.fly(&said));
    }

    /// Shows what was made of the last ticks elsewhere on this device. A host saw it as it was.
    pub(crate) fn take_in(&mut self, sound: Sound) -> Vec<Event> {
        if !self.net.told {
            self.flash(sound.flashes, &sound.events);
        }
        sound.events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gfg_net::words::FIRST;

    fn bytes(what: &impl Say) -> Vec<u8> {
        let mut out = Vec::new();
        what.write(&mut out);
        // With what gfg-net puts before it, and four colours.
        assert!(out.len() + 10 <= gfg_pad::frame::MOST_TO_PAD, "{what:?}");
        out
    }

    #[test]
    fn everything_reads_back() {
        for mode in Mode::all() {
            for ships in [vec![Some(0)], vec![Some(3), None, Some(0), None]] {
                let start = Start {
                    mode,
                    waiting: ships.len() == 1,
                    ships,
                };
                assert_eq!(Start::read(&bytes(&start)), Some(start));
            }
            let ask = Action::Play(mode);
            assert_eq!(Action::read(&bytes(&ask)), Some(ask));
        }
        for ask in [Action::Again, Action::Bots, Action::Side(0), Action::Docks] {
            assert_eq!(Action::read(&bytes(&ask)), Some(ask));
        }
        let hand = Command {
            push: [-127, 3],
            button: true,
        };
        assert_eq!(Command::of(hand.parts().0, hand.parts().1), hand);
    }

    #[test]
    fn nonsense_is_nothing_and_a_controller_is_not_a_friend() {
        for bad in [&[][..], &[0, 0], &[99, 0, 0], &[0, 2, 0], &[0, 0, 4]] {
            assert_eq!(Start::read(bad), None, "{bad:?}");
        }
        assert_eq!(Start::read(&[0, 0, 0, 1, 2, 3, 255]), None);
        assert_eq!(Action::read(&[9]), None);
        for first in FIRST..=255 {
            assert_eq!(ToGame::read(&[first, 0, 0, 1, 2]), None);
        }
    }
}
