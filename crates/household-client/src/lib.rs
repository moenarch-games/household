//! Household's client: one crate for the native window and the browser page. [`game`] plays a
//! [`household_sim::World`] and shows it; [`app`] gives it a window, [`run`] also an offscreen
//! frame for pictures.

mod app;
mod audio;
mod camera;
mod controls;
mod figure;
mod files;
mod game;
mod gpu;
mod guide;
mod hud;
mod light;
mod models;
#[cfg(not(target_arch = "wasm32"))]
mod offscreen;
mod picture;
mod release;
mod settings;
mod shape;
mod stage;
mod store;
mod ui;
#[cfg(target_arch = "wasm32")]
mod web;
mod words;

use winit::event_loop::EventLoop;

/// Seconds of real time in a tick of the simulation.
const TICK: f32 = 1.0 / household_sim::world::TICKS_PER_SECOND as f32;

/// Opens the window (or the page's canvas) and plays until it closes; with `--screenshot` it
/// draws one frame offscreen instead.
///
/// # Panics
///
/// If the platform has no event loop.
pub fn run() {
    #[cfg(not(target_arch = "wasm32"))]
    match offscreen::Args::parse(std::env::args().skip(1)) {
        Ok(Some(args)) => {
            if let Err(error) = offscreen::run(&args) {
                fail(&error);
                std::process::exit(1);
            }
            return;
        }
        Ok(None) => {}
        Err(error) => {
            fail(&error);
            std::process::exit(2);
        }
    }
    let event_loop = EventLoop::<app::Ready>::with_user_event()
        .build()
        .expect("an event loop");
    #[allow(unused_mut)]
    let mut app = app::App::new(event_loop.create_proxy());
    #[cfg(not(target_arch = "wasm32"))]
    if let Err(error) = event_loop.run_app(&mut app) {
        fail(&error.to_string());
    }
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(app);
    }
}

/// A seed nobody has seen yet.
fn new_seed() -> u64 {
    let since = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH);
    since.map_or(1, |time| time.as_millis() as u64)
}

fn log(message: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("{message}");
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&message.into());
}

/// A fatal error: logged, and shown on the page in the browser.
fn fail(message: &str) {
    log(message);
    #[cfg(target_arch = "wasm32")]
    web::show_error(message);
}
