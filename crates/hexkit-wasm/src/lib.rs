//! WebAssembly entry point for Hexkit's browser version.
//!
//! Exposes the same `devtools_core::run(action, params)` dispatcher the Tauri
//! `run_action` command and the CLI use, so the web build runs identical Rust
//! code. Params and results cross the boundary as JSON strings, which keeps
//! the JS side free of serde glue and preserves key order exactly as on desktop.

use devtools_core::ToolError;
use serde_json::Value;

/// Run `action` with JSON-encoded `params` and return the JSON-encoded result.
///
/// On failure, returns the JSON-encoded [`ToolError`] (`{"kind","message"}`),
/// the same shape the desktop app receives over Tauri IPC.
pub fn run_json(action: &str, params_json: &str) -> Result<String, String> {
    let params: Value = serde_json::from_str(params_json).map_err(|e| {
        encode_error(&ToolError::invalid_input(format!(
            "params are not valid JSON: {e}"
        )))
    })?;
    let result = devtools_core::run(action, params).map_err(|e| encode_error(&e))?;
    serde_json::to_string(&result).map_err(|e| encode_error(&ToolError::other(e.to_string())))
}

fn encode_error(error: &ToolError) -> String {
    serde_json::to_string(error)
        .unwrap_or_else(|_| r#"{"kind":"other","message":"unknown error"}"#.into())
}

#[cfg(target_arch = "wasm32")]
mod bindings {
    use wasm_bindgen::prelude::*;

    /// JS: `run_action(action: string, paramsJson: string): string`.
    /// Throws the JSON-encoded `ToolError` string on failure.
    /// JS: `namespaces(): string` — JSON array of the action namespaces this
    /// module can run, so the loader knows when to fetch the full module.
    #[wasm_bindgen]
    pub fn namespaces() -> String {
        serde_json::to_string(&devtools_core::namespaces()).unwrap_or_else(|_| "[]".into())
    }

    #[wasm_bindgen]
    pub fn run_action(action: &str, params_json: &str) -> Result<String, JsValue> {
        super::run_json(action, params_json).map_err(|e| JsValue::from_str(&e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_an_action_and_returns_json() {
        let out = run_json("json.minify", r#"{"input":"{ \"a\": 1 }"}"#).unwrap();
        assert_eq!(out, r#""{\"a\":1}""#);
    }

    #[test]
    fn tool_errors_are_encoded_like_tauri_ipc() {
        let err = run_json("bogus.thing", "{}").unwrap_err();
        let value: Value = serde_json::from_str(&err).unwrap();
        assert_eq!(value["kind"], "invalid_input");
        assert!(value["message"]
            .as_str()
            .unwrap()
            .contains("unknown action"));
    }

    #[test]
    fn malformed_params_are_invalid_input() {
        let err = run_json("json.minify", "not json").unwrap_err();
        assert!(err.contains("invalid_input"));
    }
}
