//! What a Boctopus looks like: an iron shell with one eye, and eight arms. The arms are only for
//! show. As the original's, each looks for rock on its own side, takes hold of it, and lets go when
//! the body has left it behind; it eases there along a curve. When it rears up the front two are
//! drawn back, and then they reach.

use gfg_scene::srgb;
use gfg_toy::mesh::At;
use gfg_toy::{Glow, Lamp, Lights, Mesh, MeshId, Part, ToyRenderer};
use glam::{Mat4, Quat, Vec2, Vec3};

use crate::boctopus::{Boctopus, WARNING};
use crate::dock::{brass, bronze, iron, lamp};
use crate::look::shining;
use crate::parts::Parts;
use crate::rules::What;
use crate::run::Session;
use crate::sim::Sim;

const ARMS: usize = 8;
/// How far an arm reaches, metres, and how far it hangs with nothing to hold.
const REACH: f32 = 4.2;
const LOOSE: f32 = 2.1;
/// Where an arm leaves the body.
const SHOULDER: f32 = 0.42;
/// The pieces an arm is drawn in.
const BITS: usize = 9;
/// Seconds an arm is seen to have struck.
const STRUCK: f32 = 0.28;

#[derive(Clone, Copy, Debug)]
struct Arm {
    tip: Vec2,
    /// The rock it has hold of.
    hold: Option<Vec2>,
}

/// One's arms, and seconds since it struck.
#[derive(Clone, Debug)]
struct Pose {
    arms: [Arm; ARMS],
    struck: f32,
}

/// Every one's.
#[derive(Clone, Debug, Default)]
pub struct Den {
    poses: Vec<Pose>,
    time: f32,
}

/// Which way arm `k` leaves the body: four each side of where it faces, front to back.
fn shoulder(facing: Vec2, k: usize) -> Vec2 {
    let turn = [0.70, 1.20, 1.75, 2.40][k / 2];
    let side = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
    Vec2::from_angle(turn * side).rotate(facing)
}

impl Den {
    /// All of them asleep, their arms drawn in.
    pub fn new(sim: &Sim) -> Den {
        let pose = |b: &Boctopus| Pose {
            arms: [Arm {
                tip: sim.thing(b.thing).at,
                hold: None,
            }; ARMS],
            struck: 9.0,
        };
        Den {
            poses: sim.beasts().iter().map(pose).collect(),
            time: 0.0,
        }
    }

    /// The nearest has just hit a ship here.
    pub fn strike(&mut self, sim: &Sim, at: Vec2) {
        let far = |b: &Boctopus| sim.thing(b.thing).at.distance(at);
        let all = sim.beasts().iter().zip(&mut self.poses);
        if let Some((_, pose)) = all.min_by(|a, b| far(a.0).total_cmp(&far(b.0))) {
            pose.struck = 0.0;
        }
    }

    /// Eases on by `dt` seconds.
    pub fn follow(&mut self, sim: &Sim, dt: f32) {
        self.time += dt;
        let gates = &sim.rules().gates;
        for (b, pose) in sim.beasts().iter().zip(&mut self.poses) {
            pose.struck += dt;
            let me = sim.thing(b.thing);
            let held = sim.holder(b.thing).is_some();
            for (k, arm) in pose.arms.iter_mut().enumerate() {
                let out = shoulder(b.facing, k);
                let sway = (self.time * 1.7 + k as f32 * 2.1).sin();
                let limp = b.limp > 0 || held;
                let front = k < 2;
                let to = if !b.awake {
                    // Wrapped round itself, breathing.
                    arm.hold = None;
                    me.at + out * (0.62 + 0.05 * sway) + out.perp() * 0.45
                } else if limp {
                    arm.hold = None;
                    me.at + Vec2::new(out.x * 0.9 + sway * 0.12, -1.5 - 0.3 * out.y)
                } else if front && pose.struck < STRUCK {
                    me.at + b.facing * 3.1 + out * 0.3
                } else if front && b.rearing > 0 {
                    let back = b.rearing as f32 / WARNING as f32;
                    me.at + out * (1.5 + 0.5 * back) - b.facing * 1.6 * back
                } else {
                    // Ahead of itself, the way it is going.
                    let look = (out + me.v * 0.10).normalize_or(out);
                    let from = me.at + out * SHOULDER;
                    let kept = arm.hold.filter(|at| {
                        let off = *at - me.at;
                        off.length() < REACH * 1.12 && off.normalize_or(out).dot(out) > 0.1
                    });
                    arm.hold = kept.or_else(|| sim.walls().hit(from, me.at + look * REACH, gates));
                    arm.hold
                        .unwrap_or(me.at + look * LOOSE + look.perp() * sway * 0.5)
                };
                let quick = if front && pose.struck < STRUCK {
                    40.0
                } else {
                    9.0
                };
                arm.tip = arm.tip.lerp(to, 1.0 - (-quick * dt).exp());
            }
        }
    }
}

