//! What the missions down the mine are done with, made and drawn: crystals, the ram, embers and the
//! vents they fall from, gates and how battered they are, and the furnace or the cooler that things
//! are brought to, which is a side's base with a light of its own; power cells and the lamps that
//! want them, beacons, charges, and the mine's heart.

use gfg_scene::srgb;
use gfg_toy::mesh::At;
use gfg_toy::{Glow, Lamp, Lights, Material, Mesh, MeshId, Part, ToyRenderer};
use glam::{Mat4, Quat, Vec2, Vec3};

use crate::arena::Fixture;
use crate::dock::{block, brass, bronze, iron, lamp, Look};
use crate::hazards::cold;
use crate::look::shining;
use crate::mission::Job;
use crate::parts::Parts;
use crate::rules::{Lot, What, FUSE, GATE};
use crate::run::Session;

const ROUND: (f32, f32) = (0.0, std::f32::consts::TAU);

pub struct Works {
    crystal: MeshId,
    ram: MeshId,
    ram_lights: MeshId,
    ember: MeshId,
    ember_lights: MeshId,
    /// A metre of gate, and what of it shines.
    gate: MeshId,
    gate_lights: MeshId,
    cell: MeshId,
    cell_lights: MeshId,
    socket: MeshId,
    socket_lights: MeshId,
    beacon: MeshId,
    beacon_lights: MeshId,
    heart: MeshId,
    heart_lights: MeshId,
}

impl Works {
    pub fn new(renderer: &mut ToyRenderer) -> Works {
        let (ram, ram_lights) = ram();
        let (ember, ember_lights) = ember();
        let (gate, gate_lights) = gate();
        let (cell, cell_lights) = cell();
        let (socket, socket_lights) = socket();
        let (beacon, beacon_lights) = beacon();
        let (heart, heart_lights) = heart();
        Works {
            crystal: renderer.add(crystal()),
            ram: renderer.add(ram),
            ram_lights: renderer.add(ram_lights),
            ember: renderer.add(ember),
            ember_lights: renderer.add(ember_lights),
            gate: renderer.add(gate),
            gate_lights: renderer.add(gate_lights),
            cell: renderer.add(cell),
            cell_lights: renderer.add(cell_lights),
            socket: renderer.add(socket),
            socket_lights: renderer.add(socket_lights),
            beacon: renderer.add(beacon),
            beacon_lights: renderer.add(beacon_lights),
            heart: renderer.add(heart),
            heart_lights: renderer.add(heart_lights),
        }
    }
}

/// A six-sided crystal from `foot`, pointing where `turn` puts z.
fn shard(m: &mut Mesh, foot: Vec3, turn: Quat, (r, long): (f32, f32), look: Look) {
    const SIDES: usize = 6;
    // Its rings from the foot up: how wide, and how far along.
    let rings = [(0.55, 0.0), (1.0, 0.22), (0.86, 0.70), (0.0, 1.0)];
    let point = |(wide, up): (f32, f32), k: usize| {
        let a = k as f32 / SIDES as f32 * std::f32::consts::TAU;
        foot + turn * Vec3::new(a.cos() * wide * r, a.sin() * wide * r, up * long)
    };
    for pair in rings.windows(2) {
        for k in 0..SIDES {
            // Flat faces, each with corners of its own.
            let corners = [
                point(pair[0], k),
                point(pair[0], k + 1),
                point(pair[1], k + 1),
                point(pair[1], k),
            ];
            let normal = (corners[1] - corners[0]).cross(corners[3] - corners[0]);
            let first = corners.map(|p| m.vertex(p, normal, p, look))[0];
            m.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        }
    }
}

