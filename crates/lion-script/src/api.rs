//! The shared `lion.*` API surface exposed to both JS and Lua.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use thiserror::Error;

/// Errors that can occur in the scripting API.
#[derive(Debug, Error)]
pub enum ScriptError {
    #[error("Network error: {0}")]
    Network(String),
    #[error("Invalid argument: {0}")]
    InvalidArgument(String),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("Internal error: {0}")]
    Internal(String),
}

pub type ScriptResult<T> = Result<T, ScriptError>;

/// Event listener callback type.
pub type EventCallback = Box<dyn Fn(serde_json::Value) + Send + Sync>;

/// Shared event bus for the lion.* API.
#[derive(Clone)]
pub struct EventBus {
    listeners: Arc<Mutex<HashMap<String, Vec<EventCallback>>>>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            listeners: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn on(&self, event: &str, callback: EventCallback) {
        self.listeners
            .lock()
            .unwrap()
            .entry(event.to_string())
            .or_default()
            .push(callback);
    }

    pub fn off(&self, event: &str) {
        self.listeners.lock().unwrap().remove(event);
    }

    pub fn emit(&self, event: &str, data: serde_json::Value) {
        if let Some(callbacks) = self.listeners.lock().unwrap().get(event) {
            for cb in callbacks {
                cb(data.clone());
            }
        }
    }
}

/// Tween configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TweenConfig {
    pub duration: f64,        // milliseconds
    pub easing: EasingFunction,
    pub delay: Option<f64>,   // milliseconds
    pub loop_count: Option<u32>,
    pub yoyo: Option<bool>,
}

impl Default for TweenConfig {
    fn default() -> Self {
        Self {
            duration: 300.0,
            easing: EasingFunction::EaseOut,
            delay: None,
            loop_count: None,
            yoyo: None,
        }
    }
}

/// Easing functions for tweens.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EasingFunction {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    EaseInQuad,
    EaseOutQuad,
    EaseInOutQuad,
    EaseInCubic,
    EaseOutCubic,
    EaseInOutCubic,
    EaseInQuart,
    EaseOutQuart,
    EaseInOutQuart,
    EaseInQuint,
    EaseOutQuint,
    EaseInOutQuint,
    EaseInSine,
    EaseOutSine,
    EaseInOutSine,
    EaseInExpo,
    EaseOutExpo,
    EaseInOutExpo,
    EaseInCirc,
    EaseOutCirc,
    EaseInOutCirc,
    EaseInBack,
    EaseOutBack,
    EaseInOutBack,
    EaseInElastic,
    EaseOutElastic,
    EaseInOutElastic,
    EaseInBounce,
    EaseOutBounce,
    EaseInOutBounce,
}

