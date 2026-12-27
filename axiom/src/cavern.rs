//! The rock, as one mesh: a sheet over the whole arena that stands proud of the ships' plane where
//! there is rock, and falls away behind it where there is none, so the ships fly in a cavern cut
//! open toward the camera. Its edge is exactly the outline the physics has. As in the original,
//! rock fades to black away from the cavern, lamps light the walls behind, and seams of ore glow.
//! The light that never moves is painted in here, once.

use std::collections::HashMap;

use gfg_toy::{Material, Mesh};
use glam::{Vec2, Vec3};

use crate::arena::{inside, Arena, Outline, WALL};

/// The sheet's squares, metres: for a computer, and for a phone, which has not the time for as many
/// nor the size to show them.
pub const FINE: f32 = 0.17;
pub const COARSE: f32 = 0.27;
/// How far behind the ships the back wall is, and how far in front the rock stands.
pub const BACK: f32 = -3.4;
const FRONT: f32 = 0.9;

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth noise, 0 to 1, a metre to a lump.
fn noise(p: Vec2) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let w = f * f * (3.0 - 2.0 * f);
    let at = |x: i32, y: i32| hash(i.x as i32 + x, i.y as i32 + y);
    let low = at(0, 0) + (at(1, 0) - at(0, 0)) * w.x;
    let high = at(0, 1) + (at(1, 1) - at(0, 1)) * w.x;
    low + (high - low) * w.y
}

/// Craggy noise, 0 to 1: sharp ridges, finer ones on them, slanted like split rock.
fn crags(p: Vec2) -> f32 {
    let p = Vec2::new(p.x + p.y * 0.45, p.y * 1.25 - p.x * 0.2);
    let mut sum = 0.0;
    let mut size = 0.55;
    let mut q = p * 0.42;
    for _ in 0..4 {
        let ridge = 1.0 - (noise(q) * 2.0 - 1.0).abs();
        sum += ridge * ridge * size;
        size *= 0.5;
        q = Vec2::new(q.x * 1.9 + q.y * 0.6, q.y * 1.9 - q.x * 0.6) + 7.3;
    }
    sum
}

/// 1 along the seams of ore, gone a hand's width to either side.
fn seam(p: Vec2) -> f32 {
    let line = |p: Vec2| {
        let bent = p * 0.30 + Vec2::new(noise(p * 0.8), noise(p * 0.8 + 31.0)) * 0.7;
        noise(bent) * 2.0 - 1.0
    };
    // How far away the line is, in metres, from how fast it is coming.
    let (here, e) = (line(p), 0.05);
    let slope = Vec2::new(line(p + Vec2::X * e) - here, line(p + Vec2::Y * e) - here) / e;
    let away = here.abs() / slope.length().max(0.12);
    let patch = ((noise(p * 0.13 + 50.0) - 0.50) * 7.0).clamp(0.0, 1.0);
    let thick = 0.10 + 0.16 * noise(p * 1.1 + 4.0);
    (-(away / thick).powi(2)).exp() * patch
}

/// How far toward the camera the rock is at `p`, `depth` into it (below 0: that far from it).
fn height(p: Vec2, depth: f32) -> f32 {
    if depth > 0.0 {
        let rise = 1.0 - (-depth * 3.2).exp();
        rise * (FRONT + 0.55 * (crags(p) - 0.5))
    } else {
        let fall = 1.0 - (depth * 1.35).exp();
        let rough = fall * (1.7 * (crags(p) - 0.45) + 0.7 * (noise(p * 0.21) - 0.5));
        BACK * fall + rough
    }
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

/// Colours are linear.
fn color(arena: &Arena, at: Vec3, normal: Vec3, depth: f32) -> Vec3 {
    let p = at.truncate();
    let grit = 0.72 + 0.5 * noise(p * 3.1) * noise(p * 1.3 + 9.0) + 0.16 * hash_at(p);
    let vein = noise(Vec2::new(
        p.x * 0.35 + p.y * 0.1,
        p.y * 1.6 + noise(p * 0.5) * 1.5,
    ));
    // Finer than this is the material's.
    let crag = 0.5 + 0.75 * crags(p);
    let mut lit = Vec3::ZERO;
    for l in &arena.lights {
        let to = l.at - at;
        let far = 1.0 - to.length() / l.reach;
        if far > 0.0 {
            let face = 0.2 + 0.8 * normal.dot(to.normalize()).max(0.0);
            lit += l.color * l.strength * 3.0 * far * far * face;
        }
    }
    let teal = Vec3::new(0.03, 0.85, 0.80) * (0.6 + 0.8 * noise(p * 2.0)) * seam(p);
    if depth > 0.0 {
        // Warm stone with a chipped, bright lip, gone to black a stride in: that it is solid
        // must be plain at a glance.
        let stone = mix(
            Vec3::new(0.30, 0.235, 0.18),
            Vec3::new(0.40, 0.29, 0.19),
            vein * 1.3 - 0.25,
        );
        let lip = (-depth * 9.0).exp();
        let shown = (-depth * 1.5).exp();
        stone * grit * crag * (0.35 + lit * 0.7 + 1.5 * lip) * shown + teal * shown * 0.5
    } else {
        // The wall behind: cold, dim, and darkest right under the lip.
        let stone = mix(
            Vec3::new(0.050, 0.060, 0.090),
            Vec3::new(0.095, 0.085, 0.095),
            vein * 1.3 - 0.25,
        );
        let under = 0.25 + 0.75 * (1.0 - (depth * 1.3).exp());
        stone * grit * crag * (0.24 + 0.62 * lit) * under + teal * 0.7
    }
}

fn hash_at(p: Vec2) -> f32 {
    hash((p.x * 40.0) as i32, (p.y * 40.0) as i32)
}

/// The rock's outside alone. A cavern is made of outlines laid over each other, and where one is
/// buried in the next there is no edge to see.
struct Skin<'a> {
    rocks: &'a [Outline],
    edges: Vec<(Vec2, Vec2)>,
}

