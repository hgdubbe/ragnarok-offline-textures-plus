//! Shared packager library: the GRF reader/writer, the material catalog and
//! the category-gated build pipeline. Both binaries drive this library —
//! `textures-plus-packager` (CLI/TUI, `src/main.rs`) and `textures-plus-gui`
//! (`src/gui.rs`).
#![allow(dead_code)]

pub mod build;
pub mod catalog;
pub mod grf;