//! `LionView` — the page surface handed to Godot.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

use godot::classes::control::FocusMode;
use godot::classes::{Control, IControl, InputEvent, InputEventKey, InputEventMouseButton};
use godot::global::{Key, MouseButton};
use godot::prelude::*;
use lion_engine::{Engine, FetchedPage};
use lion_net::{client_config, fetch, FetchRequest};
use lion_proto::url::{parse_url, Target};

use crate::render;

/// Work handed to a background thread: one fetch, one result.
///
/// The engine and the Godot objects stay on the main thread. Only an owned
/// URL, a socket and the finished page cross the boundary.
struct FetchJob {
    url: String,
    rx: Receiver<std::result::Result<FetchedPage, String>>,
}

/// A `Control` that owns a Lion engine and paints its display list.
///
/// Scroll state lives in the engine, not in Godot, so a resize keeps the
/// reading position and a future scroll-driven animation sees the same value
/// the renderer used.
#[derive(GodotClass)]
#[class(base=Control)]
pub struct LionView {
    base: Base<Control>,
    engine: Engine,
    job: Option<FetchJob>,
}

#[godot_api]
impl IControl for LionView {
    fn init(base: Base<Control>) -> Self {
        Self {
            base,
            engine: Engine::new(),
            job: None,
        }
    }

    fn ready(&mut self) {
        let mut base = self.base_mut();
        base.set_clip_contents(true);
        base.set_focus_mode(FocusMode::ALL);
        base.set_mouse_filter(godot::classes::control::MouseFilter::STOP);
        drop(base);
        self.sync_viewport();
    }

    fn process(&mut self, _delta: f64) {
        let Some(job) = self.job.take() else {
            return;
        };
        let result = match job.rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                self.job = Some(job);
                return;
            }
            Err(TryRecvError::Disconnected) => {
                Err("the fetch worker stopped without an answer".to_owned())
            }
        };

        let changed = match result {
            Ok(page) => self.engine.finish_fetch(&job.url, page),
            Err(message) => self.engine.fail_fetch(&job.url, message),
        };
        if changed {
            self.changed();
        }
    }

    fn draw(&mut self) {
        self.sync_viewport();

        let list = self.engine.display_list().clone();
        let fonts = render::Fonts {
            ui: self.base().get_theme_default_font(),
            mono: self.base().get_theme_font(&StringName::from("mono")),
        };
        let scroll = self.engine.scroll();
        render::draw(&mut self.base_mut(), &list, &fonts, scroll);
    }

    fn gui_input(&mut self, event: Gd<InputEvent>) {
        if let Ok(button) = event.clone().try_cast::<InputEventMouseButton>() {
            if button.is_pressed() {
                let dy = match button.get_button_index() {
                    MouseButton::WHEEL_DOWN => 84.0,
                    MouseButton::WHEEL_UP => -84.0,
                    _ => 0.0,
                };
                if dy != 0.0 {
                    if self.engine.scroll_by(dy) {
                        self.base_mut().queue_redraw();
                    }
                    self.base_mut().accept_event();
                }
            }
            return;
        }

        if let Ok(key) = event.try_cast::<InputEventKey>() {
            if !key.is_pressed() {
                return;
            }
            let page = self.base().get_size().y * 0.85;
            let moved = match key.get_keycode() {
                Key::PAGEDOWN => self.engine.scroll_by(page),
                Key::PAGEUP => self.engine.scroll_by(-page),
                Key::HOME => self.engine.scroll_to(0.0),
                Key::END => self.engine.scroll_to(f32::MAX),
                _ => false,
            };
            if moved {
                self.base_mut().queue_redraw();
                self.base_mut().accept_event();
            }
        }
    }
}

#[godot_api]
impl LionView {
    /// Emitted when a page becomes live, fails, or the address changes.
    ///
    /// The chrome listens so the tab title and address bar follow a fetch that
    /// finishes on a background thread.
    #[signal]
    fn page_changed();

