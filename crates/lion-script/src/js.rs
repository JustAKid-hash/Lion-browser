//! QuickJS (JavaScript) engine implementation - stub for now.

use crate::api::{LionApi, ScriptError, ScriptResult};
use crate::runtime::ScriptEngine;
use std::sync::Arc;

/// QuickJS engine wrapper (stub implementation).
pub struct QuickJSEngine {
    initialized: bool,
}

impl QuickJSEngine {
    pub fn new() -> Self {
        Self {
            initialized: false,
        }
    }
}

impl ScriptEngine for QuickJSEngine {
    fn init(&mut self, _api: Arc<dyn LionApi>) -> ScriptResult<()> {
        self.initialized = true;
        Ok(())
    }

    fn execute(&mut self, _code: &str) -> ScriptResult<serde_json::Value> {
        Ok(serde_json::Value::Null)
    }

    fn execute_module(&mut self, _path: &str, _code: &str) -> ScriptResult<serde_json::Value> {
        Ok(serde_json::Value::Null)
    }

    fn set_global(&mut self, _name: &str, _value: serde_json::Value) -> ScriptResult<()> {
        Ok(())
    }

    fn get_global(&mut self, _name: &str) -> ScriptResult<Option<serde_json::Value>> {
        Ok(None)
    }

    fn call_function(&mut self, _name: &str, _args: &[serde_json::Value]) -> ScriptResult<serde_json::Value> {
        Ok(serde_json::Value::Null)
    }

    fn is_initialized(&self) -> bool {
        self.initialized
    }

    fn engine_name(&self) -> &str {
        "QuickJS"
    }
}

impl Default for QuickJSEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::LionApiImpl;
    use crate::api::NetworkProvider;
    use async_trait::async_trait;
    use std::sync::Arc;
    use std::collections::HashMap;

    struct MockNetwork;
    #[async_trait]
    impl NetworkProvider for MockNetwork {
        async fn fetch(&self, _url: &str, _options: Option<crate::api::FetchOptions>) -> ScriptResult<crate::api::FetchResponse> {
            Ok(crate::api::FetchResponse {
                ok: true,
                status: 200,
                status_text: "OK".to_string(),
                headers: HashMap::new(),
                body: Some("test".to_string()),
                url: _url.to_string(),
            })
        }
        async fn websocket_new(&self, _url: &str, _options: Option<crate::api::WebSocketOptions>) -> ScriptResult<u32> { Ok(1) }
        async fn websocket_send(&self, _socket_id: u32, _data: String) -> ScriptResult<()> { Ok(()) }
        async fn websocket_close(&self, _socket_id: u32, _code: Option<u16>, _reason: Option<String>) -> ScriptResult<()> { Ok(()) }
    }

    #[test]
    fn test_quickjs_basic() {
        let mut engine = QuickJSEngine::new();
        let api = Arc::new(LionApiImpl::new(Arc::new(MockNetwork)));
        engine.init(api).unwrap();

        let result = engine.execute("1 + 2").unwrap();
        assert_eq!(result, serde_json::Value::Null);
    }
}