impl EasingFunction {
    pub fn apply(&self, t: f64) -> f64 {
        use std::f64::consts::PI;
        match self {
            EasingFunction::Linear => t,
            EasingFunction::EaseIn => t * t,
            EasingFunction::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            EasingFunction::EaseInOut => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - 2.0 * (1.0 - t) * (1.0 - t)
                }
            }
            EasingFunction::EaseInQuad => t * t,
            EasingFunction::EaseOutQuad => 1.0 - (1.0 - t) * (1.0 - t),
            EasingFunction::EaseInOutQuad => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - 2.0 * (1.0 - t) * (1.0 - t)
                }
            }
            EasingFunction::EaseInCubic => t * t * t,
            EasingFunction::EaseOutCubic => 1.0 - (1.0 - t).powi(3),
            EasingFunction::EaseInOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
            EasingFunction::EaseInQuart => t.powi(4),
            EasingFunction::EaseOutQuart => 1.0 - (1.0 - t).powi(4),
            EasingFunction::EaseInOutQuart => {
                if t < 0.5 {
                    8.0 * t.powi(4)
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(4) / 2.0
                }
            }
            EasingFunction::EaseInQuint => t.powi(5),
            EasingFunction::EaseOutQuint => 1.0 - (1.0 - t).powi(5),
            EasingFunction::EaseInOutQuint => {
                if t < 0.5 {
                    16.0 * t.powi(5)
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(5) / 2.0
                }
            }
            EasingFunction::EaseInSine => 1.0 - (t * PI / 2.0).cos(),
            EasingFunction::EaseOutSine => (t * PI / 2.0).sin(),
            EasingFunction::EaseInOutSine => -(PI * t).cos() / 2.0 + 0.5,
            EasingFunction::EaseInExpo => {
                if t == 0.0 { 0.0 } else { 2.0_f64.powf(10.0 * (t - 1.0)) }
            }
            EasingFunction::EaseOutExpo => {
                if t == 1.0 { 1.0 } else { 1.0 - 2.0_f64.powf(-10.0 * t) }
            }
            EasingFunction::EaseInOutExpo => {
                if t == 0.0 { 0.0 }
                else if t == 1.0 { 1.0 }
                else if t < 0.5 { 2.0_f64.powf(20.0 * t - 10.0) / 2.0 }
                else { (2.0 - 2.0_f64.powf(-20.0 * t + 10.0)) / 2.0 }
            }
            EasingFunction::EaseInCirc => 1.0 - (1.0 - t * t).sqrt(),
            EasingFunction::EaseOutCirc => (1.0 - (t - 1.0).powi(2)).sqrt(),
            EasingFunction::EaseInOutCirc => {
                if t < 0.5 {
                    (1.0 - (1.0 - (2.0 * t).powi(2)).sqrt()) / 2.0
                } else {
                    ((1.0 - (-2.0 * t + 2.0).powi(2)).sqrt() + 1.0) / 2.0
                }
            }
            EasingFunction::EaseInBack => {
                let c1 = 1.70158;
                let c3 = c1 + 1.0;
                c3 * t * t * t - c1 * t * t
            }
            EasingFunction::EaseOutBack => {
                let c1 = 1.70158;
                let c3 = c1 + 1.0;
                1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
            }
            EasingFunction::EaseInOutBack => {
                let c1 = 1.70158;
                let c2 = c1 * 1.525;
                if t < 0.5 {
                    (2.0 * t).powi(2) * ((c2 + 1.0) * 2.0 * t - c2) / 2.0
                } else {
                    ((2.0 * t - 2.0).powi(2) * ((c2 + 1.0) * (2.0 * t - 2.0) + c2) + 2.0) / 2.0
                }
            }
            EasingFunction::EaseInElastic => {
                if t == 0.0 { 0.0 }
                else if t == 1.0 { 1.0 }
                else {
                    -2.0_f64.powf(10.0 * (t - 1.0)) * (t * 10.0 - 10.75).sin() * (2.0 * PI / 3.0)
                }
            }
            EasingFunction::EaseOutElastic => {
                if t == 0.0 { 0.0 }
                else if t == 1.0 { 1.0 }
                else {
                    2.0_f64.powf(-10.0 * t) * (t * 10.0 - 0.75).sin() * (2.0 * PI / 3.0) + 1.0
                }
            }
            EasingFunction::EaseInOutElastic => {
                if t == 0.0 { 0.0 }
                else if t == 1.0 { 1.0 }
                else if t < 0.5 {
                    -(2.0_f64.powf(20.0 * t - 10.0) * (20.0 * t - 11.125).sin() * (2.0 * PI / 4.5)) / 2.0
                } else {
                    (2.0_f64.powf(-20.0 * t + 10.0) * (20.0 * t - 11.125).sin() * (2.0 * PI / 4.5)) / 2.0 + 1.0
                }
            }
            EasingFunction::EaseInBounce => 1.0 - EasingFunction::EaseOutBounce.apply(1.0 - t),
            EasingFunction::EaseOutBounce => {
                let n1 = 7.5625;
                let d1 = 2.75;
                if t < 1.0 / d1 {
                    n1 * t * t
                } else if t < 2.0 / d1 {
                    n1 * (t - 1.5 / d1).powi(2) + 0.75
                } else if t < 2.5 / d1 {
                    n1 * (t - 2.25 / d1).powi(2) + 0.9375
                } else {
                    n1 * (t - 2.625 / d1).powi(2) + 0.984375
                }
            }
            EasingFunction::EaseInOutBounce => {
                if t < 0.5 {
                    (1.0 - EasingFunction::EaseOutBounce.apply(1.0 - 2.0 * t)) / 2.0
                } else {
                    (1.0 + EasingFunction::EaseOutBounce.apply(2.0 * t - 1.0)) / 2.0
                }
            }
        }
    }
}

