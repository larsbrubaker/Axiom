//! A frame of the game as gfg-toy draws it: the dark cavern and its machines, and everything that
//! moves, lit by a cold, low sun, with beams, flames and the ball bright in it.

use gfg_scene::srgb;
use gfg_toy::{Ball, Glow, Lamp, Lights, Part, Toy, MOST_LAMPS};
use glam::{Mat4, Quat, Vec2, Vec3};

use crate::cavern::BACK;
use crate::den;
use crate::dock::SEAT;
use crate::grapple::REACH;
use crate::hazards::cold;
use crate::mode::Mode;
use crate::parts::{Parts, ShipParts};
use crate::rules::{blast, ring, What};
use crate::run::Session;
use crate::shown::{Boom, Looks, BOOM};
use crate::works;

pub const CYAN: u32 = 0x4FD8FF;
const HOT: u32 = 0xFFB45A;

pub fn color(mode: Mode, who: usize) -> Vec3 {
    srgb(mode.rgb(who))
}

pub fn shining(part: Part, tint: Vec3, glow: f32) -> Part {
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
    let color = |who| color(session.mode, who);
    let half = camera.eye.distance(camera.target) * (camera.fov_y / 2.0).tan();
    let mut parts = vec![
        Part::still(set.cavern, Mat4::IDENTITY),
        Part::still(set.fixed, Mat4::IDENTITY),
        shining(
            Part::still(set.fixed_lights, Mat4::IDENTITY),
            srgb(CYAN),
            1.2,
        ),
    ];
    for (i, dock) in session.arena.pads.iter().enumerate() {
        let place = Mat4::from_translation(dock.at.extend(0.0));
        parts.push(Part::still(set.dock, place));
        let (tint, bright) = seat(session, i);
        parts.push(shining(
            Part::still(set.dock_lights, place),
            tint,
            0.35 + 0.65 * bright,
        ));
    }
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
    bases(session, set, &mut parts);
    let rules = session.sim.rules();
    hazards(session, set, &mut parts);
    works::draw(session, set, &mut parts);
    den::draw(session, set, &mut parts);
    let balls = (0..session.sim.things()).filter_map(|i| {
        let what = rules.lots[i].what;
        let ball = matches!(what, What::Ball | What::Core(_) | What::Emp);
        if rules.lots[i].gone > 0 || !ball {
            return None;
        }
        let caged = what != What::Ball;
        let at = session.thing_at(i);
        let turn = Quat::from_rotation_z(session.sim.thing_turn(i).to_angle());
        let r = session.sim.kind(i).radius;
        let whose = rules.lots[i].side();
        if caged {
            // Its light is inside its cage.
            let place = Mat4::from_rotation_translation(turn, at.extend(0.0));
            parts.push(Part::new(
                set.cage,
                place * Mat4::from_scale(Vec3::splat(r)),
            ));
        }
        Some(Ball {
            at: at.extend(0.0),
            turn: turn * Quat::from_rotation_x(0.6),
            r: if caged { r * 0.8 } else { r },
            color: match what {
                What::Emp => cold(),
                _ => (whose.or(rules.owner)).map_or(Vec3::splat(0.85), color),
            },
            glow: if rules.is_paying() { 1.0 } else { 0.55 },
            pattern: if caged { 0.0 } else { 1.0 },
            ground: (Vec3::new(at.x, at.y, BACK), Vec3::Z),
        })
    });
    let balls = balls.collect();
    let day = works::daylight(session);
    Toy {
        camera,
        sun_direction: Vec3::new(-0.55, 0.75, 0.95),
        sun: Vec3::new(1.15, 1.12, 1.10) * day,
        sky: Vec3::new(0.50, 0.55, 0.68) * day,
        background: srgb(0x010102),
        floor: BACK - 3.0,
        fade: (BACK - 1.0, BACK - 3.0),
        focus: camera.target,
        reach: (half * aspect.max(1.0) * 1.15).clamp(8.0, 40.0),
        parts,
        balls,
        overlay: None,
    }
}

/// A dock's colour and how bright it is, 0 to 1: its ship's while that sits there, dim when away,
/// and dimmer with none.
fn seat(session: &Session, dock: usize) -> (Vec3, f32) {
    let seat = session.arena.pads[dock].at + Vec2::Y * SEAT;
    let starts = &session.arena.starts[..session.sim.ships().len()];
    let color = |who| color(session.mode, who);
    match starts.iter().position(|at| at.distance(seat) < 1.0) {
        Some(who) if session.ship_at(who).distance(seat) < 1.2 => (color(who), 1.0),
        Some(who) => (color(who), 0.35),
        None => (srgb(CYAN), 0.15),
    }
}

