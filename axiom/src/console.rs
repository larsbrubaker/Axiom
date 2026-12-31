//! The phone as a controller, seen: an iron console trimmed in brass, with the player's own ship
//! behind a porthole that flies as they push, and a big lens of their colour for the button. It is
//! a small scene like the game's (z toward the player), with the game's own metal and light.
//! `controller` says what it shows and writes the words on it.

use gfg_scene::{srgb, Camera};
use gfg_toy::{Glow, Lamp, Lights, Material, Mesh, MeshId, Part, Toy, ToyRenderer};
use glam::{Mat4, Quat, Vec2, Vec3};

use crate::look::{color, flare, hull, shining, CYAN};
use crate::mode::Mode;
use crate::parts::ShipParts;
use crate::shown::Looks;

/// The porthole's radius, the lens's, how big the ship in it is, and how far that flies.
const HOLE: f32 = 3.05;
const LENS: f32 = 1.75;
const SHIP: f32 = 2.0;
const TRAVEL: f32 = 1.05;
/// How far above the porthole's floor the ship is.
const AFLOAT: f32 = 1.2;
/// The ring it hangs in while the phone is level.
const LEVEL: f32 = 1.5;

/// What a console shows.
pub struct Shown {
    pub mode: Mode,
    /// The player's ship, once they have one.
    pub ship: Option<usize>,
    pub push: Vec2,
    /// Steered by leaning: how level the phone is, 0 to 1, which a ring of light round the ship shows.
    pub level: Option<f32>,
    pub looks: Looks,
    pub pressed: bool,
    /// Whether their beam has the ball, and whether the ball is earning them the bonus.
    pub holds: bool,
    pub bonus: bool,
    pub seconds: f32,
    /// Whether they are being asked how to steer: only the porthole is there.
    pub asking: bool,
}

/// Where things are on a phone `aspect` wide per unit high, x right and y up from its middle.
/// Held upright the porthole and the lens sit one above the other; sideways, under each thumb.
#[derive(Clone, Copy)]
pub struct Places {
    pub wide: f32,
    pub high: f32,
    pub hole: Vec2,
    pub lens: Vec2,
    pub plaque: Vec2,
}

pub fn places(aspect: f32, asking: bool) -> Places {
    let mut p = if aspect < 1.0 {
        let high = 18.3f32.max(8.0 / aspect);
        Places {
            wide: high * aspect,
            high,
            hole: Vec2::new(0.0, -4.55),
            lens: Vec2::new(0.0, 1.85),
            plaque: Vec2::new(0.0, 5.85),
        }
    } else {
        let wide = 10.0 * aspect;
        let out = wide / 2.0 - 4.2;
        Places {
            wide,
            high: 10.0,
            hole: Vec2::new(-out, -0.75),
            lens: Vec2::new(out, -0.75),
            plaque: Vec2::new(0.0, 2.9),
        }
    };
    if asking && aspect < 1.0 {
        p.hole = Vec2::new(0.0, 3.4);
    }
    p
}

impl Places {
    /// Where a place is on a screen of `size`, y up.
    pub fn on_screen(&self, at: Vec2, size: Vec2) -> Vec2 {
        size / 2.0 + at * size.y / self.high
    }

    /// The porthole on a screen of `size`: its middle, and how far out the ship in it reaches, or
    /// as near the lens as that is on a squarish screen.
    pub fn porthole(&self, size: Vec2) -> (Vec2, f32) {
        let clear = (self.hole.distance(self.lens) - LENS - 0.45) / 1.35;
        let r = (TRAVEL + LEVEL).min(clear).max(0.0) * size.y / self.high;
        (self.on_screen(self.hole, size), r)
    }

    /// The button on a screen of `size`: its middle and radius.
    pub fn button(&self, size: Vec2) -> (Vec2, f32) {
        let r = (LENS + 0.45) * size.y / self.high;
        (self.on_screen(self.lens, size), r)
    }
}

pub struct Console {
    ship: ShipParts,
    panel: MeshId,
    rail: MeshId,
    hole: MeshId,
    hole_light: MeshId,
    level: MeshId,
    bezel: MeshId,
    lens: MeshId,
    plaque: MeshId,
}

fn brass() -> (Material, Vec3) {
    (Material::Metal, srgb(0xA8702C))
}

fn bronze() -> (Material, Vec3) {
    (Material::Metal, srgb(0x5E3820))
}

fn iron(shade: u32) -> (Material, Vec3) {
    (Material::Lacquer, srgb(shade))
}

fn points(p: &[(f32, f32)]) -> Vec<Vec2> {
    p.iter().copied().map(Vec2::from).collect()
}

