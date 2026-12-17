//! Bindet die Tauri-freien Module der Desktop-App ein, damit sie sich auch für ein
//! anderes Zielsystem prüfen lassen (`cargo clippy --target x86_64-pc-windows-msvc`).
//! Das Tauri-Crate selbst braucht dafür Windows-Werkzeuge, die es auf dem Mac nicht gibt.
//! Hier steht kein eigener Code. Die Abhängigkeiten in `Cargo.toml` müssen denen der
//! eingebundenen Module in `apps/desktop/src-tauri/Cargo.toml` entsprechen.

#[path = "../../../apps/desktop/src-tauri/src/config.rs"]
pub mod config;
#[path = "../../../apps/desktop/src-tauri/src/controller.rs"]
pub mod controller;
#[path = "../../../apps/desktop/src-tauri/src/engine.rs"]
pub mod engine;
#[path = "../../../apps/desktop/src-tauri/src/error.rs"]
pub mod error;
#[path = "../../../apps/desktop/src-tauri/src/platform/mod.rs"]
pub mod platform;
#[path = "../../../apps/desktop/src-tauri/src/state.rs"]
pub mod state;
