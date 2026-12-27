//! A ship nobody is flying. It has a goal, by the game: something to fetch, or somewhere to take
//! what it has. In Keep Away it goes for the ball, or for whoever has it, and carries it to the
//! bonus zone, where it stays, winding up when someone comes near so the ball is hard to catch.
//! Capturing the flag it raids, brings its own core back when that is gone, and flies beside a
//! mate who has the other side's. At basketball it takes the ball over the hoop and down through
//! it; in sumo it takes hold of whoever is nearest and winds them up toward the ring; in death match
//! it throws bombs at whoever it can see. It flies with the same `Command` a player's hands make, and
//! always does the same in the same game.

use glam::Vec2;

use crate::arena::{inside, Arena};
use crate::flight::HZ;
use crate::grapple::REACH;
use crate::mission::Job;
use crate::mode::Mode;
use crate::nav::{Nav, Way};
use crate::rules::{blast, ring, What};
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
    /// Wind up what it has, and throw it this way.
    Hurl(Vec2),
}

/// Ticks it winds before it throws.
const WIND: u32 = 75;
/// As far as it throws at anyone, and the least past a blast's reach.
const RANGE: f32 = 9.5;
const CLEAR: f32 = 1.4;
/// A throw falls short by this much of how far it goes.
const DROP: f32 = 0.06;
/// How far inside the ring it stays.
const INSIDE: f32 = 2.6;

pub struct Bots {
    nav: Nav,
    hoop: Option<Vec2>,
    ring: Option<Vec2>,
    zone: Vec<Vec2>,
    via: Option<Vec2>,
    drop: Option<Vec2>,
    sockets: Vec<Vec2>,
    beacons: Vec<Vec2>,
    /// The middles of the gates.
    gates: Vec<Vec2>,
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
    /// Ticks it has wound what it has.
    wound: u32,
    /// Which way it means to throw it.
    hurl: Option<Vec2>,
    /// What it was after when it last looked, and whose beam that was on.
    after: Option<usize>,
    whose: Option<usize>,
}

impl Bots {
    pub fn new(arena: &Arena) -> Bots {
        Bots {
            nav: Nav::new(arena),
            zone: arena.zone.clone(),
            hoop: arena.hoop,
            ring: arena.circle,
            via: arena.via,
            drop: arena.drop,
            sockets: arena.sockets.clone(),
            beacons: arena.beacons.clone(),
            gates: arena.gates.iter().map(|g| g.at).collect(),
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
            Mode::Hoops if held.is_some() => self.dunk(sim.ship(who).at),
            Mode::Hoops => Goal::Fetch(0),
            Mode::Sumo => self.wrestle(sim, who, held),
            Mode::Bombs => self.fight(sim, who, held),
            Mode::Mine(_) => self.work(sim, who, held),
        }
    }

    /// Up beside the hoop, over it, and then down through it, the ball hanging below.
    fn dunk(&self, me: Vec2) -> Goal {
        let hoop = self.hoop.unwrap_or_default();
        if me.y < hoop.y + 1.2 && (me.x - hoop.x).abs() > 0.5 || me.y < hoop.y - 1.0 {
            // Not up through the net.
            let side = if me.x < hoop.x { -3.4 } else { 3.4 };
            return Goal::Go(hoop + Vec2::new(side, 2.4));
        }
        let over = (me.x - hoop.x).abs() < 0.5 && me.y > hoop.y - 1.0;
        Goal::Go(hoop + Vec2::Y * if over { -2.5 } else { 3.3 })
    }

