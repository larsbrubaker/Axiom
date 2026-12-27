//! A ship nobody is flying. It has a goal, by the game: something to fetch, or somewhere to take
//! what it has. In Keep Away it goes for the ball, or for whoever has it, and carries it to the
//! bonus zone, where it stays, winding up when someone comes near so the ball is hard to catch.
//! Capturing the flag it raids, brings its own core back when that is gone, and flies beside a
//! mate who has the other side's. It flies with the same `Command` a player's hands make, and
//! always does the same in the same game.

use glam::Vec2;

use crate::arena::{inside, Arena};
use crate::flight::HZ;
use crate::grapple::REACH;
use crate::mode::Mode;
use crate::nav::{Nav, Way};
use crate::sim::{Command, Sim};

/// The most it leans on the stick, so a person can beat it.
const PUSH: f32 = 0.85;
/// How fast it means to go, metres a second.
const CRUISE: f32 = 8.0;
/// How far from the ball it hangs, to take hold of: ramming it only makes a heap.
const HANG: f32 = REACH * 0.8;
/// How long it lets whoever has just taken the ball get away with it, or nobody ever would.
const MANNERS: u32 = HZ * 3;
/// It looks again at where it is going this often.
const THINK: u32 = 12;

/// How far over a base's middle it carries a core: that hangs below it.
const OVER: f32 = 1.3;

/// What a ship is trying to do.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    /// Get this thing on its beam.
    Fetch(usize),
    /// Go here: with what it has, or to keep somebody company.
    Go(Vec2),
}

pub struct Bots {
    nav: Nav,
    zone: Vec<Vec2>,
    via: Option<Vec2>,
    /// The middle of the zone.
    home: Vec2,
    minds: Vec<Option<Mind>>,
}

struct Mind {
    to: Vec2,
    way: Way,
    button: bool,
    /// The tick it may next press the button.
    ready: u32,
    /// What it was after when it last looked, and whose beam that was on.
    after: Option<usize>,
    whose: Option<usize>,
}

impl Bots {
    pub fn new(arena: &Arena) -> Bots {
        Bots {
            nav: Nav::new(arena),
            zone: arena.zone.clone(),
            via: arena.via,
            home: arena.zone.iter().sum::<Vec2>() / arena.zone.len().max(1) as f32,
            minds: Vec::new(),
        }
    }

    fn goal(&self, sim: &Sim, who: usize) -> Goal {
        let held = sim.ships()[who].hold.map(|h| h.thing);
        match sim.rules().mode {
            Mode::KeepAway if held.is_some() => Goal::Go(self.home),
            Mode::KeepAway => Goal::Fetch(0),
            Mode::Flag => raid(sim, who, held.is_some()),
        }
    }

    /// What ship `who` does this tick.
    pub fn fly(&mut self, sim: &Sim, who: usize) -> Command {
        let me = sim.ship(who);
        let goal = self.goal(sim, who);
        let (after, to) = match goal {
            Goal::Fetch(thing) => (Some(thing), sim.thing(thing).at),
            Goal::Go(to) => (None, to),
        };
        // A side's second ship goes the other way round, while that is between it and the target.
        let second = sim.rules().mode.is_teams() && who > 1;
        let round = (self.via).filter(|v| second && (me.at.x - v.x) * (to.x - v.x) < -9.0);
        let to = round.unwrap_or(to);
        if self.minds.len() <= who {
            self.minds.resize_with(who + 1, || None);
        }
        let tick = sim.tick();
        // Everyone thinks on their own tick.
        let stale = (tick + who as u32 * 5).is_multiple_of(THINK);
        let mind = match self.minds[who].take() {
            Some(mind) if !stale && mind.after == after => mind,
            old => Mind {
                to,
                way: self.nav.way(to),
                button: old.as_ref().is_some_and(|m| m.button),
                after,
                whose: old.as_ref().and_then(|m| m.whose),
                ready: old.map_or(tick + HZ / 2, |m| m.ready),
            },
        };
        let mind = self.minds[who].insert(mind);
        let whose = after.and_then(|thing| sim.holder(thing));
        if std::mem::replace(&mut mind.whose, whose) != whose && whose.is_some() {
            mind.ready = tick + MANNERS + who as u32 * 9;
        }
        let mut next = self.nav.next(&mind.way, me.at, mind.to);
        let near = after.filter(|_| round.is_none()).map(|_| me.at - to);
        if let Some(off) = near.filter(|off| off.length() < HANG * 1.6) {
            // Near enough: it goes round the thing at arm's length, rather than at it. Someone
            // else's it gives more room until it may grab again.
            let room = if tick < mind.ready { 1.7 } else { 1.0 };
            next = to + off.normalize_or(Vec2::Y) * HANG * room;
        }
        let left = next - me.at;
        // A thing on the beam swings; it is easier to be slow with it.
        let want = left.normalize_or_zero() * CRUISE.min(left.length() * 2.5);
        let want = want + dodge(sim, who, want);
        let push = ((want - me.v) * 0.35).clamp_length_max(PUSH);
        if let Some(off) = near {
            // A press takes hold; it must be let up before the next.
            let press = off.length() < REACH * 0.95 && !mind.button && tick >= mind.ready;
            if press {
                mind.ready = tick + HZ * 3 / 4 + who as u32 * 9;
            }
            mind.button = press;
            return Command::new(push, press);
        }
        if sim.rules().mode != Mode::KeepAway {
            mind.button = false;
            return Command::new(push, false);
        }
        let others = (0..sim.ships().len()).filter(|i| *i != who);
        let chased = others.into_iter().any(|i| {
            let away = sim.ship(i).at.distance(me.at);
            away < REACH * 2.2
        });
        // Once winding it goes on until nobody is near; letting go would throw the ball, so it
        // only ever starts in the zone, and there throws it round the zone when left alone.
        mind.button = (mind.button || chased) && inside(&self.zone, me.at);
        Command::new(push, mind.button)
    }
}

