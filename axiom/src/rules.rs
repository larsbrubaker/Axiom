//! How each game is scored and won. `Rules` has what they all share: the clock, which waits until
//! somebody moves, the scores by side, and where each loose thing belongs. The simulation shows it
//! every tick where everything is; it answers with what happened, and hangs a thing up at home by
//! marking it so.
//!
//! - **Keep Away**, as Hailey's: one ball. Whoever last had it on their beam owns it, and scores
//!   for every tick they do; thrown, it stays theirs two seconds more. While the ball someone owns
//!   is in the bonus zone it earns ten times that again.
//! - **Capture the Flag**, ours: each side has a core, hung in its base. Take the other side's into your
//!   own base while your own core is home, and that is a point. A core out of its base goes back
//!   when its own side brings it there, or when nobody has touched it for ten seconds.

use glam::Vec2;

use crate::arena::{inside, Outline};
use crate::flight::HZ;
use crate::grapple::Moving;
use crate::mode::Mode;
use crate::sim::Event;

/// How long a thrown ball is still its thrower's.
const LINGER: u32 = 2 * HZ;
const BONUS: u32 = 10;
/// When the bell rings, and from when each second is counted out.
const BELL: u32 = 30 * HZ;
const COUNT: u32 = 5 * HZ;

/// A core this near the middle of a base is in it, and so is one on the beam of a ship that near.
pub const BASE: f32 = 2.2;
/// A core nobody touches for this long goes home.
pub const ALONE: u32 = 10 * HZ;
/// Cores to bring home.
const RAIDS: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    /// The last stretch.
    Bell,
    /// One of the last seconds.
    Beep,
    Over,
}

/// What the rules know of a loose thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lot {
    pub home: Vec2,
    /// Whose it is, by side.
    pub side: Option<usize>,
    /// Hanging at home until somebody takes it.
    pub hung: bool,
    /// Who had it last, and ticks since.
    pub last: Option<usize>,
    pub idle: u32,
}

impl Lot {
    pub fn at(home: Vec2, side: Option<usize>) -> Lot {
        Lot {
            home,
            side,
            hung: true,
            last: None,
            idle: 0,
        }
    }
}

/// Where everything is at the end of a tick, and whose beam each thing is on.
pub struct Seen<'a> {
    pub ships: &'a [Moving],
    pub things: &'a [Moving],
    pub holders: &'a [Option<usize>],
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
    /// Keep Away: whose the ball is, ticks they have left once nobody holds it, and whether it is
    /// earning the bonus now.
    pub owner: Option<usize>,
    linger: u32,
    pub bonus: bool,
}

impl Rules {
    pub fn new(mode: Mode, ships: usize, lots: Vec<Lot>) -> Rules {
        Rules {
            mode,
            left: mode.length(),
            running: false,
            scores: vec![0; mode.sides(ships)],
            lots,
            owner: None,
            linger: 0,
            bonus: false,
        }
    }

    pub fn is_over(&self) -> bool {
        self.left == 0
    }

    /// Whether a ship's beam may take a thing, that is on `holder`'s now: not off one of its own
    /// side, nor its own core while that is home.
    pub fn may_take(&self, who: usize, thing: usize, holder: Option<usize>) -> bool {
        let side = |who| self.mode.side(who);
        let lot = &self.lots[thing];
        let own = lot.hung && lot.side == Some(side(who));
        !own && holder.is_none_or(|h| side(h) != side(who))
    }

