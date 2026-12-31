//! libr3d: a self-hosted library for 3D printing projects, with a web
//! interface, a REST API and an MCP server.

pub mod api;
pub mod config;
pub mod db;
pub mod error;
pub mod library;
pub mod mcp;
pub mod mesh;
pub mod privileges;
pub mod search;
pub mod server;
pub mod text;
pub mod web;

pub use config::Config;
pub use error::{Error, Result};
pub use library::Library;