    /// A mission: gates are for the ram and the charges, and come first; a ram is for what lives
    /// there as well; anything else is taken where it is wanted.
    fn work(&self, sim: &Sim, who: usize, held: Option<usize>) -> Goal {
        /// How far off a gate it winds up, and how near that is near enough.
        const BACK: f32 = 4.6;
        const NEAR: f32 = 1.3;
        let (me, rules) = (sim.ship(who).at, sim.rules());
        let near = |at: &Vec2| at.distance(me);
        let nearest = |a: &Vec2, b: &Vec2| near(a).total_cmp(&near(b));
        let gate = rules.gates.iter().position(|left| *left > 0);
        let breaks = |what| matches!(what, What::Ram | What::Charge);
        let hunt = rules.mode.mission().is_some_and(|m| m.job == Job::Hunt);
        let Some(held) = held else {
            let wanted = |i: &usize| {
                let lot = &rules.lots[*i];
                let use_for = match gate {
                    Some(_) => breaks(lot.what),
                    None => hunt || !breaks(lot.what),
                };
                let there = lot.gone == 0 && sim.holder(*i).is_none();
                there && use_for && lot.what != What::Boctopus
            };
            // What is falling before what hangs, and then the nearest.
            let order = |i: &usize| (rules.lots[*i].hung, near(&sim.thing(*i).at));
            let next = (0..sim.things()).filter(wanted);
            let next = next.min_by(|a, b| order(a).partial_cmp(&order(b)).expect("a distance"));
            let dark = self
                .beacons
                .iter()
                .zip(&rules.lit)
                .filter(|(_, lit)| !**lit);
            let beacon = dark.map(|(at, _)| *at).min_by(nearest);
            return match (next, beacon) {
                (Some(i), _) => Goal::Fetch(i),
                (None, at) => Goal::Go(at.unwrap_or(me)),
            };
        };
        let what = rules.lots[held].what;
        if what == What::Boctopus {
            // Not what it came for, or just that: against the nearest wall.
            let wall = -sim.walls().off(me, &rules.gates);
            return Goal::Hurl(wall.normalize_or(Vec2::X));
        }
        if what == What::Cell {
            let dark = self
                .sockets
                .iter()
                .zip(&rules.lit)
                .filter(|(_, lit)| !**lit);
            let socket = dark.map(|(at, _)| *at).min_by(nearest);
            return Goal::Go(socket.unwrap_or(me) + Vec2::Y * OVER);
        }
        if !breaks(what) {
            return Goal::Go(self.drop.unwrap_or_default() + Vec2::Y * OVER);
        }
        let Some(gate) = gate.map(|i| self.gates[i]) else {
            let beasts = (rules.lots.iter().enumerate())
                .filter(|(_, l)| hunt && l.what == What::Boctopus && l.gone == 0);
            let beast = beasts.map(|(i, _)| sim.thing(i).at).min_by(nearest);
            // With nothing left to break it puts it down.
            let Some(at) = beast else {
                return Goal::Hurl(Vec2::X);
            };
            let off = at - me;
            return match off.length() < 6.0 && self.nav.sees(me, at) {
                true => Goal::Hurl((off + Vec2::Y * off.length() * DROP).normalize_or(Vec2::X)),
                false => Goal::Go(at),
            };
        };
        let side = if me.x < gate.x { -1.0 } else { 1.0 };
        let from = gate + Vec2::X * side * BACK;
        match me.distance(from) < NEAR {
            true => Goal::Hurl((gate - me + Vec2::Y * 0.3).normalize_or(Vec2::X)),
            false => Goal::Go(from),
        }
    }

    fn wrestle(&self, sim: &Sim, who: usize, held: Option<usize>) -> Goal {
        let middle = self.ring.unwrap_or_default();
        if let Some(thing) = held {
            let out = sim.thing(thing).at - middle;
            return Goal::Hurl(out.normalize_or(Vec2::X));
        }
        match nearest_foe(sim, who) {
            Some(foe) => Goal::Fetch(sim.things() + foe),
            None => Goal::Go(middle),
        }
    }

    fn fight(&self, sim: &Sim, who: usize, held: Option<usize>) -> Goal {
        let (me, rules) = (sim.ship(who).at, sim.rules());
        let foe = nearest_foe(sim, who).map(|f| sim.ship(f).at);
        let Some(thing) = held else {
            let lots = rules.lots.iter().enumerate();
            // Only ones still hanging: one that is loose is about to go off.
            let there = lots.filter(|(i, l)| l.hung && l.gone == 0 && sim.holder(*i).is_none());
            let near = |at: Vec2| at.distance(me);
            let next = there.min_by(|a, b| near(a.1.home).total_cmp(&near(b.1.home)));
            return next.map_or(Goal::Go(self.home), |(i, _)| Goal::Fetch(i));
        };
        let Some(foe) = foe else {
            return Goal::Go(me);
        };
        let (off, reach) = (foe - me, blast(rules.lots[thing].what).reach);
        let far = off.length();
        if far < reach + CLEAR {
            // Not in its own blast.
            return Goal::Go(me - off.normalize_or(Vec2::X) * 3.0);
        }
        match far < RANGE && self.nav.sees(me, foe) {
            true => Goal::Hurl((off + Vec2::Y * far * DROP).normalize_or(Vec2::X)),
            false => Goal::Go(foe),
        }
    }

