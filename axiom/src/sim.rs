//! The game itself, a tick at a time: ships, the ball, the rock (box2d-rust), and the rules. The
//! same commands give the same game on every machine, and it can be saved and gone back to: no
//! clock, no `std` trigonometry, nothing random. Everything only seen or heard is made from what
//! this says, in `Event`s and by looking.

mod beasts;

use box2d_rust::body::{
    body_get_angular_velocity, body_get_linear_velocity, body_get_position, body_get_rotation,
    body_set_angular_velocity, body_set_linear_velocity, body_set_transform, create_body,
};
use box2d_rust::collision::Circle;
use box2d_rust::math_functions::ROT_IDENTITY;
use box2d_rust::recording::{world_restore, world_snapshot};
use box2d_rust::shape::{create_chain, create_circle_shape};
use box2d_rust::types::{
    default_body_def, default_chain_def, default_shape_def, default_surface_material,
    default_world_def, BodyType, SurfaceMaterial,
};
use box2d_rust::world::{world_step, World};
use box2d_rust::BodyId;
use glam::Vec2;

use crate::arena::{Arena, Fixture};
use crate::boctopus::Boctopus;
use crate::flight::{self, fly, DT};
use crate::grapple::{
    best, swirl, Aimed, Kind, Moving, Pair, BIG_BOMB, BOCTOPUS, BOMB, CELL, CORE, CRYSTAL, EMBER,
    HEART, KEEP_AWAY_BALL, RAM, SAMPLES, SHIP,
};
use crate::mode::Mode;
use crate::rules::{blast, Call, Field, Rules, Seen, What, GATE};
use crate::walls::Walls;

/// The physics' own steps in a tick.
const SUBSTEPS: i32 = 4;
/// Nothing slides on anything.
const FRICTION: f32 = 10.0;
/// A held button this many ticks old winds; let go of sooner it only throws.
const WIND_AFTER: u32 = 8;
/// A ship this far from where it began has left its pad: more than it sinks settling into it.
const LEFT: f32 = 0.9;
/// Something hung up and nudged no further than this is left to drift back.
const STRAYED: f32 = 0.9;
/// A parked ship moving sideways faster than this has been hit.
const NUDGE: f32 = 0.25;
/// A ship is held no longer than this many ticks.
const HELD: u32 = 150;
/// How quickly something hung up is drawn back to its hook when it is nudged, a second.
const HOOK: f32 = 6.0;
/// How much of its weight an ember nobody has touched falls with.
const FLOATS: f32 = 0.3;
/// A change of speed that is worth hearing.
const KNOCK: f32 = 0.8;

/// What a player's hands do for a tick, in whole numbers so it is the same everywhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Command {
    /// Right and up, 127 a full push.
    pub push: [i8; 2],
    pub button: bool,
}

impl Command {
    pub fn new(push: Vec2, button: bool) -> Command {
        let whole = |n: f32| (n * 127.0).round() as i8;
        let push = push.clamp_length_max(1.0);
        Command {
            push: [whole(push.x), whole(push.y)],
            button,
        }
    }

    pub fn push(self) -> Vec2 {
        (Vec2::new(self.push[0].into(), self.push[1].into()) / 127.0).clamp_length_max(1.0)
    }
}

/// Something happened that should be seen or heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A beam took hold, off someone else's if `from`.
    Grab {
        who: usize,
        from: Option<usize>,
    },
    /// A beam reached for something and found nothing.
    Miss(usize),
    /// Let go of, at this speed.
    Throw {
        who: usize,
        speed: f32,
    },
    /// Something hit something.
    Knock {
        at: Vec2,
        hard: f32,
    },
    /// A side's core was taken from its base.
    Taken(usize),
    /// A side's core is back in its base.
    Home(usize),
    /// A side scored, by a ship's doing.
    Point {
        side: usize,
        by: usize,
        points: u32,
    },
    /// Something went off that a ship had thrown.
    Blast {
        at: Vec2,
        what: What,
        by: usize,
    },
    /// A ship is out, by somebody's doing.
    Out {
        who: usize,
        by: Option<usize>,
    },
    /// Something is broken, or burnt out.
    Broke {
        at: Vec2,
        what: What,
    },
    /// A gate has given way.
    Burst(usize),
    /// A Boctopus has woken; it has hit a ship; it has taken a blow.
    Woke(Vec2),
    Lashed {
        who: usize,
    },
    Dazed(Vec2),
    Call(Call),
}