/// A cluster of radius 1, pale, for a tint.
fn crystal() -> Mesh {
    let mut m = Mesh::new();
    let look = (Material::Lacquer, Vec3::splat(0.9));
    let up = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    for (lean, toward, r, long) in [
        (0.0, 0.0, 0.42, 2.0),
        (0.62, 0.1, 0.30, 1.5),
        (-0.66, 0.2, 0.32, 1.4),
        (1.25, -0.1, 0.22, 1.1),
        (-1.3, 0.1, 0.20, 1.0),
        (0.2, 0.7, 0.26, 1.2),
    ] {
        let turn = Quat::from_rotation_z(lean) * Quat::from_rotation_x(toward) * up;
        shard(&mut m, Vec3::Y * -0.8, turn, (r, long), look);
    }
    m
}

/// Of radius 1: a studded iron ball, and the band of light round it.
fn ram() -> (Mesh, Mesh) {
    let (mut m, mut lights) = (Mesh::new(), Mesh::new());
    m.ball(Vec3::ZERO, 0.90, iron());
    let facing = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    m.band(
        At::new(Vec3::ZERO, facing),
        0.90,
        ROUND,
        Vec2::new(0.18, 0.5),
        bronze(),
    );
    for z in [-0.29, 0.29] {
        let at = At::new(Vec3::Z * z, facing);
        lights.band(at, 0.90, ROUND, Vec2::new(0.12, 0.06), lamp());
    }
    for i in 0..8 {
        let turn = Quat::from_rotation_z(i as f32 / 8.0 * std::f32::consts::TAU);
        let stud = At::new(turn * Vec3::X * 0.98, turn * Quat::from_rotation_y(1.571));
        let profile = [(0.17, -0.06), (0.17, 0.05), (0.06, 0.20), (0.0, 0.20)];
        m.turned(stud, &profile.map(Vec2::from), brass());
    }
    m.ball(Vec3::Z * 0.80, 0.30, brass());
    lights.ball(Vec3::Z * 1.02, 0.13, lamp());
    (m, lights)
}

/// Of radius 1: a burnt lump, and what glows through its cracks.
fn ember() -> (Mesh, Mesh) {
    let (mut m, mut lights) = (Mesh::new(), Mesh::new());
    lights.ball(Vec3::ZERO, 0.80, lamp());
    let crust = (Material::Lacquer, srgb(0x2A1410));
    for (i, (x, y, z)) in [
        (0.55, 0.45, 0.35),
        (-0.55, 0.40, 0.40),
        (0.0, -0.62, 0.45),
        (0.62, -0.35, 0.25),
        (-0.66, -0.30, 0.20),
        (0.05, 0.78, 0.05),
        (0.0, 0.1, 0.80),
        (0.0, 0.0, -0.8),
    ]
    .into_iter()
    .enumerate()
    {
        let turn = Quat::from_rotation_z(i as f32 * 1.3) * Quat::from_rotation_x(i as f32 * 0.7);
        let at = At::new(Vec3::new(x, y, z) * 0.78, turn);
        m.rounded_box(at, Vec3::new(0.62, 0.52, 0.48), 0.16, crust);
    }
    (m, lights)
}

/// A metre of gate about its middle: an iron leaf between brass rails, a lamp in it.
fn gate() -> (Mesh, Mesh) {
    let (mut m, mut lights) = (Mesh::new(), Mesh::new());
    block(&mut m, (-0.19, -0.49), (0.19, 0.49), (-0.5, 2.5), iron());
    for z in [-1.2, 0.68] {
        block(&mut m, (-0.25, -0.5), (0.25, 0.5), (z, 0.22), brass());
    }
    block(&mut m, (-0.25, -0.5), (0.25, -0.36), (-0.26, 2.0), bronze());
    block(
        &mut lights,
        (-0.06, -0.22),
        (0.06, 0.36),
        (0.80, 0.06),
        lamp(),
    );
    for x in [-0.22, 0.22] {
        block(
            &mut lights,
            (x - 0.02, -0.2),
            (x + 0.02, 0.34),
            (-0.26, 0.9),
            lamp(),
        );
    }
    (m, lights)
}