pub struct Bodies {
    shell: MeshId,
    lid: MeshId,
    eye: MeshId,
    limb: MeshId,
    joint: MeshId,
    claw: MeshId,
}

impl Bodies {
    pub fn new(renderer: &mut ToyRenderer) -> Bodies {
        let mut joint = Mesh::new();
        let round = (0.0, std::f32::consts::TAU);
        let along = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
        joint.band(
            At::new(Vec3::ZERO, along),
            1.0,
            round,
            Vec2::new(0.10, 0.5),
            lamp(),
        );
        let mut eye = Mesh::new();
        eye.ball(Vec3::ZERO, 1.0, lamp());
        Bodies {
            shell: renderer.add(shell()),
            lid: renderer.add(lid()),
            eye: renderer.add(eye),
            limb: renderer.add(limb()),
            joint: renderer.add(joint),
            claw: renderer.add(claw()),
        }
    }
}

/// Of radius 1, facing the camera: a shell of plates round a deep socket.
fn shell() -> Mesh {
    let mut m = Mesh::new();
    m.ball(Vec3::ZERO, 0.92, iron());
    let toward = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let round = (0.0, std::f32::consts::TAU);
    // Rings stepping in toward the eye, and a crest over the top.
    for (r, z, wide, look) in [
        (0.90, 0.10, 0.20, bronze()),
        (0.76, 0.44, 0.14, brass()),
        (0.56, 0.70, 0.12, bronze()),
    ] {
        let at = At::new(Vec3::Z * z, toward);
        m.band(at, r, round, Vec2::new(0.14, wide), look);
    }
    for i in 0..ARMS {
        let turn = Quat::from_rotation_z((i as f32 + 0.5) / ARMS as f32 * round.1);
        let at = At::new(turn * Vec3::new(0.92, 0.0, 0.05), turn);
        m.rounded_box(at, Vec3::new(0.30, 0.30, 0.52), 0.08, brass());
        let stud = turn * Vec3::new(0.70, 0.0, 0.56);
        m.ball(stud, 0.07, brass());
    }
    m
}

/// Half a lid, hinged at the middle: over the eye toward y.
fn lid() -> Mesh {
    let mut m = Mesh::new();
    // Half a dome, a slat at a time.
    for i in 0..5 {
        let a = (i as f32 + 0.5) / 5.0 * std::f32::consts::FRAC_PI_2;
        let at = At::new(
            Vec3::new(0.0, a.sin() * 0.50, a.cos() * 0.50),
            Quat::from_rotation_x(-a),
        );
        let wide = 0.98 * (1.0 - (a.sin() * 0.92).powi(2)).sqrt();
        m.rounded_box(at, Vec3::new(wide, 0.17, 0.05), 0.02, bronze());
    }
    m
}

/// A piece of arm along x, a unit long and a unit in radius.
fn limb() -> Mesh {
    let mut m = Mesh::new();
    let along = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let profile = [
        (0.86, 0.0),
        (1.0, 0.18),
        (1.0, 0.62),
        (0.80, 0.80),
        (0.80, 1.0),
    ];
    m.turned(At::new(Vec3::ZERO, along), &profile.map(Vec2::from), iron());
    m
}

/// What an arm holds on with, of radius 1, its fingers along x.
fn claw() -> Mesh {
    let mut m = Mesh::new();
    m.ball(Vec3::ZERO, 0.9, brass());
    for i in 0..3 {
        let round = Quat::from_rotation_x(i as f32 / 3.0 * std::f32::consts::TAU);
        let turn = round * Quat::from_rotation_z(0.45);
        let at = At::new(turn * Vec3::X * 1.35, turn);
        m.rounded_box(at, Vec3::new(1.7, 0.5, 0.5), 0.18, bronze());
    }
    m
}

/// Its eye: amber, red as it rears, and nearly out while it is dazed or asleep.
fn mood(session: &Session, b: &Boctopus) -> (Vec3, f32) {
    let time = session.sim.tick() as f32;
    let amber = srgb(0xFFA42E);
    match () {
        _ if b.limp > 0 => (amber, 0.10 + 0.08 * (time * 0.7).sin()),
        _ if !b.awake => (amber, 0.10 + 0.05 * (time * 0.04).sin()),
        _ if b.rearing > 0 => (srgb(0xFF2A12), 1.7),
        _ if b.is_resting() => (amber, 0.5),
        _ => (amber, 1.0),
    }
}

