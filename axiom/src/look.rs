//! A frame of the game as gfg-toy draws it: the dark cavern and its machines, and everything that
//! moves, lit by a cold, low sun, with beams, flames and the ball bright in it.

use gfg_scene::srgb;
use gfg_toy::{Ball, Part, Toy};
use glam::{Mat4, Quat, Vec2, Vec3};

use crate::cavern::BACK;
use crate::grapple::REACH;
use crate::parts::Parts;
use crate::run::{Session, COLORS};

const CYAN: u32 = 0x4FD8FF;
const HOT: u32 = 0xFFB45A;

pub fn color(who: usize) -> Vec3 {
    srgb(COLORS[who % COLORS.len()])
}

fn shining(part: Part, tint: Vec3, glow: f32) -> Part {
    Part { tint, glow, ..part }
}

/// A bar of radius `r` from one point to another.
fn between(parts: &Parts, a: Vec3, b: Vec3, r: f32) -> Part {
    let along = b - a;
    let turn = Quat::from_rotation_arc(Vec3::X, along.normalize_or(Vec3::X));
    let place = Mat4::from_scale_rotation_translation(Vec3::new(along.length(), r, r), turn, a);
    Part::new(parts.bar, place)
}

pub fn toy(session: &Session, set: &Parts, aspect: f32) -> Toy {
    let camera = session.camera();
    let half = camera.eye.distance(camera.target) * (camera.fov_y / 2.0).tan();
    let mut parts = vec![
        Part::new(set.cavern, Mat4::IDENTITY),
        Part::new(set.fixed, Mat4::IDENTITY),
        shining(Part::new(set.fixed_lights, Mat4::IDENTITY), srgb(CYAN), 1.2),
    ];
    for who in 0..session.sim.ships().len() {
        ship(session, set, who, &mut parts);
    }
    hoops(session, set, &mut parts);
    for s in &session.sparks {
        let left = 1.0 - s.age / s.life;
        let tint = s.who.map_or(srgb(HOT), color);
        let place = Mat4::from_scale_rotation_translation(
            Vec3::splat(s.size * (0.3 + 0.7 * left)),
            Quat::IDENTITY,
            s.at,
        );
        parts.push(shining(Part::new(set.dot, place), tint, 1.0 + 2.0 * left));
    }
    let at = session.ball_at();
    let owner = session.sim.rules().owner;
    let turn = session.sim.thing_turn(0);
    let bonus = session.sim.rules().bonus;
    let ball = Ball {
        at: at.extend(0.0),
        turn: Quat::from_rotation_z(turn.to_angle()) * Quat::from_rotation_x(0.6),
        r: crate::grapple::KEEP_AWAY_BALL.radius,
        color: owner.map_or(Vec3::splat(0.85), color),
        glow: if bonus { 1.0 } else { 0.55 },
        pattern: 1.0,
        ground: (Vec3::new(at.x, at.y, BACK), Vec3::Z),
    };
    Toy {
        camera,
        sun_direction: Vec3::new(-0.55, 0.75, 0.95),
        sun: Vec3::new(1.15, 1.12, 1.10),
        sky: Vec3::new(0.50, 0.55, 0.68),
        background: srgb(0x10141C),
        floor: BACK - 3.0,
        fade: (BACK - 1.0, BACK - 3.0),
        focus: camera.target,
        reach: (half * aspect.max(1.0) * 1.15).clamp(8.0, 40.0),
        parts,
        balls: vec![ball],
        overlay: None,
    }
}