/// Of radius 1: a glass drum of light between two brass caps, a bar down each side.
fn cell() -> (Mesh, Mesh) {
    let (mut m, mut lights) = (Mesh::new(), Mesh::new());
    let up = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let drum = [
        (0.0, -0.62),
        (0.56, -0.62),
        (0.62, 0.0),
        (0.56, 0.62),
        (0.0, 0.62),
    ];
    lights.turned(At::new(Vec3::ZERO, up), &drum.map(Vec2::from), lamp());
    let cap = [
        (0.0, 0.0),
        (0.70, 0.0),
        (0.76, 0.12),
        (0.76, 0.26),
        (0.40, 0.42),
        (0.0, 0.42),
    ];
    for way in [1.0, -1.0] {
        let turn = Quat::from_rotation_x(-way * std::f32::consts::FRAC_PI_2);
        let at = At::new(Vec3::Y * way * 0.56, turn);
        m.turned(at, &cap.map(Vec2::from), brass());
    }
    for i in 0..4 {
        let turn = Quat::from_rotation_y((i as f32 + 0.5) * std::f32::consts::FRAC_PI_2);
        let at = At::new(turn * Vec3::Z * 0.68, turn);
        m.rounded_box(at, Vec3::new(0.14, 1.2, 0.12), 0.03, bronze());
    }
    (m, lights)
}

/// A dead lamp about its middle: a great dish behind, and claws for a cell. What shines is the
/// dish, once it has one.
fn socket() -> (Mesh, Mesh) {
    let (mut m, mut lights) = (Mesh::new(), Mesh::new());
    let facing = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let at = |z: f32| At::new(Vec3::Z * z, facing);
    for (r, z, wide, look) in [
        (1.42, -0.95, 0.40, bronze()),
        (1.30, -0.70, 0.18, brass()),
        (0.72, -1.0, 0.30, brass()),
    ] {
        m.band(at(z), r, ROUND, Vec2::new(0.16, wide), look);
    }
    let dish = [(0.0, 0.0), (0.66, 0.02), (1.26, 0.22)];
    let toward = At::new(Vec3::Z * -1.05, Quat::IDENTITY);
    lights.turned(toward, &dish.map(Vec2::from), lamp());
    for i in 0..3 {
        let a = (i as f32 / 3.0 + 0.25) * std::f32::consts::TAU;
        let turn = Quat::from_rotation_z(a);
        let claw = At::new(turn * Vec3::new(0.98, 0.0, -0.55), turn);
        m.rounded_box(claw, Vec3::new(0.80, 0.20, 0.24), 0.06, bronze());
        let tip = At::new(turn * Vec3::new(0.62, 0.0, -0.36), turn);
        m.rounded_box(tip, Vec3::new(0.16, 0.30, 0.42), 0.05, brass());
    }
    (m, lights)
}

/// A ring to fly through, facing the camera: brass, with a lit band inside.
fn beacon() -> (Mesh, Mesh) {
    let (mut m, mut lights) = (Mesh::new(), Mesh::new());
    let facing = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let at = |z: f32| At::new(Vec3::Z * z, facing);
    m.band(at(-0.75), 1.42, ROUND, Vec2::new(0.16, 0.34), brass());
    lights.band(at(-0.55), 1.30, ROUND, Vec2::new(0.08, 0.10), lamp());
    for i in 0..4 {
        let turn = Quat::from_rotation_z((i as f32 + 0.5) * std::f32::consts::FRAC_PI_2);
        let at = At::new(turn * Vec3::new(1.52, 0.0, -0.75), turn);
        m.rounded_box(at, Vec3::new(0.46, 0.34, 0.44), 0.07, bronze());
        lights.ball(turn * Vec3::new(1.58, 0.0, -0.48), 0.09, lamp());
    }
    (m, lights)
}

