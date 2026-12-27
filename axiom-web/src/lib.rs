//! Axiom in a browser: the game, or a friend's with `?friend=<room>` on its address, or with
//! `?pad=<room>` a phone as the controller for one on a big screen. The canvas, the frame loop,
//! touches, keys, gamepads and the tilt sensor are agg-gui-web-shell's; the game is `axiom`'s; the
//! sound (`sound`) and what a phone's browser wants done inside a tap are gfg-page's.
//! `web/build.sh` builds this into `web/public/pkg`, which `web/src/main.js` loads.

#[cfg(all(target_arch = "wasm32", feature = "lab"))]
mod lab;
#[cfg(target_arch = "wasm32")]
mod sound;

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::RefCell;
    use std::rc::Rc;

    use agg_gui::App;
    use agg_gui_web_shell::{
        start, Frame, RedrawPolicy, WebShellConfig, WebShellControl, WebShellError, WebShellHost,
    };
    use agg_gui_web_shell::{LocalStorageSettings, SettingsAutoSave};
    use axiom::controller::Controller;
    use axiom::heard::Tone;
    use axiom::view::{ArenaView, Shared, State};
    use gfg_toy::{Pace, Quality};
    use wasm_bindgen::prelude::*;
    use web_time::Instant;

    use crate::sound::{felt, Voice};

    /// The canvas in `web/index.html`.
    const CANVAS_ID: &str = "game";
    /// Where the browser keeps the best times.
    const BEST: &str = "axiom.best";

    struct Host {
        state: Shared,
        /// None until a tap allows sound.
        voice: Rc<RefCell<Option<Voice>>>,
        last: Option<Instant>,
        best: SettingsAutoSave<LocalStorageSettings>,
    }

    impl WebShellHost for Host {
        fn on_frame(&mut self, _app: &mut App, _frame: &Frame) {
            let now = Instant::now();
            let dt = self
                .last
                .map_or(0.0, |l| now.duration_since(l).as_secs_f32());
            self.last = Some(now);
            let mut heard = self.state.borrow_mut().advance(dt);
            if self.state.borrow().controller.is_some() {
                felt(&heard.tones);
                // The big screen has these; from every phone as well they would be a racket.
                heard
                    .tones
                    .retain(|t| matches!(t, Tone::Grab | Tone::Steal | Tone::Throw(_)));
                heard.engine *= 0.5;
            }
            if let Some(voice) = self.voice.borrow().as_ref() {
                voice.play(&heard);
            }
        }

        fn on_idle(&mut self, _app: &mut App, control: &mut WebShellControl<'_>) {
            let state = self.state.borrow();
            let kept = || state.session.kept();
            self.best.tick(control.pointer_idle(), kept);
        }

        fn on_page_hide(&mut self, _app: &mut App) {
            // Friends go on without a host who has gone to sleep.
            self.state.borrow_mut().leave();
            let state = self.state.borrow();
            self.best.flush(|| state.session.kept());
        }
    }

    /// The phone's end of a game if the address asks for one, or a friend's game, or else a room
    /// here for phones to join. The site this page came from has the relay.
    fn settle(state: &Shared, window: &web_sys::Window) -> Result<(), JsValue> {
        let at = window.location();
        let origin = at.origin()?;
        let mut state = state.borrow_mut();
        let search = at.search()?;
        if let Some(room) = gfg_pad::invited(&search) {
            state.controller = Controller::join(&origin, &room);
            return Ok(());
        }
        let path = at.pathname()?;
        let path = path.trim_end_matches("index.html");
        let friend = gfg_net::online::invited(&search);
        // A phone cannot scan its own screen, nor be the one everybody watches.
        if gfg_page::is_phone(window) {
            state.meet(&origin, path);
        } else {
            state.invite(&origin, path);
        }
        if let Some(room) = friend {
            state.join(&room);
        }
        Ok(())
    }

    #[wasm_bindgen(start)]
    pub fn main() -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("no window")?;
        let state = State::share();
        settle(&state, &window)?;
        {
            let mut state = state.borrow_mut();
            let phone = gfg_page::is_phone(&window);
            state.pace = Some(match phone {
                true => Pace::phone(window.device_pixel_ratio() as f32),
                false => Pace::full(),
            });
            if phone {
                state.quality = Quality::PHONE;
            }
        }
        #[cfg(feature = "lab")]
        crate::lab::set(&mut state.borrow_mut(), &window.location().search()?);
        let voice = Rc::new(RefCell::new(None));
        let (in_tap, wanted) = (Rc::clone(&voice), Rc::clone(&state));
        gfg_page::on_tap(&window, move || {
            let mut voice = in_tap.borrow_mut();
            if voice.is_none() {
                *voice = Voice::new().ok();
            }
            if let Some(v) = voice.as_ref() {
                v.wake();
            }
            let page = wanted.borrow_mut().to_send.take();
            if let (Some(page), Some(window)) = (page, web_sys::window()) {
                let copied = gfg_page::send(&window, "Axiom", "Fly with me in Axiom", &page);
                wanted.borrow_mut().session.sent = copied;
            }
            // Only for someone who chose tilt, or it asks everyone for a sensor they won't use.
            if wanted.borrow().wants_tilt() {
                gfg_page::ask_for_tilt();
            }
        })?;
        let holding = Rc::clone(&state);
        gfg_page::on_menu(&window, move |open| holding.borrow_mut().held = open)?;
        let config = WebShellConfig::new(CANVAS_ID)
            .with_app_name("Axiom".to_string())
            // Beams turn and hoops drift whether or not anyone touches the page.
            .with_redraw_policy(RedrawPolicy::Continuous)
            .with_device_label("axiom");
        start(config, move |_init| {
            let mut app = App::new(Box::new(ArenaView::new(state.clone())));
            app.focus_first();
            let (best, kept) = SettingsAutoSave::new(LocalStorageSettings::new(BEST));
            if let Some(kept) = kept {
                state.borrow_mut().session.remember(&kept);
            }
            let host = Host {
                state,
                voice,
                last: None,
                best,
            };
            Ok::<_, WebShellError>((app, host))
        })
        .map_err(|e| JsValue::from_str(&e.to_string()))
    }
}