impl Skin<'_> {
    fn of(arena: &Arena) -> Skin<'_> {
        /// Edges are looked at in pieces this long, this far to either side.
        const PIECE: f32 = 0.2;
        const ASIDE: f32 = 0.02;
        let mut skin = Skin {
            rocks: &arena.rocks,
            edges: Vec::new(),
        };
        let mut edges = Vec::new();
        for rock in &arena.rocks {
            for (a, b) in rock.iter().zip(rock.iter().cycle().skip(1)) {
                let aside = (*b - *a).perp().normalize_or_zero() * ASIDE;
                let pieces = (a.distance(*b) / PIECE).ceil().max(1.0) as usize;
                let at = |i: usize| a.lerp(*b, i as f32 / pieces as f32);
                let bare = |i: usize| {
                    let mid = (at(i) + at(i + 1)) / 2.0;
                    !(skin.solid(mid + aside) && skin.solid(mid - aside))
                };
                // Bare pieces in a row are one edge.
                let mut from = None;
                for i in 0..=pieces {
                    let shows = i < pieces && bare(i);
                    if shows && from.is_none() {
                        from = Some(i);
                    }
                    if let Some(start) = from.filter(|_| !shows) {
                        edges.push((at(start), at(i)));
                        from = None;
                    }
                }
            }
        }
        skin.edges = edges;
        skin
    }

    fn solid(&self, p: Vec2) -> bool {
        self.rocks.iter().any(|r| inside(r, p))
    }

    /// How far `p` is into the rock (above 0) or from it (below 0).
    fn depth(&self, p: Vec2) -> f32 {
        let away = self.edges.iter().map(|(a, b)| {
            let along = *b - *a;
            let t = (p - *a).dot(along) / along.length_squared().max(1e-12);
            p.distance_squared(*a + along * t.clamp(0.0, 1.0))
        });
        let near = away.fold(f32::INFINITY, f32::min).sqrt();
        near * if self.solid(p) { 1.0 } else { -1.0 }
    }
}

/// The whole sheet in squares of `cell`, `beyond` metres past the arena's own edge on every side.
pub fn mesh(arena: &Arena, beyond: f32, cell: f32) -> Mesh {
    let (box_low, box_high) = arena.bounds();
    // The rock does not end at the arena's edge: from there on out it is only ever deeper.
    let edge = |p: Vec2| WALL - (p - box_low).min(box_high - p).min_element();
    let (low, high) = (box_low - beyond, box_high + beyond);
    let size = ((high - low) / cell).ceil();
    let (across, down) = (size.x as usize + 1, size.y as usize + 1);
    let square = |i: usize| low + Vec2::new((i % across) as f32, (i / across) as f32) * cell;
    let skin = Skin::of(arena);
    let mut depths = Vec::with_capacity(across * down);
    let mut skip = 0usize;
    for i in 0..across * down {
        // Deep in, the depth only matters for being deep: go on from the last one known.
        if skip > 0 && i % across != 0 {
            skip -= 1;
            let last: f32 = depths[i - 1];
            depths.push(last - cell);
            continue;
        }
        let d = skin.depth(square(i)).max(edge(square(i)));
        skip = if d > 6.0 {
            ((d - 5.0) / cell) as usize
        } else {
            0
        };
        depths.push(d);
    }
    let heights: Vec<f32> = (0..across * down)
        .map(|i| height(square(i), depths[i]))
        .collect();
    let mut m = Mesh::new();
    for i in 0..across * down {
        let (x, y) = (i % across, i / across);
        let z = |x: usize, y: usize| heights[y * across + x];
        let slope = |a: f32, b: f32, steps: usize| (b - a) / (steps as f32 * cell);
        let (l, r) = (x.saturating_sub(1), (x + 1).min(across - 1));
        let (b, t) = (y.saturating_sub(1), (y + 1).min(down - 1));
        let normal = Vec3::new(
            -slope(z(l, y), z(r, y), r - l),
            -slope(z(x, b), z(x, t), t - b),
            1.0,
        )
        .normalize();
        corner(
            &mut m,
            arena,
            square(i).extend(heights[i]),
            normal,
            depths[i],
        );
    }
    let w = across as u32;
    let mut cuts = Cuts::default();
    for y in 0..down as u32 - 1 {
        for x in 0..w - 1 {
            let a = y * w + x;
            let square = [a, a + 1, a + w + 1, a + w];
            let solid = square.map(|i| depths[i as usize] > 0.0);
            if solid.iter().any(|s| *s != solid[0]) {
                cuts.split(&mut m, arena, &skin, square, &depths);
                continue;
            }
            // Split along the way that bends less, or ridges come out as saw teeth.
            let [a, b, c, d] = square;
            let h = |i: u32| heights[i as usize];
            if (h(a) - h(c)).abs() <= (h(b) - h(d)).abs() {
                m.indices.extend([a, b, c, a, c, d]);
            } else {
                m.indices.extend([a, b, d, b, c, d]);
            }
        }
    }
    m
}