/// Of radius 1: a molten ball in a cage of heavy ribs.
fn heart() -> (Mesh, Mesh) {
    let (mut m, mut lights) = (Mesh::new(), Mesh::new());
    lights.ball(Vec3::ZERO, 0.74, lamp());
    for i in 0..4 {
        let turn = Quat::from_rotation_y(i as f32 / 4.0 * std::f32::consts::PI)
            * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let look = if i % 2 == 0 { brass() } else { bronze() };
        m.band(
            At::new(Vec3::ZERO, turn),
            0.90,
            ROUND,
            Vec2::new(0.16, 0.17),
            look,
        );
    }
    m.band(Vec3::ZERO, 0.94, ROUND, Vec2::new(0.18, 0.24), iron());
    for way in [1.0, -1.0] {
        m.ball(Vec3::Y * way * 0.92, 0.24, brass());
    }
    (m, lights)
}

/// How light it is, 0 to 1: dark where there are dead lamps, and lighter with each that is lit.
pub fn daylight(session: &Session) -> f32 {
    const DARK: f32 = 0.34;
    let all = session.arena.sockets.len();
    if all == 0 {
        return 1.0;
    }
    let lit = session.sim.rules().lit.iter().filter(|l| **l).count();
    DARK + (1.0 - DARK) * lit as f32 / all as f32
}

/// How a charge blinks: quicker and quicker.
fn blink(lot: &Lot) -> f32 {
    if lot.fuse == 0 {
        return 0.7;
    }
    let left = 1.0 - lot.fuse as f32 / FUSE as f32;
    let every = 5.0 + 34.0 * left;
    if lot.fuse as f32 % every < every * 0.45 {
        2.2
    } else {
        0.25
    }
}

/// How the heart beats: twice, and a rest.
fn beat(tick: u32) -> f32 {
    let t = (tick % 72) as f32 / 72.0;
    let thump = |at: f32| (-((t - at) * 16.0).powi(2)).exp();
    0.55 + 0.75 * thump(0.15) + 0.5 * thump(0.38)
}

/// What a mission's thing shines with.
pub fn tint(what: What) -> Vec3 {
    srgb(match what {
        What::Crystal => 0x3DF08C,
        What::Ember => 0xFF7A2A,
        What::Cell => 0x6FE6FF,
        What::Charge => 0xFF4A2A,
        What::Heart => 0xFF3A3A,
        What::Boctopus => 0xFF3A1E,
        _ => 0xFFB04A,
    })
}

/// The light of the place things are brought to.
pub fn drop_tint(session: &Session) -> Vec3 {
    match session.mode.mission().map(|m| m.job) {
        Some(Job::Embers) => cold(),
        _ => srgb(0xFF8A3A),
    }
}

/// How bright that is: beating, while somebody has something for it.
fn drop_light(session: &Session) -> f32 {
    let coming = session.sim.ships().iter().any(|s| s.hold.is_some());
    match coming {
        true => 1.5 + 0.5 * (session.sim.tick() as f32 * 0.12).sin(),
        false => 0.8,
    }
}

/// A beacon's light: calling, and steady once somebody has been through.
fn beacon_light(session: &Session, lit: bool) -> (Vec3, f32) {
    let beat = 0.5 + 0.5 * (session.sim.tick() as f32 * 0.09).sin();
    match lit {
        true => (srgb(0xFFC04A), 1.9),
        false => (tint(What::Cell), 0.35 + 0.5 * beat),
    }
}

/// How an ember glows: more and more until it falls, and bright from then on.
fn heat(lot: &Lot) -> f32 {
    match lot.hung {
        true => (lot.idle as f32 / 150.0).min(1.0),
        false => 1.0,
    }
}

/// A gate from its foot up, a metre at a time: the middles.
fn courses(gate: &Fixture) -> impl Iterator<Item = Vec2> + '_ {
    let ys = gate.outline.iter().map(|p| p.y);
    let (low, high) = ys.fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), y| {
        (l.min(y), h.max(y))
    });
    let n = (high - low).ceil() as usize;
    (0..n).map(move |i| Vec2::new(gate.at.x, low + 0.5 + i as f32))
}

