//! The game itself, a tick at a time: ships, the ball, the rock (box2d-rust), and the rules. The
//! same commands give the same game on every machine, and it can be saved and gone back to: no
//! clock, no `std` trigonometry, nothing random. Everything only seen or heard is made from what
//! this says, in `Event`s and by looking.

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

use crate::arena::{Arena, Outline};
use crate::flight::{self, fly, DT};
use crate::grapple::{best, swirl, Aimed, Kind, Moving, Pair, CORE, KEEP_AWAY_BALL, SAMPLES};
use crate::mode::Mode;
use crate::rules::{Call, Rules, Seen};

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
/// How quickly something hung up is drawn back to its hook when it is nudged, a second.
const HOOK: f32 = 6.0;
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
    Call(Call),
}

/// A beam that has hold of something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub thing: usize,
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
    kinds: Vec<Kind>,
    now: Now,
    starts: Vec<Vec2>,
    zone: Outline,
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
            let mut chain = default_chain_def();
            chain.points = outline.iter().copied().map(vec).collect();
            chain.materials = vec![surface(0.0)];
            chain.is_loop = true;
            create_chain(&mut world, ground, &chain);
        }
        let starts: Vec<Vec2> = arena.starts[..players].to_vec();
        let mut bodies: Vec<BodyId> = starts
            .iter()
            .map(|at| {
                let ship = (flight::RADIUS, flight::MASS, flight::BOUNCE);
                round(&mut world, *at, ship)
            })
            .collect();
        let lots = arena.lots(mode);
        let kind = match mode {
            Mode::KeepAway => KEEP_AWAY_BALL,
            Mode::Flag => CORE,
        };
        for lot in &lots {
            let thing = (kind.radius, kind.mass, kind.bounce);
            bodies.push(round(&mut world, lot.home, thing));
        }
        let ship = Ship {
            push: Vec2::ZERO,
            hold: None,
            parked: true,
            wheel: Vec2::ZERO,
            stick: [Vec2::ZERO; SAMPLES],
            next: 0,
            button: false,
        };
        Sim {
            world,
            bodies,
            kinds: vec![kind; lots.len()],
            now: Now {
                tick: 0,
                ships: vec![ship; players],
                rules: Rules::new(mode, players, lots),
            },
            starts,
            zone: arena.zone.clone(),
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

    pub fn thing(&self, i: usize) -> Moving {
        self.body(self.now.ships.len() + i)
    }

    pub fn kind(&self, thing: usize) -> &Kind {
        &self.kinds[thing]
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
        for who in 0..self.now.ships.len() {
            let command = commands.get(who).copied().unwrap_or_default();
            self.work_beam(who, command, &before, &mut change);
        }
        for who in 0..self.now.ships.len() {
            self.fly(who, &before, &mut change);
        }
        let ships = self.now.ships.len();
        for (i, lot) in self.now.rules.lots.iter().enumerate() {
            if lot.hung && self.holder(i).is_none() {
                let thing = before[ships + i];
                change[ships + i] = (lot.home - thing.at) * HOOK - thing.v;
            }
        }
        for (i, body) in self.bodies.iter().enumerate() {
            let turning = body_get_angular_velocity(&self.world, *body) * flight::SPIN_KEPT;
            body_set_angular_velocity(&mut self.world, *body, turning);
            body_set_linear_velocity(&mut self.world, *body, vec(before[i].v + change[i]));
        }
        world_step(&mut self.world, DT, SUBSTEPS);
        for (i, was) in before.iter().enumerate() {
            let now = self.body(i);
            let hard = now.v.distance(was.v + change[i]);
            if hard > KNOCK {
                self.events.push(Event::Knock { at: now.at, hard });
            }
        }
        self.score();
    }

    fn score(&mut self) {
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
        };
        (self.now.rules).step(&seen, &self.zone, &mut self.events);
        // What the rules sent home goes there at once, off any beam.
        for (i, thing) in things.iter().enumerate() {
            let lot = self.now.rules.lots[i];
            if !lot.hung || (holders[i].is_none() && thing.at.distance(lot.home) < STRAYED) {
                continue;
            }
            if let Some(who) = holders[i] {
                self.now.ships[who].hold = None;
            }
            self.place(self.now.ships.len() + i, lot.home, Vec2::ZERO);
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
                let things = before[players..].iter().enumerate().map(|(i, m)| {
                    let may = self.now.rules.may_take(who, i, self.holder(i));
                    if may {
                        m.at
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
        let pair = Pair::new(before[who], before[players + hold.thing]);
        let kind = self.kinds[hold.thing];
        let mut thrown = None;
        if let Some(aimed) = &mut hold.aimed {
            thrown = aimed.moment(&pair, &kind);
        } else if down {
            hold.pressed = Some(0);
            hold.way = match hold.winding {
                0.0 => pair.way_round(push),
                way => way,
            };
        } else if let (Some(_), true) = (hold.pressed, up) {
            if pair.aims(push) {
                let mut aimed = Aimed::new(&pair, push, hold.winding);
                thrown = aimed.moment(&pair, &kind);
                hold.aimed = Some(aimed);
            } else {
                thrown = Some(pair.toss(&kind));
            }
        } else if let Some(ticks) = &mut hold.pressed {
            *ticks += 1;
        }
        self.now.ships[who].hold = Some(hold);
        if let Some(kick) = thrown {
            change[players + hold.thing] += kick;
            let speed = (before[players + hold.thing].v + kick).length();
            self.now.ships[who].hold = None;
            self.events.push(Event::Throw { who, speed });
        }
    }

    fn take(&mut self, who: usize, thing: usize, before: &[Moving]) {
        let from = self.holder(thing);
        if let Some(from) = from {
            self.now.ships[from].hold = None;
        }
        let players = self.now.ships.len();
        self.now.ships[who].hold = Some(Hold {
            thing,
            length: before[who].at.distance(before[players + thing].at),
            pressed: None,
            way: 0.0,
            aimed: None,
            winding: 0.0,
        });
        self.events.push(Event::Grab { who, from });
    }

    /// The engine, the flywheel and the beam.
    fn fly(&mut self, who: usize, before: &[Moving], change: &mut [Vec2]) {
        let players = self.now.ships.len();
        let ship = &mut self.now.ships[who];
        // A nudge from someone else sets it free as well.
        ship.parked &= ship.push == Vec2::ZERO && before[who].v.x.abs() < NUDGE;
        if ship.parked {
            change[who].x = -before[who].v.x;
            return;
        }
        let winding = ship.hold.is_some_and(|h| h.winding != 0.0);
        change[who] += fly(&mut ship.wheel, ship.push, before[who].v, winding);
        let Some(hold) = &mut ship.hold else {
            return;
        };
        let kind = &self.kinds[hold.thing];
        let pair = Pair::new(before[who], before[players + hold.thing]);
        let held = hold.pressed.is_some_and(|t| t >= WIND_AFTER);
        let way = match hold.aimed {
            Some(aimed) => aimed.swirl,
            None if held => hold.way,
            None => swirl(&ship.stick, ship.next),
        };
        let pulled = pair.pull(&mut hold.length, kind);
        let (a, b, winding) = pair.wind(way, held, kind);
        hold.winding = winding;
        change[who] += pulled.0 + a;
        change[players + hold.thing] += pulled.1 + b;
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
        for i in 0..self.bodies.len() {
            let m = self.body(i);
            for n in [m.at.x, m.at.y, m.v.x, m.v.y] {
                eat(n.to_bits());
            }
        }
        for s in &self.now.ships {
            eat(s.wheel.x.to_bits());
            eat(s.hold.map_or(0, |h| h.length.to_bits()));
        }
        h
    }
}
