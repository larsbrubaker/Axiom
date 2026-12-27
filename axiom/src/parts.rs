//! The machines, as meshes: ships, the projectors and hoops of the bonus zone, beams,
//! flames and sparks. Drawn after the original's: charcoal and white armour round a dark core,
//! with strips of light. A piece that shines, or takes a player's colour, is a mesh of its own, for
//! a `Part`'s tint and glow are for the whole mesh. Everything lies in the ships' plane, x right,
//! y up, facing the camera along z.

use gfg_scene::srgb;
use gfg_toy::mesh::At;
use gfg_toy::{Material, Mesh, MeshId, ToyRenderer};
use glam::{Quat, Vec2, Vec3};

use crate::arena::{Arena, Fixture};
use crate::den::Bodies;
use crate::works::Works;
use crate::{base, cavern, dock, hazards};

/// How far past the arena's edge rock goes on: as far as a wide screen sees.
const BEYOND: f32 = 14.0;

pub struct Parts {
    /// The arena these stand in.
    arena: String,
    pub cavern: MeshId,
    /// The side of the rock's squares.
    cell: f32,
    /// The projectors, which stand still.
    pub fixed: MeshId,
    /// The lamps on them.
    pub fixed_lights: MeshId,
    /// Where a ship starts, and what of it shines in the ship's colour.
    pub dock: MeshId,
    pub dock_lights: MeshId,
    /// Where a side's core hangs, what of that shines, and the cage round a core of radius 1.
    pub base: MeshId,
    pub base_lights: MeshId,
    pub cage: MeshId,
    /// The hoop to throw a ball through, and what of it shines.
    pub net: MeshId,
    pub net_lights: MeshId,
    /// A bomb of radius 1, what of it shines, and what one hangs from.
    pub bomb: MeshId,
    pub bomb_lights: MeshId,
    pub clamp: MeshId,
    pub works: Works,
    pub den: Bodies,
    pub ship: ShipParts,
    /// A bar along x, a unit long and a unit in radius.
    pub bar: MeshId,
    /// A ball of radius 1.
    pub dot: MeshId,
    /// A hoop of radius 1 standing across y.
    pub hoop: MeshId,
}

pub struct ShipParts {
    /// Its core and white armour, the plates in its player's colour, and its lights.
    pub hull: MeshId,
    pub plates: MeshId,
    pub lights: MeshId,
    /// Its engine, which turns round it, pushing toward x.
    pub engine: MeshId,
    /// A flame from it, a unit long, going back along x.
    pub flame: MeshId,
}

type Look = (Material, Vec3);

fn white() -> Look {
    (Material::Lacquer, srgb(0xC9CED6))
}

fn dark() -> Look {
    (Material::Lacquer, srgb(0x23272F))
}

fn steel() -> Look {
    (Material::Metal, srgb(0x8E97A6))
}

fn copper() -> Look {
    (Material::Metal, srgb(0xB4744A))
}

/// White, for a tint to colour.
fn plain(m: Material) -> Look {
    (m, Vec3::ONE)
}

/// Stands a band, which bends in x-z, up in the ships' plane, its axle toward the camera.
fn facing() -> Quat {
    Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}

/// An arc round the middle of a ship, from one angle to another, degrees anticlockwise from x.
fn arc(m: &mut Mesh, r: f32, (from, to): (f32, f32), z: f32, size: Vec2, look: Look) {
    // Standing the band up mirrors its angles.
    let angles = (-to.to_radians(), -from.to_radians());
    m.band(At::new(Vec3::Z * z, facing()), r, angles, size, look);
}