/// How battered a gate is, 0 to 1, if it still stands.
fn battered(session: &Session, gate: usize) -> Option<f32> {
    let left = *session.sim.rules().gates.get(gate)?;
    (left > 0).then_some(1.0 - left as f32 / GATE as f32)
}

pub fn draw(session: &Session, set: &Parts, parts: &mut Vec<Part>) {
    let (rules, arena, works) = (session.sim.rules(), &session.arena, &set.works);
    if let Some(at) = arena.drop {
        let place = Mat4::from_translation(at.extend(0.0));
        parts.push(Part::new(set.base, place));
        let lights = Part::new(set.base_lights, place);
        parts.push(shining(
            lights,
            drop_tint(session),
            0.3 + drop_light(session),
        ));
    }
    for at in &arena.vents {
        let place = Mat4::from_translation(at.extend(0.0)) * Mat4::from_scale(Vec3::splat(0.6));
        parts.push(Part::new(set.clamp, place));
    }
    for (at, lit) in arena.sockets.iter().zip(&rules.lit) {
        let place = Mat4::from_translation(at.extend(0.0));
        parts.push(Part::new(works.socket, place));
        let glow = if *lit { 2.0 } else { 0.05 };
        let tint = if *lit {
            srgb(0xFFE6B0)
        } else {
            tint(What::Cell)
        };
        parts.push(shining(Part::new(works.socket_lights, place), tint, glow));
        if *lit {
            let size = Vec3::splat(crate::grapple::CELL.radius);
            let cell = place * Mat4::from_scale(size);
            parts.push(Part::new(works.cell, cell));
            parts.push(shining(Part::new(works.cell_lights, cell), tint, 2.0));
        }
    }
    let beacons = rules.lit.iter().skip(arena.sockets.len());
    for (at, lit) in arena.beacons.iter().zip(beacons) {
        let place = Mat4::from_translation(at.extend(0.0));
        parts.push(Part::new(works.beacon, place));
        let (tint, glow) = beacon_light(session, *lit);
        parts.push(shining(Part::new(works.beacon_lights, place), tint, glow));
    }
    for (i, gate) in arena.gates.iter().enumerate() {
        let Some(worn) = battered(session, i) else {
            continue;
        };
        for (k, at) in courses(gate).enumerate() {
            // Each course knocked its own way out of line.
            let bent = ((k * 7 + i * 3) % 5) as f32 / 2.0 - 1.0;
            let turn = Quat::from_euler(
                glam::EulerRot::ZYX,
                bent * worn * 0.16,
                bent * worn * 0.20,
                0.0,
            );
            let at = at.extend(0.0) + Vec3::X * bent * worn * 0.12;
            let place = Mat4::from_rotation_translation(turn, at);
            parts.push(Part::new(works.gate, place));
            let tint = cold().lerp(srgb(0xFF3A1E), worn);
            parts.push(shining(Part::new(works.gate_lights, place), tint, 1.3));
        }
    }
    for (i, lot) in rules.lots.iter().enumerate() {
        if lot.what == What::Charge {
            let size = Vec3::splat(session.sim.kind(i).radius);
            let home = Mat4::from_translation(lot.home.extend(0.0)) * Mat4::from_scale(size);
            parts.push(Part::new(set.clamp, home));
        }
        if lot.gone > 0 {
            continue;
        }
        let turn = Quat::from_rotation_z(session.sim.thing_turn(i).to_angle());
        let place = Mat4::from_rotation_translation(turn, session.thing_at(i).extend(0.0))
            * Mat4::from_scale(Vec3::splat(session.sim.kind(i).radius));
        let mut put = |metal: Option<MeshId>, light: MeshId, glow: f32| {
            parts.extend(metal.map(|m| Part::new(m, place)));
            parts.push(shining(Part::new(light, place), tint(lot.what), glow));
        };
        match lot.what {
            What::Crystal => put(None, works.crystal, 0.12),
            What::Ram => put(Some(works.ram), works.ram_lights, 0.9),
            What::Cell => put(Some(works.cell), works.cell_lights, 1.3),
            What::Charge => put(Some(set.bomb), set.bomb_lights, blink(lot)),
            What::Heart => {
                let beat = beat(session.sim.tick());
                put(Some(works.heart), works.heart_lights, 0.4 + 1.2 * beat);
            }
            What::Ember => put(Some(works.ember), works.ember_lights, 0.3 + 1.9 * heat(lot)),
            _ => {}
        }
    }
}

