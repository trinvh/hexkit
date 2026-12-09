//! Self-signed X.509 certificate generation for local development and tests.
//!
//! Keys come from pure-Rust crates (p256, ed25519-dalek, rsa) and are signed
//! through rcgen's `SigningKey` trait instead of rcgen's ring backend, so the
//! generator also builds for wasm32 (the browser version). The clock is read
//! with jiff, which works in the browser too.

use crate::error::{ToolError, ToolResult};
use crate::x509::{self, CertInfo};
use p256::elliptic_curve::Generate;
use p256::pkcs8::{EncodePrivateKey, LineEnding};
use rand::RngExt;
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, KeyUsagePurpose,
    PublicKeyData, SerialNumber, SignatureAlgorithm, SigningKey,
};
use rsa::pkcs1::EncodeRsaPublicKey;
use serde::{Deserialize, Serialize};
use signature::{SignatureEncoding, Signer};

/// Longest validity accepted, in days (10 years).
const MAX_DAYS: u32 = 3650;

/// Key type for the generated certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum KeyAlgorithm {
    #[serde(rename = "ecdsa-p256")]
    EcdsaP256,
    #[serde(rename = "ed25519")]
    Ed25519,
    #[serde(rename = "rsa-2048")]
    Rsa2048,
}

/// What to put in the certificate.
#[derive(Debug, Deserialize)]
pub struct GenerateParams {
    #[serde(default)]
    pub common_name: String,
    /// DNS names and IP addresses for the subjectAltName extension.
    #[serde(default)]
    pub sans: Vec<String>,
    #[serde(default)]
    pub organization: String,
    #[serde(default = "default_days")]
    pub days: u32,
    #[serde(default = "default_key")]
    pub key: KeyAlgorithm,
    /// Mark the certificate as a CA that can sign other certificates.
    #[serde(default)]
    pub is_ca: bool,
}

fn default_days() -> u32 {
    365
}

fn default_key() -> KeyAlgorithm {
    KeyAlgorithm::EcdsaP256
}

#[derive(Debug, Serialize)]
pub struct GeneratedCert {
    /// PEM `CERTIFICATE` block.
    pub certificate: String,
    /// PEM PKCS#8 `PRIVATE KEY` block.
    pub private_key: String,
    /// The certificate decoded, for display.
    pub info: CertInfo,
}

/// Generate a self-signed certificate and its private key.
///
/// The common name defaults to the first SAN. For a leaf, the SAN list defaults
/// to a hostname-like common name, because browsers ignore the CN and only
/// match hostnames against SANs.
pub fn generate(params: &GenerateParams) -> ToolResult<GeneratedCert> {
    if params.days == 0 || params.days > MAX_DAYS {
        return Err(ToolError::invalid_input(format!(
            "validity must be between 1 and {MAX_DAYS} days"
        )));
    }
    let mut sans: Vec<String> = params
        .sans
        .iter()
        .map(|san| san.trim().to_string())
        .filter(|san| !san.is_empty())
        .collect();
    let common_name = match params.common_name.trim() {
        "" => sans.first().cloned(),
        cn => Some(cn.to_string()),
    }
    .ok_or_else(|| ToolError::invalid_input("enter a common name or at least one SAN"))?;
    // A leaf's CN is normally its hostname; a CA's ("Hexkit Dev CA") isn't.
    if sans.is_empty() && !params.is_ca && !common_name.contains(char::is_whitespace) {
        sans.push(common_name.clone());
    }
    if let Some(bad) = sans.iter().find(|san| san.contains(char::is_whitespace)) {
        return Err(ToolError::invalid_input(format!("invalid SAN: {bad:?}")));
    }

    let mut cert_params =
        CertificateParams::new(sans).map_err(|e| ToolError::invalid_input(e.to_string()))?;
    cert_params
        .distinguished_name
        .push(DnType::CommonName, common_name);
    if !params.organization.trim().is_empty() {
        cert_params
            .distinguished_name
            .push(DnType::OrganizationName, params.organization.trim());
    }
    // jiff reads the clock in the browser too; time's own `now_utc` doesn't.
    let now = jiff::Timestamp::now().as_second();
    cert_params.not_before = timestamp(now)?;
    cert_params.not_after = timestamp(now + i64::from(params.days) * 86_400)?;
    cert_params.serial_number = Some(random_serial());
    if params.is_ca {
        cert_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        cert_params.key_usages = vec![
            KeyUsagePurpose::KeyCertSign,
            KeyUsagePurpose::CrlSign,
            KeyUsagePurpose::DigitalSignature,
        ];
    } else {
        cert_params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        if params.key == KeyAlgorithm::Rsa2048 {
            cert_params
                .key_usages
                .push(KeyUsagePurpose::KeyEncipherment);
        }
        cert_params.extended_key_usages = vec![
            ExtendedKeyUsagePurpose::ServerAuth,
            ExtendedKeyUsagePurpose::ClientAuth,
        ];
    }

    let key = Key::generate(params.key)?;
    let cert = cert_params
        .self_signed(&key)
        .map_err(|e| ToolError::other(format!("couldn't sign the certificate: {e}")))?;
    let certificate = cert.pem();
    Ok(GeneratedCert {
        info: x509::decode(&certificate)?,
        certificate,
        private_key: key.private_key_pem()?,
    })
}