/// Download options.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadOptions {
    pub url: String,
    pub filename: Option<String>,
    pub on_progress: Option<String>, // callback name
}

/// Fetch options (mirrors WHATWG fetch).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchOptions {
    pub method: Option<String>,
    pub headers: Option<HashMap<String, String>>,
    pub body: Option<String>,
    pub credentials: Option<CredentialsMode>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CredentialsMode {
    Omit,
    SameOrigin,
    Include,
}

impl Default for CredentialsMode {
    fn default() -> Self {
        CredentialsMode::SameOrigin
    }
}

/// Fetch response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchResponse {
    pub ok: bool,
    pub status: u16,
    pub status_text: String,
    pub headers: HashMap<String, String>,
    pub body: Option<String>,
    pub url: String,
}

/// WebSocket ready states.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[repr(u8)]
pub enum WebSocketState {
    Connecting = 0,
    Open = 1,
    Closing = 2,
    Closed = 3,
}

/// WebSocket options.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSocketOptions {
    pub protocols: Option<Vec<String>>,
}

/// The `lion.*` API trait that both JS and Lua implementations satisfy.
pub trait LionApi: Send + Sync {
    /// Event listeners
    fn on(&self, event: &str, callback: EventCallback) -> ScriptResult<()>;
    fn off(&self, event: &str) -> ScriptResult<()>;
    fn emit(&self, event: &str, data: serde_json::Value) -> ScriptResult<()>;

    /// Tween animations
    fn tween(
        &self,
        target: &str,
        properties: HashMap<String, serde_json::Value>,
        config: TweenConfig,
    ) -> ScriptResult<String>; // returns tween ID

    fn tween_cancel(&self, tween_id: &str) -> ScriptResult<()>;

    /// Downloads
    fn download(&self, options: DownloadOptions) -> ScriptResult<String>; // returns download ID

    /// Network
    fn fetch(&self, url: &str, options: Option<FetchOptions>) -> ScriptResult<FetchResponse>;
    fn websocket_new(&self, url: &str, options: Option<WebSocketOptions>) -> ScriptResult<u32>; // returns socket ID
    fn websocket_send(&self, socket_id: u32, data: String) -> ScriptResult<()>;
    fn websocket_close(&self, socket_id: u32, code: Option<u16>, reason: Option<String>) -> ScriptResult<()>;

    /// Utilities
    fn log(&self, level: LogLevel, message: &str) -> ScriptResult<()>;
    fn now(&self) -> f64; // milliseconds since epoch
    fn uuid(&self) -> String;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Default implementation of the LionApi that can be shared.
pub struct LionApiImpl {
    event_bus: EventBus,
    network: Arc<dyn NetworkProvider>,
}

impl LionApiImpl {
    pub fn new(network: Arc<dyn NetworkProvider>) -> Self {
        Self {
            event_bus: EventBus::new(),
            network,
        }
    }

    pub fn event_bus(&self) -> &EventBus {
        &self.event_bus
    }
}

impl LionApi for LionApiImpl {
    fn on(&self, event: &str, callback: EventCallback) -> ScriptResult<()> {
        self.event_bus.on(event, callback);
        Ok(())
    }

    fn off(&self, event: &str) -> ScriptResult<()> {
        self.event_bus.off(event);
        Ok(())
    }

    fn emit(&self, event: &str, data: serde_json::Value) -> ScriptResult<()> {
        self.event_bus.emit(event, data);
        Ok(())
    }