/// What to add to the speed a ship wants, to go round another in its way: always to its own
/// right, so that two that meet pass.
fn dodge(sim: &Sim, who: usize, want: Vec2) -> Vec2 {
    const LOOK: f32 = 3.4;
    let (me, way) = (sim.ship(who).at, want.normalize_or_zero());
    let others = (0..sim.ships().len()).filter(|i| *i != who);
    let ahead = others
        .map(|i| sim.ship(i).at - me)
        .filter(|to| to.length() < LOOK && to.normalize_or_zero().dot(way) > 0.6)
        .map(|to| 1.0 - to.length() / LOOK);
    -way.perp() * ahead.fold(0.0, f32::max) * CRUISE
}

/// Capture the flag, for a ship with a core on its beam or not.
fn raid(sim: &Sim, who: usize, laden: bool) -> Goal {
    let rules = sim.rules();
    let side = rules.mode.side(who);
    let (own, theirs) = (&rules.lots[side], 1 - side);
    let base = Goal::Go(own.home + Vec2::Y * OVER);
    if laden {
        return base;
    }
    let is_mate = |i: &usize| *i != who && rules.mode.side(*i) == side;
    let mate = (0..sim.ships().len()).find(is_mate);
    let laden_mate = mate.filter(|m| sim.ships()[*m].hold.is_some());
    if !own.hung {
        // Whoever is nearer goes after it.
        let at = sim.thing(side).at;
        let nearer = mate.is_none_or(|m| {
            let far = |i| sim.ship(i).at.distance(at);
            far(who) < far(m)
        });
        let back = laden_mate.is_some_and(|m| sim.holder(side) == Some(m));
        if !back && (nearer || laden_mate.is_some()) {
            return Goal::Fetch(side);
        }
    }
    match laden_mate {
        Some(m) if sim.holder(theirs) == Some(m) => {
            // Between the mate and the other side.
            let at = sim.ship(m).at;
            let out = (rules.lots[theirs].home - at).normalize_or_zero();
            Goal::Go(at + out * 3.0 + Vec2::Y)
        }
        _ => Goal::Fetch(theirs),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Event;

    #[test]
    fn four_bots_fight_over_the_ball_and_score() {
        let arena = Arena::round_one();
        let mut sim = Sim::new(&arena, Mode::KeepAway, 4);
        let mut bots = Bots::new(&arena);
        let mut owners = Vec::new();
        let mut paid = 0;
        while !sim.rules().is_over() {
            assert!(sim.tick() < 120 * HZ, "a game of bots ends");
            let hands: Vec<Command> = (0..4).map(|i| bots.fly(&sim, i)).collect();
            sim.step(&hands);
            paid += u32::from(sim.rules().bonus);
            owners.extend(sim.holder(0).filter(|o| owners.last() != Some(o)));
        }
        let scores = &sim.rules().scores;
        assert!(owners.len() > 6, "the ball changes hands: {owners:?}");
        println!("{} takes, {paid} ticks of bonus, {scores:?}", owners.len());
        assert!(paid > 3 * HZ, "somebody gets it to the hoops: {paid} ticks");
        assert!(scores.iter().all(|s| *s > 0), "{scores:?}");
    }

    #[test]
    fn two_sides_of_bots_take_cores_home_and_back() {
        let arena = Arena::of(Mode::Flag);
        let mut sim = Sim::new(&arena, Mode::Flag, 4);
        let mut bots = Bots::new(&arena);
        let (mut taken, mut home) = ([0; 2], 0);
        while !sim.rules().is_over() {
            let hands: Vec<Command> = (0..4).map(|i| bots.fly(&sim, i)).collect();
            sim.step(&hands);
            for e in &sim.events {
                match e {
                    Event::Taken(side) => taken[*side] += 1,
                    Event::Home(_) => home += 1,
                    _ => {}
                }
            }
        }
        let scores = &sim.rules().scores;
        println!(
            "{taken:?} taken, {home} home, {scores:?} at {}",
            sim.tick() / HZ
        );
        assert!(taken.iter().all(|n| *n > 1), "both raid: {taken:?}");
        assert!(home > 0 && scores.iter().sum::<u32>() > 1, "{scores:?}");
    }
}