fn timestamp(seconds: i64) -> ToolResult<time::OffsetDateTime> {
    time::OffsetDateTime::from_unix_timestamp(seconds).map_err(|e| ToolError::other(e.to_string()))
}

/// 16 random bytes with the top bit cleared, so the DER integer stays positive.
fn random_serial() -> SerialNumber {
    let mut bytes: [u8; 16] = rand::rng().random();
    bytes[0] &= 0x7f;
    SerialNumber::from_slice(&bytes)
}

/// A freshly generated key pair, plus its public key in the form rcgen embeds
/// (SEC1 point, raw Ed25519 key, or PKCS#1 `RSAPublicKey`).
struct Key {
    secret: Secret,
    public: Vec<u8>,
}

enum Secret {
    EcdsaP256(p256::ecdsa::SigningKey),
    Ed25519(ed25519_dalek::SigningKey),
    Rsa(Box<rsa::PrivateKey>),
}

impl Key {
    fn generate(algorithm: KeyAlgorithm) -> ToolResult<Self> {
        let mut rng = rand::rng();
        let key = match algorithm {
            KeyAlgorithm::EcdsaP256 => {
                let secret = p256::ecdsa::SigningKey::generate_from_rng(&mut rng);
                let public = secret
                    .verifying_key()
                    .to_sec1_point(false)
                    .as_bytes()
                    .to_vec();
                Key {
                    secret: Secret::EcdsaP256(secret),
                    public,
                }
            }
            KeyAlgorithm::Ed25519 => {
                let secret = ed25519_dalek::SigningKey::generate(&mut rng);
                let public = secret.verifying_key().to_bytes().to_vec();
                Key {
                    secret: Secret::Ed25519(secret),
                    public,
                }
            }
            KeyAlgorithm::Rsa2048 => {
                let secret = rsa::PrivateKey::new(&mut rng, 2048)
                    .map_err(|e| ToolError::other(format!("RSA key generation failed: {e}")))?;
                let public = secret
                    .to_public_key()
                    .to_pkcs1_der()
                    .map_err(|e| ToolError::other(e.to_string()))?
                    .into_vec();
                Key {
                    secret: Secret::Rsa(Box::new(secret)),
                    public,
                }
            }
        };
        Ok(key)
    }