/// The light everything casts on what is round it, and the glare of what is brightest.
pub fn lights(session: &Session) -> Lights {
    let color = |who| color(session.mode, who);
    let mut l = Lights::default();
    let mut lamp = |at: Vec3, reach: f32, color: Vec3| l.lamps.push(Lamp { at, reach, color });
    let mut glares = Vec::new();
    let mut glows = Vec::new();
    let mut glow = |from: Vec3, to: Vec3, size: f32, color: Vec3| {
        glows.push(Glow {
            from,
            to,
            size,
            color,
        })
    };
    let rules = session.sim.rules();
    for b in &session.booms {
        // First of all, so that it is among the lamps there are.
        let left = 1.0 - b.age / BOOM;
        let (reach, tint) = (blast(b.what).reach, boom_tint(b));
        lamp(b.at.extend(0.8), reach * 4.0, tint * 34.0 * left * left);
        let at = b.at.extend(0.4);
        glow(at, at, reach * 2.6, tint * 1.3 * left * left);
    }
    let strong = if rules.is_paying() { 1.6 } else { 1.0 };
    for (i, lot) in rules.lots.iter().enumerate() {
        if lot.gone > 0 || lot.what.is_work() {
            continue;
        }
        let ball = session.thing_at(i).extend(0.3);
        if lot.what.is_bomb() {
            let (tint, bright) = primed(session, i);
            glow(ball, ball, 1.7, tint * 0.34 * bright);
            if lot.is_loose() {
                lamp(ball, 5.0, tint * 6.0 * bright);
            }
            continue;
        }
        let tint = lot.side().or(rules.owner).map_or(srgb(0xBFE6FF), color);
        lamp(ball - Vec3::Z * 0.6, 7.0, tint * 7.0 * strong);
        glow(ball, ball, 1.5, tint * 0.42 * strong);
        if let Some(side) = lot.side() {
            let bright = base_light(session, side);
            let home = lot.home.extend(-0.7);
            lamp(home, 6.0, tint * 3.0 * bright);
            glow(home, home, 3.4, tint * 0.10 * bright);
        }
    }
    let there = (0..session.sim.ships().len()).filter(|i| rules.is_in(*i));
    for who in there {
        let (at, looks, tint) = (session.ship_at(who), &session.looks[who], color(who));
        // Behind it, so that it lights the rock and not its own face.
        let alive = if rules.dead[who] > 0 { 0.12 } else { 1.0 };
        lamp(at.extend(-0.9), 4.6, tint * 3.6 * alive);
        glares.extend(flare(at.extend(0.0), 1.0, looks));
        if let Some(hold) = session.sim.ships()[who].hold {
            let hot = if hold.winding != 0.0 { 1.7 } else { 1.0 };
            let ball = session.thing_at(hold.thing);
            let from = session.beam_from(who, ball).extend(0.3);
            let ball = ball.extend(0.3);
            glow(from, ball, 0.32, tint * 0.6 * hot);
            glow(from, from, 0.32, tint * 0.35 * hot);
        }
    }
    for (i, dock) in session.arena.pads.iter().enumerate() {
        let (tint, bright) = seat(session, i);
        let at = (dock.at + Vec2::Y * SEAT).extend(-0.4);
        lamp(at - Vec3::Z * 0.2, 3.6, tint * 1.3 * bright);
        glow(at, at, 2.0, tint * 0.10 * bright);
        let badge = (dock.at - Vec2::Y * 1.1).extend(0.9);
        glow(badge, badge, 0.6, tint * 0.28 * bright);
    }
    if let Some(ring) = session.arena.ring {
        let tint = rules
            .owner
            .filter(|_| rules.is_paying())
            .map_or(srgb(CYAN), color);
        lamp(ring.extend(-0.5), 6.0, tint * 3.5 * strong);
    }
    if let Some(hoop) = session.arena.hoop {
        let tint = rules.owner.map_or(cold(), color);
        lamp(hoop.extend(0.6), 6.5, tint * 5.0);
        let at = (hoop - Vec2::Y * 0.5).extend(0.2);
        glow(at, at, 2.6, tint * 0.14);
    }
    if let Some((points, tint)) = circle(session) {
        for (i, p) in points.iter().enumerate() {
            let next = points[(i + 1) % points.len()];
            glow(p.extend(0.1), next.extend(0.1), 0.55, tint * 0.34);
            if i % 8 == 0 {
                lamp(p.extend(-0.4), 5.5, tint * 4.0);
            }
        }
    }
    for s in session.sparks.iter() {
        let left = 1.0 - s.age / s.life;
        let tint = s.who.map_or(srgb(HOT), color);
        glow(s.at, s.at - s.v * 0.03, 0.16, tint * left);
    }
    glows.append(&mut glares);
    l.glows = glows;
    works::lights(session, &mut l);
    den::lights(session, &mut l);
    if l.lamps.len() > MOST_LAMPS {
        // Those whose light comes nearest to the middle of the picture. The first are drawn.
        let middle = session.camera().target;
        let far = |lamp: &Lamp| lamp.at.distance(middle) - lamp.reach;
        l.lamps.sort_by(|a, b| far(a).total_cmp(&far(b)));
    }
    l
}

