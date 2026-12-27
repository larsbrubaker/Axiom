//! A ship nobody is flying. It goes for the ball, or for whoever has it, takes it, and carries
//! it to the bonus zone, where it stays, winding up when someone comes near so the ball is hard
//! to catch. It flies with the same `Command` a player's hands make, and always does the same in
//! the same game.

use glam::Vec2;

use crate::arena::{inside, Arena};
use crate::flight::HZ;
use crate::grapple::REACH;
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

pub struct Bots {
    nav: Nav,
    zone: Vec<Vec2>,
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
    /// Whose beam the ball was on when it last looked.
    whose: Option<usize>,
}

impl Bots {
    pub fn new(arena: &Arena) -> Bots {
        Bots {
            nav: Nav::new(arena),
            zone: arena.zone.clone(),
            home: arena.zone.iter().sum::<Vec2>() / arena.zone.len().max(1) as f32,
            minds: Vec::new(),
        }
    }

    /// What ship `who` does this tick.
    pub fn fly(&mut self, sim: &Sim, who: usize) -> Command {
        let (me, ball) = (sim.ship(who), sim.thing(0));
        let mine = sim.holder(0) == Some(who);
        let to = if mine { self.home } else { ball.at };
        if self.minds.len() <= who {
            self.minds.resize_with(who + 1, || None);
        }
        let tick = sim.tick();
        // Everyone thinks on their own tick.
        let stale = (tick + who as u32 * 5).is_multiple_of(THINK);
        let mind = match self.minds[who].take() {
            Some(mind) if !stale => mind,
            old => Mind {
                to,
                way: self.nav.way(to),
                button: old.as_ref().is_some_and(|m| m.button),
                whose: old.as_ref().and_then(|m| m.whose),
                ready: old.map_or(tick + HZ / 2, |m| m.ready),
            },
        };
        let mind = self.minds[who].insert(mind);
        let whose = sim.holder(0);
        if std::mem::replace(&mut mind.whose, whose) != whose && whose.is_some() && !mine {
            mind.ready = tick + MANNERS + who as u32 * 9;
        }
        let mut next = self.nav.next(&mind.way, me.at, mind.to);
        let off = me.at - ball.at;
        if !mine && off.length() < HANG * 1.6 {
            // Near enough: it goes round the ball at arm's length, rather than at it. Someone
            // else's it gives more room until it may grab again.
            let room = if tick < mind.ready { 1.7 } else { 1.0 };
            next = ball.at + off.normalize_or(Vec2::Y) * HANG * room;
        }
        let left = next - me.at;
        // A thing on the beam swings; it is easier to be slow with it.
        let want = left.normalize_or_zero() * CRUISE.min(left.length() * 2.5);
        let push = ((want - me.v) * 0.35).clamp_length_max(PUSH);
        let near = me.at.distance(ball.at) < REACH * 0.95;
        if !mine {
            // A press takes hold; it must be let up before the next.
            let press = near && !mind.button && tick >= mind.ready;
            if press {
                mind.ready = tick + HZ * 3 / 4 + who as u32 * 9;
            }
            mind.button = press;
            return Command::new(push, press);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_bots_fight_over_the_ball_and_score() {
        let arena = Arena::round_one();
        let mut sim = Sim::new(&arena, 4);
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
}
