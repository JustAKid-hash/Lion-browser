//! TLS configuration for both ends of a Lion connection.
//!
//! Lion speaks TLS 1.3 only and advertises exactly one ALPN protocol. The
//! certificate is always a short-lived LIONCA leaf; the root is the only
//! long-lived secret, and it never leaves the Lion home.

use std::io::BufReader;
use std::sync::{Arc, Once};

use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ClientConfig, RootCertStore, ServerConfig};
use sha2::{Digest, Sha256};

use lion_proto::protocol::ALPN;

use crate::{NetError, Result};

static PROVIDER: Once = Once::new();

/// Installs the ring crypto provider once per process.
///
/// rustls 0.23 keeps the provider in a process-wide slot; installing it here
/// means neither the browser nor `liond` has to remember to do it before the
/// first handshake.
pub fn install_provider() {
    PROVIDER.call_once(|| {
        // ring is the portable provider and keeps the Windows DLL small. It
        // has no post-quantum key exchange yet; Lion is a local-first network
        // and can switch providers without touching the protocol.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

/// Builds a client configuration that trusts exactly the supplied LIONCA root.
pub fn client_config(root_pem: &[u8]) -> Result<Arc<ClientConfig>> {
    install_provider();

    let mut roots = RootCertStore::empty();
    let mut reader = BufReader::new(root_pem);
    let certs = rustls_pemfile::certs(&mut reader)
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| NetError::InvalidCertificate(format!("root PEM: {e}")))?;
    if certs.is_empty() {
        return Err(NetError::InvalidCertificate(
            "the LIONCA root file contains no certificate".into(),
        ));
    }
    let (added, ignored) = roots.add_parsable_certificates(certs);
    if added == 0 {
        return Err(NetError::InvalidCertificate(format!(
            "the LIONCA root is not a usable certificate ({ignored} ignored)"
        )));
    }

    let mut config = ClientConfig::builder_with_protocol_versions(&[&rustls::version::TLS13])
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.alpn_protocols = vec![ALPN.to_vec()];
    Ok(Arc::new(config))
}

/// Builds a server configuration from a PEM chain and key.
pub fn server_config(cert_pem: &[u8], key_pem: &[u8]) -> Result<Arc<ServerConfig>> {
    install_provider();

    let mut cert_reader = BufReader::new(cert_pem);
    let certs = rustls_pemfile::certs(&mut cert_reader)
        .collect::<std::result::Result<Vec<CertificateDer<'static>>, _>>()
        .map_err(|e| NetError::InvalidCertificate(format!("server chain: {e}")))?;
    if certs.is_empty() {
        return Err(NetError::InvalidCertificate(
            "the server certificate file contains no certificate".into(),
        ));
    }

    let mut key_reader = BufReader::new(key_pem);
    let key: PrivateKeyDer<'static> = rustls_pemfile::private_key(&mut key_reader)
        .map_err(|e| NetError::InvalidCertificate(format!("server key: {e}")))?
        .ok_or_else(|| NetError::InvalidCertificate("the server key file is empty".into()))?;

    let mut config = ServerConfig::builder_with_protocol_versions(&[&rustls::version::TLS13])
        .with_no_client_auth()
        .with_single_cert(certs, key)?;
    config.alpn_protocols = vec![ALPN.to_vec()];
    Ok(Arc::new(config))
}

/// `sha256:<hex>` of a certificate's SubjectPublicKeyInfo.
///
/// The value is what `HELLO-ACK` announces and what LIONDNS will sign in M2,
/// so it must be computed from the same bytes on both sides. rcgen hashes the
/// key pair's SPKI; x509-parser's `subject_pki.raw` is that same DER sequence.
pub fn cert_key_of(cert_der: &[u8]) -> Result<String> {
    let (_, cert) = x509_parser::parse_x509_certificate(cert_der)
        .map_err(|e| NetError::InvalidCertificate(format!("{e}")))?;
    Ok(hash_bytes(cert.tbs_certificate.subject_pki.raw))
}

pub(crate) fn hash_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(7 + digest.len() * 2);
    out.push_str("sha256:");
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}
