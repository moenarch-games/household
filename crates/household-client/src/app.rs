//! The window (or the page's canvas): it feeds the pointer, the wheel, touches and keys to the
//! [`Game`] and draws a frame whenever the display wants one.

use crate::audio::Sounds;
use crate::files::Ask;
use crate::game::{Drag, Game};
use crate::gpu::Gpu;
use crate::release::Release;
use render_engine::glam::Vec2;
use std::sync::Arc;
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowId};

/// What the event loop waits for from elsewhere.
pub enum Ready {
    Gpu(Box<Result<Gpu, String>>),
    /// The models, or why there are none.
    #[cfg(target_arch = "wasm32")]
    Kit(Box<Result<Release, String>>),
    /// A file the player chose.
    #[cfg(target_arch = "wasm32")]
    File(String, Vec<u8>),
}

/// Browsers report a wheel notch as about this many pixels.
const PIXELS_PER_NOTCH: f64 = 90.0;

/// A pointer that moved less than this (layout pixels) clicked instead of dragging.
const STILL: f32 = 7.0;

/// A finger on the canvas.
struct Finger {
    id: u64,
    at: Vec2,
    /// How far it has come.
    gone: f32,
}

/// A held mouse button that moves the camera, and how far it has come.
struct Held {
    button: MouseButton,
    how: Drag,
    gone: f32,
}

pub struct App {
    proxy: EventLoopProxy<Ready>,
    window: Option<Arc<Window>>,
    /// The GPU comes later in a browser.
    playing: Option<(Gpu, Game)>,
    pointer: Vec2,
    held: Option<Held>,
    fingers: Vec<Finger>,
    last: Option<Instant>,
}

fn point(at: PhysicalPosition<f64>) -> Vec2 {
    Vec2::new(at.x as f32, at.y as f32)
}

impl App {
    pub fn new(proxy: EventLoopProxy<Ready>) -> Self {
        Self {
            proxy,
            window: None,
            playing: None,
            pointer: Vec2::ZERO,
            held: None,
            fingers: Vec::new(),
            last: None,
        }
    }

    fn density(&self) -> f32 {
        self.window
            .as_ref()
            .map_or(1.0, |window| window.scale_factor() as f32)
    }

