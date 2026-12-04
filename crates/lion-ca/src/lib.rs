//! LIONCA — the certificate authority behind `lion://`.
//!
//! The browser trusts exactly one thing to start with: the LIONCA root. That
//! root is created once, in the user's Lion home (`%USERPROFILE%\.lion` by
//! default, or `$LION_HOME`), and every `liond` leaf is signed by it. The root
//! is deliberately small and boring: Ed25519, key-cert-sign, ten years.
//!
//! Leaves are short-lived (seven days) and regenerated whenever `liond` starts.
//! M2 will bind each leaf's public key into the signed LIONDNS record, which is
//! what makes the cleartext `101` safe even against a CA that issues a
//! substituted certificate.
//!
//! The leaf's public-key hash is mirrored to `server.keyhash` so `liond` can
//! put it in `HELLO-ACK` without parsing X.509 at runtime.

#![forbid(unsafe_code)]

use std::fmt;
use std::fs;
use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose, PublicKeyData, SanType, PKCS_ED25519,
};
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime};

/// Common name of the root every Lion browser pins.
pub const ROOT_COMMON_NAME: &str = "LIONCA Root R1";
/// Common name given to the server leaf.
pub const LEAF_COMMON_NAME: &str = "liond";
/// Leaf lifetime. Short on purpose: LIONCA can rotate leaves weekly.
pub const LEAF_LIFETIME_DAYS: i64 = 7;

/// Environment variable that moves the Lion home directory.
pub const HOME_ENV: &str = "LION_HOME";

#[derive(Debug)]
pub enum CaError {
    Io(io::Error),
    Rcgen(rcgen::Error),
    /// One half of the root exists without the other.
    BrokenRoot(PathBuf),
    InvalidDomain(String),
}

impl fmt::Display for CaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaError::Io(e) => write!(f, "certificate storage: {e}"),
            CaError::Rcgen(e) => write!(f, "certificate generation: {e}"),
            CaError::BrokenRoot(path) => write!(
                f,
                "LIONCA root is incomplete at {}: both ca.pem and ca.key are required",
                path.display()
            ),
            CaError::InvalidDomain(domain) => write!(f, "`{domain}` is not a usable certificate name"),
        }
    }
}

impl std::error::Error for CaError {}

impl From<io::Error> for CaError {
    fn from(value: io::Error) -> Self {
        CaError::Io(value)
    }
}

impl From<rcgen::Error> for CaError {
    fn from(value: rcgen::Error) -> Self {
        CaError::Rcgen(value)
    }
}

pub type Result<T> = std::result::Result<T, CaError>;

/// The Lion home, which holds the root and any future browser state.
///
/// `$LION_HOME` wins so tests and portable installs can redirect everything
/// without touching the real profile.
pub fn default_dir() -> PathBuf {
    if let Some(home) = std::env::var_os(HOME_ENV) {
        return PathBuf::from(home);
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".lion")
}

/// File layout inside the Lion home.
#[derive(Clone, Debug)]
pub struct Paths {
    dir: PathBuf,
}

impl Paths {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn default_home() -> Self {
        Self::new(default_dir())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn root_cert(&self) -> PathBuf {
        self.dir.join("ca.pem")
    }

    pub fn root_key(&self) -> PathBuf {
        self.dir.join("ca.key")
    }

    pub fn leaf_cert(&self) -> PathBuf {
        self.dir.join("server.pem")
    }

    pub fn leaf_key(&self) -> PathBuf {
        self.dir.join("server.key")
    }

    /// `sha256:...` of the leaf public key, as sent in `HELLO-ACK`.
    pub fn leaf_keyhash(&self) -> PathBuf {
        self.dir.join("server.keyhash")
    }

