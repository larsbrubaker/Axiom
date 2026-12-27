//! Axiom in a desktop window: keys, mouse and gamepad; no sound. `AXIOM_SITE` names a site that
//! has the game (`http://localhost:8787`), for phones to join through.
//! `axiom-native --screenshot out.png [frames] [bots]` lets bots fly every ship, draws that many
//! frames, saves the last and quits.

use std::time::Instant;

use agg_gui::App;
use agg_gui_shell::{Frame, RedrawPolicy, ShellConfig, ShellError, ShellHost};
use axiom::mode::Mode;
use axiom::run::{Session, Setup};
use axiom::view::{ArenaView, Shared, State};

/// The game's page on the site.
const PAGE: &str = "/play/axiom/";

struct Host {
    state: Shared,
    last: Instant,
}

impl ShellHost for Host {
    fn on_frame(&mut self, _app: &mut App, _frame: &Frame) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        self.state.borrow_mut().advance(dt);
    }
}

fn main() -> Result<(), ShellError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut config = ShellConfig::new("Axiom")
        .with_logical_size(1280.0, 720.0)
        .with_redraw_policy(RedrawPolicy::Continuous)
        .with_device_label("axiom");
    let state = State::share();
    if let Ok(site) = std::env::var("AXIOM_SITE") {
        state.borrow_mut().invite(&site, PAGE);
    }
    if let [flag, path, rest @ ..] = args.as_slice() {
        if flag == "--screenshot" {
            let number = |i: usize| rest.get(i).and_then(|n| n.parse::<u32>().ok());
            config = config.with_screenshot(path, number(0).unwrap_or(60));
            if let Some(bots) = number(1) {
                let bots = bots.clamp(1, 4) as usize;
                state.borrow_mut().session =
                    Session::new(Mode::default(), Setup { people: 0, bots });
            }
        }
    }
    agg_gui_shell::run(config, move |_init| {
        let mut app = App::new(Box::new(ArenaView::new(state.clone())));
        app.focus_first();
        let last = Instant::now();
        Ok((app, Host { state, last }))
    })
}
