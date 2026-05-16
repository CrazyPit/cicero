//! Cargo build script — runs the Tauri codegen step before compilation.

fn main() {
    tauri_build::build();
}
