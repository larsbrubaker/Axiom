//! The words of a mission over the picture: how much is done and what was lost, which way to go
//! next, and at the end the medal and the time.

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::Color;
use glam::{Vec2, Vec3};

use crate::flight::HZ;
use crate::hud::{plate, text, CYAN, PAPER, SHADE};
use crate::mission::{Job, Medal, Mission, LANDED};
use crate::rules::What;
use crate::run::Session;
use crate::works;

fn color(c: Vec3) -> Color {
    Color::rgba(c.x, c.y, c.z, 1.0)
}

pub fn metal(medal: Medal) -> Color {
    color(gfg_scene::srgb(medal.rgb()).powf(1.0 / 2.2))
}

/// Ticks as minutes and seconds.
pub fn clock(ticks: u32) -> String {
    let left = ticks.div_ceil(HZ);
    format!("{}:{:02}", left / 60, left % 60)
}

/// What is counted, top left, and beside it, at the embers, how many more may land.
pub fn tally(ctx: &mut dyn DrawCtx, session: &Session, mission: &Mission, size: Vec2, u: f32) {
    let rules = session.sim.rules();
    let done = format!("{} / {}", rules.scores[0], mission.goal);
    let lost = format!("{} / {LANDED}", rules.lost);
    let mut plates = vec![(mission.count, done, CYAN)];
    if mission.job == Job::Embers {
        plates.push(("Landed", lost, color(works::tint(What::Ember))));
    }
    let gap = 8.0 * u;
    let one = Vec2::new(98.0, 44.0) * u;
    for (i, (name, count, edge)) in plates.into_iter().enumerate() {
        // On either side of the clock.
        let x = if i == 0 { gap } else { size.x - gap - one.x };
        let y = size.y - gap - one.y;
        plate(ctx, Vec2::new(x, y), one, 7.0 * u, SHADE, edge);
        let cx = x + one.x / 2.0;
        text(
            ctx,
            &count,
            (cx, y + 8.0 * u),
            21.0 * u,
            one.x * 0.88,
            PAPER,
        );
        text(ctx, name, (cx, y + 30.0 * u), 10.5 * u, one.x * 0.88, edge);
    }
}

/// Where to go next, for whoever cannot see it: where what is held is wanted, or what there is to
/// take hold of.
pub fn goals(session: &Session, mission: &Mission) -> Vec<(Vec2, Color)> {
    let rules = session.sim.rules();
    let arena = &session.arena;
    let held = (0..rules.lots.len()).find(|i| session.sim.holder(*i).is_some());
    let held = held.map(|i| rules.lots[i].what);
    let dark = |places: &[Vec2], from: usize| -> Vec<(Vec2, Color)> {
        let lit = rules.lit.iter().skip(from);
        let dark = places.iter().zip(lit).filter(|(_, lit)| !**lit);
        dark.map(|(at, _)| (*at, CYAN)).collect()
    };
    if mission.job == Job::Beacons {
        return dark(&arena.beacons, arena.sockets.len());
    }
    if held == Some(What::Cell) {
        return dark(&arena.sockets, 0);
    }
    if matches!(held, Some(What::Ram | What::Charge)) && mission.job != Job::Hunt {
        let gate = rules.gates.iter().position(|left| *left > 0);
        return gate.map_or(Vec::new(), |i| vec![(arena.gates[i].at, CYAN)]);
    }
    if mission.job == Job::Hunt {
        let beasts = rules.lots.iter().enumerate();
        let up = beasts.filter(|(_, l)| l.what == What::Boctopus && l.gone == 0);
        return up
            .map(|(i, l)| (session.thing_at(i), color(works::tint(l.what))))
            .collect();
    }
    if held.is_some() {
        let tint = color(works::drop_tint(session));
        return arena.drop.map(|at| (at, tint)).into_iter().collect();
    }
    let lots = rules.lots.iter().enumerate();
    let lots = lots.filter(|(_, l)| l.gone == 0 && l.what != What::Boctopus);
    lots.map(|(i, l)| (session.thing_at(i), color(works::tint(l.what))))
        .collect()
}

/// How it went: two lines and the colour of the first.
pub fn ending(session: &Session, mission: &Mission) -> (String, String, Color) {
    let rules = session.sim.rules();
    if !rules.won {
        let why = match mission.job {
            Job::Embers if rules.lost >= LANDED => "Too many landed",
            _ => "Out of time",
        };
        let count = mission.count.to_lowercase();
        let done = format!("{} of {} {count}", rules.scores[0], mission.goal);
        return (why.into(), done, PAPER);
    }
    let medal = mission.medal(rules.took);
    let best = session.best.get(&session.mode.number()).copied();
    let took = clock(rules.took);
    let mut under = match best {
        Some(best) if best < rules.took => format!("{took}   Best {}", clock(best)),
        _ => format!("{took}   Your best"),
    };
    let next = match medal {
        Medal::Gold => None,
        Medal::Silver => Some((Medal::Gold, mission.gold)),
        Medal::Bronze => Some((Medal::Silver, mission.silver)),
    };
    if let Some((medal, seconds)) = next {
        under += &format!("   {} is {}", medal.name(), clock(seconds * HZ));
    }
    (format!("{}!", medal.name()), under, metal(medal))
}
