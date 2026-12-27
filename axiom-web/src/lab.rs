//! Measuring on a phone: `?lab=hoops&share=0.7&maps=1024,512&taps=5,5` plays that game by itself,
//! four bots in it, drawn that well; what is left out is as the device would have it. Only built with
//! the `lab` feature.

use axiom::crew::{Pilot, Setup};
use axiom::mode::Mode;
use axiom::run::Session;
use axiom::view::State;

pub fn set(state: &mut State, search: &str) {
    let asked = |name: &str| {
        let pairs = search.trim_start_matches('?').split('&');
        let mut of = pairs.filter_map(|p| p.split_once('='));
        of.find(|(k, _)| *k == name).map(|(_, v)| v)
    };
    let two = |name| -> Option<(u32, u32)> {
        let (a, b) = asked(name)?.split_once(',')?;
        Some((a.parse().ok()?, b.parse().ok()?))
    };
    let Some(game) = asked("lab") else {
        return;
    };
    let named = |m: &Mode| m.title().replace(' ', "").eq_ignore_ascii_case(game);
    let short = |m: &Mode| m.short().replace(' ', "").eq_ignore_ascii_case(game);
    let mode = Mode::all()
        .find(|m| named(m) || short(m))
        .unwrap_or(Mode::Hoops);
    let mut session = Session::new(mode, Setup { people: 1, bots: 3 });
    session.crew.pilots.fill(Pilot::Bot);
    session.hands.picked = true;
    state.session = session;
    if let Some(share) = asked("share").and_then(|s| s.parse().ok()) {
        state.quality.share = share;
        state.pace = None;
    }
    state.quality.maps = two("maps").unwrap_or(state.quality.maps);
    state.quality.taps = two("taps").unwrap_or(state.quality.taps);
}
