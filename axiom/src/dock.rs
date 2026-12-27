//! A dock: where a ship starts. A brass tower of stepped fins, as the 2007 menus were framed, with a
//! ring of its ship's colour standing behind the cradle. Its solid outline is the level's (a `pad`);
//! everything beyond that is behind the ships' plane or drawn on the front. One dock is made, about
//! the middle of its notch, and stood wherever the level has a pad.

use gfg_scene::srgb;
use gfg_toy::mesh::At;
use gfg_toy::{Material, Mesh};
use glam::{Quat, Vec2, Vec3};

pub type Look = (Material, Vec3);

/// Where a ship's middle rests, above the middle of the notch.
pub const SEAT: f32 = 0.51;

pub fn brass() -> Look {
    (Material::Metal, srgb(0xA8702C))
}

pub fn bronze() -> Look {
    (Material::Metal, srgb(0x5E3820))
}

pub fn iron() -> Look {
    (Material::Lacquer, srgb(0x12141A))
}

pub fn lamp() -> Look {
    (Material::Paper, Vec3::ONE)
}

/// A box from one corner to the other, `z` its middle and `deep` its depth.
pub fn block(m: &mut Mesh, low: (f32, f32), high: (f32, f32), (z, deep): (f32, f32), look: Look) {
    let size = Vec3::new(high.0 - low.0, high.1 - low.1, deep);
    let middle = Vec3::new((low.0 + high.0) / 2.0, (low.1 + high.1) / 2.0, z);
    let round = (size.min_element() * 0.3).min(0.05);
    m.rounded_box(middle, size, round, look);
}

/// A hoop standing round the ship's seat, facing the camera.
fn ring(m: &mut Mesh, r: f32, z: f32, size: Vec2, look: Look) {
    let turn = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let round = (0.0, std::f32::consts::TAU);
    m.band(At::new(Vec3::new(0.0, SEAT, z), turn), r, round, size, look);
}

/// The metal, and what shines in the ship's colour.
pub fn dock() -> (Mesh, Mesh) {
    let (mut m, mut lights) = (Mesh::new(), Mesh::new());
    // The tower behind: fins stepping down from the middle, a light up each gap.
    for (i, top) in [2.35f32, 2.05, 1.6, 1.0].into_iter().enumerate() {
        for side in if i == 0 { &[0.0][..] } else { &[-1.0, 1.0] } {
            let x = side * i as f32 * 0.40;
            let look = if i % 2 == 0 { brass() } else { bronze() };
            let z = -1.25 - 0.10 * i as f32;
            block(
                &mut m,
                (x - 0.17, -1.0),
                (x + 0.17, SEAT + top),
                (z, 0.34),
                look,
            );
            if i > 0 {
                let gap = x - side * 0.20;
                let high = SEAT + top - 0.18;
                block(
                    &mut lights,
                    (gap - 0.015, 0.0),
                    (gap + 0.015, high),
                    (z + 0.16, 0.04),
                    lamp(),
                );
            }
        }
    }
    // The ring, brass outside, alight inside.
    ring(&mut m, 1.22, -0.78, Vec2::new(0.16, 0.34), brass());
    ring(&mut m, 1.07, -0.86, Vec2::new(0.12, 0.30), iron());
    ring(&mut lights, 0.98, -0.72, Vec2::new(0.05, 0.10), lamp());
    // Studs round it.
    for i in 0..12 {
        let a = (i as f32 + 0.5) / 12.0 * std::f32::consts::TAU;
        let at = Vec2::from_angle(a) * 1.22 + Vec2::Y * SEAT;
        m.ball(at.extend(-0.60), 0.045, bronze());
    }
    // The base: black iron between brass courses, fluted.
    block(&mut m, (-1.66, -1.95), (1.67, -0.62), (0.0, 1.40), iron());
    block(&mut m, (-1.68, -0.76), (1.69, -0.60), (0.0, 1.62), brass());
    block(&mut m, (-1.68, -1.36), (1.69, -1.27), (0.0, 1.56), bronze());
    for i in 0..11 {
        let x = (i as f32 - 5.0) * 0.29;
        if x.abs() > 0.5 {
            block(
                &mut m,
                (x - 0.045, -1.24),
                (x + 0.045, -0.80),
                (0.70, 0.12),
                brass(),
            );
        }
    }
    for (x, wide) in [(-0.98, 0.95), (0.98, 0.95)] {
        block(
            &mut lights,
            (x - wide / 2.0, -1.50),
            (x + wide / 2.0, -1.45),
            (0.71, 0.04),
            lamp(),
        );
    }
    // The badge in the middle of it.
    let rim = [
        (0.0, 0.0),
        (0.40, 0.0),
        (0.40, 0.10),
        (0.34, 0.14),
        (0.28, 0.08),
        (0.0, 0.08),
    ];
    m.turned(Vec3::new(0.0, -1.10, 0.72), &rim.map(Vec2::from), brass());
    let lens = [(0.25, 0.08), (0.20, 0.13), (0.0, 0.16)].map(Vec2::from);
    lights.turned(Vec3::new(0.0, -1.10, 0.72), &lens, lamp());
    // The cradle: what the ship sits between.
    block(&mut m, (-0.62, -0.9), (0.62, -0.46), (0.0, 1.2), iron());
    for (low, high) in [(-1.22, -0.44), (0.42, 1.02)] {
        block(&mut m, (low, -0.8), (high, -0.24), (0.0, 0.92), iron());
        block(&mut m, (low, -0.26), (high, -0.15), (0.0, 1.0), brass());
        block(
            &mut lights,
            (low + 0.1, -0.42),
            (high - 0.1, -0.36),
            (0.46, 0.04),
            lamp(),
        );
    }
    (m, lights)
}