    /// Navigates to `address`. Remote lion:// pages are fetched off-thread.
    #[func]
    fn navigate(&mut self, address: GString) {
        let url = lion_engine::normalize_address(&address.to_string());
        if url == lion_engine::START_URL
            || url == lion_engine::TOS_URL
            || url == lion_engine::SUPPORTERS_URL
        {
            self.job = None;
            self.engine.navigate(&url);
            self.redraw();
            return;
        }
        match parse_url(&url) {
            Ok(target) => self.start_fetch(url, target),
            Err(_) => {
                self.job = None;
                self.engine.navigate(&url);
                self.redraw();
            }
        }
    }

    #[func]
    fn reload(&mut self) {
        let url = self.engine.url().to_owned();
        if url != lion_engine::START_URL
            && url != lion_engine::TOS_URL
            && url != lion_engine::SUPPORTERS_URL
        {
            if let Ok(target) = parse_url(&url) {
                self.start_fetch(url, target);
                return;
            }
        }
        self.engine.reload();
        self.redraw();
    }

    #[func]
    fn current_url(&self) -> GString {
        GString::from(self.engine.url())
    }

    #[func]
    fn page_title(&self) -> GString {
        GString::from(self.engine.title())
    }

    #[func]
    fn is_loading(&self) -> bool {
        self.engine.is_loading()
    }

    #[func]
    fn page_height(&self) -> f32 {
        self.engine.display_list().size.h
    }

    #[func]
    fn scroll_top(&mut self) {
        if self.engine.scroll_to(0.0) {
            self.base_mut().queue_redraw();
        }
    }

    /// 0.0 at the top, 1.0 at the end of the page. Drives the status bar.
    #[func]
    fn scroll_ratio(&self) -> f32 {
        let max = self.engine.scroll_max();
        if max <= 0.0 {
            0.0
        } else {
            (self.engine.scroll() / max).clamp(0.0, 1.0)
        }
    }

    #[func]
    fn viewport_width(&self) -> f32 {
        self.base().get_size().x
    }

    fn sync_viewport(&mut self) {
        let size = self.base().get_size();
        if size.x > 0.0 && size.y > 0.0 {
            self.engine.set_viewport(size.x, size.y);
        }
    }

    fn changed(&mut self) {
        self.base_mut().queue_redraw();
        self.base_mut().emit_signal("page_changed", &[]);
    }

    /// Redraws without notifying the chrome. Used when the caller (GDScript)
    /// is already about to read the new state, so no signal can re-enter this
    /// object while it is borrowed.
    fn redraw(&mut self) {
        self.base_mut().queue_redraw();
    }

    fn start_fetch(&mut self, url: String, target: Target) {
        self.engine.begin_fetch(&url);
        let pending = self.engine.url().to_owned();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(fetch_page(target));
        });
        self.job = Some(FetchJob { url: pending, rx });
        self.redraw();
    }
}

/// The blocking half of a navigation.
///
/// Runs on a worker thread: it reads the LIONCA root, builds a rustls client
/// and returns a page the engine can lay out.
fn fetch_page(target: Target) -> std::result::Result<FetchedPage, String> {
    let root = lion_ca::Paths::default_home().root_cert();
    eprintln!("[fetch_page] reading CA root from: {}", root.display());
    let root_pem = std::fs::read(&root).map_err(|error| {
        format!(
            "could not read the LIONCA root at {}: {error}\nStart liond once to create it.",
            root.display()
        )
    })?;
    let config = client_config(&root_pem).map_err(|error| error.to_string())?;

    let mut request = FetchRequest::get(target.host, target.path);
    request.port = target.port;
    request.timeout = std::time::Duration::from_secs(8);
    let started = Instant::now();
    let response = fetch(&config, &request).map_err(|error| {
        eprintln!("[fetch_page] fetch error: {}", error);
        error.to_string()
    })?;
    let elapsed_ms = started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;

    Ok(FetchedPage {
        status: response.status.to_string(),
        content_type: response.content_type().to_owned(),
        cert_key: response.cert_key,
        bytes: response.body.len(),
        text: response.text.map(|text| clip(text, 16 * 1024)),
        elapsed_ms,
    })
}

/// Keeps a preview bounded without splitting a UTF-8 character.
fn clip(mut text: String, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text;
    }
    let cut = text
        .char_indices()
        .nth(max_chars)
        .map(|(index, _)| index)
        .unwrap_or(text.len());
    text.truncate(cut);
    text.push_str("\n… (preview truncated)");
    text
}
