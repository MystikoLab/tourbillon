//! Tourbillon: The engine for all macOS launchers in rust
#![deny(missing_docs)]
pub mod app;
pub mod config;
pub(crate) mod discovery;
pub mod engine;
pub mod error;
pub mod index;
pub mod pasteboard;
pub mod query;
pub mod system;
