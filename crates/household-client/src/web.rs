//! The page around the canvas (`web/index.html`).

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        console_error_panic_hook::hook(info);
        show_error(&info.to_string());
    }));
    super::run();
}

/// A parameter of the page's address.
pub fn query(name: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search)
        .ok()?
        .get(name)
}

fn body() -> Option<web_sys::HtmlElement> {
    web_sys::window()?.document()?.body()
}

/// The first frame is on its way: the page takes its loading note away.
pub fn ready() {
    if let Some(body) = body() {
        let _ = body.set_attribute("data-ready", "");
    }
}

/// Shows `message` instead of the game. If WebGPU is what failed, the page starts again on WebGL 2;
/// the home is kept between visits. An address that names a renderer gets to see the failure.
pub fn show_error(message: &str) {
    if message.to_lowercase().contains("gpu")
        && query("renderer").is_none()
        && let Some(window) = web_sys::window()
        && window.location().set_search("renderer=webgl2").is_ok()
    {
        return;
    }
    let note = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("note"));
    if let (Some(body), Some(note)) = (body(), note) {
        let _ = body.set_attribute("data-failed", "");
        note.set_text_content(Some(&format!("Household could not run: {message}")));
    }
}

/// Puts the game's state on the page (`window.household`, JSON) for its checks.
pub fn publish(state: &str) {
    if let Some(window) = web_sys::window() {
        let _ = js_sys::Reflect::set(&window, &"household".into(), &state.into());
    }
}
