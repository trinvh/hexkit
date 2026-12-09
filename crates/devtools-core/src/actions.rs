//! Uniform action dispatcher: the single entry point shared by every adapter
//! (Tauri commands, the headless CLI, and the `hexkit://` deep-link handler).
//!
//! An action id is namespaced as `"<tool>.<verb>"` (e.g. `"json.format"`).
//! Params and results are JSON values so external callers need no Rust types.

use crate::error::{ToolError, ToolResult};
use serde_json::Value;

/// Declares the action namespaces once and generates both [`run`] and
/// [`namespaces`] from that list, so the two can never disagree. Entries marked
/// `#[cfg(feature = "full")]` exist only in builds with the heavy tools.
macro_rules! routes {
    ($($(#[$cfg:meta])* $namespace:literal => $module:ident,)*) => {
        /// Run an action by id with JSON `params`, returning a JSON result.
        ///
        /// Returns [`ToolError::InvalidInput`] for unknown actions, ids without a
        /// `<tool>.<verb>` namespace, or params that fail to deserialize. Tool-specific
        /// failures propagate unchanged.
        pub fn run(action: &str, params: Value) -> ToolResult<Value> {
            let (namespace, _verb) = action
                .split_once('.')
                .ok_or_else(|| ToolError::invalid_input(format!("malformed action id: {action}")))?;

            match namespace {
                $($(#[$cfg])* $namespace => crate::$module::dispatch(action, params),)*
                _ => Err(ToolError::invalid_input(format!("unknown action: {action}"))),
            }
        }

        /// Action namespaces (the `<tool>` part of `<tool>.<verb>`) this build can run.
        ///
        /// The browser build uses this to decide whether an action needs the
        /// larger module compiled with the `full` feature.
        // One push per entry so each can carry its own `#[cfg]`; a `vec![]`
        // literal can't hold cfg-gated elements.
        #[allow(clippy::vec_init_then_push)]
        pub fn namespaces() -> Vec<&'static str> {
            let mut list = Vec::new();
            $($(#[$cfg])* list.push($namespace);)*
            list
        }
    };
}

routes! {
    "json" => json,
    "base64" => base64,
    "url" => urls,
    "html" => html,
    "number" => numbase,
    "case" => textcase,
    "time" => unixtime,
    "hash" => hash,
    "id" => ids,
    "diff" => textdiff,
    "jwt" => jwt,
    "detect" => detect,
    "hex" => hex,
    "escape" => escape,
    "lines" => lines,
    "string" => inspector,
    "random" => random,
    "lorem" => lorem,
    "color" => color,
    "cron" => cron,
    "yaml" => yaml,
    "csv" => csvjson,
    "sql" => sql,
    "php" => php,
    "svg" => svg,
    "jsx" => jsx,
    #[cfg(feature = "full")] "css" => css,
    "xml" => xml,
    #[cfg(feature = "full")] "js" => js,
    #[cfg(feature = "full")] "htmlfmt" => htmlfmt,
    "regexp" => regexp,
    "markdown" => markdown,
    "x509" => x509,
    #[cfg(feature = "full")] "qr" => qr,
    "curl" => curlcode,
    "httpreq" => httpreq,
    "jsoncode" => jsoncode,
    "luhn" => luhn,
    "card" => creditcard,
    "tlv" => tlv,
    #[cfg(feature = "full")] "pgp" => pgp,
    "base32" => base32,
    "base58" => base58,
    "chmod" => chmod,
    "toml" => toml_convert,
    #[cfg(feature = "full")] "htmlmd" => htmlmd,
    "gzip" => gzipcodec,
    "pwhash" => pwhash,
    "aes" => aescrypt,
    "totp" => totp,
    "cidr" => cidr,
    "dockerc" => dockercompose,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn dispatches_json_format() {
        let out = run(
            "json.format",
            json!({ "input": "{\"a\":1}", "indent": "  " }),
        )
        .unwrap();
        assert_eq!(out, json!("{\n  \"a\": 1\n}"));
    }

    #[test]
    fn dispatches_json_minify() {
        let out = run("json.minify", json!({ "input": "{ \"a\": 1 }" })).unwrap();
        assert_eq!(out, json!("{\"a\":1}"));
    }

    #[test]
    fn unknown_verb_in_known_namespace_is_invalid_input() {
        let err = run("json.nope", json!({})).unwrap_err();
        assert!(matches!(err, ToolError::InvalidInput(_)));
    }

    #[test]
    fn unknown_namespace_is_invalid_input() {
        let err = run("bogus.thing", json!({})).unwrap_err();
        assert!(matches!(err, ToolError::InvalidInput(_)));
    }

    #[test]
    fn action_without_namespace_is_invalid_input() {
        let err = run("noseparator", json!({})).unwrap_err();
        assert!(matches!(err, ToolError::InvalidInput(_)));
    }

    #[test]
    fn missing_params_field_is_invalid_input() {
        // `indent` is required by json.format.
        let err = run("json.format", json!({ "input": "{}" })).unwrap_err();
        assert!(matches!(err, ToolError::InvalidInput(_)));
    }

    #[test]
    fn namespaces_reports_core_and_full_tools() {
        let list = namespaces();
        assert!(list.contains(&"json"));
        assert!(list.contains(&"time"));
        assert!(list.contains(&"x509"));
        assert_eq!(list.contains(&"pgp"), cfg!(feature = "full"));
        assert_eq!(list.contains(&"css"), cfg!(feature = "full"));
    }

    #[test]
    fn propagates_tool_errors() {
        let err = run("json.format", json!({ "input": "{bad}", "indent": "  " })).unwrap_err();
        assert!(matches!(err, ToolError::InvalidInput(_)));
    }
}
