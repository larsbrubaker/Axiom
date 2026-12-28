//! The words over the picture while it is played: the clock, everyone's score, and who won; and
//! how words and buttons are drawn at all. The first screen's are `board`'s. Positions are the
//! widget's, y up from its foot.

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::Color;
use glam::Vec2;

use crate::board::{self, Room};
use crate::brief;
use crate::flight::HZ;
use crate::run::{Action, Session};
use crate::shown::ink;
use crate::wire::Stage;

pub const PAPER: Color = Color::rgba(0.88, 0.95, 1.0, 1.0);
pub const SHADE: Color = Color::rgba(0.02, 0.03, 0.06, 0.62);
pub const CYAN: Color = Color::rgba(0.42, 0.88, 1.0, 1.0);
pub const HOT: Color = Color::rgba(1.0, 0.76, 0.32, 1.0);
pub const INK: Color = Color::rgba(0.03, 0.05, 0.09, 1.0);

pub struct Button<A> {
    pub at: Vec2,
    pub size: Vec2,
    pub action: A,
    pub words: String,
    /// The one to press, or the one that is on.
    pub lit: bool,
    /// Its edge, if not the usual: a mission's medal.
    pub edge: Option<Color>,
}

impl<A> Button<A> {
    pub fn holds(&self, p: Vec2) -> bool {
        p.cmpge(self.at).all() && p.cmple(self.at + self.size).all()
    }

    pub fn draw(&self, ctx: &mut dyn DrawCtx, u: f32) {
        // No bigger than it was made for.
        let u = u.min(self.size.y / 38.0);
        let fill = if self.lit {
            CYAN.with_alpha(0.42)
        } else {
            SHADE
        };
        let edge = self.edge.unwrap_or(CYAN.with_alpha(0.8));
        plate(ctx, self.at, self.size, 9.0 * u, fill, edge);
        let middle = self.at + Vec2::new(self.size.x / 2.0, self.size.y / 2.0 - 5.5 * u);
        let most = self.size.x * 0.86;
        text(ctx, &self.words, middle.into(), 17.0 * u, most, PAPER);
    }
}

/// How big things are written on a screen of this size.
pub fn unit(size: Vec2) -> f32 {
    (size.min_element() / 420.0).clamp(0.75, 2.2)
}

/// The buttons there are: how to set the game up before it begins, and playing again after.
pub fn buttons(session: &Session, size: Vec2, room: Room) -> Vec<Button<Action>> {
    let online = session.net.online.is_some();
    if session.notice.is_some() {
        let u = unit(size);
        let one = Vec2::new(132.0, 40.0) * u;
        return vec![Button {
            at: Vec2::new((size.x - one.x) / 2.0, size.y * 0.5 - 100.0 * u),
            size: one,
            action: Action::Leave,
            words: "Leave".into(),
            lit: false,
            edge: None,
        }];
    }
    match session.stage() {
        Stage::Lobby => board::buttons(session, size, room),
        // The others did not wait for them to say.
        Stage::Play if online && room.touch && !session.hands.picked && !session.net.watching => {
            board::steer_row(size, unit(size), true)
        }
        // They would drift until it is over.
        Stage::Play if room.touch && session.is_without_tilt() && !session.net.watching => {
            board::steer_row(size, unit(size), false)
        }
        Stage::Play => Vec::new(),
        Stage::Over => {
            let u = unit(size);
            // Three fit across a phone.
            let one = Vec2::new((132.0 * u).min(size.x * 0.29), 40.0 * u);
            // A mission done leads on to the next.
            let next = (session.sim.rules().won).then(|| session.mode.next());
            let next = next.filter(|m| m.mission().is_some());
            let mut all = Vec::new();
            if online {
                all.push((Action::Docks, "Other games"));
            }
            all.push((Action::Again, "Play again"));
            all.extend(next.map(|m| (Action::Play(m), "Next mission")));
            let (n, apart) = (all.len() as f32, one.x + 14.0 * u);
            let left = (size.x - n * apart + 14.0 * u) / 2.0;
            let last = all.len() - 1;
            let button = |(i, (action, words)): (usize, (Action, &str))| Button {
                at: Vec2::new(left + i as f32 * apart, size.y * 0.5 - 88.0 * u),
                size: one,
                action,
                words: words.into(),
                lit: i == last,
                edge: None,
            };
            all.into_iter().enumerate().map(button).collect()
        }
    }
}

