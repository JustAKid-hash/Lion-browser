//! Shared scripting API surface for Lion browser.
//!
//! This crate defines the `lion.*` API that both JavaScript (QuickJS) and Lua (mlua)
//! will expose to page scripts. The API includes:
//! - Event listeners (on/off/emit)
//! - Tween animations
//! - File downloads
//! - fetch() and WebSocket (delegated to host)

pub mod api;
pub mod js;
pub mod lua;
pub mod runtime;

use api::{LionApi, LionApiImpl};
use runtime::{ScriptRuntime, ScriptEngine};

pub use api::*;
pub use runtime::*;