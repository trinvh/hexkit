//! X.509 certificate decoding (PEM). Generation lives in `x509gen`.

use crate::error::{ToolError, ToolResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize)]
pub struct CertInfo {
    pub subject: String,
    pub issuer: String,
    pub serial: String,
    pub not_before: String,
    pub not_after: String,
    pub signature_algorithm: String,
    /// Readable name of `signature_algorithm` (e.g. `sha256WithRSAEncryption`);
    /// the dotted OID when the registry doesn't know it.
    pub signature_algorithm_name: String,
    pub version: String,
}

/// Decode a PEM-encoded X.509 certificate into its key fields.
pub fn decode(input: &str) -> ToolResult<CertInfo> {
    if !input.contains("BEGIN CERTIFICATE") {
        return Err(ToolError::invalid_input(
            "expected a PEM-encoded certificate",
        ));
    }
    let block = pem::parse(input).map_err(|e| ToolError::invalid_input(e.to_string()))?;
    let der = block.into_contents();
    let (_, cert) = x509_parser::parse_x509_certificate(&der)
        .map_err(|e| ToolError::invalid_input(e.to_string()))?;

    let sig_oid = &cert.signature_algorithm.algorithm;
    let sig_name = x509_parser::objects::oid2sn(sig_oid, x509_parser::objects::oid_registry())
        .map(str::to_string)
        .unwrap_or_else(|_| sig_oid.to_id_string());

    Ok(CertInfo {
        subject: cert.subject().to_string(),
        issuer: cert.issuer().to_string(),
        serial: cert.raw_serial_as_string(),
        not_before: cert.validity().not_before.to_string(),
        not_after: cert.validity().not_after.to_string(),
        signature_algorithm: sig_oid.to_id_string(),
        signature_algorithm_name: sig_name,
        version: cert.version().to_string(),
    })
}

#[derive(Deserialize)]
struct OneInput {
    input: String,
}

pub fn dispatch(action: &str, params: Value) -> ToolResult<Value> {
    let invalid = |e: serde_json::Error| ToolError::invalid_input(e.to_string());
    let output = match action {
        "x509.decode" => {
            let parsed: OneInput = serde_json::from_value(params).map_err(invalid)?;
            serde_json::to_value(decode(&parsed.input)?)
        }
        "x509.generate" => {
            let parsed: crate::x509gen::GenerateParams =
                serde_json::from_value(params).map_err(invalid)?;
            serde_json::to_value(crate::x509gen::generate(&parsed)?)
        }
        _ => {
            return Err(ToolError::invalid_input(format!(
                "unknown action: {action}"
            )))
        }
    };
    output.map_err(|e| ToolError::other(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_a_generated_certificate() {
        let params = serde_json::from_value(serde_json::json!({ "common_name": "hexkit.example" }));
        let generated = crate::x509gen::generate(&params.unwrap()).unwrap();
        let info = decode(&generated.certificate).unwrap();
        assert!(!info.serial.is_empty());
        assert!(!info.not_before.is_empty());
        assert!(!info.signature_algorithm.is_empty());
    }

    #[test]
    fn rejects_non_pem_input() {
        assert!(matches!(
            decode("not a cert"),
            Err(ToolError::InvalidInput(_))
        ));
    }
}
