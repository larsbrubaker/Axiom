//! How each game is scored and won. `Rules` has what they all share: the clock, which waits until
//! somebody moves, the scores by side, where each loose thing belongs, and who is out. The
//! simulation shows it every tick where everything is. It answers with what happened, and the
//! simulation does what it says: hangs a thing at home, takes one that is spent away, stands a ship
//! that is out aside and brings it back. What is peculiar to a game is in its own file.

mod bombs;
mod errands;
mod flag;
mod hoops;
mod keep_away;
mod mine;
mod sumo;

pub use bombs::{blast, Blast};
pub use errands::FUSE;
pub use flag::BASE;
pub use hoops::RIM;
pub use mine::{DROP, GATE};
pub use sumo::ring;

use glam::Vec2;

use crate::arena::Outline;
use crate::flight::HZ;
use crate::grapple::Moving;
use crate::mode::Mode;
use crate::sim::Event;

/// When the bell rings, and from when each second is counted out.
const BELL: u32 = 30 * HZ;
const COUNT: u32 = 5 * HZ;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    /// The last stretch.
    Bell,
    /// One of the last seconds.
    Beep,
    Over,
}

/// What a loose thing is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Ball,
    /// A side's.
    Core(usize),
    Bomb,
    /// One that reaches much further.
    BigBomb,
    /// One that stops engines and beams, and hurts nobody.
    Emp,
    /// To be hauled, and easily broken.
    Crystal,
    /// To break gates with.
    Ram,
    /// Hot, and falling.
    Ember,
    /// Power for a dead lamp.
    Cell,
    /// To blow gates up with; taking it lights it.
    Charge,
    /// What the mine was dug for.
    Heart,
    /// Alive.
    Boctopus,
}

impl What {
    pub fn is_bomb(self) -> bool {
        matches!(self, What::Bomb | What::BigBomb | What::Emp)
    }

    /// Whether it is what a mission is about.
    pub fn is_work(self) -> bool {
        use What::*;
        matches!(
            self,
            Crystal | Ram | Ember | Cell | Charge | Heart | Boctopus
        )
    }
}

/// What the rules know of a loose thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lot {
    pub what: What,
    pub home: Vec2,
    /// Hanging at home until somebody takes it.
    pub hung: bool,
    /// Who had it last, and ticks since.
    pub last: Option<usize>,
    pub idle: u32,
    /// Ticks until there is one again: it has gone off.
    pub gone: u32,
    /// How many there have been before this one.
    pub turn: u32,
    /// Ticks its fuse has burnt.
    pub fuse: u32,
}

impl Lot {
    pub fn new(what: What, home: Vec2) -> Lot {
        Lot {
            what,
            home,
            hung: true,
            last: None,
            idle: 0,
            gone: 0,
            turn: 0,
            fuse: 0,
        }
    }

    /// Whose it is, by side.
    pub fn side(&self) -> Option<usize> {
        match self.what {
            What::Core(side) => Some(side),
            _ => None,
        }
    }

    /// Whether it is somewhere between its home and whoever will have it next.
    pub fn is_loose(&self) -> bool {
        !self.hung && self.gone == 0
    }
}

/// The places in an arena that a game is about.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    /// Where the ball earns the bonus.
    pub zone: Outline,
    /// The middle of the hoop a ball goes down through.
    pub hoop: Option<Vec2>,
    /// The middle of the ring nobody may touch.
    pub ring: Option<Vec2>,
    /// Where things are to be brought, where embers fall from, and the gates' outlines.
    pub drop: Option<Vec2>,
    pub vents: Vec<Vec2>,
    pub gates: Vec<Outline>,
    /// Dead lamps, and places to fly through.
    pub sockets: Vec<Vec2>,
    pub beacons: Vec<Vec2>,
}

