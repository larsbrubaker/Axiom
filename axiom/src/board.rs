//! The first screen: the game's name over the docks, how to play, how to set it up, and on a
//! screen worth sharing the code a phone scans to fly.

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::Color;
use gfg_drive::Steer;
use gfg_pad::qr::QrCode;
use gfg_toy::gauge;
use glam::Vec2;

use crate::brief::metal;
use crate::crew::Pilot;
use crate::hud::{plate, text, unit, Button, CYAN, HOT, INK, PAPER, SHADE};
use crate::mission::{Mission, MISSIONS};
use crate::mode::Mode;
use crate::run::{Action, Session};
use crate::wire::Stage;

/// How far up the picture the words and buttons begin, clear of the docks.
const NAMED: f32 = 0.56;

pub const STEERS: [(Steer, &str, &str); 3] = [
    (
        Steer::Tilt,
        "Tilt",
        "Lean to fly, touch to grab. Tap the dial to recenter.",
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

/// What of the screen the picture needs told: fingers steer it, or others may join through it.
#[derive(Clone, Copy)]
pub struct Room<'a> {
    pub touch: bool,
    pub door: Option<Door<'a>>,
}

/// The way into the room this screen has open.
#[derive(Clone, Copy)]
pub struct Door<'a> {
    /// What a phone's camera reads.
    pub code: &'a QrCode,
    /// Whether it can be found now.
    pub open: bool,
    /// What scanning it does.
    pub words: &'static str,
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
    if room.door.is_none() {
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
    let online = session.net.online;
    // Two sides are always full: there it is which to be on. The last person here changes.
    let last = match online {
        Some(color) => Pilot::Phone(color),
        None => Pilot::Here(setup.people.max(1) - 1),
    };
    let pilots = session.crew.pilots.iter();
    let change = match pilots.clone().position(|p| *p == last) {
        // The missions have a grid of their own, in place of the games.
        _ if session.mode.mission().is_some() => {
            Some((Action::Play(Mode::default()), "Games".into(), false))
        }
        _ if !session.mode.is_teams() => Some(rivals),
        Some(ship) => {
            let words = match setup.people {
                n if n == 1 || online.is_some() => {
                    format!("{} side", session.mode.name(session.mode.side(ship)))
                }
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
    let asks = online.is_some() && room.touch && !session.hands.picked;
    let modes: Vec<_> = (Mode::GAMES.into_iter().chain([Mode::Mine(0)]))
        .filter(|_| session.mode.mission().is_none() && !asks)
        .map(|m| (Action::Play(m), m.short().to_string(), m == session.mode))
        .collect();
    let steers = STEERS.map(|(steer, name, _)| {
        let on = session.hands.picked && session.hands.steer() == steer;
        (Action::Steer(steer), name.to_string(), on)
    });
    let friends = (session.meets && !session.waiting && online.is_none())
        .then(|| (Action::Friends, "Friends online".to_string(), false));
    // With friends there is no room for all the ways to steer: the one that is on leads to the next.
    let on = STEERS
        .iter()
        .position(|s| s.0 == session.hands.steer())
        .unwrap_or(0);
    let other = (online.is_some() && room.touch).then(|| {
        let next = STEERS[(on + 1) % STEERS.len()].0;
        (Action::Steer(next), STEERS[on].1.to_string(), false)
    });
    let change = change.into_iter().chain(friends).chain(other);
    // From the lowest row up.
    let first: Vec<(Action, String, bool)> = if asks {
        steers.to_vec()
    } else if online.is_some() {
        vec![
            (Action::Again, "Start".into(), true),
            (Action::Send, "Send the link".into(), false),
            (Action::Leave, "Leave".into(), false),
        ]
    } else if session.waiting {
        vec![(Action::Again, "Start".into(), true)]
    } else if room.touch {
        steers.to_vec()
    } else {
        vec![(Action::People, format!("{} here", setup.people), false)]
    };
    let upright = room.touch && size.x < size.y;
    let mut rows = match upright && (!session.waiting || online.is_some()) {
        // One thing at a time: first how they steer.
        _ if asks => vec![vec![(Action::Leave, "Leave".into(), false)], first],
        true => vec![first, change.collect()],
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
    if session.mode.mission().is_some() && !asks {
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

/// How to steer, across the middle: for a friend whose game began before they said, or, without
/// tilt, for someone who can't have it.
pub fn steer_row(size: Vec2, u: f32, tilt: bool) -> Vec<Button<Action>> {
    let ways = STEERS.iter().filter(|s| tilt || s.0 != Steer::Tilt);
    let gap = 12.0 * u;
    let one = Vec2::new(
        (132.0 * u).min((size.x * 0.92 + gap) / 3.0 - gap),
        (44.0 * u).max(40.0),
    );
    let n = ways.clone().count() as f32;
    let left = (size.x - n * (one.x + gap) + gap) / 2.0;
    let button = |(i, (steer, name, _)): (usize, &(Steer, &str, &str))| Button {
        at: Vec2::new(left + i as f32 * (one.x + gap), size.y * 0.5 - 60.0 * u),
        size: one,
        action: Action::Steer(*steer),
        words: name.to_string(),
        lit: false,
        edge: None,
    };
    ways.enumerate().map(button).collect()
}

/// What to say to someone who waits in the docks with friends.
fn gathered(session: &Session) -> String {
    let people = session.setup.people;
    let ship = session
        .mine()
        .map(|i| session.mode.name(session.mode.side(i)));
    match (session.sent, people, ship) {
        (true, ..) => "Link copied. Send it to your friends.".into(),
        (_, 0 | 1, _) => "Send your friends the link. Up to four can fly.".into(),
        (_, n, Some(ship)) => format!("{n} players in. You are {ship}. Any of you can start."),
        (_, n, None) => format!("{n} players in. Any of you can start."),
    }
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
        // With friends one button leads to the next way, and says the one that is on.
        (_, true, _) if session.is_without_tilt() && session.net.online.is_some() => {
            "Motion is turned off. Press Tilt to steer another way.".into()
        }
        (_, true, _) if session.is_without_tilt() => {
            "Motion is turned off. Pick Swipe or Stick.".into()
        }
        (_, true, _) if session.net.online.is_some() && !session.hands.picked => {
            "Pick how you steer.".into()
        }
        (true, ..) if session.net.online.is_some() => gathered(session),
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
    let refused = room.touch && session.is_without_tilt();
    let color = if refused { HOT } else { PAPER };
    text(ctx, &hint, (p.cx, p.foot), 14.0 * u, p.wide, color);
    if let (Some(square), Some(door)) = (p.code, room.door) {
        code(ctx, square, door, u);
    }
}

fn code(ctx: &mut dyn DrawCtx, (at, side): (Vec2, f32), door: Door, u: f32) {
    let middle = at + Vec2::splat(side / 2.0);
    let card = Vec2::splat(side + 10.0 * u);
    let fill = if door.open { PAPER } else { SHADE };
    plate(ctx, middle - card / 2.0, card, 8.0 * u, fill, CYAN);
    let below = at.y - 20.0 * u;
    if !door.open {
        let most = side * 0.9;
        let (one, two) = ("Opening a room...", "Phones need the internet");
        text(ctx, one, middle.into(), 13.0 * u, most, PAPER);
        let under = (middle.x, middle.y - 18.0 * u);
        text(ctx, two, under, 10.0 * u, most, PAPER);
        return;
    }
    // Four squares of light all round, as cameras expect. Whole pixels, so none shows a seam.
    let n = door.code.size;
    let one = (side / (n + 6) as f32).floor().max(1.0);
    let left = (middle.x - one * n as f32 / 2.0).round();
    let top = (middle.y + one * n as f32 / 2.0).round();
    ctx.set_fill_color(INK);
    ctx.begin_path();
    for y in 0..n {
        for x in (0..n).filter(|x| door.code.is_dark(*x, y)) {
            let (x, y) = (left + x as f32 * one, top - (y + 1) as f32 * one);
            ctx.rect(x.into(), y.into(), one.into(), one.into());
        }
    }
    ctx.fill();
    text(
        ctx,
        door.words,
        (middle.x, below),
        13.0 * u,
        side * 1.1,
        PAPER,
    );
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
    // From the dock on: there a lean is what sets off.
    let flies = session.stage() != Stage::Over && !session.net.watching;
    if let Some(l) = hands.lean().filter(|_| touch && flies) {
        // A tap on it is gfg-drive's to answer.
        let (at, r) = crate::hands::dial(size);
        gauge::dial(
            ctx,
            at.as_dvec2().into(),
            r.into(),
            (l.x, l.y),
            l.level,
            CYAN,
        );
        return;
    }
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

    /// Every picture's shape there might be.
    const SHAPES: [(f32, f32); 9] = [
        (390.0, 844.0),
        (390.0, 664.0),
        (320.0, 568.0),
        (667.0, 320.0),
        (844.0, 390.0),
        (975.0, 1127.0),
        (1000.0, 1000.0),
        (1000.0, 562.0),
        (2560.0, 1080.0),
    ];

    /// Whether all of the first screen can be read and pressed, and nothing is over anything.
    fn fits(session: &Session, size: Vec2, room: Room) {
        let mode = session.mode;
        let (all, u) = layout(session, size, room);
        assert!(u > 0.4, "{mode:?} at {size} is tiny: {u}");
        let p = places(size, room, u);
        for (i, b) in all.iter().enumerate() {
            let end = b.at + b.size;
            let small = b.size.cmplt(Vec2::new(40.0, 33.0)).any();
            assert!(
                !room.touch || !small,
                "{mode:?} {size}: {} for a thumb",
                b.size
            );
            assert!(
                b.at.x >= 0.0 && end.x <= size.x && end.y < p.top,
                "{mode:?} {size}"
            );
            let over =
                |o: &Button<Action>| b.at.cmplt(o.at + o.size).all() && o.at.cmplt(end).all();
            assert!(
                !all[i + 1..].iter().any(over),
                "{mode:?} {size}: two overlap"
            );
        }
    }

    #[test]
    fn everything_fits_a_screen_of_any_shape() {
        let code = QrCode::encode("https://a.example/play/axiom/?friend=ABC234").unwrap();
        let door = Door {
            code: &code,
            open: true,
            words: "Scan to join",
        };
        for mode in Mode::all() {
            let mut session = Session {
                meets: true,
                ..Session::default()
            };
            session.act(Action::Play(mode));
            let mut friends = Session::default();
            friends.net.become_host(0);
            friends.act(Action::Play(mode));
            gfg_net::Game::lobby(&mut friends, &[0, 1]);
            let mut picked = Session::default();
            picked.net.become_host(0);
            picked.act(Action::Play(mode));
            gfg_net::Game::lobby(&mut picked, &[0, 1]);
            picked.hands.picked = true;
            for (x, y) in SHAPES {
                for session in [&session, &friends, &picked] {
                    for door in [None, Some(door)] {
                        let touch = door.is_none();
                        fits(session, Vec2::new(x, y), Room { touch, door });
                    }
                }
            }
        }
    }

    #[test]
    fn whoever_is_refused_tilt_has_a_button_to_another_way() {
        let room = Room {
            touch: true,
            door: None,
        };
        let refuse = |s: &mut Session| {
            s.act(Action::Steer(Steer::Tilt));
            s.hands.refused = true;
        };
        let leads_on = |s: &Session| {
            let ways = [Steer::Swipe, Steer::Stick].map(Action::Steer);
            SHAPES.iter().all(|size| {
                let all = crate::hud::buttons(s, Vec2::from(*size), room);
                all.iter().any(|b| ways.contains(&b.action))
            })
        };
        let mut alone = Session::default();
        refuse(&mut alone);
        assert!(alone.is_without_tilt() && leads_on(&alone), "in the docks");

        let mut friends = Session::default();
        friends.net.become_host(0);
        gfg_net::Game::lobby(&mut friends, &[0, 1]);
        refuse(&mut friends);
        assert!(
            friends.is_without_tilt() && leads_on(&friends),
            "with friends"
        );

        friends.act(Action::Again);
        refuse(&mut friends);
        assert_eq!(friends.stage(), Stage::Play);
        assert!(leads_on(&friends), "flying");

        // Phones fly now: this screen has nothing to ask.
        alone.gather(&[0]);
        assert!(!alone.is_without_tilt());
    }
}