/// What they light, and their glare.
pub fn lights(session: &Session, l: &mut Lights) {
    let rules = session.sim.rules();
    let mut glow = |from: Vec3, to: Vec3, size: f32, color: Vec3| {
        l.glows.push(Glow {
            from,
            to,
            size,
            color,
        })
    };
    for (i, lot) in rules.lots.iter().enumerate() {
        if lot.gone > 0 {
            continue;
        }
        let (at, color) = (session.thing_at(i).extend(0.3), tint(lot.what));
        let (reach, strong, wide) = match lot.what {
            What::Crystal => (5.5, 3.6, 1.6),
            What::Ram => (4.5, 1.8, 1.0),
            What::Ember => (6.0, 8.0 * heat(lot), 2.0),
            What::Cell => (6.5, 5.5, 1.5),
            What::Charge => (4.5, 2.4 * blink(lot), 1.3),
            What::Heart => (9.0, 7.0 * beat(session.sim.tick()), 3.0),
            _ => continue,
        };
        glow(at, at, wide, color * strong * 0.055);
        if lot.what == What::Ember && !lot.hung {
            let back = at - session.sim.thing(i).v.extend(0.0) * 0.28;
            glow(at, back, 0.8, color * 0.4);
        }
        l.lamps.push(Lamp {
            at: at - Vec3::Z * 0.8,
            reach,
            color: color * strong,
        });
    }
    if let Some(at) = session.arena.drop {
        let (color, bright) = (drop_tint(session), drop_light(session));
        let at = at.extend(-0.7);
        glow(at, at, 3.6, color * 0.12 * bright);
        l.lamps.push(Lamp {
            at,
            reach: 7.0,
            color: color * 4.5 * bright,
        });
    }
    for (at, lit) in session.arena.sockets.iter().zip(&rules.lit) {
        if *lit {
            let (at, warm) = (at.extend(-0.4), srgb(0xFFDFA0));
            glow(at, at, 4.6, warm * 0.30);
            l.lamps.push(Lamp {
                at: at + Vec3::Z * 1.6,
                reach: 13.0,
                color: warm * 9.0,
            });
        } else {
            let at = at.extend(-0.4);
            let beat = 0.6 + 0.4 * (session.sim.tick() as f32 * 0.08).sin();
            glow(at, at, 2.4, tint(What::Cell) * 0.07 * beat);
        }
    }
    let beacons = rules.lit.iter().skip(session.arena.sockets.len());
    for (at, lit) in session.arena.beacons.iter().zip(beacons) {
        let (tint, bright) = beacon_light(session, *lit);
        let at = at.extend(-0.5);
        glow(at, at, 3.4, tint * 0.07 * bright);
        if *lit {
            l.lamps.push(Lamp {
                at,
                reach: 6.0,
                color: tint * 4.0,
            });
        }
    }
    for (i, gate) in session.arena.gates.iter().enumerate() {
        if let Some(worn) = battered(session, i) {
            let color = cold().lerp(srgb(0xFF3A1E), worn);
            l.lamps.push(Lamp {
                at: gate.at.extend(1.4),
                reach: 5.0,
                color: color * 2.6,
            });
        }
    }
}