    fn private_key_pem(&self) -> ToolResult<String> {
        let pem = match &self.secret {
            Secret::EcdsaP256(key) => key.to_pkcs8_pem(LineEnding::LF),
            Secret::Ed25519(key) => key.to_pkcs8_pem(LineEnding::LF),
            Secret::Rsa(key) => key.to_pkcs8_pem(LineEnding::LF),
        };
        pem.map(|pem| pem.to_string())
            .map_err(|e| ToolError::other(e.to_string()))
    }
}

impl PublicKeyData for Key {
    fn der_bytes(&self) -> &[u8] {
        &self.public
    }

    fn algorithm(&self) -> &'static SignatureAlgorithm {
        match self.secret {
            Secret::EcdsaP256(_) => &rcgen::PKCS_ECDSA_P256_SHA256,
            Secret::Ed25519(_) => &rcgen::PKCS_ED25519,
            Secret::Rsa(_) => &rcgen::PKCS_RSA_SHA256,
        }
    }
}

impl SigningKey for Key {
    fn sign(&self, msg: &[u8]) -> Result<Vec<u8>, rcgen::Error> {
        let signature = match &self.secret {
            Secret::EcdsaP256(key) => {
                let signature: p256::ecdsa::DerSignature = key.sign(msg);
                signature.to_vec()
            }
            Secret::Ed25519(key) => key.sign(msg).to_vec(),
            Secret::Rsa(key) => {
                let signer = rsa::pkcs1v15::SigningKey::<sha2::Sha256>::new((**key).clone());
                signer.sign(msg).to_vec()
            }
        };
        Ok(signature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use x509_parser::extensions::GeneralName;

    fn params(common_name: &str, sans: &[&str]) -> GenerateParams {
        GenerateParams {
            common_name: common_name.into(),
            sans: sans.iter().map(|s| s.to_string()).collect(),
            organization: String::new(),
            days: 30,
            key: KeyAlgorithm::EcdsaP256,
            is_ca: false,
        }
    }

    fn parse(cert_pem: &str) -> Vec<u8> {
        pem::parse(cert_pem).unwrap().into_contents()
    }

    fn sans_of(der: &[u8]) -> Vec<String> {
        let (_, cert) = x509_parser::parse_x509_certificate(der).unwrap();
        let ext = cert.subject_alternative_name().unwrap().unwrap();
        ext.value
            .general_names
            .iter()
            .map(|name| match name {
                GeneralName::DNSName(dns) => dns.to_string(),
                GeneralName::IPAddress(ip) => format!("ip:{}", ip.len()),
                other => format!("{other:?}"),
            })
            .collect()
    }

    #[rstest]
    #[case::ecdsa(KeyAlgorithm::EcdsaP256, "1.2.840.10045.4.3.2", "ecdsa-with-SHA256")]
    #[case::ed25519(KeyAlgorithm::Ed25519, "1.3.101.112", "ed25519")]
    #[case::rsa(
        KeyAlgorithm::Rsa2048,
        "1.2.840.113549.1.1.11",
        "sha256WithRSAEncryption"
    )]
    fn generates_a_verifiable_self_signed_cert(
        #[case] key: KeyAlgorithm,
        #[case] sig_oid: &str,
        #[case] sig_name: &str,
    ) {
        let mut p = params("localhost", &["localhost", "127.0.0.1"]);
        p.key = key;
        let out = generate(&p).unwrap();

        assert!(out.certificate.starts_with("-----BEGIN CERTIFICATE-----"));
        assert!(out.private_key.starts_with("-----BEGIN PRIVATE KEY-----"));
        assert_eq!(out.info.signature_algorithm, sig_oid);
        assert_eq!(out.info.signature_algorithm_name, sig_name);
        assert!(out.info.subject.contains("CN=localhost"));
        assert_eq!(out.info.subject, out.info.issuer);

        let der = parse(&out.certificate);
        let (_, cert) = x509_parser::parse_x509_certificate(&der).unwrap();
        // Self-signed: the signature checks out against its own public key.
        cert.verify_signature(None).unwrap();
    }