/// Written across `cx`, its foot at `y`, no wider than `most`.
pub fn text(
    ctx: &mut dyn DrawCtx,
    s: &str,
    (cx, y): (f32, f32),
    size: f32,
    most: f32,
    color: Color,
) {
    ctx.set_font_size(size.into());
    let wide = |ctx: &mut dyn DrawCtx| ctx.measure_text(s).map_or(0.0, |m| m.width as f32);
    let mut w = wide(ctx);
    if w > most {
        ctx.set_font_size((size * most / w).into());
        w = wide(ctx);
    }
    for (off, color) in [(size / 14.0, SHADE), (0.0, color)] {
        ctx.set_fill_color(color);
        ctx.fill_text(s, (cx - w / 2.0).into(), (y - off).into());
    }
}

pub fn plate(ctx: &mut dyn DrawCtx, at: Vec2, size: Vec2, r: f32, fill: Color, edge: Color) {
    let [x, y, w, h, r] = [at.x, at.y, size.x, size.y, r].map(f64::from);
    ctx.begin_path();
    ctx.rounded_rect(x, y, w, h, r);
    ctx.set_fill_color(fill);
    ctx.fill();
    ctx.begin_path();
    ctx.rounded_rect(x, y, w, h, r);
    ctx.set_stroke_color(edge);
    ctx.set_line_width(2.0);
    ctx.stroke();
}

pub fn draw(ctx: &mut dyn DrawCtx, session: &Session, size: Vec2, room: Room) {
    let u = unit(size);
    let (rules, mode) = (session.sim.rules(), session.mode);
    let cx = size.x / 2.0;
    if let Some((words, why)) = session.notice {
        let wide = size.x * 0.9;
        text(ctx, words, (cx, size.y * 0.5), 58.0 * u, wide, CYAN);
        let under = (cx, size.y * 0.5 - 34.0 * u);
        text(ctx, why, under, 18.0 * u, wide, PAPER);
        for b in buttons(session, size, room) {
            b.draw(ctx, u);
        }
        return;
    }
    let hurry = rules.running && rules.left <= 10 * HZ;
    let clock = brief::clock(rules.left);
    let red = Color::rgba(1.0, 0.42, 0.32, 1.0);
    let top = size.y - 40.0 * u;
    if session.stage() == Stage::Play {
        text(
            ctx,
            &clock,
            (cx, top),
            32.0 * u,
            size.x,
            if hurry { red } else { PAPER },
        );
        match mode.mission() {
            Some(mission) => brief::tally(ctx, session, mission, size, u),
            None => scores(ctx, session, size, u),
        }
        pointers(ctx, session, size, u);
        let late = "You came in the middle: you fly in the next game";
        let pick = match session.is_without_tilt() {
            true => "Motion is turned off. Pick Swipe or Stick",
            false => "Pick how you steer",
        };
        let ask = !buttons(session, size, room).is_empty();
        let words = session.net.watching.then_some(late);
        if let Some(words) = words.or(ask.then_some(pick)) {
            let at = (cx, size.y * 0.5 + if ask { 0.0 } else { -size.y * 0.44 });
            text(ctx, words, at, 18.0 * u, size.x * 0.9, PAPER);
        }
    }
    if let (true, Some(mission)) = (rules.is_over(), mode.mission()) {
        let (words, under, color) = brief::ending(session, mission);
        let wide = size.x * 0.9;
        text(ctx, &words, (cx, size.y * 0.5), 58.0 * u, wide, color);
        let at = (cx, size.y * 0.5 - 28.0 * u);
        text(ctx, &under, at, 18.0 * u, wide, PAPER);
    } else if rules.is_over() {
        let who = rules.leader();
        let words = who.map_or("A draw".to_string(), |w| match mode.is_teams() {
            true => format!("{} team wins", mode.name(w)),
            false => format!("{} wins", mode.name(w)),
        });
        let color = who.map_or(PAPER, |w| ink(mode, w));
        text(
            ctx,
            &words,
            (cx, size.y * 0.5),
            58.0 * u,
            size.x * 0.9,
            color,
        );
    } else if session.stage() == Stage::Lobby {
        board::draw(ctx, session, size, room);
    } else if let Some((words, side, age)) = &session.said {
        let grow = 1.0 + 0.5 * (1.0 - age * 6.0).max(0.0);
        let at = (cx, top - 40.0 * u);
        text(
            ctx,
            words,
            at,
            28.0 * u * grow,
            size.x * 0.9,
            ink(mode, *side),
        );
    } else if rules.is_between() {
        text(
            ctx,
            "Nobody's round",
            (cx, top - 40.0 * u),
            28.0 * u,
            size.x,
            PAPER,
        );
    } else if rules.ready > 0 {
        // Above what a friend who has yet to pick how to steer is asked.
        let up = if buttons(session, size, room).is_empty() {
            0.5
        } else {
            0.62
        };
        text(ctx, "Ready...", (cx, size.y * up), 40.0 * u, size.x, PAPER);
    } else if rules.is_paying() {
        let color = rules.owner.map_or(CYAN, |w| ink(mode, w));
        text(ctx, "Bonus!", (cx, top - 30.0 * u), 22.0 * u, size.x, color);
    }
    for b in buttons(session, size, room) {
        b.draw(ctx, u);
    }
    board::thumbs(ctx, session, size, room.touch);
}

