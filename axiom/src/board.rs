//! The first screen: the game's name over the docks, how to play, how to set it up, and on a
//! screen worth sharing the code a phone scans to fly.

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::Color;
use gfg_drive::Steer;
use glam::Vec2;

use crate::brief::metal;
use crate::crew::Pilot;
use crate::hud::{plate, text, unit, Button, CYAN, INK, PAPER, SHADE};
use crate::mission::{Mission, MISSIONS};
use crate::mode::Mode;
use crate::party::Party;
use crate::run::{Action, Session};

/// How far up the picture the words and buttons begin, clear of the docks.
const NAMED: f32 = 0.56;

pub const STEERS: [(Steer, &str, &str); 3] = [
    (
        Steer::Tilt,
        "Tilt",
        "Lean the phone to fly. Touch anywhere to grab.",
    ),
    (
        Steer::Swipe,
        "Swipe",
        "Swipe to fly. Press the button to grab.",
    ),
    (
        Steer::Stick,
        "Stick",
        "Drag a thumb to fly. Press the button to grab.",
    ),
];

/// What of the screen the picture needs told: fingers steer it, or phones may join.
#[derive(Clone, Copy)]
pub struct Room<'a> {
    pub touch: bool,
    pub party: Option<&'a Party>,
}

/// How big this screen's words are: a wide one has less height for them.
fn scale(size: Vec2) -> f32 {
    unit(size) * if size.x > size.y { 0.84 } else { 1.0 }
}

/// How the rows are spaced, and how big the name over them is.
struct Rows {
    lead: f32,
    high: f32,
    gap: f32,
    name: f32,
}

/// A wide screen has less height for them.
fn spacing(session: &Session, size: Vec2, touch: bool, u: f32) -> Rows {
    /// The least a thumb can hit, and how near the next may be.
    const THUMB: (f32, f32) = (34.0, 6.0);
    let (lead, high, gap, name) = match session.mode.mission() {
        Some(_) if size.x > size.y => (22.0, 38.0, 10.0, 40.0),
        _ => (26.0, 40.0, 12.0, 46.0),
    };
    Rows {
        lead: lead * u,
        high: (high * u).max(if touch { THUMB.0 } else { 0.0 }),
        gap: (gap * u).max(if touch { THUMB.1 } else { 0.0 }),
        name: name * u,
    }
}

/// Where the words go: their middle, how wide they may be, and the code's square if there is one.
struct Places {
    cx: f32,
    wide: f32,
    foot: f32,
    /// How far up they may go.
    top: f32,
    code: Option<(Vec2, f32)>,
}

fn places(size: Vec2, room: Room, u: f32) -> Places {
    let whole = Places {
        cx: size.x / 2.0,
        wide: size.x * 0.92,
        foot: size.y * NAMED + 8.0 * u,
        top: size.y - 4.0 * u,
        code: None,
    };
    if room.party.is_none() {
        return whole;
    }
    let edge = 20.0 * u;
    if size.x > size.y {
        let side = (size.y * 0.35).min(size.x * 0.26);
        let at = Vec2::new(edge * 1.6, size.y - edge * 1.2 - side);
        let left = at.x + side + edge;
        Places {
            cx: (left + size.x) / 2.0,
            wide: size.x - left - edge,
            code: Some((at, side)),
            ..whole
        }
    } else {
        let side = (size.x * 0.45).min(size.y * 0.19);
        let at = Vec2::new((size.x - side) / 2.0, size.y - edge * 0.8 - side);
        Places {
            foot: whole.foot - 24.0 * u,
            // Clear of the words under the code.
            top: at.y - 26.0 * u,
            code: Some((at, side)),
            ..whole
        }
    }
}

pub fn buttons(session: &Session, size: Vec2, room: Room) -> Vec<Button<Action>> {
    layout(session, size, room).0
}