    /// One tick of the game: who has what now, and what that comes to.
    pub fn step(&mut self, seen: &Seen, zone: &Outline, events: &mut Vec<Event>) {
        if self.is_over() {
            return;
        }
        for (lot, holder) in self.lots.iter_mut().zip(seen.holders) {
            lot.idle += 1;
            if holder.is_some() {
                let taken = lot.hung && lot.side.is_some();
                events.extend(lot.side.filter(|_| taken).map(Event::Taken));
                (lot.last, lot.idle, lot.hung) = (*holder, 0, false);
            }
        }
        match self.mode {
            Mode::KeepAway => self.keep_away(seen, zone),
            Mode::Flag => self.raid(seen, events),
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

    fn keep_away(&mut self, seen: &Seen, zone: &Outline) {
        // The ball hangs until somebody flies.
        self.lots[0].hung &= !self.running;
        if seen.holders[0].is_some() {
            (self.owner, self.linger) = (seen.holders[0], LINGER);
        } else if self.linger > 0 {
            self.linger -= 1;
        } else {
            self.owner = None;
        }
        let in_zone = inside(zone, seen.things[0].at);
        self.bonus = in_zone && self.owner.is_some();
        if let Some(who) = self.owner.filter(|_| self.running) {
            self.scores[who] += 1 + if in_zone { BONUS } else { 0 };
        }
    }

    fn raid(&mut self, seen: &Seen, events: &mut Vec<Event>) {
        for i in 0..self.lots.len() {
            let lot = self.lots[i];
            let (Some(side), false) = (lot.side, lot.hung) else {
                continue;
            };
            let holder = seen.holders[i].map(|h| self.mode.side(h));
            let carrier = seen.holders[i].map(|h| seen.ships[h].at);
            let is_in = |base: Vec2| {
                let near = |at: Vec2| at.distance(base) < BASE;
                near(seen.things[i].at) || carrier.is_some_and(near)
            };
            let home = is_in(lot.home) && holder.is_none_or(|h| h == side);
            if home || lot.idle > ALONE {
                self.hang(i);
                events.push(Event::Home(side));
                continue;
            }
            // In the other side's base, brought there by them.
            let other = 1 - side;
            let theirs = self.lots.iter().find(|l| l.side == Some(other));
            // Only while their own core is home.
            let there = theirs.is_some_and(|l| l.hung && is_in(l.home));
            let by = lot.last.filter(|w| self.mode.side(*w) == other);
            if let (true, Some(by)) = (there, by) {
                self.hang(i);
                self.point(other, by, 1, events);
                if self.scores[other] >= RAIDS {
                    self.left = 0;
                    return;
                }
            }
        }
    }

    fn hang(&mut self, thing: usize) {
        let lot = &mut self.lots[thing];
        (lot.hung, lot.last, lot.idle) = (true, None, 0);
    }

    fn point(&mut self, side: usize, by: usize, points: u32, events: &mut Vec<Event>) {
        self.scores[side] += points;
        events.push(Event::Point { side, by, points });
    }

    /// The side that is ahead, if one is alone in front.
    pub fn leader(&self) -> Option<usize> {
        let best = *self.scores.iter().max()?;
        let mut ahead = (0..self.scores.len()).filter(|i| self.scores[*i] == best);
        ahead.next().filter(|_| ahead.next().is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AWAY: Vec2 = Vec2::new(50.0, 50.0);

    /// A game, and a tick of it with each thing somewhere on somebody's beam.
    struct Table(Rules, Outline);

    impl Table {
        fn tick(&mut self, things: &[(Vec2, Option<usize>)]) -> Vec<Event> {
            let mut events = Vec::new();
            let at: Vec<Moving> = (things.iter())
                .map(|t| Moving {
                    at: t.0,
                    v: Vec2::ZERO,
                })
                .collect();
            let holders: Vec<_> = things.iter().map(|t| t.1).collect();
            let far = Moving {
                at: Vec2::splat(99.0),
                v: Vec2::ZERO,
            };
            let seen = Seen {
                ships: &[far; 4],
                things: &at,
                holders: &holders,
            };
            self.0.step(&seen, &self.1, &mut events);
            events
        }
    }

    /// The zone is a square round the origin.
    fn keep_away() -> Table {
        let zone = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(Vec2::from);
        let mut rules = Rules::new(Mode::KeepAway, 2, vec![Lot::at(AWAY, None)]);
        rules.running = true;
        Table(rules, zone.to_vec())
    }

    const BASES: [Vec2; 2] = [Vec2::new(-10.0, 0.0), Vec2::new(10.0, 0.0)];

    fn raid() -> Table {
        let lots = vec![Lot::at(BASES[0], Some(0)), Lot::at(BASES[1], Some(1))];
        let mut rules = Rules::new(Mode::Flag, 4, lots);
        rules.running = true;
        Table(rules, Vec::new())
    }

    #[test]
    fn a_thrown_ball_is_still_yours_for_two_seconds() {
        let mut t = keep_away();
        t.tick(&[(AWAY, Some(1))]);
        for _ in 0..LINGER {
            t.tick(&[(AWAY, None)]);
            assert_eq!(t.0.owner, Some(1));
        }
        t.tick(&[(AWAY, None)]);
        assert_eq!((t.0.owner, t.0.scores[1]), (None, 1 + LINGER));
    }

    #[test]
    fn the_zone_pays_ten_more_and_only_an_owned_ball_earns() {
        let mut t = keep_away();
        t.tick(&[(Vec2::ZERO, None)]);
        assert_eq!(t.0.scores, [0, 0]);
        t.tick(&[(Vec2::ZERO, Some(0))]);
        assert_eq!(t.0.scores, [11, 0]);
        assert_eq!(t.0.leader(), Some(0));
    }

    #[test]
    fn the_clock_waits_for_somebody_and_calls_the_last_seconds() {
        let mut t = keep_away();
        t.0.running = false;
        let length = Mode::KeepAway.length();
        assert!((0..600).all(|_| t.tick(&[(AWAY, None)]).is_empty()) && t.0.left == length);
        t.0.running = true;
        let calls: Vec<Event> = (0..length + 9)
            .flat_map(|_| t.tick(&[(AWAY, None)]))
            .collect();
        assert_eq!(calls.first(), Some(&Event::Call(Call::Bell)));
        assert_eq!(calls.last(), Some(&Event::Call(Call::Over)));
        let beeps = calls.iter().filter(|c| **c == Event::Call(Call::Beep));
        assert_eq!((beeps.count(), t.0.leader()), (5, None));
    }

    #[test]
    fn a_core_scores_only_while_your_own_is_home() {
        let mut t = raid();
        // Ship 0 has red's core, but red has blue's.
        t.tick(&[(AWAY, Some(1)), (AWAY, Some(0))]);
        assert!(t.tick(&[(AWAY, Some(1)), (BASES[0], Some(0))]).is_empty());
        // Its mate brings theirs back first.
        let events = t.tick(&[(BASES[0], Some(2)), (AWAY, Some(0))]);
        assert_eq!(events, [Event::Home(0)]);
        let events = t.tick(&[(BASES[0], None), (BASES[0], Some(0))]);
        let point = Event::Point {
            side: 0,
            by: 0,
            points: 1,
        };
        assert_eq!((events, &t.0.scores[..]), (vec![point], &[1, 0][..]));
        assert!(t.0.lots.iter().all(|l| l.hung));
    }

    #[test]
    fn three_raids_win_and_a_core_left_alone_goes_home() {
        let mut t = raid();
        t.tick(&[(BASES[0], None), (AWAY, Some(2))]);
        let mut home = 0;
        while !t.0.lots[1].hung {
            home += 1;
            t.tick(&[(BASES[0], None), (AWAY, None)]);
        }
        assert_eq!(home, ALONE + 1);
        let mut all = Vec::new();
        for _ in 0..RAIDS {
            all.extend(t.tick(&[(BASES[0], None), (BASES[0], Some(2))]));
        }
        assert_eq!(all.last(), Some(&Event::Call(Call::Over)));
        assert!(t.0.is_over() && t.0.leader() == Some(0));
    }

    #[test]
    fn nobody_takes_their_own_core_from_home_or_anything_off_a_mate() {
        let t = raid();
        assert!(!t.0.may_take(0, 0, None) && t.0.may_take(1, 0, None));
        assert!(!t.0.may_take(1, 0, Some(3)) && t.0.may_take(1, 0, Some(2)));
    }
}