/// A beam that has hold of something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    /// The thing's number; those past the last are the ships.
    pub thing: usize,
    /// Ticks since it took hold.
    pub age: u32,
    length: f32,
    /// Ticks the button has been down since it took hold and was let up again.
    pressed: Option<u32>,
    /// Which way the button winds.
    way: f32,
    aimed: Option<Aimed>,
    /// Which way they are being wound now, or 0.
    pub winding: f32,
}

impl Hold {
    /// Let go of, and waiting for its moment.
    pub fn is_aimed(&self) -> bool {
        self.aimed.is_some()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ship {
    /// What it was pushed with last.
    pub push: Vec2,
    pub hold: Option<Hold>,
    /// On its pad, not flown yet: it settles straight down and stays there.
    parked: bool,
    wheel: Vec2,
    stick: [Vec2; SAMPLES],
    next: usize,
    button: bool,
}

/// Everything about a game but the physics' world.
#[derive(Clone, Debug, PartialEq)]
struct Now {
    tick: u32,
    ships: Vec<Ship>,
    rules: Rules,
    beasts: Vec<Boctopus>,
}

/// A tick to go back to.
#[derive(Clone)]
pub struct Saved {
    now: Now,
    world: Vec<u8>,
}

pub struct Sim {
    world: World,
    /// The ships' bodies, then the things'.
    bodies: Vec<BodyId>,
    gates: Vec<BodyId>,
    kinds: Vec<Kind>,
    now: Now,
    starts: Vec<Vec2>,
    field: Field,
    walls: Walls,
    /// Whether ships begin on pads; if not they hang where they start until somebody pushes.
    pads: bool,
    pub events: Vec<Event>,
}

fn vec(v: Vec2) -> box2d_rust::Vec2 {
    box2d_rust::Vec2 { x: v.x, y: v.y }
}

fn surface(bounce: f32) -> SurfaceMaterial {
    SurfaceMaterial {
        friction: FRICTION,
        restitution: bounce,
        ..default_surface_material()
    }
}

/// A round thing that moves.
fn round(world: &mut World, at: Vec2, (r, mass, bounce): (f32, f32, f32)) -> BodyId {
    let mut def = default_body_def();
    def.type_ = BodyType::Dynamic;
    def.position = vec(at);
    def.is_bullet = true;
    def.enable_sleep = false;
    let body = create_body(world, &def);
    let mut shape = default_shape_def();
    shape.material = surface(bounce);
    shape.density = mass / (std::f32::consts::PI * r * r);
    let circle = Circle {
        center: vec(Vec2::ZERO),
        radius: r,
    };
    create_circle_shape(world, body, &shape, &circle);
    body
}

fn kind_of(what: What) -> Kind {
    match what {
        What::Ball => KEEP_AWAY_BALL,
        What::Core(_) => CORE,
        What::Bomb | What::Emp | What::Charge => BOMB,
        What::BigBomb => BIG_BOMB,
        What::Crystal => CRYSTAL,
        What::Ram => RAM,
        What::Ember => EMBER,
        What::Cell => CELL,
        What::Heart => HEART,
        What::Boctopus => BOCTOPUS,
    }
}

/// Something solid that stands still.
fn wall(world: &mut World, body: BodyId, outline: &[Vec2]) {
    let mut chain = default_chain_def();
    chain.points = outline.iter().copied().map(vec).collect();
    chain.materials = vec![surface(0.0)];
    chain.is_loop = true;
    create_chain(world, body, &chain);
}

/// Where a body waits that is not there: far from any arena, and from the others.
fn aside(body: usize) -> Vec2 {
    Vec2::new(400.0 + 20.0 * body as f32, 400.0)
}

impl Sim {
    /// A game in `arena` for `players`, everyone on their pads. No more of them than it has
    /// places to start.
    pub fn new(arena: &Arena, mode: Mode, players: usize) -> Sim {
        let players = players.clamp(1, arena.starts.len());
        let mut def = default_world_def();
        // Gravity is given out with the other pulls: a beam can hold it off.
        def.gravity = vec(Vec2::ZERO);
        def.restitution_threshold = 0.05;
        def.enable_sleep = false;
        let mut world = World::new(&def);
        let ground = create_body(&mut world, &default_body_def());
        for outline in arena.solids() {
            wall(&mut world, ground, outline);
        }
        // Each a body of its own, so that it can be taken away.
        let gate = |g: &Fixture| {
            let body = create_body(&mut world, &default_body_def());
            wall(&mut world, body, &g.outline);
            body
        };
        let gates: Vec<BodyId> = arena.gates.iter().map(gate).collect();
        let starts: Vec<Vec2> = arena.starts[..players].to_vec();
        let mut bodies: Vec<BodyId> = starts
            .iter()
            .map(|at| {
                let ship = (flight::RADIUS, flight::MASS, flight::BOUNCE);
                round(&mut world, *at, ship)
            })
            .collect();
        let lots = arena.lots(mode);
        let kinds: Vec<Kind> = lots.iter().map(|l| kind_of(l.what)).collect();
        for (lot, kind) in lots.iter().zip(&kinds) {
            let thing = (kind.radius, kind.mass, kind.bounce);
            bodies.push(round(&mut world, lot.home, thing));
        }
        let ship = Ship {
            push: Vec2::ZERO,
            hold: None,
            parked: !arena.pads.is_empty(),
            wheel: Vec2::ZERO,
            stick: [Vec2::ZERO; SAMPLES],
            next: 0,
            button: false,
        };
        let alive = |i: &usize| lots[*i].what == What::Boctopus;
        let beasts = (0..lots.len()).filter(alive).map(Boctopus::new).collect();
        let mut rules = Rules::new(mode, players, lots);
        rules.gates = vec![GATE; gates.len()];
        rules.lit = vec![false; arena.sockets.len() + arena.beacons.len()];
        Sim {
            world,
            bodies,
            gates,
            kinds,
            now: Now {
                tick: 0,
                ships: vec![ship; players],
                rules,
                beasts,
            },
            starts,
            field: arena.field(),
            walls: Walls::new(arena),
            pads: !arena.pads.is_empty(),
            events: Vec::new(),
        }
    }

    pub fn tick(&self) -> u32 {
        self.now.tick
    }

    pub fn rules(&self) -> &Rules {
        &self.now.rules
    }

    pub fn ships(&self) -> &[Ship] {
        &self.now.ships
    }

    pub fn beasts(&self) -> &[Boctopus] {
        &self.now.beasts
    }

    pub fn walls(&self) -> &Walls {
        &self.walls
    }

    fn body(&self, i: usize) -> Moving {
        let (at, v) = (
            body_get_position(&self.world, self.bodies[i]),
            body_get_linear_velocity(&self.world, self.bodies[i]),
        );
        Moving {
            at: Vec2::new(at.x, at.y),
            v: Vec2::new(v.x, v.y),
        }
    }

    pub fn ship(&self, who: usize) -> Moving {
        self.body(who)
    }

    /// The body of a thing, or of a ship by its number after the things.
    fn body_of(&self, thing: usize) -> usize {
        match thing.checked_sub(self.kinds.len()) {
            Some(ship) => ship,
            None => self.now.ships.len() + thing,
        }
    }

    pub fn thing(&self, i: usize) -> Moving {
        self.body(self.body_of(i))
    }

    pub fn kind(&self, thing: usize) -> &Kind {
        self.kinds.get(thing).unwrap_or(&SHIP)
    }

    /// The ship that a thing's number stands for, if it does.
    pub fn as_ship(&self, thing: usize) -> Option<usize> {
        thing.checked_sub(self.kinds.len())
    }

    pub fn things(&self) -> usize {
        self.kinds.len()
    }

    /// How a thing is turned: its own x axis.
    pub fn thing_turn(&self, i: usize) -> Vec2 {
        let q = body_get_rotation(&self.world, self.bodies[self.now.ships.len() + i]);
        Vec2::new(q.c, q.s)
    }

    /// Whose beam has a thing.
    pub fn holder(&self, thing: usize) -> Option<usize> {
        let ships = self.now.ships.iter();
        ships
            .enumerate()
            .find(|(_, s)| s.hold.is_some_and(|h| h.thing == thing))
            .map(|(i, _)| i)
    }

    /// Runs one tick. A ship without a command is let drift.
    pub fn step(&mut self, commands: &[Command]) {
        self.events.clear();
        self.now.tick += 1;
        let before: Vec<Moving> = (0..self.bodies.len()).map(|i| self.body(i)).collect();
        let mut change = vec![-Vec2::Y * flight::GRAVITY * DT; before.len()];
        let given = |who: usize| commands.get(who).copied().unwrap_or_default();
        let ships = self.now.ships.len();
        if !self.pads && (0..ships).any(|who| given(who).push() != Vec2::ZERO) {
            self.now.rules.running = true;
        }
        let waits = !self.pads && (!self.now.rules.running || self.now.rules.ready > 0);
        for who in 0..ships {
            let able = !waits && self.now.rules.is_in(who) && self.now.rules.dead[who] == 0;
            let command = if able { given(who) } else { Command::default() };
            self.work_beam(who, command, &before, &mut change);
        }
        for who in 0..ships {
            if !self.now.rules.is_in(who) {
                change[who] = -before[who].v;
            } else if waits {
                change[who] = (self.start(who) - before[who].at) * HOOK - before[who].v;
            } else {
                self.fly(who, &before, &mut change);
            }
        }
        for (i, lot) in self.now.rules.lots.iter().enumerate() {
            if lot.gone > 0 {
                change[ships + i] = -before[ships + i].v;
            } else if lot.hung && self.holder(i).is_none() {
                let thing = before[ships + i];
                change[ships + i] = (lot.home - thing.at) * HOOK - thing.v;
            } else if lot.what == What::Ember && lot.last.is_none() {
                // Until somebody has had it, it falls slowly enough to be got to.
                change[ships + i] *= FLOATS;
            }
        }
        self.rouse(&before, &mut change);
        for (i, body) in self.bodies.iter().enumerate() {
            let turning = body_get_angular_velocity(&self.world, *body) * flight::SPIN_KEPT;
            body_set_angular_velocity(&mut self.world, *body, turning);
            body_set_linear_velocity(&mut self.world, *body, vec(before[i].v + change[i]));
        }
        world_step(&mut self.world, DT, SUBSTEPS);
        let mut knocks = vec![0.0; before.len()];
        for (i, was) in before.iter().enumerate() {
            let now = self.body(i);
            let hard = now.v.distance(was.v + change[i]);
            knocks[i] = hard;
            if hard > KNOCK {
                self.events.push(Event::Knock { at: now.at, hard });
            }
        }
        self.score(&knocks[ships..]);
    }

    fn score(&mut self, knocks: &[f32]) {
        let left = |(i, at): (usize, &Vec2)| self.body(i).at.distance(*at) > LEFT;
        if !self.now.rules.running && self.starts.iter().enumerate().any(left) {
            self.now.rules.running = true;
        }
        let things: Vec<Moving> = (0..self.things()).map(|i| self.thing(i)).collect();
        let holders: Vec<Option<usize>> = (0..self.things()).map(|i| self.holder(i)).collect();
        let ships: Vec<Moving> = (0..self.now.ships.len()).map(|i| self.ship(i)).collect();
        let seen = Seen {
            ships: &ships,
            things: &things,
            holders: &holders,
            knocks,
        };
        let out = self.now.rules.out.clone();
        let from = self.events.len();
        (self.now.rules).step(&seen, &self.field, &mut self.events);
        for i in from..self.events.len() {
            match self.events[i] {
                Event::Blast { at, what, .. } => self.blow(at, what),
                Event::Burst(gate) => {
                    let (id, out) = (self.gates[gate], aside(self.bodies.len() + gate));
                    body_set_transform(&mut self.world, id, vec(out), ROT_IDENTITY);
                }
                _ => {}
            }
        }
        self.feel(&things, &holders, knocks, from);
        self.settle_ships(&out);
        // What the rules sent home goes there at once, off any beam.
        for (i, thing) in things.iter().enumerate() {
            let lot = self.now.rules.lots[i];
            let body = self.now.ships.len() + i;
            if lot.gone > 0 {
                if let Some(who) = holders[i] {
                    self.now.ships[who].hold = None;
                }
                if thing.at != aside(body) {
                    self.place(body, aside(body), Vec2::ZERO);
                }
                continue;
            }
            if !lot.hung || (holders[i].is_none() && thing.at.distance(lot.home) < STRAYED) {
                continue;
            }
            if let Some(who) = holders[i] {
                self.now.ships[who].hold = None;
            }
            self.place(body, lot.home, Vec2::ZERO);
        }
    }

    /// Where a ship begins: each round, one place on.
    fn start(&self, who: usize) -> Vec2 {
        self.starts[(who + self.now.rules.rounds as usize) % self.starts.len()]
    }

    /// Everything near a blast is pushed away from it.
    fn blow(&mut self, at: Vec2, what: What) {
        let blast = blast(what);
        for (i, id) in self.bodies.iter().enumerate() {
            let m = self.body(i);
            let away = m.at - at;
            let near = 1.0 - away.length() / blast.wind.max(f32::EPSILON);
            if near > 0.0 {
                let v = m.v + away.normalize_or(Vec2::Y) * near * blast.push;
                body_set_linear_velocity(&mut self.world, *id, vec(v));
            }
        }
    }

    /// Does to the ships what the rules said: `out` is how it was with them before.
    fn settle_ships(&mut self, out: &[u32]) {
        for (who, was) in out.iter().enumerate() {
            let rules = &self.now.rules;
            let (now, fresh) = (rules.out[who], rules.fresh);
            if now > 0 || rules.dead[who] > 0 || fresh {
                self.let_go(who, now > 0 || fresh);
            }
            if now > 0 && *was == 0 {
                self.place(who, aside(who), Vec2::ZERO);
            } else if (now == 0 && *was > 0) || fresh {
                self.place(who, self.start(who), Vec2::ZERO);
                self.now.ships[who].parked = self.pads;
            }
        }
    }

    /// A ship lets go of what it has, and if it is `gone`, what has it lets go as well.
    fn let_go(&mut self, who: usize, gone: bool) {
        self.now.ships[who].hold = None;
        if let Some(by) = self.holder(self.kinds.len() + who).filter(|_| gone) {
            self.now.ships[by].hold = None;
        }
    }

    /// The button: takes hold, winds, lets go.
    fn work_beam(&mut self, who: usize, command: Command, before: &[Moving], change: &mut [Vec2]) {
        let players = self.now.ships.len();
        let push = command.push();
        let ship = &mut self.now.ships[who];
        let was = std::mem::replace(&mut ship.button, command.button);
        ship.push = push;
        ship.stick[ship.next] = push;
        ship.next = (ship.next + 1) % SAMPLES;
        let (down, up) = (command.button && !was, was && !command.button);
        let Some(mut hold) = ship.hold else {
            if down {
                let all = 0..self.kinds.len() + players;
                let things = all.map(|i| {
                    let may = match self.as_ship(i) {
                        Some(other) => self.now.rules.may_take_ship(who, other),
                        None => self.now.rules.may_take(who, i, self.holder(i)),
                    };
                    if may {
                        before[self.body_of(i)].at
                    } else {
                        // Out of reach.
                        Vec2::INFINITY
                    }
                });
                match best(before[who].at, push, things) {
                    Some(thing) => self.take(who, thing, before),
                    None => self.events.push(Event::Miss(who)),
                }
            }
            return;
        };
        let body = self.body_of(hold.thing);
        let pair = Pair::new(before[who], before[body]);
        let kind = *self.kind(hold.thing);
        let mut thrown = None;
        hold.age += 1;
        if let Some(aimed) = &mut hold.aimed {
            thrown = aimed.moment(&pair, &kind);
        } else if down {
            hold.pressed = Some(0);
            hold.way = match hold.winding {
                0.0 => pair.way_round(push),
                way => way,
            };
        } else if let (Some(_), true) = (hold.pressed, up) {
            if pair.aims(push, &kind) {
                let mut aimed = Aimed::new(&pair, push, hold.winding);
                thrown = aimed.moment(&pair, &kind);
                hold.aimed = Some(aimed);
            } else {
                thrown = Some(pair.toss(&kind));
            }
        } else if let Some(ticks) = &mut hold.pressed {
            *ticks += 1;
        }
        if self.as_ship(hold.thing).is_some() && hold.age > HELD {
            // Nobody is held for good.
            thrown = thrown.or(Some(Vec2::ZERO));
        }
        self.now.ships[who].hold = Some(hold);
        if let Some(kick) = thrown {
            change[body] += kick;
            let speed = (before[body].v + kick).length();
            self.now.ships[who].hold = None;
            if let Some(other) = self.as_ship(hold.thing) {
                self.now.rules.thrown(other, speed);
            }
            self.events.push(Event::Throw { who, speed });
        }
    }

    fn take(&mut self, who: usize, thing: usize, before: &[Moving]) {
        let from = self.holder(thing);
        if let Some(from) = from {
            self.now.ships[from].hold = None;
        }
        if let Some(other) = self.as_ship(thing) {
            // Taking hold of whoever has hold of you turns the tables.
            let back = self.now.ships[other].hold;
            if back.is_some_and(|h| self.as_ship(h.thing) == Some(who)) {
                self.now.ships[other].hold = None;
            }
        }
        let body = self.body_of(thing);
        self.now.ships[who].hold = Some(Hold {
            thing,
            age: 0,
            length: before[who].at.distance(before[body].at),
            pressed: None,
            way: 0.0,
            aimed: None,
            winding: 0.0,
        });
        self.events.push(Event::Grab { who, from });
    }

    /// The engine, the flywheel and the beam.
    fn fly(&mut self, who: usize, before: &[Moving], change: &mut [Vec2]) {
        let held = self.now.ships[who]
            .hold
            .map(|h| (*self.kind(h.thing), self.body_of(h.thing)));
        let powered = self.now.rules.dead[who] == 0;
        let ship = &mut self.now.ships[who];
        // A nudge from someone else sets it free as well.
        ship.parked &= ship.push == Vec2::ZERO && before[who].v.x.abs() < NUDGE;
        if ship.parked {
            change[who].x = -before[who].v.x;
            return;
        }
        let winding = ship.hold.is_some_and(|h| h.winding != 0.0);
        if powered {
            change[who] += fly(&mut ship.wheel, ship.push, before[who].v, winding);
        }
        let (Some(hold), Some((kind, body))) = (&mut ship.hold, held) else {
            return;
        };
        let pair = Pair::new(before[who], before[body]);
        let held = hold.pressed.is_some_and(|t| t >= WIND_AFTER);
        let way = match hold.aimed {
            Some(aimed) => aimed.swirl,
            None if held => hold.way,
            None => swirl(&ship.stick, ship.next),
        };
        let pulled = pair.pull(&mut hold.length, &kind);
        let (a, b, winding) = pair.wind(way, held, &kind);
        hold.winding = winding;
        change[who] += pulled.0 + a;
        change[body] += pulled.1 + b;
    }

    /// Puts a ship, or the thing after the last ship, somewhere: for tests and tools.
    pub fn place(&mut self, body: usize, at: Vec2, v: Vec2) {
        body_set_transform(&mut self.world, self.bodies[body], vec(at), ROT_IDENTITY);
        body_set_linear_velocity(&mut self.world, self.bodies[body], vec(v));
        if let Some(ship) = self.now.ships.get_mut(body) {
            (ship.hold, ship.wheel, ship.parked) = (None, v, false);
        }
    }

    pub fn save(&self) -> Saved {
        Saved {
            now: self.now.clone(),
            world: world_snapshot(&self.world),
        }
    }

    /// Goes back to `saved`. False, with nothing changed, if it is of another game.
    pub fn restore(&mut self, saved: &Saved) -> bool {
        if saved.now.ships.len() != self.now.ships.len()
            || !world_restore(&mut self.world, &saved.world)
        {
            return false;
        }
        self.now = saved.now.clone();
        self.events.clear();
        true
    }

    /// A number that is the same only for the same game at the same tick.
    pub fn hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |n: u32| h = (h ^ u64::from(n)).wrapping_mul(0x0100_0000_01b3);
        eat(self.now.tick);
        eat(self.now.rules.left);
        self.now.rules.scores.iter().for_each(|s| eat(*s));
        (self.now.rules.lots.iter()).for_each(|l| eat(l.idle << 1 | u32::from(l.hung)));
        let rules = &self.now.rules;
        rules
            .out
            .iter()
            .chain(&rules.dead)
            .chain(&rules.slips)
            .chain(&rules.gates)
            .chain([&rules.lost, &rules.took])
            .chain(rules.lots.iter().map(|l| &l.fuse))
            .for_each(|n| eat(*n));
        eat(rules.rounds);
        eat(rules.round);
        eat(rules.ready);
        for i in 0..self.bodies.len() {
            let m = self.body(i);
            for n in [m.at.x, m.at.y, m.v.x, m.v.y] {
                eat(n.to_bits());
            }
        }
        rules.lit.iter().for_each(|on| eat(u32::from(*on)));
        for b in &self.now.beasts {
            eat(b.limp << 8 | b.rearing << 1 | u32::from(b.awake));
            eat(b.hurt);
            eat(b.facing.x.to_bits());
        }
        for s in &self.now.ships {
            eat(s.wheel.x.to_bits());
            eat(s.hold.map_or(0, |h| h.length.to_bits()));
        }
        h
    }
}