fn corner(m: &mut Mesh, arena: &Arena, at: Vec3, normal: Vec3, depth: f32) -> u32 {
    let shade = color(arena, at, normal, depth);
    m.vertex(at, normal, at, (Material::Stone, shade))
}

/// Where the rock's edge crosses the sides of the sheet's squares. The sheet is cut there, so the
/// edge is a clean line, bright rock on one side of it and the dark behind on the other.
#[derive(Default)]
struct Cuts {
    /// By the two corners a side joins: the cut's corner in the rock, and in the open.
    made: HashMap<(u32, u32), [u32; 2]>,
}

impl Cuts {
    fn at(
        &mut self,
        m: &mut Mesh,
        arena: &Arena,
        skin: &Skin,
        (a, b): (u32, u32),
        depths: &[f32],
    ) -> [u32; 2] {
        let (a, b) = (a.min(b), a.max(b));
        *self.made.entry((a, b)).or_insert_with(|| {
            let (da, db) = (depths[a as usize], depths[b as usize]);
            let place = |i: u32| Vec3::from(m.vertices[i as usize].pos).truncate();
            let at = place(a).lerp(place(b), da / (da - db));
            // Toward the open, the way the rock's side faces.
            let e = FINE * 0.1;
            let up = |v: Vec2| skin.depth(at + v * e) - skin.depth(at - v * e);
            let out = -Vec2::new(up(Vec2::X), up(Vec2::Y)).normalize_or_zero();
            let normal = out.extend(0.45).normalize();
            [1.0, -1.0].map(|side| corner(m, arena, at.extend(0.0), normal, side * 1e-4))
        })
    }

    /// Lays one square the edge goes through, each side of the edge a fan of its own.
    fn split(
        &mut self,
        m: &mut Mesh,
        arena: &Arena,
        skin: &Skin,
        square: [u32; 4],
        depths: &[f32],
    ) {
        let solid = |i: u32| depths[i as usize] > 0.0;
        for (side, rock) in [(0, true), (1, false)] {
            let mut fan: Vec<u32> = Vec::with_capacity(6);
            for k in 0..4 {
                let (a, b) = (square[k], square[(k + 1) % 4]);
                if solid(a) == rock {
                    fan.push(a);
                }
                if solid(a) != solid(b) {
                    fan.push(self.at(m, arena, skin, (a, b), depths)[side]);
                }
            }
            for k in 1..fan.len().saturating_sub(1) {
                m.indices.extend([fan[0], fan[k], fan[k + 1]]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rock_meets_the_ships_plane_on_its_outline() {
        for p in [Vec2::ZERO, Vec2::new(4.0, -7.0)] {
            assert!(height(p, 0.0).abs() < 1e-6);
            assert!(height(p, 0.3) > 0.2 && height(p, -0.3) < -0.3);
            assert!(height(p, -4.0) < -1.5, "ships have room behind them");
        }
    }

    #[test]
    fn rocks_laid_over_each_other_are_one() {
        let laid = "rock 0 0 4 0 4 4 0 4\nrock 3 0 9 0 9 4 3 4\nstart 0 9\nball 0 8";
        let arena = Arena::read(laid).expect("an arena");
        let skin = Skin::of(&arena);
        for x in [2.5, 3.0, 3.5, 4.0, 4.5] {
            let depth = skin.depth(Vec2::new(x, 2.0));
            assert!((depth - 2.0).abs() < 0.1, "{x}: {depth}");
        }
        assert!((skin.depth(Vec2::new(2.0, 5.0)) + 1.0).abs() < 1e-3);
    }

    #[test]
    fn the_sheet_is_whole_and_not_too_big_for_a_phone() {
        let m = mesh(&Arena::round_one(), 4.0, FINE);
        assert!(m
            .vertices
            .iter()
            .all(|v| v.pos.iter().chain(&v.color).all(|n| n.is_finite())));
        assert!(m.indices.iter().all(|i| (*i as usize) < m.vertices.len()));
        assert!(m.bytes() < 9_000_000, "{}", m.bytes());
    }
}
