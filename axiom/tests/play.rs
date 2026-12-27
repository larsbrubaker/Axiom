//! The whole game, played by hand and checked: flying, holding, winding, throwing, stealing, and
//! going back to a tick.

use axiom::arena::Arena;
use axiom::mode::Mode;
use axiom::sim::{Command, Event, Sim};
use glam::Vec2;

fn game(players: usize) -> Sim {
    Sim::new(&Arena::round_one(), Mode::KeepAway, players)
}

fn hand(x: f32, y: f32, button: bool) -> Command {
    Command::new(Vec2::new(x, y), button)
}

/// Runs some ticks of the same hands and answers what happened.
fn run(sim: &mut Sim, ticks: u32, hands: &[Command]) -> Vec<Event> {
    let mut all = Vec::new();
    for _ in 0..ticks {
        sim.step(hands);
        all.append(&mut sim.events);
    }
    all
}

/// Ship 0 beside the ball in the open middle, both at rest, holding it.
fn holding(players: usize) -> Sim {
    let mut sim = game(players);
    sim.place(0, Vec2::new(0.0, 3.0), Vec2::ZERO);
    sim.place(players, Vec2::new(1.9, 3.0), Vec2::ZERO);
    run(&mut sim, 1, &[hand(0.0, 0.0, true)]);
    run(&mut sim, 1, &[hand(0.0, 0.0, false)]);
    assert_eq!(sim.holder(0), Some(0));
    sim
}

#[test]
fn ships_wait_on_their_pads_and_the_clock_waits_for_them() {
    let mut sim = game(4);
    run(&mut sim, 300, &[]);
    for (who, start) in Arena::round_one().starts.iter().enumerate() {
        let sunk = *start - sim.ship(who).at;
        assert!(sunk.x.abs() < 0.02 && sunk.y < 0.55, "ship {who}: {sunk}");
        assert!(sim.ship(who).v.length() < 0.05);
    }
    assert!(!sim.rules().running);
    run(&mut sim, 60, &[hand(0.0, 1.0, false)]);
    assert!(sim.rules().running && sim.ship(0).v.y > 5.0);
}

#[test]
fn nothing_leaves_the_arena_however_hard_it_is_flown() {
    let arena = Arena::round_one();
    let mut sim = game(4);
    let mut seed = 7u32;
    let mut hands = [Command::default(); 4];
    for tick in 0..3600 {
        if tick % 20 == 0 {
            for h in &mut hands {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let [a, b, c, _] = seed.to_le_bytes().map(|n| n as i8);
                *h = Command {
                    push: [a, b],
                    button: c > 40,
                };
            }
        }
        sim.step(&hands);
        for i in 0..4 {
            let at = sim.ship(i).at;
            assert!(arena.depth(at) < -0.4, "tick {tick}: ship {i} at {at}");
        }
        assert!(arena.depth(sim.thing(0).at) < -0.2, "tick {tick}: the ball");
    }
}

#[test]
fn a_held_ball_stays_on_its_beam() {
    let mut sim = holding(1);
    for _ in 0..120 {
        run(&mut sim, 1, &[hand(0.6, 0.6, false)]);
        let apart = sim.ship(0).at.distance(sim.thing(0).at);
        assert!((1.6..2.3).contains(&apart), "{apart}");
    }
}

#[test]
fn holding_the_button_winds_it_up_and_letting_go_throws_it_where_you_push() {
    let mut sim = holding(1);
    let from = sim.ship(0).at;
    run(&mut sim, 90, &[hand(0.0, 0.0, true)]);
    let fast = sim.thing(0).v.length();
    assert!(fast > 12.0, "{fast}");
    assert!(sim.ship(0).at.distance(from) < 2.5, "it winds in place");
    let mut thrown = None;
    for _ in 0..40 {
        let events = run(&mut sim, 1, &[hand(0.0, 1.0, false)]);
        if let Some(Event::Throw { speed, .. }) =
            events.iter().find(|e| matches!(e, Event::Throw { .. }))
        {
            thrown = Some((*speed, sim.thing(0).v));
            break;
        }
    }
    let (speed, v) = thrown.expect("it lets go within a turn");
    assert!(speed > fast * 1.3, "{speed} from {fast}");
    assert!(v.normalize().dot(Vec2::Y) > 0.9, "{v} is up");
}

