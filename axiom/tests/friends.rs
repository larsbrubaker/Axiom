//! Friends each on their own screen: every device has the same ships, whatever the connection does,
//! and goes on with them when the host leaves. What gfg-net does whatever the game is tested there.

use std::thread;
use std::time::{Duration, Instant};

use agg_gui::event::Key;
use axiom::mode::Mode;
use axiom::run::{Action, Session};
use axiom::sim::Command;
use axiom::view::{Shared, State};
use axiom::wire::Stage;
use gfg_net::friend::Standing;
use gfg_net::kit::devices::{still, wild, Devices};
use gfg_net::kit::relay;
use gfg_net::Game;

type Friends = Devices<Session>;

/// The host, 0, in the docks with these friends.
fn devices(friends: &[usize]) -> Friends {
    Devices::new(Session::default(), friends, |s, hand| {
        s.given = Some(vec![hand])
    })
}

fn play(game: &mut Friends, mode: Mode) {
    game.ask(&Action::Play(mode));
    game.run(40, |_, _| still());
    game.ask(&Action::Again);
}

/// Ticks that the friend furthest from the host is from it.
fn apart(game: &Friends) -> u32 {
    let tick = game.host.sim.tick();
    let all = game.friends.iter();
    let all = all.map(|d| d.shown.sim.tick().abs_diff(tick));
    all.max().unwrap_or(0)
}

#[test]
fn every_device_flies_the_same_game_bots_and_all() {
    thread::scope(|s| {
        for mode in Mode::GAMES
            .into_iter()
            .chain([Mode::Mine(0), Mode::Mine(11)])
        {
            s.spawn(move || {
                let mut game = devices(&[1, 3]);
                play(&mut game, mode);
                for _ in 0..15 {
                    game.run(100, wild);
                    // Sums are compared once a second: one that differs would not play on.
                    assert!(game.all_along(), "{mode:?}: a device went its own way");
                }
                assert!(apart(&game) < 40, "{mode:?}: {} apart", apart(&game));
                for d in &game.friends {
                    assert_eq!(d.shown.mode, mode);
                    assert_eq!(d.shown.crew.pilots, game.host.crew.pilots);
                    assert_eq!(d.shown.mine(), game.host.crew.ship(d.color));
                }
                let bots = if mode.mission().is_some() { 0 } else { 1 };
                assert_eq!(game.host.sim.ships().len(), 3 + bots, "{mode:?}");
            });
        }
    });
}

#[test]
fn a_friends_own_ship_answers_at_once() {
    let mut game = devices(&[1]);
    play(&mut game, Mode::KeepAway);
    game.run(60, |_, _| still());
    let up = |color: usize, _| Command {
        push: [0, if color == 1 { 127 } else { 0 }],
        button: false,
    };
    let ship = game.host.crew.ship(1).unwrap();
    let from = game.friends[0].shown.ship_at(ship).y;
    let there = game.host.ship_at(ship).y;
    game.run(4, up);
    assert!(game.friends[0].shown.ship_at(ship).y > from);
    assert!(game.host.ship_at(ship).y <= there + 0.001, "it cannot know");
    // Being put right never throws it back.
    let mut last = from;
    for _ in 0..60 {
        game.run(1, up);
        let now = game.friends[0].shown.ship_at(ship).y;
        assert!(now > last - 0.02, "{now} after {last}");
        last = now;
    }
}

#[test]
fn a_bot_flies_for_a_friend_who_is_gone_until_they_are_back() {
    let mut game = devices(&[1, 2]);
    play(&mut game, Mode::KeepAway);
    game.run(120, wild);
    let ship = game.host.crew.ship(2).unwrap();
    game.hosting.went(2);
    game.friends.remove(1);
    game.run(60, wild);
    assert!(game.host.is_bot(ship) && game.friends[0].shown.is_bot(ship));
    let from = game.host.sim.ship(ship).at;
    game.run(240, wild);
    assert!(game.host.sim.ship(ship).at.distance(from) > 1.0);
    game.join(2);
    game.run(200, wild);
    assert!(game.all_along() && !game.host.is_bot(ship));
    // A late one looks on, and flies in the next.
    game.join(3);
    game.run(200, wild);
    assert_eq!(game.friends[2].friend.standing, Standing::Watching);
    assert_eq!(game.friends[2].shown.mine(), None);
    game.ask(&Action::Again);
    game.run(200, wild);
    assert!(game.all_along() && game.friends[2].shown.mine().is_some());
}

