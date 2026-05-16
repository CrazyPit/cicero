//! Binary entry point. All logic lives in the library; this file exists
//! only to satisfy Cargo's `src/main.rs` convention so `cargo run` works.

fn main() {
    cicero::run();
}