/// A round bar's top, from its outside in: a ring `r` in radius and `thick` across.
fn collar(r: f32, thick: f32, foot: f32) -> Vec<Vec2> {
    let half = thick / 2.0;
    let mut out = vec![Vec2::new(r + half, 0.0)];
    out.extend((0..=8).map(|i| {
        let a = i as f32 / 8.0 * std::f32::consts::PI;
        Vec2::new(r + half * a.cos(), foot + half * 0.8 * a.sin())
    }));
    out.push(Vec2::new(r - half, 0.0));
    out
}

impl Console {
    pub fn new(renderer: &mut ToyRenderer) -> Console {
        let lamp = (Material::Paper, Vec3::ONE);
        // Bigger than any screen; the picture's edge cuts it.
        let mut panel = Mesh::new();
        let slab = Vec3::new(44.0, 44.0, 1.0);
        panel.rounded_box(Vec3::Z * -0.5, slab, 0.1, (Material::Metal, srgb(0x1C2028)));

        // A brass course between two of bronze, fluted, for the top and the foot.
        let mut rail = Mesh::new();
        let long = |high: f32, deep: f32| Vec3::new(44.0, high, deep);
        rail.rounded_box(Vec3::ZERO, long(0.80, 0.30), 0.05, iron(0x0E1016));
        rail.rounded_box(Vec3::Y * 0.42, long(0.12, 0.50), 0.05, brass());
        rail.rounded_box(Vec3::Y * -0.42, long(0.12, 0.50), 0.05, brass());
        for i in -44..=44 {
            let at = Vec3::new(i as f32 * 0.42, 0.0, 0.12);
            rail.rounded_box(at, Vec3::new(0.10, 0.56, 0.2), 0.04, bronze());
        }

        let mut hole = Mesh::new();
        // Rock a long way down, as far as the light on it says.
        let floor = [(HOLE, 0.05), (HOLE * 0.6, 0.03), (0.0, 0.02)];
        hole.turned(
            Vec3::ZERO,
            &points(&floor),
            (Material::Stone, srgb(0x4A4E5C)),
        );
        hole.turned(Vec3::ZERO, &collar(HOLE + 0.30, 0.52, 0.34), brass());
        hole.turned(Vec3::ZERO, &collar(HOLE + 0.02, 0.16, 0.52), iron(0x0E1016));
        for i in 0..16 {
            let a = (i as f32 + 0.5) / 16.0 * std::f32::consts::TAU;
            let at = Vec2::from_angle(a) * (HOLE + 0.30);
            hole.ball(at.extend(0.56), 0.085, bronze());
        }
        let mut hole_light = Mesh::new();
        hole_light.turned(Vec3::ZERO, &collar(HOLE - 0.12, 0.09, 0.42), lamp);

        let mut level = Mesh::new();
        level.turned(Vec3::ZERO, &collar(LEVEL, 0.09, 0.02), lamp);
        for i in 0..4 {
            let way = (Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_2)).extend(0.0);
            let size = way.abs() * 0.33 + Vec3::splat(0.07);
            level.rounded_box(way * (LEVEL + 0.2), size, 0.02, lamp);
        }

        let mut bezel = Mesh::new();
        bezel.turned(Vec3::ZERO, &collar(LENS + 0.62, 0.34, 0.26), bronze());
        bezel.turned(Vec3::ZERO, &collar(LENS + 0.30, 0.44, 0.44), brass());
        for i in 0..12 {
            let a = i as f32 / 12.0 * std::f32::consts::TAU;
            let at = (Vec2::from_angle(a) * (LENS + 0.62)).extend(0.40);
            bezel.ball(at, 0.07, brass());
        }
        let mut lens = Mesh::new();
        let dome: Vec<Vec2> = (0..=10)
            .map(|i| {
                let a = i as f32 / 10.0 * std::f32::consts::FRAC_PI_2;
                Vec2::new(LENS * a.cos(), 0.10 + 0.55 * a.sin())
            })
            .collect();
        lens.turned(Vec3::ZERO, &dome, (Material::Lacquer, Vec3::ONE));