/// Where the line on how to play goes, and the name over it, above these buttons.
fn heading(all: &[Button<Action>], p: &Places, r: &Rows, u: f32) -> (f32, f32) {
    let above = all.iter().map(|b| b.at.y + b.size.y).fold(p.foot, f32::max);
    let y = above + r.gap + 6.0 * u;
    (y, y + r.name * 0.56)
}

/// The buttons, and how big everything is: as big as fits, whatever the screen's shape.
fn layout(session: &Session, size: Vec2, room: Room) -> (Vec<Button<Action>>, f32) {
    let mut u = scale(size);
    loop {
        let all = buttons_at(session, size, room, u);
        let (p, r) = (places(size, room, u), spacing(session, size, room.touch, u));
        let (_, name) = heading(&all, &p, &r, u);
        if name + r.name * 0.74 <= p.top || u < 0.3 {
            return (all, u);
        }
        u *= 0.96;
    }
}

fn buttons_at(session: &Session, size: Vec2, room: Room, u: f32) -> Vec<Button<Action>> {
    if session.given.is_some() {
        return Vec::new();
    }
    let setup = session.setup;
    let several = if setup.bots == 1 { "" } else { "s" };
    let rivals = (
        Action::Bots,
        format!("{} rival{several}", setup.bots),
        false,
    );
    // Two sides are always full: there it is which to be on. The last person here changes.
    let last = Pilot::Here(setup.people.max(1) - 1);
    let pilots = session.crew.pilots.iter();
    let change = match pilots.clone().position(|p| *p == last) {
        // The missions have a grid of their own, in place of the games.
        _ if session.mode.mission().is_some() => {
            Some((Action::Play(Mode::default()), "Games".into(), false))
        }
        _ if !session.mode.is_teams() => Some(rivals),
        Some(ship) => {
            let words = match setup.people {
                1 => format!("{} side", session.mode.name(session.mode.side(ship))),
                _ => {
                    let first = pilots.clone().position(|p| *p == Pilot::Here(0));
                    let with = first.is_some_and(|f| f % 2 == ship % 2);
                    if with { "Together" } else { "Against" }.into()
                }
            };
            Some((Action::Side(ship), words, false))
        }
        None => None,
    };
    let modes: Vec<_> = (Mode::GAMES.into_iter().chain([Mode::Mine(0)]))
        .filter(|_| session.mode.mission().is_none())
        .map(|m| (Action::Play(m), m.short().to_string(), m == session.mode))
        .collect();
    let steers = STEERS.map(|(steer, name, _)| {
        let on = session.hands.picked && session.hands.steer() == steer;
        (Action::Steer(steer), name.to_string(), on)
    });
    // From the lowest row up.
    let first: Vec<(Action, String, bool)> = if session.waiting {
        vec![(Action::Again, "Start".into(), true)]
    } else if room.touch {
        steers.to_vec()
    } else {
        vec![(Action::People, format!("{} here", setup.people), false)]
    };
    let mut rows = match room.touch && !session.waiting && size.x < size.y {
        true => vec![first, change.into_iter().collect()],
        false => vec![first.into_iter().chain(change).collect::<Vec<_>>()],
    };
    let p = places(size, room, u);
    // On one row if they can be read on it.
    let across = if p.wide > modes.len() as f32 * 92.0 * u {
        modes.len()
    } else {
        3
    };
    rows.extend(modes.chunks(across.max(1)).rev().map(<[_]>::to_vec));
    let Rows {
        lead, high, gap, ..
    } = spacing(session, size, room.touch, u);
    let mut out = Vec::new();
    for (row, all) in rows.into_iter().enumerate() {
        let n = all.len() as f32;
        let one = Vec2::new((132.0 * u).min((p.wide + gap) / n - gap), high);
        let left = p.cx - (n * (one.x + gap) - gap) / 2.0;
        let y = p.foot + lead + row as f32 * (one.y + gap);
        for (i, (action, words, lit)) in all.into_iter().enumerate() {
            out.push(Button {
                at: Vec2::new(left + i as f32 * (one.x + gap), y),
                size: one,
                action,
                words,
                lit,
                edge: None,
            });
        }
    }
    if session.mode.mission().is_some() {
        let above = out.iter().map(|b| b.at.y + b.size.y).fold(p.foot, f32::max);
        out.extend(missions(
            session,
            (p.cx, above + gap),
            p.wide,
            (u, high * 1.15, gap),
        ));
    }
    out
}

