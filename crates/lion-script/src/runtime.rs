//! Script runtime abstraction for JavaScript and Lua engines.

use crate::api::{LionApi, ScriptError, ScriptResult};
use std::sync::Arc;

/// A script engine that can execute code and expose the Lion API.
pub trait ScriptEngine: Send + Sync {
    /// Initialize the engine with the Lion API.
    fn init(&mut self, api: Arc<dyn LionApi>) -> ScriptResult<()>;

    /// Execute a script string.
    fn execute(&mut self, code: &str) -> ScriptResult<serde_json::Value>;

    /// Execute a script from a file/module.
    fn execute_module(&mut self, path: &str, code: &str) -> ScriptResult<serde_json::Value>;

    /// Set a global variable.
    fn set_global(&mut self, name: &str, value: serde_json::Value) -> ScriptResult<()>;

    /// Get a global variable.
    fn get_global(&mut self, name: &str) -> ScriptResult<Option<serde_json::Value>>;

    /// Call a global function.
    fn call_function(&mut self, name: &str, args: &[serde_json::Value]) -> ScriptResult<serde_json::Value>;

    /// Check if the engine is initialized.
    fn is_initialized(&self) -> bool;

    /// Engine name (e.g., "QuickJS", "Lua").
    fn engine_name(&self) -> &str;
}

/// A runtime that manages one or more script engines.
pub trait ScriptRuntime: Send + Sync {
    /// Create a new script engine.
    fn create_engine(&self) -> Box<dyn ScriptEngine>;

    /// Runtime name.
    fn runtime_name(&self) -> &str;
}

/// JavaScript runtime using QuickJS.
pub struct QuickJSRuntime;

impl ScriptRuntime for QuickJSRuntime {
    fn create_engine(&self) -> Box<dyn ScriptEngine> {
        Box::new(crate::js::QuickJSEngine::new())
    }

    fn runtime_name(&self) -> &str {
        "QuickJS"
    }
}

/// Lua runtime using mlua.
pub struct LuaRuntime;

impl ScriptRuntime for LuaRuntime {
    fn create_engine(&self) -> Box<dyn ScriptEngine> {
        Box::new(crate::lua::LuaEngine::new())
    }

    fn runtime_name(&self) -> &str {
        "Lua"
    }
}

/// Registry of available script runtimes.
pub struct RuntimeRegistry {
    runtimes: Vec<Box<dyn ScriptRuntime>>,
}

impl Default for RuntimeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeRegistry {
    pub fn new() -> Self {
        Self {
            runtimes: vec![
                Box::new(QuickJSRuntime),
                Box::new(LuaRuntime),
            ],
        }
    }

    pub fn get(&self, name: &str) -> Option<&dyn ScriptRuntime> {
        self.runtimes.iter().find(|r| r.runtime_name() == name).map(|r| r.as_ref())
    }

    pub fn all(&self) -> &[Box<dyn ScriptRuntime>] {
        &self.runtimes
    }

    pub fn register(&mut self, runtime: Box<dyn ScriptRuntime>) {
        self.runtimes.push(runtime);
    }
}

/// Script context for a page - holds the engine and API.
pub struct ScriptContext {
    engine: Box<dyn ScriptEngine>,
    api: Arc<dyn LionApi>,
}

impl ScriptContext {
    pub fn new(runtime: &dyn ScriptRuntime, api: Arc<dyn LionApi>) -> ScriptResult<Self> {
        let mut engine = runtime.create_engine();
        engine.init(api.clone())?;
        Ok(Self { engine, api })
    }

    pub fn execute(&mut self, code: &str) -> ScriptResult<serde_json::Value> {
        self.engine.execute(code)
    }

    pub fn execute_module(&mut self, path: &str, code: &str) -> ScriptResult<serde_json::Value> {
        self.engine.execute_module(path, code)
    }

    pub fn set_global(&mut self, name: &str, value: serde_json::Value) -> ScriptResult<()> {
        self.engine.set_global(name, value)
    }

    pub fn get_global(&mut self, name: &str) -> ScriptResult<Option<serde_json::Value>> {
        self.engine.get_global(name)
    }

    pub fn call_function(&mut self, name: &str, args: &[serde_json::Value]) -> ScriptResult<serde_json::Value> {
        self.engine.call_function(name, args)
    }

    pub fn api(&self) -> &Arc<dyn LionApi> {
        &self.api
    }

    pub fn engine_name(&self) -> &str {
        self.engine.engine_name()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry() {
        let registry = RuntimeRegistry::new();
        assert!(registry.get("QuickJS").is_some());
        assert!(registry.get("Lua").is_some());
        assert!(registry.get("Python").is_none());
    }
}