/// A ship standing at `place`, a flame's flicker being `flicker`.
pub fn hull(
    set: &ShipParts,
    place: Mat4,
    looks: &Looks,
    tint: Vec3,
    flicker: f32,
    parts: &mut Vec<Part>,
) {
    let body = place * Mat4::from_rotation_z(looks.lean);
    parts.push(Part::new(set.hull, body));
    parts.push(shining(Part::new(set.plates, body), tint, 0.0));
    parts.push(shining(Part::new(set.lights, body), tint, 1.5));
    // The engine pushes toward its own x.
    let engine = place * Mat4::from_rotation_z(looks.engine.to_angle());
    parts.push(Part::new(set.engine, engine));
    if looks.burn > 0.04 {
        for y in [-0.15, 0.15] {
            let nozzle = Mat4::from_translation(Vec3::new(-0.64, y, 0.0));
            let size = Vec3::new(0.8 * looks.burn * flicker, 1.0, 1.0);
            let place = engine * nozzle * Mat4::from_scale(size);
            parts.push(shining(Part::new(set.flame, place), Vec3::ONE, 1.7));
        }
    }
}

/// The glare of a ship's flame, a ship being `size` times its own size with its middle at `at`.
pub fn flare(at: Vec3, size: f32, looks: &Looks) -> Vec<Glow> {
    if looks.burn <= 0.04 {
        return Vec::new();
    }
    let back = -looks.engine.extend(0.0) * size;
    let from = at + back * 0.66 + Vec3::Z * 0.2 * size;
    let to = at + back * (0.8 + 0.8 * looks.burn) + Vec3::Z * 0.2 * size;
    let one = |to, r: f32, color: Vec3| Glow {
        from,
        to,
        size: r * size,
        color: color * looks.burn,
    };
    vec![
        one(to, 0.40, Vec3::new(0.10, 0.30, 0.95)),
        one(from, 0.26, Vec3::new(1.0, 0.45, 0.12)),
    ]
}