/// Every mission by its number, edged with the medal it has been done for: any can be picked.
/// `foot` is the middle of the lowest row's foot.
fn missions(
    session: &Session,
    foot: (f32, f32),
    wide: f32,
    (u, high, gap): (f32, f32, f32),
) -> Vec<Button<Action>> {
    let all = MISSIONS.len();
    let across = if wide > all as f32 * (48.0 * u).max(44.0) {
        all
    } else {
        all / 2
    };
    let rows = all.div_ceil(across);
    let one = Vec2::new(
        ((wide + gap) / across as f32 - gap).min((60.0 * u).max(46.0)),
        high,
    );
    let left = foot.0 - (across as f32 * (one.x + gap) - gap) / 2.0;
    let button = |(i, mission): (usize, &Mission)| {
        let mode = Mode::Mine(i as u8);
        let (row, column) = (rows - 1 - i / across, i % across);
        let best = session.best.get(&mode.number());
        Button {
            at: Vec2::new(
                left + column as f32 * (one.x + gap),
                foot.1 + row as f32 * (one.y + gap),
            ),
            size: one,
            action: Action::Play(mode),
            words: (i + 1).to_string(),
            lit: mode == session.mode,
            edge: best.map(|took| metal(mission.medal(*took))),
        }
    };
    MISSIONS.iter().enumerate().map(button).collect()
}

pub fn draw(ctx: &mut dyn DrawCtx, session: &Session, size: Vec2, room: Room) {
    let (all, u) = layout(session, size, room);
    let (p, r) = (places(size, room, u), spacing(session, size, room.touch, u));
    let (y, title) = heading(&all, &p, &r, u);
    text(ctx, session.mode.how(), (p.cx, y), 16.0 * u, p.wide, PAPER);
    let name = session.mode.title();
    text(ctx, name, (p.cx, title), r.name, p.wide, CYAN);
    let phones = session.crew.phones.len();
    let hint = match (session.waiting, room.touch, session.setup.people) {
        (true, ..) if phones == 1 => "1 phone in. Its engine is lit: press Start.".to_string(),
        (true, ..) if phones > crate::crew::SHIPS => {
            format!("{phones} phones in, and four ships. The rest fly when one is free.")
        }
        (true, ..) => format!("{phones} phones in. Press Start on any of them."),
        (_, true, _) if !session.hands.picked => "Pick how you steer.".into(),
        (_, true, _) if session.hands.tilt_silent() => "Tap once to turn tilt on.".into(),
        (_, true, _) => STEERS
            .iter()
            .find(|s| s.0 == session.hands.steer())
            .map_or(String::new(), |s| s.2.into()),
        (.., 1) => "WASD flies. Space grabs; hold it to wind up, let go to throw.".into(),
        _ => {
            let name = |i: usize| {
                let mut pilots = session.crew.pilots.iter();
                let ship = pilots.position(|p| *p == Pilot::Here(i));
                session.mode.name(ship.unwrap_or(i))
            };
            let (one, two) = (name(0), name(1));
            format!("{one}: WASD and Space.   {two}: arrows and Enter.")
        }
    };
    text(ctx, &hint, (p.cx, p.foot), 14.0 * u, p.wide, PAPER);
    if let (Some(square), Some(party)) = (p.code, room.party) {
        code(ctx, square, party, u);
    }
}