/// Where everything is at the end of a tick, whose beam each thing is on, and how hard each was
/// knocked in it, metres a second.
pub struct Seen<'a> {
    pub ships: &'a [Moving],
    pub things: &'a [Moving],
    pub holders: &'a [Option<usize>],
    pub knocks: &'a [f32],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub mode: Mode,
    /// Ticks to go.
    pub left: u32,
    pub running: bool,
    /// By side.
    pub scores: Vec<u32>,
    pub lots: Vec<Lot>,
    /// By ship: ticks until it is back, 0 while it flies; and ticks its engine and beam are dead.
    pub out: Vec<u32>,
    pub dead: Vec<u32>,
    /// Ticks before another ship's beam may take hold of it again.
    pub slips: Vec<u32>,
    /// Ticks everyone is held where they start before a round.
    pub ready: u32,
    /// Rounds played before this one, and ticks into it.
    pub rounds: u32,
    pub round: u32,
    /// Everyone goes back to where they start, now.
    pub fresh: bool,
    /// Whose the ball is, ticks they have left once nobody holds it, and whether it is earning the
    /// bonus now.
    pub owner: Option<usize>,
    linger: u32,
    pub bonus: bool,
    /// Where the ball was let go of, and where it was a tick ago.
    from: Vec2,
    was: Vec2,
    /// On a mission: which sockets are lit, and then which beacons.
    pub lit: Vec<bool>,
    /// What each gate still stands, how much was lost, ticks it has taken, and
    /// whether it is done.
    pub gates: Vec<u32>,
    pub lost: u32,
    pub took: u32,
    pub won: bool,
}

impl Rules {
    pub fn new(mode: Mode, ships: usize, lots: Vec<Lot>) -> Rules {
        Rules {
            mode,
            left: mode.length(),
            running: false,
            scores: vec![0; mode.sides(ships)],
            was: lots.first().map_or(Vec2::ZERO, |l| l.home),
            lots,
            out: vec![0; ships],
            dead: vec![0; ships],
            slips: vec![0; ships],
            ready: 0,
            rounds: 0,
            round: 0,
            fresh: false,
            owner: None,
            linger: 0,
            bonus: false,
            from: Vec2::ZERO,
            lit: Vec::new(),
            gates: Vec::new(),
            lost: 0,
            took: 0,
            won: false,
        }
    }

    pub fn is_over(&self) -> bool {
        self.left == 0
    }

    /// Whether this ship is there to be flown.
    pub fn is_in(&self, who: usize) -> bool {
        self.out.get(who) == Some(&0)
    }

    /// Whether a ship's beam may take a thing, that is on `holder`'s now: not off one of its own
    /// side, nor its own core while that is home.
    pub fn may_take(&self, who: usize, thing: usize, holder: Option<usize>) -> bool {
        let side = |who| self.mode.side(who);
        let lot = &self.lots[thing];
        let own = lot.hung && lot.side() == Some(side(who));
        lot.gone == 0 && !own && holder.is_none_or(|h| side(h) != side(who))
    }

    /// Whether a ship's beam may take hold of another ship.
    pub fn may_take_ship(&self, who: usize, other: usize) -> bool {
        self.mode == Mode::Sumo && who != other && self.is_in(other) && self.slips[other] == 0
    }

    /// A ship was thrown by another: if hard, it tumbles for a moment before its engine answers.
    pub fn thrown(&mut self, who: usize, speed: f32) {
        const TUMBLE: u32 = HZ * 2 / 3;
        const HARD: f32 = 9.0;
        self.slips[who] = HZ * 3 / 2;
        if speed > HARD {
            self.dead[who] = TUMBLE;
        }
    }

    /// Whether the ball is earning the bonus now.
    pub fn is_paying(&self) -> bool {
        self.mode == Mode::KeepAway && self.bonus
    }

    /// Whether a round has been won, and the next is not yet set up.
    pub fn is_between(&self) -> bool {
        self.mode == Mode::Sumo && self.bonus
    }