fn hull() -> Mesh {
    let mut m = Mesh::new();
    m.ball(Vec3::ZERO, 0.43, dark());
    // The hub.
    let rim = [
        (0.0, 0.30),
        (0.28, 0.30),
        (0.33, 0.36),
        (0.33, 0.43),
        (0.27, 0.46),
    ];
    let inside = [(0.24, 0.42), (0.13, 0.41), (0.11, 0.47), (0.0, 0.48)];
    let hub: Vec<Vec2> = rim.iter().chain(&inside).map(|p| Vec2::from(*p)).collect();
    m.turned(Vec3::ZERO, &hub, steel());
    for i in 0..10 {
        let a = i as f32 / 10.0 * std::f32::consts::TAU;
        m.ball(
            Vec2::from_angle(a).extend(0.0) * 0.30 + Vec3::Z * 0.45,
            0.018,
            copper(),
        );
    }
    // Armour over the top, and a jaw below it.
    arc(
        &mut m,
        0.525,
        (38.0, 142.0),
        0.03,
        Vec2::new(0.13, 0.60),
        white(),
    );
    arc(
        &mut m,
        0.525,
        (218.0, 322.0),
        0.03,
        Vec2::new(0.13, 0.60),
        white(),
    );
    for side in [0.0, 180.0] {
        arc(
            &mut m,
            0.49,
            (side - 34.0, side + 34.0),
            0.0,
            Vec2::new(0.07, 0.42),
            dark(),
        );
    }
    m
}

fn plates() -> Mesh {
    let mut m = Mesh::new();
    let lacquer = plain(Material::Lacquer);
    arc(
        &mut m,
        0.548,
        (66.0, 114.0),
        0.05,
        Vec2::new(0.115, 0.68),
        lacquer,
    );
    arc(
        &mut m,
        0.548,
        (246.0, 294.0),
        0.05,
        Vec2::new(0.115, 0.68),
        lacquer,
    );
    m
}

fn lights() -> Mesh {
    let mut m = Mesh::new();
    let lamp = plain(Material::Paper);
    // A ring round the hub, broken twice, and a strip along each piece of armour.
    for from in [100.0, 280.0] {
        arc(
            &mut m,
            0.185,
            (from, from + 160.0),
            0.43,
            Vec2::new(0.05, 0.05),
            lamp,
        );
    }
    for (from, to) in [(40.0, 54.0), (126.0, 140.0), (220.0, 234.0), (306.0, 320.0)] {
        arc(&mut m, 0.53, (from, to), 0.33, Vec2::new(0.055, 0.05), lamp);
    }
    for side in [0.0, 180.0] {
        arc(
            &mut m,
            0.50,
            (side - 26.0, side + 26.0),
            0.20,
            Vec2::new(0.045, 0.05),
            lamp,
        );
    }
    m
}

/// Its nozzles are at -x.
fn engine() -> Mesh {
    let mut m = Mesh::new();
    arc(
        &mut m,
        0.47,
        (150.0, 210.0),
        0.0,
        Vec2::new(0.14, 0.34),
        steel(),
    );
    let back = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    for y in [-0.15, 0.15] {
        let bell = [
            (0.05, 0.0),
            (0.075, 0.03),
            (0.075, 0.08),
            (0.115, 0.20),
            (0.09, 0.20),
            (0.05, 0.10),
        ];
        let bell: Vec<Vec2> = bell.map(Vec2::from).to_vec();
        m.turned(At::new(Vec3::new(-0.47, y, 0.0), back), &bell, copper());
    }
    m
}

fn flame() -> Mesh {
    let mut m = Mesh::new();
    let back = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    let shape = [
        (0.0, 0.0),
        (0.09, 0.05),
        (0.10, 0.18),
        (0.07, 0.5),
        (0.03, 0.8),
        (0.0, 1.0),
    ];
    let shape: Vec<Vec2> = shape.map(Vec2::from).to_vec();
    m.turned(At::new(Vec3::ZERO, back), &shape, plain(Material::Paper));
    // White at the nozzle, blue, and at last nearly nothing.
    for v in &mut m.vertices {
        let t = -v.pos[0];
        let c = if t < 0.3 {
            Vec3::new(0.9, 0.97, 1.0).lerp(srgb(0x58B8FF), t / 0.3)
        } else {
            srgb(0x58B8FF).lerp(srgb(0x1B2F9C), (t - 0.3) / 0.7)
        };
        v.color[..3].copy_from_slice(&c.to_array());
    }
    m
}

fn bar() -> Mesh {
    let mut m = Mesh::new();
    let along = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let ends = [Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0)];
    m.turned(At::new(Vec3::ZERO, along), &ends, plain(Material::Paper));
    m
}

