//! Axiom in a browser. The canvas, the frame loop, touches, keys and gamepads are
//! agg-gui-web-shell's; the game is `axiom`'s. `web/build.sh` builds this into `web/public/pkg`,
//! which `web/src/main.js` loads.

#[cfg(target_arch = "wasm32")]
mod browser {
    use agg_gui::App;
    use agg_gui_web_shell::{
        start, Frame, RedrawPolicy, WebShellConfig, WebShellError, WebShellHost,
    };
    use axiom::view::{ArenaView, Shared, State};
    use wasm_bindgen::prelude::*;
    use web_time::Instant;

    /// The canvas in `web/index.html`.
    const CANVAS_ID: &str = "game";

    struct Host {
        state: Shared,
        last: Option<Instant>,
    }

    impl WebShellHost for Host {
        fn on_frame(&mut self, _app: &mut App, _frame: &Frame) {
            let now = Instant::now();
            let dt = self
                .last
                .map_or(0.0, |l| now.duration_since(l).as_secs_f32());
            self.last = Some(now);
            self.state.borrow_mut().advance(dt);
        }
    }

    #[wasm_bindgen(start)]
    pub fn main() -> Result<(), JsValue> {
        let state = State::share();
        let config = WebShellConfig::new(CANVAS_ID)
            .with_app_name("Axiom".to_string())
            // Beams turn and hoops drift whether or not anyone touches the page.
            .with_redraw_policy(RedrawPolicy::Continuous)
            .with_device_label("axiom");
        start(config, move |_init| {
            let mut app = App::new(Box::new(ArenaView::new(state.clone())));
            app.focus_first();
            Ok::<_, WebShellError>((app, Host { state, last: None }))
        })
        .map_err(|e| JsValue::from_str(&e.to_string()))
    }
}