    fn create_dir(&self) -> Result<()> {
        fs::create_dir_all(&self.dir)?;
        Ok(())
    }
}

/// What `liond` needs after `ensure`.
#[derive(Clone, Debug)]
pub struct Identity {
    pub root_cert: PathBuf,
    pub cert: PathBuf,
    pub key: PathBuf,
    /// `sha256:<lowercase hex>` of the leaf's SubjectPublicKeyInfo.
    pub cert_key: String,
    /// True when this call created the root rather than loading it.
    pub root_created: bool,
    /// Names covered by the leaf, for logging.
    pub domains: Vec<String>,
}

/// Ensures root + leaf in the default Lion home.
pub fn ensure(domains: &[String]) -> Result<Identity> {
    ensure_in(&Paths::default_home(), domains)
}

/// Ensures a root and a fresh server leaf for `domains`.
///
/// The root is created once and reused; the leaf is rewritten on every call so
/// a changed host list or an expired certificate never needs manual cleanup.
pub fn ensure_in(paths: &Paths, domains: &[String]) -> Result<Identity> {
    if domains.is_empty() {
        return Err(CaError::InvalidDomain("empty host list".into()));
    }
    paths.create_dir()?;
    let now = OffsetDateTime::now_utc();
    let (root_params, root_key, root_created) = load_or_create_root(paths, now)?;

    let leaf_params = leaf_params(domains, now)?;
    let leaf_key = KeyPair::generate_for(&PKCS_ED25519)?;
    let issuer = Issuer::new(root_params, root_key);
    let leaf = leaf_params.signed_by(&leaf_key, &issuer)?;

    let cert_key = key_hash(&leaf_key);
    fs::write(paths.leaf_cert(), leaf.pem())?;
    write_private(&paths.leaf_key(), &leaf_key.serialize_pem())?;
    fs::write(paths.leaf_keyhash(), format!("{cert_key}\n"))?;

    Ok(Identity {
        root_cert: paths.root_cert(),
        cert: paths.leaf_cert(),
        key: paths.leaf_key(),
        cert_key,
        root_created,
        domains: domains.to_vec(),
    })
}

fn load_or_create_root(
    paths: &Paths,
    now: OffsetDateTime,
) -> Result<(CertificateParams, KeyPair, bool)> {
    let cert_path = paths.root_cert();
    let key_path = paths.root_key();
    let have_cert = cert_path.exists();
    let have_key = key_path.exists();

    if have_cert && have_key {
        let key_pem = fs::read_to_string(&key_path)?;
        let key = KeyPair::from_pem(&key_pem)?;
        return Ok((root_params(now), key, false));
    }
    if have_cert || have_key {
        return Err(CaError::BrokenRoot(paths.dir().to_path_buf()));
    }

    let key = KeyPair::generate_for(&PKCS_ED25519)?;
    let params = root_params(now);
    let cert = params.self_signed(&key)?;
    fs::write(&cert_path, cert.pem())?;
    write_private(&key_path, &key.serialize_pem())?;
    Ok((params, key, true))
}

fn root_params(now: OffsetDateTime) -> CertificateParams {
    let mut params = CertificateParams::new(Vec::<String>::new())
        .expect("an empty subject-alt-name list is valid");
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.distinguished_name.push(DnType::OrganizationName, "Lion Network");
    params.distinguished_name.push(DnType::CommonName, ROOT_COMMON_NAME);
    params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    params.not_before = now - Duration::hours(1);
    params.not_after = now + Duration::days(3650);
    params
}

fn leaf_params(domains: &[String], now: OffsetDateTime) -> Result<CertificateParams> {
    for domain in domains {
        if domain.is_empty() || domain.len() > 253 {
            return Err(CaError::InvalidDomain(domain.clone()));
        }
    }
    let mut params = CertificateParams::new(domains.to_vec())?;
    for domain in domains {
        if let Ok(ip) = domain.parse::<IpAddr>() {
            params.subject_alt_names.push(SanType::IpAddress(ip));
        }
    }
    params.is_ca = IsCa::NoCa;
    params
        .distinguished_name
        .push(DnType::OrganizationName, "Lion Network");
    params
        .distinguished_name
        .push(DnType::CommonName, LEAF_COMMON_NAME);
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    params.use_authority_key_identifier_extension = true;
    params.not_before = now - Duration::hours(1);
    params.not_after = now + Duration::days(LEAF_LIFETIME_DAYS);
    Ok(params)
}

/// `sha256:hex` of the key pair's SubjectPublicKeyInfo.
pub fn key_hash(key: &KeyPair) -> String {
    let spki = key.subject_public_key_info();
    let digest = Sha256::digest(&spki);
    let mut hex = String::with_capacity(7 + digest.len() * 2);
    hex.push_str("sha256:");
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

fn write_private(path: &Path, contents: &str) -> Result<()> {
    fs::write(path, contents)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("lion-ca-test-{name}-{}-{nanos}", std::process::id()))
    }

    #[test]
    fn creates_a_root_once_and_rotates_leaves() {
        let dir = temp_dir("root");
        let paths = Paths::new(&dir);
        let hosts = vec!["blog.lion".to_string(), "localhost".to_string()];

        let first = ensure_in(&paths, &hosts).unwrap();
        assert!(first.root_created);
        assert!(first.cert_key.starts_with("sha256:"));
        assert_eq!(first.cert_key.len(), 7 + 64);
        let root_pem = fs::read_to_string(paths.root_cert()).unwrap();
        assert!(root_pem.contains("BEGIN CERTIFICATE"));
        assert!(fs::read_to_string(paths.leaf_cert()).unwrap().contains("BEGIN CERTIFICATE"));

        let second = ensure_in(&paths, &hosts).unwrap();
        assert!(!second.root_created, "root must not be regenerated");
        assert_eq!(
            fs::read_to_string(paths.root_cert()).unwrap(),
            root_pem,
            "root bytes must be stable across runs"
        );
        assert_ne!(first.cert_key, second.cert_key, "each start gets a new leaf key");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn refuses_half_a_root() {
        let dir = temp_dir("broken");
        let paths = Paths::new(&dir);
        paths.create_dir().unwrap();
        fs::write(paths.root_cert(), "not a root").unwrap();
        let err = ensure_in(&paths, &["blog.lion".to_string()]).unwrap_err();
        assert!(matches!(err, CaError::BrokenRoot(_)));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rejects_empty_host_lists() {
        let dir = temp_dir("empty");
        let paths = Paths::new(&dir);
        assert!(ensure_in(&paths, &[]).is_err());
        fs::remove_dir_all(&dir).ok();
    }
}