    /// One tick of the game: who has what now, and what that comes to.
    pub fn step(&mut self, seen: &Seen, field: &Field, events: &mut Vec<Event>) {
        self.fresh = false;
        if self.is_over() {
            return;
        }
        for (lot, holder) in self.lots.iter_mut().zip(seen.holders) {
            lot.idle += 1;
            if holder.is_some() {
                let taken = lot.hung;
                events.extend(lot.side().filter(|_| taken).map(Event::Taken));
                (lot.last, lot.idle, lot.hung) = (*holder, 0, false);
            }
            if lot.gone > 0 {
                lot.gone -= 1;
                if lot.gone == 0 {
                    (lot.hung, lot.last, lot.idle, lot.fuse) = (true, None, 0, 0);
                }
            }
        }
        for n in self.dead.iter_mut().chain(&mut self.slips) {
            *n = n.saturating_sub(1);
        }
        match self.mode {
            Mode::KeepAway => self.keep_away(seen, field),
            Mode::Flag => self.raid(seen, events),
            Mode::Hoops => self.hoops(seen, field, events),
            Mode::Sumo => self.sumo(seen, field, events),
            Mode::Bombs => self.bombs(seen, events),
            Mode::Mine(_) => {
                if let Some(mission) = self.mode.mission() {
                    self.mine(mission, seen, field, events);
                }
            }
        }
        if self.running && !self.is_over() {
            self.left -= 1;
        }
        let call = match self.left {
            _ if !self.running => None,
            0 => Some(Call::Over),
            BELL => Some(Call::Bell),
            n if n <= COUNT && n % HZ == 0 => Some(Call::Beep),
            _ => None,
        };
        events.extend(call.map(Event::Call));
    }

    fn hang(&mut self, thing: usize) {
        let lot = &mut self.lots[thing];
        (lot.hung, lot.last, lot.idle) = (true, None, 0);
    }

    fn point(&mut self, side: usize, by: usize, points: u32, events: &mut Vec<Event>) {
        self.scores[side] += points;
        events.push(Event::Point { side, by, points });
    }

    /// Whether everyone but `who` is the same to it as itself: nobody scores off their own side.
    fn is_foe(&self, who: usize, other: usize) -> bool {
        self.mode.side(who) != self.mode.side(other)
    }

    /// The side that is ahead, if one is alone in front.
    pub fn leader(&self) -> Option<usize> {
        let best = *self.scores.iter().max()?;
        let mut ahead = (0..self.scores.len()).filter(|i| self.scores[*i] == best);
        ahead.next().filter(|_| ahead.next().is_none())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Nowhere near anything.
    pub const AWAY: Vec2 = Vec2::new(50.0, 50.0);

    /// A game under way, and a tick of it with everything wherever a test says.
    pub struct Table(pub Rules, pub Field);

    impl Table {
        pub fn new(mode: Mode, ships: usize, lots: Vec<Lot>, field: Field) -> Table {
            let mut rules = Rules::new(mode, ships, lots);
            rules.running = true;
            Table(rules, field)
        }

        /// Each thing somewhere, on somebody's beam or nobody's.
        pub fn tick(&mut self, things: &[(Vec2, Option<usize>)]) -> Vec<Event> {
            let ships = vec![AWAY * 2.0; self.0.out.len()];
            self.tick_all(&ships, things, 0.0)
        }

        /// The same with the ships somewhere, and everything loose knocked so hard.
        pub fn tick_all(
            &mut self,
            ships: &[Vec2],
            things: &[(Vec2, Option<usize>)],
            knock: f32,
        ) -> Vec<Event> {
            let still = |at: &Vec2| Moving {
                at: *at,
                v: Vec2::ZERO,
            };
            let ships: Vec<Moving> = ships.iter().map(still).collect();
            let at: Vec<Moving> = things.iter().map(|t| still(&t.0)).collect();
            let holders: Vec<_> = things.iter().map(|t| t.1).collect();
            let seen = Seen {
                ships: &ships,
                things: &at,
                holders: &holders,
                knocks: &vec![knock; things.len()],
            };
            let mut events = Vec::new();
            self.0.step(&seen, &self.1, &mut events);
            events
        }
    }
}