fn ship(session: &Session, set: &Parts, who: usize, parts: &mut Vec<Part>) {
    let (at, looks) = (session.ship_at(who).extend(0.0), &session.looks[who]);
    let tint = color(who);
    let body = Mat4::from_rotation_translation(Quat::from_rotation_z(looks.lean), at);
    parts.push(Part::new(set.hull, body));
    parts.push(shining(Part::new(set.plates, body), tint, 0.0));
    parts.push(shining(Part::new(set.lights, body), tint, 1.5));
    // The engine pushes toward its own x.
    let turn = Quat::from_rotation_z(looks.engine.to_angle());
    let engine = Mat4::from_rotation_translation(turn, at);
    parts.push(Part::new(set.engine, engine));
    if looks.burn > 0.04 {
        let flicker = 1.0 + 0.16 * (session.sim.tick() as f32 * 1.9 + who as f32).sin();
        for y in [-0.15, 0.15] {
            let nozzle = Mat4::from_translation(Vec3::new(-0.64, y, 0.0));
            let size = Vec3::new(0.8 * looks.burn * flicker, 1.0, 1.0);
            let place = engine * nozzle * Mat4::from_scale(size);
            parts.push(shining(Part::new(set.flame, place), Vec3::ONE, 1.7));
        }
    }
    let hold = session.sim.ships()[who].hold;
    if let Some(hold) = hold {
        let (from, to) = (session.beam_from(who), session.ball_at());
        let hot = if hold.winding != 0.0 { 1.0 } else { 0.0 };
        beam(session, set, from, to, tint, hot, parts);
    } else if looks.missed < 0.22 {
        // It reached for something and found nothing.
        let long = REACH * (1.0 - looks.missed / 0.22);
        let to = session.ship_at(who) + looks.engine * long;
        parts.push(shining(between(set, at, to.extend(0.0), 0.03), tint, 1.5));
    }
}

/// A beam: a bright core with two strands of its owner's colour winding round it.
fn beam(
    session: &Session,
    set: &Parts,
    from: Vec2,
    to: Vec2,
    tint: Vec3,
    hot: f32,
    parts: &mut Vec<Part>,
) {
    const BITS: usize = 14;
    let (a, b) = (from.extend(0.05), to.extend(0.05));
    let core = Vec3::ONE.lerp(tint, 0.25);
    parts.push(shining(between(set, a, b, 0.028 + 0.014 * hot), core, 2.0));
    let side = (to - from).normalize_or(Vec2::X).perp().extend(0.0);
    let time = session.sim.tick() as f32 / 60.0;
    for strand in [0.0, std::f32::consts::PI] {
        let point = |i: usize| {
            let t = i as f32 / BITS as f32;
            let turn = t * 11.0 - time * (14.0 + 16.0 * hot) + strand;
            let wide = (0.10 + 0.05 * hot) * (t * std::f32::consts::PI).sin();
            a.lerp(b, t) + (side * turn.cos() + Vec3::Z * turn.sin()) * wide
        };
        for i in 0..BITS {
            parts.push(shining(
                between(set, point(i), point(i + 1), 0.02),
                tint,
                1.6,
            ));
        }
    }
}

/// The bonus zone: hoops drifting from one projector to the other, brighter while it pays.
fn hoops(session: &Session, set: &Parts, parts: &mut Vec<Part>) {
    const HOOPS: usize = 5;
    let Some(ring) = session.arena.ring else {
        return;
    };
    let ends = session.arena.lamps.iter().map(|l| l.at.y);
    let (low, high) = ends.fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), y| {
        (l.min(y), h.max(y))
    });
    let (low, high) = (low + 0.9, high - 0.9);
    if low >= high {
        return;
    }
    let bonus = session.sim.rules().bonus;
    let time = session.sim.tick() as f32 / 60.0;
    let tint = match session.sim.rules().owner {
        Some(who) if bonus => color(who),
        _ => srgb(CYAN),
    };
    for i in 0..HOOPS {
        let t = (i as f32 / HOOPS as f32 + time * if bonus { 0.32 } else { 0.10 }).fract();
        // They swell out of one lens and shrink into the other.
        let r = 0.35 + 1.0 * (t * std::f32::consts::PI).sin();
        let place = Mat4::from_scale_rotation_translation(
            Vec3::splat(r),
            Quat::from_rotation_x(0.32),
            Vec3::new(ring.x, low + (high - low) * t, 0.0),
        );
        let glow = if bonus { 2.2 } else { 1.0 };
        parts.push(shining(Part::new(set.hoop, place), tint, glow));
    }
}
