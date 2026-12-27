//! The words over the picture: the clock, everyone's score, how to play until someone moves, and
//! who won. Positions are the widget's, y up from its foot.

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::Color;
use glam::Vec2;

use crate::flight::HZ;
use crate::run::{ink, Action, Session, NAMES};

/// How far up the picture the first screen's words and buttons are, clear of the docks.
const NAMED: f32 = 0.56;
const PAPER: Color = Color::rgba(0.88, 0.95, 1.0, 1.0);
const SHADE: Color = Color::rgba(0.02, 0.03, 0.06, 0.62);
const CYAN: Color = Color::rgba(0.42, 0.88, 1.0, 1.0);

pub struct Button {
    pub at: Vec2,
    pub size: Vec2,
    pub action: Action,
    pub words: String,
}

impl Button {
    pub fn holds(&self, p: Vec2) -> bool {
        p.cmpge(self.at).all() && p.cmple(self.at + self.size).all()
    }
}

/// How big things are written on a screen of this size.
fn unit(size: Vec2) -> f32 {
    (size.min_element() / 420.0).clamp(0.75, 2.2)
}

/// The buttons there are: how to set the game up before it begins, and playing again after.
pub fn buttons(session: &Session, size: Vec2) -> Vec<Button> {
    let u = unit(size);
    let rules = session.sim.rules();
    let words: Vec<(Action, String)> = if rules.is_over() {
        vec![(Action::Again, "Play again".into())]
    } else if !rules.running && session.given.is_none() {
        let people = session.setup.people;
        let bots = session.setup.bots;
        vec![
            (Action::People, format!("{people} here")),
            (
                Action::Bots,
                format!("{bots} rival{}", if bots == 1 { "" } else { "s" }),
            ),
        ]
    } else {
        Vec::new()
    };
    let (one, gap) = (Vec2::new(132.0, 40.0) * u, 12.0 * u);
    let wide = words.len() as f32 * (one.x + gap) - gap;
    let y = if rules.is_over() {
        size.y * 0.5 - 88.0 * u
    } else {
        size.y * NAMED + 34.0 * u
    };
    words
        .into_iter()
        .enumerate()
        .map(|(i, (action, words))| Button {
            at: Vec2::new((size.x - wide) / 2.0 + i as f32 * (one.x + gap), y),
            size: one,
            action,
            words,
        })
        .collect()
}

/// Written across `cx`, its foot at `y`, no wider than `most`.
fn text(ctx: &mut dyn DrawCtx, s: &str, (cx, y): (f32, f32), size: f32, most: f32, color: Color) {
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

fn plate(ctx: &mut dyn DrawCtx, at: Vec2, size: Vec2, r: f32, fill: Color, edge: Color) {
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

pub fn draw(ctx: &mut dyn DrawCtx, session: &Session, size: Vec2, touch: bool) {
    let u = unit(size);
    let rules = session.sim.rules();
    let cx = size.x / 2.0;
    let left = rules.left.div_ceil(HZ);
    let hurry = rules.running && left <= 10;
    let clock = format!("{}:{:02}", left / 60, left % 60);
    let red = Color::rgba(1.0, 0.42, 0.32, 1.0);
    let top = size.y - 40.0 * u;
    if rules.running {
        text(
            ctx,
            &clock,
            (cx, top),
            32.0 * u,
            size.x,
            if hurry { red } else { PAPER },
        );
        scores(ctx, session, size, u);
    }
    if rules.is_over() {
        let who = rules.leader();
        let words = who.map_or("A draw".to_string(), |w| format!("{} wins", NAMES[w]));
        let color = who.map_or(PAPER, ink);
        text(
            ctx,
            &words,
            (cx, size.y * 0.5),
            58.0 * u,
            size.x * 0.9,
            color,
        );
    } else if !rules.running {
        let y = size.y * NAMED + 92.0 * u;
        text(
            ctx,
            "Keep Away",
            (cx, y + 26.0 * u),
            46.0 * u,
            size.x * 0.9,
            CYAN,
        );
        let how = "Hold the ball. In the hoops it pays ten times over.";
        text(ctx, how, (cx, y), 16.0 * u, size.x * 0.92, PAPER);
        let keys = match (touch, session.setup.people) {
            (true, _) => {
                "Left thumb flies. Right thumb grabs; hold it to wind up, let go to throw."
            }
            (_, 1) => "WASD flies. Space grabs; hold it to wind up, let go to throw.",
            _ => "Blue: WASD and Space.   Red: arrows and Enter.",
        };
        let y = size.y * NAMED + 8.0 * u;
        text(ctx, keys, (cx, y), 14.0 * u, size.x * 0.92, PAPER);
    } else if rules.bonus {
        let color = rules.owner.map_or(CYAN, ink);
        text(ctx, "Bonus!", (cx, top - 30.0 * u), 22.0 * u, size.x, color);
    }
    for b in buttons(session, size) {
        let edge = Color::rgba(0.42, 0.88, 1.0, 0.8);
        plate(ctx, b.at, b.size, 9.0 * u, SHADE, edge);
        let middle = b.at + Vec2::new(b.size.x / 2.0, b.size.y * 0.32);
        text(
            ctx,
            &b.words,
            middle.into(),
            17.0 * u,
            b.size.x * 0.9,
            PAPER,
        );
    }
    stick(ctx, session);
}

/// A plate for each seat, along the top on either side of the clock.
fn scores(ctx: &mut dyn DrawCtx, session: &Session, size: Vec2, u: f32) {
    let rules = session.sim.rules();
    let seats = rules.scores.len();
    let gap = 8.0 * u;
    let one = Vec2::new(((size.x - 5.0 * gap) / 4.0).min(118.0 * u), 44.0 * u);
    // On an upright phone the clock needs the top row to itself.
    let room = size.x / 2.0 - 60.0 * u;
    let beside = seats.div_ceil(2) as f32 * (one.x + gap) <= room;
    let top = size.y - gap - one.y - if beside { 0.0 } else { 46.0 * u };
    for (who, name) in NAMES.iter().enumerate().take(seats) {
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
        let color = ink(who);
        let owns = rules.owner == Some(who);
        let fill = if owns { color.with_alpha(0.55) } else { SHADE };
        plate(ctx, Vec2::new(x, top), one, 7.0 * u, fill, color);
        let cx = x + one.x / 2.0;
        let most = one.x * 0.88;
        let score = rules.scores[who].to_string();
        text(ctx, &score, (cx, top + 8.0 * u), 21.0 * u, most, PAPER);
        let shade = if owns { PAPER } else { color };
        text(ctx, name, (cx, top + 30.0 * u), 10.5 * u, most, shade);
    }
}

/// The thumb's stick, while one is held.
fn stick(ctx: &mut dyn DrawCtx, session: &Session) {
    let Some(pose) = session.hands.stick.pose() else {
        return;
    };
    for ((x, y), r, alpha) in [
        (pose.centre, pose.radius, 0.16),
        (pose.knob, pose.radius * 0.45, 0.45),
    ] {
        ctx.begin_path();
        ctx.circle(x, y, r);
        ctx.set_fill_color(CYAN.with_alpha(alpha));
        ctx.fill();
    }
}