/// A projector: a box round its outline with a lens on the side the hoops are.
fn lamp(m: &mut Mesh, lights: &mut Mesh, f: &Fixture, toward: f32) {
    let (low, high) = (f.outline.iter()).fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(l, h), p| {
        (l.min(*p), h.max(*p))
    });
    let (middle, size) = ((low + high) / 2.0, high - low);
    let base = middle.extend(0.0) - Vec3::Y * toward * size.y * 0.12;
    m.rounded_box(base, Vec3::new(size.x, size.y * 0.76, 1.2), 0.1, dark());
    let up = Quat::from_rotation_x(-toward * std::f32::consts::FRAC_PI_2);
    let foot = middle.extend(0.0) + Vec3::Y * toward * size.y * 0.2;
    let dish = [
        (0.0, 0.0),
        (0.42, 0.0),
        (0.42, 0.16),
        (0.58, 0.40),
        (0.50, 0.40),
        (0.34, 0.22),
    ];
    m.turned(At::new(foot, up), &dish.map(Vec2::from), copper());
    let lens = [(0.36, 0.24), (0.30, 0.32), (0.0, 0.36)].map(Vec2::from);
    lights.turned(At::new(foot, up), &lens, plain(Material::Paper));
    lights.rounded_box(
        base + Vec3::Z * 0.61,
        Vec3::new(size.x * 0.6, 0.08, 0.04),
        0.02,
        plain(Material::Paper),
    );
}

impl ShipParts {
    pub fn new(renderer: &mut ToyRenderer) -> ShipParts {
        ShipParts {
            hull: renderer.add(hull()),
            plates: renderer.add(plates()),
            lights: renderer.add(lights()),
            engine: renderer.add(engine()),
            flame: renderer.add(flame()),
        }
    }
}

/// What stands still in an arena, and the lights on it.
fn fixtures(arena: &Arena) -> (Mesh, Mesh) {
    let (mut fixed, mut lights) = (Mesh::new(), Mesh::new());
    for f in &arena.lamps {
        let toward = arena.ring.map_or(1.0, |r| (r.y - f.at.y).signum());
        lamp(&mut fixed, &mut lights, f, toward);
    }
    (fixed, lights)
}

impl Parts {
    /// Puts another arena round them, if it is another.
    pub fn stand_in(&mut self, arena: &Arena, renderer: &mut ToyRenderer) {
        if self.arena == arena.name {
            return;
        }
        for old in [self.cavern, self.fixed, self.fixed_lights] {
            renderer.remove(old);
        }
        let (fixed, lights) = fixtures(arena);
        self.arena = arena.name.clone();
        self.cavern = renderer.add(cavern::mesh(arena, BEYOND, self.cell));
        (self.fixed, self.fixed_lights) = (renderer.add(fixed), renderer.add(lights));
    }

    /// `cell` is how fine the rock is: `cavern::FINE` or `COARSE`.
    pub fn new(arena: &Arena, renderer: &mut ToyRenderer, cell: f32) -> Parts {
        let (fixed, fixed_lights) = fixtures(arena);
        let (base, base_lights) = base::base();
        let (net, net_lights) = hazards::hoop();
        let (bomb, bomb_lights) = hazards::bomb();
        let (dock, dock_lights) = dock::dock();
        let mut dot = Mesh::new();
        dot.ball(Vec3::ZERO, 1.0, plain(Material::Paper));
        let mut hoop = Mesh::new();
        let round = (0.0, std::f32::consts::TAU);
        // A band's own axle is y.
        hoop.band(
            Vec3::ZERO,
            1.0,
            round,
            Vec2::new(0.05, 0.09),
            plain(Material::Paper),
        );
        Parts {
            arena: arena.name.clone(),
            cavern: renderer.add(cavern::mesh(arena, BEYOND, cell)),
            cell,
            fixed: renderer.add(fixed),
            fixed_lights: renderer.add(fixed_lights),
            dock: renderer.add(dock),
            dock_lights: renderer.add(dock_lights),
            base: renderer.add(base),
            base_lights: renderer.add(base_lights),
            cage: renderer.add(base::cage()),
            net: renderer.add(net),
            net_lights: renderer.add(net_lights),
            bomb: renderer.add(bomb),
            bomb_lights: renderer.add(bomb_lights),
            clamp: renderer.add(hazards::clamp()),
            works: Works::new(renderer),
            den: Bodies::new(renderer),
            ship: ShipParts::new(renderer),
            bar: renderer.add(bar()),
            dot: renderer.add(dot),
            hoop: renderer.add(hoop),
        }
    }
}
