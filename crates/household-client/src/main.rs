//! The native client: `cargo run -p household-client --release`.

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    household_client::run();
}
