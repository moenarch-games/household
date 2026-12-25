//! Files that go out and come in: a home, a picture. In the browser they are downloaded and
//! picked; natively a home is written to the working folder and files are dropped on the window.

/// What the game wants done with files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Let the player choose a picture or a home's file.
    Pick {
        pictures: bool,
    },
    Write {
        name: String,
        text: String,
    },
}

/// Writes a file for the player; says where it is.
#[cfg(not(target_arch = "wasm32"))]
pub fn write(name: &str, text: &str) -> Result<String, String> {
    let path = std::env::current_dir()
        .map_err(|e| e.to_string())?
        .join(name);
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(format!("Written to {}", path.display()))
}

#[cfg(target_arch = "wasm32")]
pub use page::{pick, write};

#[cfg(target_arch = "wasm32")]
mod page {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::JsValue;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen_futures::JsFuture;

    fn element<T: JsCast>(name: &str) -> Result<T, JsValue> {
        let document = web_sys::window().and_then(|window| window.document());
        let element = document.ok_or(JsValue::NULL)?.create_element(name)?;
        element.dyn_into().map_err(JsValue::from)
    }

    /// Hands the browser a file to keep.
    pub fn write(name: &str, text: &str) -> Result<String, String> {
        let give = || {
            let parts = js_sys::Array::of1(&text.into());
            let blob = web_sys::Blob::new_with_str_sequence(&parts)?;
            let url = web_sys::Url::create_object_url_with_blob(&blob)?;
            let link: web_sys::HtmlAnchorElement = element("a")?;
            link.set_href(&url);
            link.set_download(name);
            link.click();
            web_sys::Url::revoke_object_url(&url)
        };
        give().map_err(|error: JsValue| format!("{error:?}"))?;
        Ok(format!("{name} is among your downloads"))
    }

    /// Opens the browser's file chooser; `then` gets the file's name and bytes.
    pub fn pick(pictures: bool, then: impl Fn(String, Vec<u8>) + Clone + 'static) {
        let open = || {
            let input: web_sys::HtmlInputElement = element("input")?;
            input.set_type("file");
            input.set_id("file");
            input.set_accept(if pictures {
                "image/png,image/jpeg"
            } else {
                ".json,application/json"
            });
            input.style_none()?;
            let chosen = input.clone();
            let changed = Closure::<dyn FnMut()>::new(move || {
                let file = chosen.files().and_then(|files| files.get(0));
                chosen.remove();
                let Some(file) = file else {
                    return;
                };
                let then = then.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let name = file.name();
                    if let Ok(buffer) = JsFuture::from(file.array_buffer()).await {
                        then(name, js_sys::Uint8Array::new(&buffer).to_vec());
                    }
                });
            });
            input.set_onchange(Some(changed.as_ref().unchecked_ref()));
            changed.forget();
            let document = web_sys::window().and_then(|window| window.document());
            let body = document
                .and_then(|document| document.body())
                .ok_or(JsValue::NULL)?;
            // One that was opened and closed without a choice.
            if let Some(old) = body.query_selector("#file")? {
                old.remove();
            }
            body.append_child(&input)?;
            input.click();
            Ok(())
        };
        if let Err::<(), JsValue>(error) = open() {
            crate::log(&format!("no file chooser: {error:?}"));
        }
    }

    trait Hidden {
        fn style_none(&self) -> Result<(), JsValue>;
    }

    impl Hidden for web_sys::HtmlInputElement {
        fn style_none(&self) -> Result<(), JsValue> {
            self.set_attribute("style", "position:fixed;left:-9999px")
        }
    }
}