    /// Shows the models of the kit, or keeps the plain ones without it.
    fn stock(&mut self, kit: Result<Release, String>) {
        let Some((gpu, game)) = &mut self.playing else {
            return;
        };
        match kit {
            Ok(kit) => game.stock(gpu, kit),
            Err(why) => crate::log(&format!("{why}; playing with plain models")),
        }
        gpu.warm_up();
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        let density = self.density();
        let (Some(window), Some((gpu, game))) = (&self.window, &mut self.playing) else {
            return;
        };
        let size = window.inner_size();
        if (size.width, size.height) != gpu.size() {
            gpu.resize(size.width, size.height);
        }
        let frame = Vec2::new(gpu.size().0 as f32, gpu.size().1 as f32);
        game.set_frame(frame, density);
        let now = Instant::now();
        let seconds = self
            .last
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32().min(0.2));
        game.play(seconds);
        if let Err(error) = game.draw(gpu, seconds) {
            crate::fail(&error);
            event_loop.exit();
            return;
        }
        #[cfg(target_arch = "wasm32")]
        crate::web::publish(&game.state(gpu.renderer()));
        window.request_redraw();
        for ask in game.take_asks() {
            self.see_to(ask);
        }
    }

    /// Does with files what the game asked for.
    fn see_to(&mut self, ask: Ask) {
        let Some((_, game)) = &mut self.playing else {
            return;
        };
        match ask {
            Ask::Write { name, text } => match crate::files::write(&name, &text) {
                Ok(words) => game.note(words, false),
                Err(why) => game.note(format!("The home could not be written: {why}"), true),
            },
            #[cfg(target_arch = "wasm32")]
            Ask::Pick { pictures } => {
                let proxy = self.proxy.clone();
                crate::files::pick(pictures, move |name, bytes| {
                    let _ = proxy.send_event(Ready::File(name, bytes));
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            Ask::Pick { pictures } => {
                let what = if pictures {
                    "a PNG or JPEG picture"
                } else {
                    "a home's file"
                };
                game.note(format!("Drop {what} on this window"), false);
            }
        }
    }

    fn button(&mut self, button: MouseButton, state: ElementState) {
        let still = STILL * self.density();
        let Some((_, game)) = &mut self.playing else {
            return;
        };
        if state == ElementState::Released {
            if button == MouseButton::Left {
                game.release(self.pointer);
            }
            if let Some(held) = self.held.take_if(|held| held.button == button)
                && button == MouseButton::Right
                && held.gone < still
            {
                game.back();
            }
            return;
        }
        game.unlock_sound();
        let how = match button {
            MouseButton::Left => {
                game.press(self.pointer);
                return;
            }
            // A right click puts away what is held; dragged, it moves the picture.
            MouseButton::Right => Drag::Pan,
            MouseButton::Middle => Drag::Orbit,
            _ => return,
        };
        self.held = Some(Held {
            button,
            how,
            gone: 0.0,
        });
    }

    /// One finger presses, draws walls and moves the picture; two pinch and turn it.
    fn touch(&mut self, touch: Touch) {
        let still = STILL * 1.8 * self.density();
        let Some((_, game)) = &mut self.playing else {
            return;
        };
        let at = point(touch.location);
        match touch.phase {
            TouchPhase::Started => {
                game.unlock_sound();
                if self.fingers.is_empty() && game.grabs(at) {
                    game.press(at);
                } else {
                    self.fingers.push(Finger {
                        id: touch.id,
                        at,
                        gone: 0.0,
                    });
                }
            }
            TouchPhase::Moved => {
                let Some(index) = self.fingers.iter().position(|f| f.id == touch.id) else {
                    game.point(Some(at));
                    return;
                };
                let by = at - self.fingers[index].at;
                self.fingers[index].gone += by.length();
                if let [one, two] = &self.fingers[..] {
                    let other = if index == 0 { two.at } else { one.at };
                    let (was, is) = (self.fingers[index].at.distance(other), at.distance(other));
                    game.drag(Drag::Orbit, by / 2.0);
                    game.wheel((is.max(1.0) / was.max(1.0)).log2() * 5.0);
                } else if self.fingers[index].gone > still {
                    game.drag(Drag::Pan, by);
                }
                self.fingers[index].at = at;
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let tapped = self.fingers.len() == 1
                    && self.fingers[0].id == touch.id
                    && self.fingers[0].gone <= still;
                if tapped && touch.phase == TouchPhase::Ended {
                    game.press(at);
                }
                game.release(at);
                // There is no pointer once the finger is gone.
                game.point(None);
                self.fingers.retain(|finger| finger.id != touch.id);
            }
        }
    }
}

impl ApplicationHandler<Ready> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let attributes = Window::default_attributes()
            .with_title("Household")
            .with_inner_size(LogicalSize::new(1280, 720));
        #[cfg(target_arch = "wasm32")]
        let attributes = {
            use winit::platform::web::WindowAttributesExtWebSys;
            // The page's style sizes the canvas.
            Window::default_attributes().with_append(true)
        };
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                crate::fail(&format!("no window: {error}"));
                event_loop.exit();
                return;
            }
        };
        self.window = Some(window.clone());
        let proxy = self.proxy.clone();
        let create = async move {
            let gpu = Box::new(Gpu::new(window).await);
            let _ = proxy.send_event(Ready::Gpu(gpu));
        };
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(create);
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(create);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, ready: Ready) {
        let gpu = match ready {
            Ready::Gpu(gpu) => *gpu,
            #[cfg(target_arch = "wasm32")]
            Ready::Kit(kit) => {
                self.stock(*kit);
                return;
            }
            #[cfg(target_arch = "wasm32")]
            Ready::File(name, bytes) => {
                if let Some((_, game)) = &mut self.playing {
                    game.receive(&name, &bytes);
                }
                return;
            }
        };
        let mut gpu = match gpu {
            Ok(gpu) => gpu,
            Err(error) => {
                crate::fail(&error);
                event_loop.exit();
                return;
            }
        };
        let game = Game::new(&mut gpu, Some(Sounds::new()), true);
        #[cfg(target_arch = "wasm32")]
        {
            // The game starts with the plain models; the kit takes their place when it is here.
            let (proxy, encoding) = (self.proxy.clone(), gpu.encoding());
            wasm_bindgen_futures::spawn_local(async move {
                let kit = Box::new(crate::release::fetch(encoding).await);
                let _ = proxy.send_event(Ready::Kit(kit));
            });
            gpu.warm_up();
        }
        self.playing = Some((gpu, game));
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((gpu, _)) = &self.playing {
            let kit = crate::release::read(gpu.encoding());
            self.stock(kit);
        }
        #[cfg(target_arch = "wasm32")]
        crate::web::ready();
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                if let Some((_, game)) = &mut self.playing {
                    game.keep();
                }
                event_loop.exit();
            }
            // The page is being left, or another one is looked at.
            WindowEvent::Occluded(true) => {
                if let Some((_, game)) = &mut self.playing {
                    game.keep();
                }
            }
            WindowEvent::RedrawRequested => self.draw(event_loop),
            WindowEvent::MouseInput { button, state, .. } => self.button(button, state),
            WindowEvent::Touch(touch) => self.touch(touch),
            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::DroppedFile(path) => {
                if let Some((_, game)) = &mut self.playing {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    match std::fs::read(&path) {
                        Ok(bytes) => game.receive(&name, &bytes),
                        Err(error) => game.note(format!("{name}: {error}"), true),
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let by = point(position) - self.pointer;
                self.pointer = point(position);
                let still = STILL * self.density();
                if let Some((_, game)) = &mut self.playing {
                    game.point(Some(self.pointer));
                    if let Some(held) = &mut self.held {
                        held.gone += by.length();
                        if held.gone > still || held.how == Drag::Orbit {
                            game.drag(held.how, by);
                        }
                    }
                }
            }
            WindowEvent::CursorLeft { .. } => {
                if let Some((_, game)) = &mut self.playing {
                    game.point(None);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some((_, game)) = &mut self.playing {
                    let notches = match delta {
                        MouseScrollDelta::LineDelta(_, lines) => lines,
                        MouseScrollDelta::PixelDelta(by) => (by.y / PIXELS_PER_NOTCH) as f32,
                    };
                    game.wheel(notches.clamp(-3.0, 3.0));
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let (Some((_, game)), PhysicalKey::Code(code)) =
                    (&mut self.playing, event.physical_key)
                {
                    let down = event.state.is_pressed();
                    if down {
                        game.unlock_sound();
                    }
                    game.controls().key(code, down, event.repeat);
                }
            }
            WindowEvent::Focused(false) => {
                self.held = None;
                self.fingers.clear();
                if let Some((_, game)) = &mut self.playing {
                    game.keep();
                    game.controls().release_all();
                    game.point(None);
                }
            }
            _ => {}
        }
    }
}