#[test]
fn a_swirled_stick_winds_as_it_always_did() {
    let mut sim = holding(1);
    // Flying round it gives the spin its start; below that a swirl does nothing.
    let across = |sim: &Sim| -(sim.thing(0).at - sim.ship(0).at).normalize().perp();
    for _ in 0..90 {
        let push = across(&sim);
        run(&mut sim, 1, &[Command::new(push, false)]);
    }
    let from = across(&sim).to_angle();
    let mut most = 0.0f32;
    for i in 0..120 {
        let push = Vec2::from_angle(from + i as f32 * std::f32::consts::TAU / 30.0);
        run(&mut sim, 1, &[Command::new(push, false)]);
        most = most.max((sim.thing(0).v - sim.ship(0).v).length() / 1.95);
    }
    assert!(most > 11.0, "{most}");
}

#[test]
fn the_ball_can_be_taken_off_a_beam() {
    let mut sim = holding(2);
    let near = sim.thing(0).at + Vec2::new(1.5, 0.0);
    sim.place(1, near, Vec2::ZERO);
    let events = run(&mut sim, 1, &[hand(0.0, 0.0, false), hand(0.0, 0.0, true)]);
    let from = Some(0);
    assert!(events.contains(&Event::Grab { who: 1, from }));
    assert_eq!((sim.holder(0), sim.rules().owner), (Some(1), Some(1)));
}

#[test]
fn the_same_hands_give_the_same_game_from_any_saved_tick() {
    let hands = |t: u32| {
        let a = (t / 25) as f32;
        [
            hand((a * 1.7).sin(), 0.8, t % 90 < 45),
            hand((a * 2.3).cos(), 0.6, t % 70 < 30),
        ]
    };
    let mut sim = game(2);
    (0..200).for_each(|t| sim.step(&hands(t)));
    let saved = sim.save();
    let mut hashes = Vec::new();
    for t in 200..700 {
        sim.step(&hands(t));
        hashes.push(sim.hash());
    }
    // In another game altogether.
    let mut again = game(2);
    assert!(again.restore(&saved));
    for (t, h) in (200..700).zip(&hashes) {
        again.step(&hands(t));
        assert_eq!(again.hash(), *h, "tick {t}");
    }
    assert!(!game(3).restore(&saved));
}

#[test]
fn the_ball_hangs_until_somebody_flies() {
    let arena = Arena::round_one();
    let mut sim = Sim::new(&arena, Mode::KeepAway, 2);
    for _ in 0..300 {
        sim.step(&[]);
    }
    assert_eq!(sim.thing(0).at, arena.ball);
    for _ in 0..120 {
        sim.step(&[Command::new(Vec2::Y, false)]);
    }
    assert!(sim.rules().running && sim.thing(0).at.y < arena.ball.y - 1.0);
}

#[test]
fn a_core_brought_home_scores_and_is_back_at_its_own_base_at_once() {
    let arena = Arena::of(Mode::Flag);
    let mut sim = Sim::new(&arena, Mode::Flag, 4);
    let players = sim.ships().len();
    let [blue, red] = [arena.cores[0], arena.cores[1]];
    let grab = [hand(0.0, 0.0, true)];
    // Its own core is not for its own beam while it hangs at home.
    sim.place(0, blue + Vec2::X * 1.9, Vec2::ZERO);
    assert_eq!(run(&mut sim, 1, &grab)[0], Event::Miss(0));
    run(&mut sim, 1, &[]);
    sim.place(0, red - Vec2::X * 1.9, Vec2::ZERO);
    let events = run(&mut sim, 1, &grab);
    assert!(events.contains(&Event::Taken(1)), "{events:?}");
    assert_eq!(sim.holder(1), Some(0));
    // Carried to a yard short of its base, and flown in.
    sim.place(0, blue + Vec2::X * 5.0, Vec2::ZERO);
    sim.place(players + 1, blue + Vec2::X * 3.4, Vec2::ZERO);
    run(&mut sim, 1, &[]);
    run(&mut sim, 1, &grab);
    let events = run(&mut sim, 90, &[hand(-0.6, 0.35, false)]);
    let point = Event::Point {
        side: 0,
        by: 0,
        points: 1,
    };
    assert!(events.contains(&point), "{events:?}");
    assert_eq!(
        (sim.holder(1), &sim.rules().scores[..]),
        (None, &[1, 0][..])
    );
    assert!(sim.thing(1).at.distance(red) < 0.1 && sim.rules().lots[1].hung);
}