    #[test]
    fn puts_dns_names_and_ips_in_the_san_extension() {
        let out = generate(&params(
            "dev",
            &["dev.test", "*.dev.test", "10.0.0.1", "::1"],
        ))
        .unwrap();
        let sans = sans_of(&parse(&out.certificate));
        assert_eq!(sans, vec!["dev.test", "*.dev.test", "ip:4", "ip:16"]);
    }

    #[test]
    fn uses_the_common_name_as_san_when_none_given() {
        let out = generate(&params("api.local", &[])).unwrap();
        assert_eq!(sans_of(&parse(&out.certificate)), vec!["api.local"]);
    }

    #[test]
    fn uses_the_first_san_as_common_name_when_none_given() {
        let out = generate(&params("", &["first.test", "second.test"])).unwrap();
        assert!(out.info.subject.contains("CN=first.test"));
    }

    #[test]
    fn validity_starts_now_and_lasts_the_requested_days() {
        let mut p = params("localhost", &[]);
        p.days = 10;
        let out = generate(&p).unwrap();
        let der = parse(&out.certificate);
        let (_, cert) = x509_parser::parse_x509_certificate(&der).unwrap();
        let now = jiff::Timestamp::now().as_second();
        let start = cert.validity().not_before.timestamp();
        let end = cert.validity().not_after.timestamp();
        assert!((now - start).abs() < 120, "starts now");
        assert_eq!(end - start, 10 * 86_400);
    }

    #[test]
    fn ca_flag_sets_basic_constraints() {
        let mut p = params("Hexkit Dev CA", &[]);
        p.is_ca = true;
        let der = parse(&generate(&p).unwrap().certificate);
        let (_, cert) = x509_parser::parse_x509_certificate(&der).unwrap();
        assert!(cert.basic_constraints().unwrap().unwrap().value.ca);

        let leaf = parse(&generate(&params("leaf.test", &[])).unwrap().certificate);
        let (_, cert) = x509_parser::parse_x509_certificate(&leaf).unwrap();
        assert!(!cert.is_ca());
    }

    #[test]
    fn organization_goes_into_the_subject() {
        let mut p = params("localhost", &[]);
        p.organization = "Hexkit".into();
        assert!(generate(&p).unwrap().info.subject.contains("O=Hexkit"));
    }

    #[test]
    fn each_call_makes_a_new_key_and_serial() {
        let a = generate(&params("localhost", &[])).unwrap();
        let b = generate(&params("localhost", &[])).unwrap();
        assert_ne!(a.private_key, b.private_key);
        assert_ne!(a.info.serial, b.info.serial);
    }

    #[rstest]
    #[case::no_names(params("", &[]))]
    #[case::blank_names(params("  ", &["  "]))]
    #[case::zero_days(GenerateParams { days: 0, ..params("a.test", &[]) })]
    #[case::too_long(GenerateParams { days: 3651, ..params("a.test", &[]) })]
    #[case::bad_dns_name(params("a.test", &["bad name.test"]))]
    fn rejects_invalid_input(#[case] p: GenerateParams) {
        assert!(matches!(generate(&p), Err(ToolError::InvalidInput(_))));
    }

    #[test]
    fn dispatch_routes_x509_generate_with_defaults() {
        let out = x509::dispatch(
            "x509.generate",
            serde_json::json!({ "common_name": "localhost" }),
        )
        .unwrap();
        assert!(out["certificate"]
            .as_str()
            .unwrap()
            .contains("BEGIN CERTIFICATE"));
        assert_eq!(out["info"]["signature_algorithm"], "1.2.840.10045.4.3.2");
    }

    #[test]
    fn dispatch_rejects_unknown_key_types() {
        let err = x509::dispatch(
            "x509.generate",
            serde_json::json!({ "common_name": "a", "key": "dsa" }),
        )
        .unwrap_err();
        assert!(matches!(err, ToolError::InvalidInput(_)));
    }
}