#[test]
fn sides_can_be_changed_and_the_docks_come_back_after_a_game() {
    let mut game = devices(&[1]);
    game.ask(&Action::Play(Mode::Flag));
    game.run(60, |_, _| still());
    let side = |s: &Session, color| s.crew.ship(color).unwrap() % 2;
    assert_ne!(side(&game.host, 0), side(&game.host, 1));
    // Together against two bots, and it does not begin again and again.
    Game::ask(&mut game.host, 1, &Action::Side(0), &[0, 1], 0.0);
    game.run(60, |_, _| still());
    assert_eq!(side(&game.host, 0), side(&game.host, 1));
    assert_eq!(game.friends[0].shown.crew.pilots, game.host.crew.pilots);
    let before = game.host.sim.tick();
    game.run(120, |_, _| still());
    assert_eq!(game.host.sim.tick(), before + 120);
    game.ask(&Action::Again);
    game.run(120, wild);
    assert_eq!(side(&game.host, 0), side(&game.host, 1));
    game.ask(&Action::Docks);
    game.run(60, |_, _| still());
    for s in [&game.host, &game.friends[0].shown] {
        assert_eq!(s.stage(), Stage::Lobby);
    }
    assert!(game.all_along());
}

#[test]
fn the_game_goes_on_without_its_host() {
    thread::scope(|s| {
        for (i, mode) in [Mode::KeepAway, Mode::Bombs, Mode::Mine(0)]
            .into_iter()
            .enumerate()
        {
            s.spawn(move || {
                let mut game = devices(&[1, 2]);
                play(&mut game, mode);
                game.run(400, wild);
                let before = game.host.sim.tick();
                game.go_on_with(1 + i % 2, 3 * i as u32);
                let mut waited = 0;
                while game.hosting.count().is_some() {
                    game.run(1, wild);
                    waited += 1;
                    assert!(waited < 300, "it never goes on");
                }
                for _ in 0..6 {
                    game.run(60, wild);
                    assert!(game.all_along(), "{mode:?}: a device went its own way");
                }
                assert!(game.host.sim.tick() + 60 > before + 300);
                let gone = game.host.crew.ship(0).unwrap();
                assert!(game.host.is_bot(gone), "nobody flies for the one who left");
            });
        }
    });
}

fn screen(site: &str) -> Shared {
    let s = State::share();
    s.borrow_mut().meet(site, "/play/axiom/");
    s
}

/// Frames for everyone until `done`, at this machine's own pace.
fn until(all: &[&Shared], what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed().as_secs() < 30, "never happened: {what}");
        for s in all {
            s.borrow_mut().advance(1.0 / 60.0);
        }
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_friend_with_the_link_flies_on_their_own_screen_and_goes_on_alone() {
    let site = relay();
    let host = screen(&site);
    host.borrow_mut().act(Action::Friends);
    until(&[&host], "the room", || {
        host.borrow().online().unwrap().is_open()
    });
    host.borrow_mut().act(Action::Send);
    let page = host.borrow_mut().to_send.take().unwrap();
    let room = gfg_net::online::invited(page.split_once('?').unwrap().1).unwrap();
    let friend = screen(&site);
    friend.borrow_mut().join(&room);
    assert!(friend.borrow().session.notice.is_some());
    let both = [&host, &friend];
    until(&both, "both in the docks", || {
        friend.borrow().session.setup.people == 2 && host.borrow().session.setup.people == 2
    });
    assert!(friend.borrow().session.notice.is_none());
    // Either may choose and start.
    friend.borrow_mut().act(Action::Play(Mode::Sumo));
    until(&both, "the friend's choice", || {
        friend.borrow().session.mode == Mode::Sumo
    });
    friend.borrow_mut().act(Action::Again);
    until(&both, "the game", || {
        friend.borrow().session.stage() == Stage::Play
    });
    assert_eq!(host.borrow().session.stage(), Stage::Play);
    let ship = host.borrow().session.crew.ship(1).unwrap();
    let engine = |s: &Shared| s.borrow().session.sim.ships()[ship].push.y;
    friend.borrow_mut().session.hands.key(&Key::Char('w'), true);
    until(&both, "their push at the host's", || engine(&host) > 0.9);
    // The host's page is hidden, and the friend goes on with the game.
    let before = friend.borrow().session.sim.tick();
    host.borrow_mut().leave();
    until(&[&friend], "the friend going on", || {
        let f = friend.borrow();
        f.online().unwrap().is_host() && f.session.sim.tick() > before + 60
    });
    assert!(friend.borrow().session.notice.is_none());
    // Out of the room, it is this screen's own game again.
    friend.borrow_mut().act(Action::Leave);
    let f = friend.borrow();
    assert!(f.online().is_none() && f.session.net.online.is_none() && !f.session.is_party());
}