fn code(ctx: &mut dyn DrawCtx, (at, side): (Vec2, f32), party: &Party, u: f32) {
    let middle = at + Vec2::splat(side / 2.0);
    let card = Vec2::splat(side + 10.0 * u);
    let fill = if party.is_open() { PAPER } else { SHADE };
    plate(ctx, middle - card / 2.0, card, 8.0 * u, fill, CYAN);
    let below = at.y - 20.0 * u;
    if !party.is_open() {
        let most = side * 0.9;
        let (one, two) = ("Opening a room...", "Phones need the internet");
        text(ctx, one, middle.into(), 13.0 * u, most, PAPER);
        let under = (middle.x, middle.y - 18.0 * u);
        text(ctx, two, under, 10.0 * u, most, PAPER);
        return;
    }
    // Four squares of light all round, as cameras expect. Whole pixels, so none shows a seam.
    let n = party.code.size;
    let one = (side / (n + 6) as f32).floor().max(1.0);
    let left = (middle.x - one * n as f32 / 2.0).round();
    let top = (middle.y + one * n as f32 / 2.0).round();
    ctx.set_fill_color(INK);
    ctx.begin_path();
    for y in 0..n {
        for x in (0..n).filter(|x| party.code.is_dark(*x, y)) {
            let (x, y) = (left + x as f32 * one, top - (y + 1) as f32 * one);
            ctx.rect(x.into(), y.into(), one.into(), one.into());
        }
    }
    ctx.fill();
    let words = "Scan to fly by phone";
    text(ctx, words, (middle.x, below), 13.0 * u, side * 1.1, PAPER);
}

/// The corner button and the thumb's stick, on a touch screen that steers with them.
pub fn thumbs(ctx: &mut dyn DrawCtx, session: &Session, size: Vec2, touch: bool) {
    let mut round = |(x, y): (f64, f64), r: f64, color: Color| {
        ctx.begin_path();
        ctx.circle(x, y, r);
        ctx.set_fill_color(color);
        ctx.fill();
    };
    let hands = &session.hands;
    if let Some(pose) = hands.stick() {
        round(pose.centre, pose.radius, CYAN.with_alpha(0.16));
        round(pose.knob, pose.radius * 0.45, CYAN.with_alpha(0.45));
    }
    if touch && hands.picked && hands.steer() != Steer::Tilt {
        let (at, r) = crate::hands::corner(size);
        let (at, r) = ((at.x.into(), at.y.into()), f64::from(r));
        let on = if hands.pressed() { 0.6 } else { 0.25 };
        round(at, r, CYAN.with_alpha(0.16));
        round(at, r * 0.78, CYAN.with_alpha(on));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_a_screen_of_any_shape() {
        // Nobody answers there: the code is drawn the same.
        let party = Party::open("http://127.0.0.1:9", "/play/axiom/").expect("a room");
        for mode in Mode::all() {
            let mut session = Session::default();
            session.act(Action::Play(mode));
            for (x, y) in [
                (390.0, 844.0),
                (390.0, 664.0),
                (320.0, 568.0),
                (667.0, 320.0),
                (844.0, 390.0),
                (975.0, 1127.0),
                (1000.0, 1000.0),
                (1000.0, 562.0),
                (2560.0, 1080.0),
            ] {
                let size = Vec2::new(x, y);
                for party in [None, Some(&party)] {
                    let touch = party.is_none();
                    let room = Room { touch, party };
                    let (all, u) = layout(&session, size, room);
                    assert!(u > 0.4, "{mode:?} at {size} is tiny: {u}");
                    let p = places(size, room, u);
                    for (i, b) in all.iter().enumerate() {
                        let end = b.at + b.size;
                        let small = b.size.cmplt(Vec2::new(40.0, 33.0)).any();
                        assert!(!touch || !small, "{mode:?} {size}: {} for a thumb", b.size);
                        assert!(
                            b.at.x >= 0.0 && end.x <= x && end.y < p.top,
                            "{mode:?} {size}"
                        );
                        let over = |o: &Button<Action>| {
                            b.at.cmplt(o.at + o.size).all() && o.at.cmplt(end).all()
                        };
                        assert!(
                            !all[i + 1..].iter().any(over),
                            "{mode:?} {size}: two overlap"
                        );
                    }
                }
            }
        }
    }
}
