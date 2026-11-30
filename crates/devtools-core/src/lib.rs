//! Pure, Tauri-independent logic for all Hexkit developer tools.
//!
//! Every tool's transformation lives here as a plain function returning
//! [`ToolResult`], so it can be unit-tested without a Tauri runtime. The
//! `src-tauri` crate exposes these as thin `#[tauri::command]` wrappers.

pub mod actions;
pub mod aescrypt;
pub mod base32;
pub mod base58;
pub mod base64;
pub mod chmod;
pub mod cidr;
pub mod dockercompose;
pub mod gzipcodec;
#[cfg(feature = "full")]
pub mod htmlmd;
pub mod pwhash;
pub mod toml_convert;
pub mod totp;
pub mod color;
pub mod creditcard;
pub mod cron;
#[cfg(feature = "full")]
pub mod css;
pub mod csvjson;
pub mod curlcode;
pub mod deeplink;
pub mod detect;
mod error;
pub mod escape;
pub mod hash;
pub mod hex;
pub mod html;
#[cfg(feature = "full")]
pub mod htmlfmt;
pub mod httpreq;
pub mod ids;
pub mod inspector;
#[cfg(feature = "full")]
pub mod js;
pub mod json;
pub mod jsoncode;
pub mod jsx;
pub mod jwt;
pub mod lines;
pub mod lorem;
pub mod luhn;
pub mod markdown;
pub mod numbase;
#[cfg(feature = "full")]
pub mod pgp;
pub mod php;
#[cfg(feature = "full")]
pub mod qr;
pub mod random;
pub mod regexp;
pub mod sql;
pub mod svg;
pub mod textcase;
pub mod textdiff;
pub mod tlv;
pub mod unixtime;
pub mod urls;
pub mod x509;
pub mod x509gen;
pub mod xml;
pub mod yaml;

pub use actions::{namespaces, run};
pub use deeplink::parse_deep_link;
pub use error::{ToolError, ToolResult};