/// Those that are there: each, its pose, and where it is.
fn there(session: &Session) -> impl Iterator<Item = (&Boctopus, &Pose, Vec2)> {
    let all = session.sim.beasts().iter().zip(&session.den.poses);
    all.filter(|(b, _)| session.sim.rules().lots[b.thing].gone == 0)
        .map(|(b, pose)| (b, pose, session.thing_at(b.thing)))
}

pub fn draw(session: &Session, set: &Parts, parts: &mut Vec<Part>) {
    let den = &set.den;
    for (b, pose, at) in there(session) {
        let (tint, bright) = mood(session, b);
        let r = session.sim.kind(b.thing).radius;
        // It turns its face a little to where it looks.
        let turn =
            Quat::from_rotation_y(b.facing.x * 0.55) * Quat::from_rotation_x(-b.facing.y * 0.55);
        let place =
            Mat4::from_scale_rotation_translation(Vec3::splat(r * 1.15), turn, at.extend(0.0));
        parts.push(Part::new(den.shell, place));
        let eye = place * Mat4::from_translation(Vec3::Z * 0.62);
        let ball = eye * Mat4::from_scale(Vec3::new(0.42, 0.42, 0.40));
        parts.push(shining(Part::new(den.eye, ball), tint, 0.2 + 1.5 * bright));
        let shut = if bright < 0.25 { 0.0 } else { 0.75 };
        for way in [1.0, -1.0] {
            let half = if way > 0.0 { 0.0 } else { std::f32::consts::PI };
            let open = Quat::from_rotation_z(half) * Quat::from_rotation_x(-shut);
            parts.push(Part::new(den.lid, eye * Mat4::from_quat(open)));
        }
        for (k, arm) in pose.arms.iter().enumerate() {
            let out = shoulder(b.facing, k);
            let from = at + out * SHOULDER;
            let long = from.distance(arm.tip);
            // Out of the shoulder, and in to the tip from the outside.
            let bow = out.perp() * if k.is_multiple_of(2) { 0.35 } else { -0.35 };
            let (c, d) = (
                from + (out * 0.45 + bow * 0.5) * long,
                arm.tip - (arm.tip - from) * 0.25 + (out * 0.18 + bow * 0.4) * long,
            );
            let deep = if k % 4 < 2 { 0.16 } else { -0.22 };
            let point = |i: usize| {
                let t = i as f32 / BITS as f32;
                let s = 1.0 - t;
                let p = from * s * s * s
                    + c * 3.0 * s * s * t
                    + d * 3.0 * s * t * t
                    + arm.tip * t * t * t;
                p.extend(deep * (t * std::f32::consts::PI).sin())
            };
            for i in 0..BITS {
                let (a, b) = (point(i), point(i + 1));
                let wide = 0.23 - 0.13 * i as f32 / BITS as f32;
                let along = b - a;
                let turn = Quat::from_rotation_arc(Vec3::X, along.normalize_or(Vec3::X));
                let size = Vec3::new(along.length() * 1.06, wide, wide);
                let place = Mat4::from_scale_rotation_translation(size, turn, a);
                parts.push(Part::new(den.limb, place));
                if i % 3 == 1 {
                    let ring = Mat4::from_scale_rotation_translation(
                        Vec3::splat(wide * 1.02),
                        turn,
                        a.lerp(b, 0.4),
                    );
                    let glow = 0.15 + 0.9 * bright;
                    parts.push(shining(Part::new(den.joint, ring), tint, glow));
                }
                if i == BITS - 1 {
                    let claw = Mat4::from_scale_rotation_translation(Vec3::splat(0.13), turn, b);
                    parts.push(Part::new(den.claw, claw));
                }
            }
        }
    }
}

/// What the eyes light, and their glare.
pub fn lights(session: &Session, l: &mut Lights) {
    for (b, _, at) in there(session) {
        let (tint, bright) = mood(session, b);
        l.lamps.push(Lamp {
            at: at.extend(1.1),
            reach: 5.0,
            color: tint * 4.0 * bright,
        });
        let eye = (at + b.facing * 0.2).extend(0.7);
        l.glows.push(Glow {
            from: eye,
            to: eye,
            size: 1.5,
            color: tint * 0.38 * bright,
        });
    }
}

/// Whether the camera should mind this thing, if it is one of them: only when it is near a ship.
pub fn is_news(session: &Session, thing: usize) -> bool {
    const NEAR: f32 = 8.0;
    if session.sim.rules().lots[thing].what != What::Boctopus {
        return true;
    }
    let at = session.sim.thing(thing).at;
    (0..session.sim.ships().len()).any(|i| session.sim.ship(i).at.distance(at) < NEAR)
}
