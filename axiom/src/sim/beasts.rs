//! What lives in the mine, in the simulation: what each Boctopus does in a tick and whom it hits,
//! and what hit it.

use glam::Vec2;

use super::{Event, Sim};
use crate::boctopus::About;
use crate::grapple::Moving;
use crate::rules::{blast, What};

/// A Boctopus' lash: how fast it sends a ship off, and ticks its engine is dead.
const LASHED: f32 = 4.0;
const STUNNED: u32 = 48;
/// A blow it feels: from something loose, and against a wall within this many ticks of a throw.
const BLOW: f32 = 2.6;
const SLAM: f32 = 5.0;
const FLUNG: u32 = 60;

impl Sim {
    /// What lives here does what it does.
    pub(super) fn rouse(&mut self, before: &[Moving], change: &mut [Vec2]) {
        if !self.now.rules.running || self.now.rules.is_over() {
            return;
        }
        let ships = self.now.ships.len();
        let there = (0..ships).filter(|i| self.now.rules.is_in(*i));
        let there: Vec<_> = there.map(|i| (i, before[i])).collect();
        for n in 0..self.now.beasts.len() {
            let thing = self.now.beasts[n].thing;
            let lot = self.now.rules.lots[thing];
            if lot.gone > 0 {
                continue;
            }
            let (me, held) = (before[ships + thing], self.holder(thing).is_some());
            let does = self.now.beasts[n].step(&About {
                me,
                home: lot.home,
                held,
                ships: &there,
                walls: &self.walls,
                gates: &self.now.rules.gates,
            });
            if does.woke {
                self.now.rules.lots[thing].hung = false;
                self.events.push(Event::Woke(me.at));
            }
            if let Some(own) = does.change.filter(|_| !held) {
                change[ships + thing] = own;
            }
            if let Some((who, way)) = does.hit {
                change[who] += way * LASHED;
                self.now.rules.dead[who] = STUNNED;
                self.events.push(Event::Lashed { who });
            }
        }
    }

    /// Whatever hit one of them, or what it was thrown at, it feels.
    pub(super) fn feel(
        &mut self,
        things: &[Moving],
        holders: &[Option<usize>],
        knocks: &[f32],
        from: usize,
    ) {
        for n in 0..self.now.beasts.len() {
            let i = self.now.beasts[n].thing;
            let lots = &self.now.rules.lots;
            if lots[i].gone > 0 || holders[i].is_some() {
                continue;
            }
            let (at, radius) = (things[i].at, self.kinds[i].radius);
            let touches = |j: &usize| {
                let near = things[*j].at.distance(at) < radius + self.kinds[*j].radius + 0.35;
                near && lots[*j].is_loose() && lots[*j].what != What::Boctopus
            };
            let thrown = (0..things.len()).filter(|_| knocks[i] > BLOW).find(touches);
            let flung = knocks[i] > SLAM && lots[i].idle < FLUNG;
            let blown = self.events[from..].iter().find_map(|e| match e {
                Event::Blast { at: b, what, by } if b.distance(at) < blast(*what).reach => {
                    Some(*by)
                }
                _ => None,
            });
            let by = (thrown.and_then(|j| lots[j].last))
                .or(lots[i].last.filter(|_| flung))
                .or(blown);
            if let Some(by) = by.filter(|_| self.now.beasts[n].take()) {
                self.now.rules.lots[i].hung = false;
                self.events.push(Event::Dazed(at));
                let blows = self.now.beasts[n].hurt;
                (self.now.rules).hunted(i, blows, by, &mut self.events);
            }
        }
    }
}