fn ship(session: &Session, set: &Parts, who: usize, parts: &mut Vec<Part>) {
    let rules = session.sim.rules();
    if !rules.is_in(who) {
        return;
    }
    let (at, looks) = (session.ship_at(who).extend(0.0), &session.looks[who]);
    let tint = color(session.mode, who);
    let flicker = 1.0 + 0.16 * (session.sim.tick() as f32 * 1.9 + who as f32).sin();
    let place = Mat4::from_translation(at);
    // Its lights stutter while its engine is dead.
    let dead = rules.dead[who];
    let lit = if dead > 0 && dead % 23 > 3 { 0.08 } else { 1.0 };
    hull(&set.ship, place, looks, tint * lit, flicker, parts);
    let hold = session.sim.ships()[who].hold;
    if let Some(hold) = hold {
        let to = session.thing_at(hold.thing);
        let from = session.beam_from(who, to);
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

/// How bright a side's base is: with its core home, and more, beating, while somebody of that
/// side brings it the other's.
fn base_light(session: &Session, side: usize) -> f32 {
    let (rules, mode) = (session.sim.rules(), session.mode);
    let coming = (0..rules.lots.len()).any(|i| {
        let by = session.sim.holder(i).map(|h| mode.side(h));
        rules.lots[i].side() != Some(side) && by == Some(side)
    });
    let home = rules.lots.iter().any(|l| l.side() == Some(side) && l.hung);
    let beat = (session.sim.tick() as f32 * 0.12).sin();
    match (home, coming) {
        (true, true) => 1.6 + 0.5 * beat,
        (true, false) => 1.0,
        (false, true) => 0.6 + 0.4 * beat,
        (false, false) => 0.2,
    }
}

/// Where each side's core hangs.
fn bases(session: &Session, set: &Parts, parts: &mut Vec<Part>) {
    for lot in &session.sim.rules().lots {
        let Some(side) = lot.side() else {
            continue;
        };
        let place = Mat4::from_translation(lot.home.extend(0.0));
        let bright = base_light(session, side);
        parts.push(Part::new(set.base, place));
        parts.push(shining(
            Part::new(set.base_lights, place),
            color(session.mode, side),
            0.2 + bright,
        ));
    }
}

/// Whose colour a bomb shines, and how bright: nobody's, slowly, until somebody primes it, and
/// quicker and quicker as its fuse runs out.
fn primed(session: &Session, i: usize) -> (Vec3, f32) {
    let lot = &session.sim.rules().lots[i];
    let tint = match (lot.what, lot.last) {
        (What::Emp, _) => cold(),
        (_, Some(who)) => color(session.mode, who),
        (What::BigBomb, None) => srgb(0xFF6A3A),
        (_, None) => srgb(0xFFE0B0),
    };
    let held = session.sim.holder(i).is_some();
    let quick = if lot.is_loose() && !held { 0.9 } else { 0.07 };
    let beat = (session.sim.tick() as f32 * quick + i as f32).sin();
    (tint, 1.0 + 0.4 * beat)
}

fn boom_tint(b: &Boom) -> Vec3 {
    match b.what {
        What::Emp => cold(),
        _ => srgb(HOT),
    }
}

/// The ring nobody may touch, as points round it, and its colour now; none in other games.
fn circle(session: &Session) -> Option<(Vec<Vec2>, Vec3)> {
    const BITS: usize = 48;
    let middle = session.arena.circle?;
    let rules = session.sim.rules();
    let closing = (rules.round as f32 / 60.0 * 5.0).sin() * 0.15;
    let r = ring(rules.round);
    let point = |i: usize| {
        let a = i as f32 / BITS as f32 * std::f32::consts::TAU;
        middle + Vec2::from_angle(a) * r
    };
    Some((
        (0..BITS).map(point).collect(),
        srgb(0xFF5A2E) * (1.0 + closing),
    ))
}

/// The hoop, the ring, bombs, and what is left of ones that went off.
fn hazards(session: &Session, set: &Parts, parts: &mut Vec<Part>) {
    let rules = session.sim.rules();
    if let Some(hoop) = session.arena.hoop {
        let place = Mat4::from_translation(hoop.extend(0.0));
        let tint = rules.owner.map_or(cold(), |w| color(session.mode, w));
        parts.push(Part::still(set.net, place));
        parts.push(shining(Part::still(set.net_lights, place), tint, 1.3));
    }
    if let Some((points, tint)) = circle(session) {
        for (i, p) in points.iter().enumerate() {
            let next = points[(i + 1) % points.len()];
            let bar = between(set, p.extend(0.0), next.extend(0.0), 0.05);
            parts.push(shining(bar, tint, 2.2));
        }
    }
    for (i, lot) in rules.lots.iter().enumerate() {
        if !lot.what.is_bomb() {
            continue;
        }
        let r = session.sim.kind(i).radius;
        let size = Mat4::from_scale(Vec3::splat(r));
        let home = Mat4::from_translation(lot.home.extend(0.0));
        parts.push(Part::new(set.clamp, home * size));
        if lot.gone > 0 || lot.what == What::Emp {
            continue;
        }
        let turn = Quat::from_rotation_z(session.sim.thing_turn(i).to_angle());
        let place = Mat4::from_rotation_translation(turn, session.thing_at(i).extend(0.0)) * size;
        let (tint, bright) = primed(session, i);
        parts.push(Part::new(set.bomb, place));
        parts.push(shining(
            Part::new(set.bomb_lights, place),
            tint,
            1.4 * bright,
        ));
    }
    for b in &session.booms {
        let t = b.age / BOOM;
        let (reach, tint) = (blast(b.what).reach, boom_tint(b));
        let facing = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        for (late, thick) in [(0.0, 1.0), (0.12, 0.6)] {
            let t = ((t - late) / (1.0 - late)).max(0.0);
            // Out fast, then slower, to as far as it does harm.
            let r = reach * (1.0 - (1.0 - t).powi(3));
            let size = Vec3::new(r, r * thick * (1.0 - t), r);
            let place = Mat4::from_scale_rotation_translation(size, facing, b.at.extend(0.1));
            parts.push(shining(Part::new(set.hoop, place), tint, 3.0 * (1.0 - t)));
        }
        if t < 0.35 {
            let r = reach * 0.42 * (1.0 - t / 0.35);
            let place = Mat4::from_translation(b.at.extend(0.0)) * Mat4::from_scale(Vec3::splat(r));
            parts.push(shining(
                Part::new(set.dot, place),
                Vec3::ONE.lerp(tint, 0.4),
                3.0,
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
    let bonus = session.sim.rules().is_paying();
    let time = session.sim.tick() as f32 / 60.0;
    let tint = match session.sim.rules().owner {
        Some(who) if bonus => color(session.mode, who),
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
