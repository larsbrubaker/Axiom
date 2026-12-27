//! A side's base in capturing the flag, and the core that hangs in it. The base is a big brass
//! wheel standing behind the ships' plane, held up from the ledge below, with lights of its
//! side's colour set round it; the core is a glowing ball in a cage of three hoops.

use gfg_toy::mesh::At;
use gfg_toy::Mesh;
use glam::{Quat, Vec2, Vec3};

use crate::dock::{block, brass, bronze, iron, lamp};
use crate::rules::BASE;

const ROUND: (f32, f32) = (0.0, std::f32::consts::TAU);
/// How far behind the ships it stands.
const BEHIND: f32 = -1.3;

/// The metal, and what shines in the side's colour, about where the core hangs.
pub fn base() -> (Mesh, Mesh) {
    let (mut m, mut lights) = (Mesh::new(), Mesh::new());
    let facing = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let at = |z: f32| At::new(Vec3::Z * z, facing);
    let size = Vec2::new;
    m.band(at(BEHIND), BASE - 0.18, ROUND, size(0.30, 0.34), bronze());
    m.band(
        at(BEHIND + 0.18),
        BASE - 0.02,
        ROUND,
        size(0.10, 0.30),
        brass(),
    );
    m.band(
        at(BEHIND + 0.18),
        BASE - 0.36,
        ROUND,
        size(0.08, 0.26),
        brass(),
    );
    lights.band(
        at(BEHIND + 0.20),
        BASE - 0.19,
        ROUND,
        size(0.06, 0.24),
        lamp(),
    );
    // Claws reaching in toward the core, each with a light along it.
    for i in 0..8 {
        let turn = Quat::from_rotation_z(i as f32 / 8.0 * std::f32::consts::TAU);
        let long = if i % 2 == 0 { 0.62 } else { 0.38 };
        let out = BASE - 0.32 - long / 2.0;
        let claw = At::new(turn * Vec3::new(out, 0.0, BEHIND + 0.08), turn);
        m.rounded_box(claw, Vec3::new(long, 0.24, 0.26), 0.05, iron());
        let strip = At::new(turn * Vec3::new(out, 0.0, BEHIND + 0.23), turn);
        lights.rounded_box(strip, Vec3::new(long * 0.7, 0.06, 0.04), 0.02, lamp());
        let knob = turn * Vec3::new(BASE - 0.18, 0.0, BEHIND + 0.22);
        if i % 2 == 0 {
            m.ball(knob, 0.17, brass());
        }
    }
    // The pillar it stands on.
    for (x, wide, look) in [
        (0.0, 0.5, bronze()),
        (-0.42, 0.22, brass()),
        (0.42, 0.22, brass()),
    ] {
        let (low, high) = ((x - wide / 2.0, -BASE - 1.1), (x + wide / 2.0, -BASE + 0.3));
        block(&mut m, low, high, (BEHIND, 0.36), look);
    }
    block(
        &mut m,
        (-1.1, -BASE - 1.0),
        (1.1, -BASE - 0.72),
        (BEHIND, 0.7),
        iron(),
    );
    (m, lights)
}

/// Round a ball of radius 0.8, itself of radius 1.
pub fn cage() -> Mesh {
    let mut m = Mesh::new();
    let third = std::f32::consts::FRAC_PI_3;
    for i in 0..3 {
        let turn = Quat::from_rotation_z(i as f32 * third) * Quat::from_rotation_x(0.25);
        let hoop = At::new(Vec3::ZERO, turn);
        m.band(hoop, 0.94, ROUND, Vec2::new(0.12, 0.16), brass());
    }
    m
}
