//! Everything Lumen does that is not UI: provider protocols, the shared network layer, settings,
//! storage and credentials. The Tauri app in `src-tauri` only wraps these as commands.

pub mod adapters;
pub mod agents;
pub mod api;
pub mod chat;
pub mod config;
pub mod engine;
pub mod files;
pub mod memory;
pub mod net;
pub mod presets;
pub mod secrets;
pub mod sse;
pub mod store;
pub mod workspace;
