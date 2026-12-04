//! Godot integration for Lion.
//!
//! Exposes one class, `LionView`, a `Control` that paints the engine's display
//! list. Everything visible in the page area comes through here; the browser
//! chrome is ordinary Godot scenes and can be edited without touching Rust.

use godot::prelude::*;

mod render;
mod view;

struct LionExtension;

#[gdextension]
unsafe impl ExtensionLibrary for LionExtension {}