    /// What ship `who` does this tick.
    pub fn fly(&mut self, sim: &Sim, who: usize) -> Command {
        if !sim.rules().is_in(who) {
            return Command::default();
        }
        let me = sim.ship(who);
        let goal = self.goal(sim, who);
        let (after, to) = match goal {
            Goal::Fetch(thing) => (Some(thing), sim.thing(thing).at),
            Goal::Go(to) => (None, to),
            Goal::Hurl(_) => (None, me.at),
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
                wound: old.as_ref().map_or(0, |m| m.wound),
                hurl: old.as_ref().and_then(|m| m.hurl),
                whose: old.as_ref().and_then(|m| m.whose),
                ready: old.map_or(tick + HZ / 2, |m| m.ready),
            },
        };
        let mind = self.minds[who].insert(mind);
        // Letting up in the middle would throw it anywhere: what it began it goes on with.
        let holds = sim.ships()[who].hold.is_some();
        let goal = match mind.hurl.filter(|_| holds && mind.wound > 6) {
            Some(way) if !matches!(goal, Goal::Hurl(_)) => Goal::Hurl(way),
            _ => goal,
        };
        if let Goal::Hurl(way) = goal {
            mind.hurl = Some(way);
            // The first press took hold: it is up again before this one.
            mind.wound += 1;
            mind.button = mind.wound > 6 && mind.wound < WIND;
            // What it has just thrown it lets fly.
            mind.ready = mind.ready.max(tick + HZ * 3 / 4);
            return Command::new(way, mind.button);
        }
        mind.wound = 0;
        let whose = after.and_then(|thing| sim.holder(thing));
        if std::mem::replace(&mut mind.whose, whose) != whose && whose.is_some() {
            mind.ready = tick + MANNERS + who as u32 * 9;
        }
        if sim.holder(sim.things() + who).is_some() {
            // On somebody's beam it is dazed, or two would pass each other back and forth for ever.
            mind.ready = mind.ready.max(tick + HZ / 3);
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
        let mut want = want + dodge(sim, who, want) + shun(sim, me.at);
        if let Some(middle) = self.ring {
            let off = me.at - middle;
            let past = off.length() - (ring(sim.rules().round) - INSIDE);
            want -= off.normalize_or_zero() * past.max(0.0) * 6.0;
        }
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

/// The nearest ship on another side that is there.
fn nearest_foe(sim: &Sim, who: usize) -> Option<usize> {
    let (rules, me) = (sim.rules(), sim.ship(who).at);
    let side = |i| rules.mode.side(i);
    let foes = (0..sim.ships().len()).filter(|i| side(*i) != side(who) && rules.is_in(*i));
    let far = |i: usize| sim.ship(i).at.distance(me);
    foes.min_by(|a, b| far(*a).total_cmp(&far(*b)))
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

/// Away from whatever is awake and near enough to lash out.
fn shun(sim: &Sim, me: Vec2) -> Vec2 {
    const ROOM: f32 = 4.4;
    let up = sim
        .beasts()
        .iter()
        .filter(|b| b.awake && b.limp == 0 && !b.is_resting());
    let there = up.filter(|b| sim.rules().lots[b.thing].gone == 0);
    let off = there.map(|b| me - sim.thing(b.thing).at);
    off.map(|off| off.normalize_or(Vec2::Y) * (ROOM - off.length()).max(0.0) * 1.8)
        .sum()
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
            paid += u32::from(sim.rules().is_paying());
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

    /// A whole game of four bots: its end, and how often each thing happened.
    fn game(mode: Mode) -> (Sim, Vec<Event>) {
        let arena = Arena::of(mode);
        let mut sim = Sim::new(&arena, mode, 4);
        let mut bots = Bots::new(&arena);
        let mut events = Vec::new();
        while !sim.rules().is_over() {
            assert!(sim.tick() < 200 * HZ, "a game of bots ends");
            let hands: Vec<Command> = (0..4).map(|i| bots.fly(&sim, i)).collect();
            sim.step(&hands);
            events.extend(sim.events.iter().copied());
        }
        println!("{mode:?}: {:?} at {}", sim.rules().scores, sim.tick() / HZ);
        (sim, events)
    }

    /// One bot by itself does every mission, in time.
    #[test]
    fn a_bot_can_do_every_mission() {
        let fly = |mode: Mode| {
            let arena = Arena::of(mode);
            let (mut sim, mut bots) = (Sim::new(&arena, mode, 1), Bots::new(&arena));
            let mut lashed = 0;
            while !sim.rules().is_over() {
                assert!(sim.tick() < 300 * HZ, "a mission ends");
                let hand = bots.fly(&sim, 0);
                sim.step(&[hand]);
                let hits = sim.events.iter();
                lashed += hits.filter(|e| matches!(e, Event::Lashed { .. })).count();
            }
            let (r, at) = (sim.rules(), sim.ship(0).at);
            let (name, took) = (mode.title(), r.took / HZ);
            let (scores, lost) = (&r.scores, r.lost);
            let how =
                format!("{name}: {scores:?} lost {lost}, lashed {lashed}, in {took}, at {at}");
            println!("{how}");
            (!r.won).then_some(how)
        };
        let missions = Mode::all().filter(|m| m.mission().is_some());
        let failed: Vec<_> = std::thread::scope(|s| {
            let all: Vec<_> = missions.map(|m| s.spawn(move || fly(m))).collect();
            let all = all.into_iter();
            all.filter_map(|t| t.join().expect("it flew")).collect()
        });
        assert!(failed.is_empty(), "{failed:?}");
    }

    #[test]
    fn bots_play_basketball() {
        let (sim, _) = game(Mode::Hoops);
        let scores = &sim.rules().scores;
        assert!(scores.iter().sum::<u32>() > 5, "{scores:?}");
        assert!(scores.iter().filter(|s| **s > 0).count() > 1, "{scores:?}");
    }

    #[test]
    fn bots_wrestle_each_other_out() {
        let (sim, events) = game(Mode::Sumo);
        let throws = events.iter().filter(|e| matches!(e, Event::Throw { .. }));
        assert!(throws.count() > 6);
        assert_eq!(sim.rules().scores.iter().max(), Some(&3));
    }

    /// Over many matches, each begun a little differently: any one of them is mostly luck.
    #[test]
    fn bots_blow_each_other_up() {
        let arena = Arena::of(Mode::Bombs);
        let play = |k: usize| {
            let (mut sim, mut bots) = (Sim::new(&arena, Mode::Bombs, 4), Bots::new(&arena));
            let at = sim.ship(k % 4).at;
            let nudge = Vec2::new(0.01 * k as f32, 0.3);
            sim.place(k % 4, at + nudge, Vec2::ZERO);
            let (mut out, mut own) = (0, 0);
            while !sim.rules().is_over() {
                assert!(sim.tick() < 300 * HZ, "a game of bots ends");
                let hands: Vec<Command> = (0..4).map(|i| bots.fly(&sim, i)).collect();
                sim.step(&hands);
                for event in &sim.events {
                    if let Event::Out { who, by } = event {
                        out += 1;
                        own += usize::from(*by == Some(*who));
                    }
                }
            }
            assert!(out > 8, "{out} out in match {k}");
            let most = sim.rules().scores.iter().max();
            (out, own, *most.expect("somebody played"))
        };
        let play = &play;
        let all: Vec<(usize, usize, u32)> = std::thread::scope(|s| {
            let all: Vec<_> = (0..16).map(|k| s.spawn(move || play(k))).collect();
            let all = all.into_iter();
            all.map(|t| t.join().expect("it played")).collect()
        });
        let (out, own) = all.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let most: u32 = all.iter().map(|m| m.2).sum();
        assert!(most > 4 * 16, "the best score {most} in all");
        println!("{out} out, {own} by their own");
        assert!(own * 3 < out, "{own} of {out}");
    }
}
