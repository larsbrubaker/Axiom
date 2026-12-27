//! What stands or hangs in the arenas of basketball, sumo and death match, as meshes: the hoop with
//! its board and net, and bombs. The ring of light the sumo ships must not touch is drawn by
//! `look` as it closes.

use gfg_scene::srgb;
use gfg_toy::mesh::At;
use gfg_toy::Mesh;
use glam::{Quat, Vec2, Vec3};

use crate::arena::POST;
use crate::dock::{block, brass, bronze, iron, lamp};
use crate::rules::RIM;

const ROUND: (f32, f32) = (0.0, std::f32::consts::TAU);
/// How far behind the ships the board stands.
const BOARD: f32 = -1.75;

/// The hoop about its middle: the metal, and what shines.
pub fn hoop() -> (Mesh, Mesh) {
    let (mut m, mut lights) = (Mesh::new(), Mesh::new());
    let size = Vec2::new;
    // The rim, which a band's own axle, y, stands across.
    m.band(Vec3::ZERO, RIM, ROUND, size(POST * 1.6, 0.24), brass());
    lights.band(Vec3::Y * 0.13, RIM, ROUND, size(0.10, 0.05), lamp());
    lights.band(Vec3::Y * -0.13, RIM, ROUND, size(0.08, 0.05), lamp());
    // A net of light, drawn in as it falls.
    for (down, r) in [(0.45, 1.02), (0.85, 0.86), (1.25, 0.76)] {
        lights.band(Vec3::Y * -down, r, ROUND, size(0.03, 0.03), lamp());
    }
    for i in 0..12 {
        let turn = Quat::from_rotation_y(i as f32 / 12.0 * std::f32::consts::TAU);
        let points = [(0.13, 1.18), (0.45, 1.02), (0.85, 0.86), (1.25, 0.76)];
        let points = points.map(|(down, r)| turn * Vec3::new(r, -down, 0.0));
        lights.tube(&points, 0.014, 0.02, lamp());
    }
    // The board, its frame, and a square lit on it over the rim.
    block(&mut m, (-2.1, -0.5), (2.1, 2.5), (BOARD, 0.16), iron());
    for (low, high) in [
        ((-2.25, 2.4), (2.25, 2.64)),
        ((-2.25, -0.64), (2.25, -0.4)),
        ((-2.25, -0.6), (-2.02, 2.6)),
        ((2.02, -0.6), (2.25, 2.6)),
    ] {
        block(&mut m, low, high, (BOARD + 0.04, 0.34), bronze());
    }
    for (low, high) in [
        ((-0.95, 1.52), (0.95, 1.6)),
        ((-0.95, 0.42), (0.95, 0.5)),
        ((-0.95, 0.42), (-0.87, 1.6)),
        ((0.87, 0.42), (0.95, 1.6)),
    ] {
        block(&mut lights, low, high, (BOARD + 0.10, 0.05), lamp());
    }
    // What holds the rim to it, and it to the roof.
    for x in [-0.5, 0.5] {
        block(
            &mut m,
            (x - 0.09, -0.12),
            (x + 0.09, 0.06),
            (BOARD + 0.45, 0.9),
            brass(),
        );
    }
    for x in [-1.3, 1.3] {
        block(
            &mut m,
            (x - 0.14, 2.4),
            (x + 0.14, 9.0),
            (BOARD - 0.1, 0.24),
            bronze(),
        );
        for y in [3.6, 5.4, 7.2] {
            block(
                &mut m,
                (x - 0.22, y),
                (x + 0.22, y + 0.22),
                (BOARD, 0.4),
                brass(),
            );
        }
    }
    (m, lights)
}

/// A bomb of radius 1: its shell, and the seams that shine in the colour of whoever primed it.
pub fn bomb() -> (Mesh, Mesh) {
    let (mut m, mut lights) = (Mesh::new(), Mesh::new());
    m.ball(Vec3::ZERO, 0.88, iron());
    let round = std::f32::consts::FRAC_PI_2;
    // Two collars across each other, a seam of light beside each.
    for turn in [Quat::IDENTITY, Quat::from_rotation_z(round)] {
        for off in [-0.26, 0.26] {
            let at = |y: f32| At::new(turn * Vec3::Y * y, turn);
            m.band(at(off), 0.86, ROUND, Vec2::new(0.16, 0.14), brass());
        }
        let at = At::new(Vec3::ZERO, turn);
        lights.band(at, 0.86, ROUND, Vec2::new(0.09, 0.20), lamp());
    }
    // Horns, as a mine has.
    for i in 0..4 {
        let turn = Quat::from_rotation_z((i as f32 + 0.5) * round);
        let at = At::new(turn * Vec3::X * 0.95, turn);
        m.rounded_box(at, Vec3::new(0.34, 0.24, 0.24), 0.06, bronze());
        lights.ball(turn * Vec3::X * 1.14, 0.10, lamp());
    }
    lights.ball(Vec3::Z * 0.84, 0.24, lamp());
    (m, lights)
}

/// What a hanging bomb hangs from: a clamp with its lamp, about where the bomb's middle is.
pub fn clamp() -> Mesh {
    let mut m = Mesh::new();
    let back = At::new(
        Vec3::Z * -1.1,
        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
    );
    m.band(back, 0.72, ROUND, Vec2::new(0.14, 0.24), bronze());
    for i in 0..3 {
        let a = i as f32 / 3.0 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_2;
        let turn = Quat::from_rotation_z(a);
        let at = At::new(turn * Vec3::new(0.62, 0.0, -0.75), turn);
        m.rounded_box(at, Vec3::new(0.16, 0.18, 0.8), 0.04, brass());
    }
    m
}

/// An EMP's light, which nobody's colour changes.
pub fn cold() -> Vec3 {
    srgb(0x58F0FF)
}