        // The score's: stepped at each end, as the docks are.
        let mut plaque = Mesh::new();
        for (i, (wide, high)) in [(6.9, 0.8), (6.3, 1.5), (5.7, 2.1)].into_iter().enumerate() {
            let look = if i == 1 { bronze() } else { brass() };
            let at = Vec3::Z * (0.10 + 0.08 * i as f32);
            plaque.rounded_box(at, Vec3::new(wide, high, 0.3), 0.06, look);
        }
        let face = Vec3::new(5.4, 1.8, 0.3);
        plaque.rounded_box(Vec3::Z * 0.32, face, 0.06, iron(0x0E1016));
        Console {
            ship: ShipParts::new(renderer),
            panel: renderer.add(panel),
            rail: renderer.add(rail),
            hole: renderer.add(hole),
            hole_light: renderer.add(hole_light),
            level: renderer.add(level),
            bezel: renderer.add(bezel),
            lens: renderer.add(lens),
            plaque: renderer.add(plaque),
        }
    }

    /// The console on a phone `aspect` wide per unit high, and its light.
    pub fn toy(&self, shown: &Shown, aspect: f32) -> (Toy, Lights) {
        let p = places(aspect, shown.asking);
        let tint = shown.ship.map_or(srgb(CYAN), |s| color(shown.mode, s));
        let beat = 0.5 + 0.5 * (shown.seconds * 9.0).sin();
        let put = |mesh, at: Vec3| Part::new(mesh, Mat4::from_translation(at));
        let mut parts = vec![put(self.panel, Vec3::ZERO)];
        for y in [-1.0, 1.0] {
            let at = Vec3::new(0.0, y * (p.high / 2.0 - 0.42), 0.0);
            parts.push(put(self.rail, at));
        }
        let hole = p.hole.extend(0.0);
        parts.push(put(self.hole, hole));
        let rim = if shown.bonus { 1.2 + beat } else { 0.9 };
        parts.push(shining(put(self.hole_light, hole), tint, rim));

        // The ship hangs in it, never quite still.
        let t = shown.seconds;
        let drift = Vec2::new((t * 0.9).sin(), (t * 1.3).cos()) * 0.06;
        let at = (p.hole + shown.push * TRAVEL + drift).extend(AFLOAT);
        let lean = Quat::from_euler(
            glam::EulerRot::XYZ,
            -shown.push.y * 0.35,
            shown.push.x * 0.35,
            0.0,
        );
        let place = Mat4::from_scale_rotation_translation(Vec3::splat(SHIP), lean, at);
        let flicker = 1.0 + 0.16 * (t * 90.0).sin();
        let mut l = Lights::default();
        if let (Some(level), false) = (shown.level, shown.asking) {
            // As high as the ship, or it would look off its middle from here.
            let ring = put(self.level, p.hole.extend(AFLOAT));
            parts.push(shining(
                ring,
                tint * (0.35 + 0.65 * level),
                0.6 + 0.5 * level,
            ));
        }
        if shown.ship.is_some() || shown.asking {
            hull(&self.ship, place, &shown.looks, tint, flicker, &mut parts);
            l.glows = flare(at, SHIP, &shown.looks);
        }
        let mut lamp = |at: Vec3, reach: f32, color: Vec3| l.lamps.push(Lamp { at, reach, color });
        lamp(at - Vec3::Z * 0.7, 5.0, tint * 5.0);
        if shown.looks.burn > 0.04 {
            let back = at - (shown.looks.engine * 2.2).extend(0.4);
            lamp(
                back,
                3.2,
                Vec3::new(0.35, 0.55, 1.0) * 5.0 * shown.looks.burn,
            );
        }
        if !shown.asking {
            let lens = p.lens.extend(0.0);
            parts.push(put(self.bezel, lens));
            let down = f32::from(shown.pressed);
            let hot = 0.35 + 0.8 * down + if shown.holds { 0.25 + 0.25 * beat } else { 0.0 };
            let cap = put(self.lens, lens + Vec3::Z * (0.30 - 0.24 * down));
            parts.push(shining(cap, tint, hot));
            lamp(lens + Vec3::Z * 1.6, 4.5, tint * (1.2 + 3.0 * down));
            let at = lens + Vec3::Z * 0.8;
            l.glows.push(Glow {
                from: at,
                to: at,
                size: LENS * 1.9,
                color: tint * (0.06 + 0.22 * hot),
            });
            parts.push(put(self.plaque, p.plaque.extend(0.0)));
        }

        // Nearly straight down, a little from the near edge, so everything has a side to it.
        let fov_y = 0.42f32;
        let far = p.high / 2.0 / (fov_y / 2.0).tan();
        let toy = Toy {
            camera: Camera {
                eye: Vec3::new(0.0, -0.14, 1.0).normalize() * far,
                target: Vec3::ZERO,
                fov_y,
                near: far * 0.3,
                far: far * 2.0,
            },
            sun_direction: Vec3::new(-0.62, 0.70, 1.0),
            sun: Vec3::new(1.10, 1.02, 0.92),
            sky: Vec3::new(0.46, 0.50, 0.62),
            background: srgb(0x0B0D13),
            floor: -1.0,
            fade: (-5.0, -6.0),
            focus: Vec3::ZERO,
            reach: p.wide.max(p.high) * 0.62,
            parts,
            balls: Vec::new(),
            overlay: None,
        };
        (toy, l)
    }
}