/// A plate for each seat, along the top on either side of the clock.
fn scores(ctx: &mut dyn DrawCtx, session: &Session, size: Vec2, u: f32) {
    let (rules, mode) = (session.sim.rules(), session.mode);
    let seats = rules.scores.len();
    // Whose the ball is, or who is making off with a core.
    let has = |side: usize| match mode.is_teams() {
        true => (0..rules.lots.len()).any(|i| {
            let holder = session.sim.holder(i).map(|h| mode.side(h));
            rules.lots[i].side() != Some(side) && holder == Some(side)
        }),
        false => rules.owner == Some(side),
    };
    let gap = 8.0 * u;
    let one = Vec2::new(((size.x - 5.0 * gap) / 4.0).min(118.0 * u), 44.0 * u);
    // On an upright phone the clock needs the top row to itself.
    let room = size.x / 2.0 - 60.0 * u;
    let beside = seats.div_ceil(2) as f32 * (one.x + gap) <= room;
    let top = size.y - gap - one.y - if beside { 0.0 } else { 46.0 * u };
    for who in 0..seats {
        let x = if beside {
            let from_right = who % 2 == 1;
            let out = (who / 2) as f32 * (one.x + gap) + gap;
            if from_right {
                size.x - out - one.x
            } else {
                out
            }
        } else {
            let wide = seats as f32 * (one.x + gap) - gap;
            (size.x - wide) / 2.0 + who as f32 * (one.x + gap)
        };
        let color = ink(mode, who);
        let owns = has(who);
        // Out for now.
        let faint = if mode.is_teams() || rules.is_in(who) {
            1.0
        } else {
            0.35
        };
        let fill = if owns { color.with_alpha(0.55) } else { SHADE };
        let edge = color.with_alpha(faint);
        plate(ctx, Vec2::new(x, top), one, 7.0 * u, fill, edge);
        let cx = x + one.x / 2.0;
        let most = one.x * 0.88;
        let score = rules.scores[who].to_string();
        text(
            ctx,
            &score,
            (cx, top + 8.0 * u),
            21.0 * u,
            most,
            PAPER.with_alpha(faint),
        );
        let shade = if owns { PAPER } else { color };
        text(
            ctx,
            mode.name(who),
            (cx, top + 30.0 * u),
            10.5 * u,
            most,
            shade.with_alpha(faint),
        );
    }
}

/// What matters wherever it is: the cores, or what a mission wants next.
fn marks(session: &Session) -> Vec<(Vec2, Color)> {
    if let Some(mission) = session.mode.mission() {
        return brief::goals(session, mission);
    }
    let lots = session.sim.rules().lots.iter().enumerate();
    let side = |(i, lot): (usize, &crate::rules::Lot)| {
        let side = lot.side()?;
        Some((session.thing_at(i), ink(session.mode, side)))
    };
    lots.filter_map(side).collect()
}

/// At the picture's edge, which way one of those that is out of it lies.
fn pointers(ctx: &mut dyn DrawCtx, session: &Session, size: Vec2, u: f32) {
    let seen = session.camera().view_proj(size.x / size.y.max(1.0));
    // Clear of the scores along the top.
    let (low, high) = (
        Vec2::splat(26.0 * u),
        size - Vec2::new(26.0, if size.x > size.y { 78.0 } else { 124.0 }) * u,
    );
    for (at, color) in marks(session) {
        let at = seen.project_point3(at.extend(0.0));
        let at = (at.truncate() + 1.0) / 2.0 * size;
        if at.cmpge(Vec2::ZERO).all() && at.cmple(size).all() {
            continue;
        }
        let edge = at.clamp(low, high);
        let way = (at - edge).normalize_or(Vec2::X) * 15.0 * u;
        ctx.begin_path();
        ctx.circle(edge.x.into(), edge.y.into(), (20.0 * u).into());
        ctx.set_fill_color(SHADE);
        ctx.fill();
        let points = [
            way,
            way.perp() * 0.7 - way * 0.6,
            way.perp() * -0.7 - way * 0.6,
        ];
        ctx.begin_path();
        for (i, p) in points.map(|p| edge + p).into_iter().enumerate() {
            match i {
                0 => ctx.move_to(p.x.into(), p.y.into()),
                _ => ctx.line_to(p.x.into(), p.y.into()),
            }
        }
        ctx.close_path();
        ctx.set_fill_color(color);
        ctx.fill();
    }
}