    fn tween(
        &self,
        target: &str,
        properties: HashMap<String, serde_json::Value>,
        config: TweenConfig,
    ) -> ScriptResult<String> {
        // In a real implementation, this would register the tween with the animation system
        // For now, return a dummy ID
        Ok(format!("tween_{}_{}", target, uuid::Uuid::new_v4().simple()))
    }

    fn tween_cancel(&self, tween_id: &str) -> ScriptResult<()> {
        // Cancel the tween
        Ok(())
    }

    fn download(&self, options: DownloadOptions) -> ScriptResult<String> {
        // In a real implementation, this would start a download via the network provider
        let download_id = format!("download_{}", uuid::Uuid::new_v4().simple());
        // Spawn download task...
        Ok(download_id)
    }

    fn fetch(&self, url: &str, options: Option<FetchOptions>) -> ScriptResult<FetchResponse> {
        let rt = tokio::runtime::Handle::try_current()
            .map_err(|_| ScriptError::Internal("No tokio runtime".to_string()))?;

        rt.block_on(async {
            self.network.fetch(url, options).await
        })
    }

    fn websocket_new(&self, url: &str, options: Option<WebSocketOptions>) -> ScriptResult<u32> {
        let rt = tokio::runtime::Handle::try_current()
            .map_err(|_| ScriptError::Internal("No tokio runtime".to_string()))?;

        rt.block_on(async {
            self.network.websocket_new(url, options).await
        })
    }

    fn websocket_send(&self, socket_id: u32, data: String) -> ScriptResult<()> {
        let rt = tokio::runtime::Handle::try_current()
            .map_err(|_| ScriptError::Internal("No tokio runtime".to_string()))?;

        rt.block_on(async {
            self.network.websocket_send(socket_id, data).await
        })
    }

    fn websocket_close(&self, socket_id: u32, code: Option<u16>, reason: Option<String>) -> ScriptResult<()> {
        let rt = tokio::runtime::Handle::try_current()
            .map_err(|_| ScriptError::Internal("No tokio runtime".to_string()))?;

        rt.block_on(async {
            self.network.websocket_close(socket_id, code, reason).await
        })
    }

    fn log(&self, level: LogLevel, message: &str) -> ScriptResult<()> {
        let prefix = match level {
            LogLevel::Debug => "[DEBUG]",
            LogLevel::Info => "[INFO]",
            LogLevel::Warn => "[WARN]",
            LogLevel::Error => "[ERROR]",
        };
        println!("{} {}", prefix, message);
        Ok(())
    }

    fn now(&self) -> f64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as f64
    }

    fn uuid(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }
}

/// Network provider trait for fetch/WebSocket.
#[async_trait::async_trait]
pub trait NetworkProvider: Send + Sync {
    async fn fetch(&self, url: &str, options: Option<FetchOptions>) -> ScriptResult<FetchResponse>;
    async fn websocket_new(&self, url: &str, options: Option<WebSocketOptions>) -> ScriptResult<u32>;
    async fn websocket_send(&self, socket_id: u32, data: String) -> ScriptResult<()>;
    async fn websocket_close(&self, socket_id: u32, code: Option<u16>, reason: Option<String>) -> ScriptResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_easing_functions() {
        assert_eq!(EasingFunction::Linear.apply(0.0), 0.0);
        assert_eq!(EasingFunction::Linear.apply(1.0), 1.0);
        assert_eq!(EasingFunction::Linear.apply(0.5), 0.5);

        assert!(EasingFunction::EaseIn.apply(0.5) < 0.5);
        assert!(EasingFunction::EaseOut.apply(0.5) > 0.5);
    }

    #[test]
    fn test_tween_config_default() {
        let config = TweenConfig::default();
        assert_eq!(config.duration, 300.0);
        assert!(matches!(config.easing, EasingFunction::EaseOut));
    }

    #[test]
    fn test_event_bus() {
        let bus = EventBus::new();
        let called = Arc::new(Mutex::new(false));
        let called_clone = called.clone();

        bus.on("test", Box::new(move |_| {
            *called_clone.lock().unwrap() = true;
        }));

        bus.emit("test", serde_json::json!({}));
        assert!(*called.lock().unwrap());
    }
}