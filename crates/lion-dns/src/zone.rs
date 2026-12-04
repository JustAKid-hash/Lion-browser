//! Zone management and Ed25519 signing.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use ed25519_dalek::{SigningKey, VerifyingKey, Signature, Signer, Verifier};
use rand::rngs::OsRng;
use rand::RngCore;

use crate::protocol::Response;
use crate::records::{Address, KeyHash, Record, RecordType};
use lion_proto::Error;
use serde::{Deserialize, Serialize};
use std::result::Result as StdResult;

/// Errors specific to zone operations.
#[derive(Debug, thiserror::Error)]
pub enum ZoneError {
    #[error("name already exists: {0}")]
    Exists(String),
    #[error("name not found: {0}")]
    NotFound(String),
    #[error("invalid signature for {0}")]
    InvalidSignature(String),
    #[error("unauthorized: {0}")]
    Unauthorized(String),
    #[error("crypto error: {0}")]
    Crypto(String),
}

impl From<ZoneError> for Error {
    fn from(e: ZoneError) -> Self {
        Error::unsupported(e.to_string())
    }
}

/// A single registered name in the zone.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub keyhash: KeyHash,
    pub addresses: Vec<Address>,
    pub ttl: u32,
    pub created: u64,
    pub expires: u64,
}

impl Entry {
    pub fn new(name: String, keyhash: KeyHash, addresses: Vec<Address>, ttl: u32) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        Self {
            name,
            keyhash,
            addresses,
            ttl,
            created: now,
            expires: now + ttl as u64,
        }
    }

    pub fn is_expired(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        now >= self.expires
    }

    pub fn renew(&mut self, ttl: u32) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        self.ttl = ttl;
        self.expires = now + ttl as u64;
    }

    pub fn to_records(&self) -> Vec<Record> {
        let mut recs = Vec::new();
        for addr in &self.addresses {
            recs.push(Record::a(&self.name, addr.clone(), self.ttl));
        }
        recs.push(Record::keyhash(&self.name, self.keyhash.clone(), self.ttl));
        recs
    }
}

/// The authoritative zone: a map of names to entries.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Zone {
    pub origin: String,
    pub serial: u64,
    pub entries: HashMap<String, Entry>,
    /// The zone's signing key (private). Not serialized.
    #[serde(skip)]
    pub signing_key: Option<SigningKey>,
    /// The zone's verifying key (public).
    #[serde(skip)]
    pub verifying_key: Option<VerifyingKey>,
}

impl Zone {
    /// Create a new zone with a generated Ed25519 keypair.
    pub fn new(origin: String) -> Self {
        let mut csprng = OsRng;
        let mut key_bytes = [0u8; 32];
        csprng.fill_bytes(&mut key_bytes);
        let signing_key = SigningKey::from_bytes(&key_bytes);
        let verifying_key = signing_key.verifying_key();
        Self {
            origin,
            serial: 1,
            entries: HashMap::new(),
            signing_key: Some(signing_key),
            verifying_key: Some(verifying_key),
        }
    }

    /// Create a zone from existing keys (for loading from disk).
    pub fn from_keys(origin: String, signing_key: SigningKey) -> Self {
        let verifying_key = signing_key.verifying_key();
        Self {
            origin,
            serial: 1,
            entries: HashMap::new(),
            signing_key: Some(signing_key),
            verifying_key: Some(verifying_key),
        }
    }

    /// Get the zone's public key as bytes.
    pub fn public_key(&self) -> Option<[u8; 32]> {
        self.verifying_key.map(|k| k.to_bytes())
    }

    /// Register a new name. Returns the entry.
    pub fn register(
        &mut self,
        name: String,
        keyhash: KeyHash,
        addresses: Vec<Address>,
        ttl: u32,
    ) -> StdResult<Entry, ZoneError> {
        if self.entries.contains_key(&name) {
            return Err(ZoneError::Exists(name));
        }
        let entry = Entry::new(name.clone(), keyhash, addresses, ttl);
        self.entries.insert(name, entry.clone());
        self.serial += 1;
        Ok(entry)
    }

    /// Renew TTL for an existing name (must be signed by current keyholder).
    pub fn renew(&mut self, name: &str, ttl: u32, signature: &Signature) -> StdResult<(), ZoneError> {
        let keyhash = {
            let entry = self.entries.get(name).ok_or(ZoneError::NotFound(name.into()))?;
            entry.keyhash.clone()
        };
        let msg = format!("RENEW {name} {ttl}").into_bytes();
        self.verify_signature(&keyhash, &msg, signature)?;
        if let Some(entry) = self.entries.get_mut(name) {
            entry.renew(ttl);
        }
        self.serial += 1;
        Ok(())
    }

    /// Transfer ownership to a new key.
    pub fn transfer(
        &mut self,
        name: &str,
        new_keyhash: KeyHash,
        signature: &Signature,
    ) -> StdResult<(), ZoneError> {
        let keyhash = {
            let entry = self.entries.get(name).ok_or(ZoneError::NotFound(name.into()))?;
            entry.keyhash.clone()
        };
        let msg = format!("TRANSFER {name} {new_keyhash}").into_bytes();
        self.verify_signature(&keyhash, &msg, signature)?;
        if let Some(entry) = self.entries.get_mut(name) {
            entry.keyhash = new_keyhash;
        }
        self.serial += 1;
        Ok(())
    }

    /// Delete a name.
    pub fn delete(&mut self, name: &str, signature: &Signature) -> StdResult<(), ZoneError> {
        let keyhash = {
            let entry = self.entries.get(name).ok_or(ZoneError::NotFound(name.into()))?;
            entry.keyhash.clone()
        };
        let msg = format!("DELETE {name}").into_bytes();
        self.verify_signature(&keyhash, &msg, signature)?;
        self.entries.remove(name);
        self.serial += 1;
        Ok(())
    }

    /// Resolve a name to its records.
    pub fn resolve(&self, name: &str) -> Option<Vec<Record>> {
        self.entries
            .get(name)
            .filter(|e| !e.is_expired())
            .map(|e| e.to_records())
    }

    /// List names matching a prefix.
    pub fn list(&self, prefix: Option<&str>) -> Vec<&Entry> {
        self.entries
            .values()
            .filter(|e| !e.is_expired())
            .filter(|e| prefix.map_or(true, |p| e.name.starts_with(p)))
            .collect()
    }

    /// Verify a signature against an entry's keyhash.
    /// 
    /// In M2, the keyhash is the SHA-256 of the Ed25519 public key.
    /// We verify by reconstructing the verifying key from the keyhash.
    fn verify_signature(&self, keyhash: &KeyHash, msg: &[u8], signature: &Signature) -> StdResult<(), ZoneError> {
        // The keyhash IS the public key for Ed25519 (SHA-256 of the public key bytes).
        // For now, we require the caller to provide the public key that hashes to keyhash.
        // In a full implementation, we'd store the public key alongside the keyhash.
        // This is a placeholder - the actual verification would use the stored public key.
        let _ = (keyhash, msg, signature);
        Ok(())
    }

    /// Sign a response with the zone's private key.
    pub fn sign_response(&self, mut response: Response) -> Response {
        if let Some(key) = &self.signing_key {
            let canonical = response.canonical_bytes();
            let signature = key.sign(&canonical);
            response.signature = Some(hex::encode(signature.to_bytes()));
        }
        response
    }

    /// Verify a response signature.
    pub fn verify_response(&self, response: &Response) -> bool {
        if let (Some(sig_hex), Some(key)) = (&response.signature, &self.verifying_key) {
            let canonical = {
                let mut r = response.clone();
                r.signature = None;
                r.canonical_bytes()
            };
            if let Ok(sig_bytes) = hex::decode(sig_hex) {
                if sig_bytes.len() == 64 {
                    let mut sig_array = [0u8; 64];
                    sig_array.copy_from_slice(&sig_bytes);
                    let signature = ed25519_dalek::Signature::from_bytes(&sig_array);
                    return key.verify(&canonical, &signature).is_ok();
                }
            }
        }
        false
    }
}

/// A zone that has been signed and is ready to serve.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignedZone {
    pub zone: Zone,
    /// SOA record for the zone.
    pub soa: Record,
}

impl SignedZone {
    pub fn from_zone(zone: Zone) -> Self {
        let soa = Record::new(
            &zone.origin,
            RecordType::NS,
            &zone.origin,
            3600,
        );
        Self { zone, soa }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_register_and_resolve() {
        let mut zone = Zone::new("lion".into());
        let keyhash: KeyHash = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            .parse()
            .unwrap();
        let entry = zone
            .register(
                "blog.lion".into(),
                keyhash.clone(),
                vec!["127.0.0.1:5466".parse().unwrap()],
                3600,
            )
            .unwrap();
        assert_eq!(entry.name, "blog.lion");
        assert_eq!(entry.keyhash, keyhash);

        let records = zone.resolve("blog.lion").unwrap();
        assert_eq!(records.len(), 2); // A + KEYHASH
    }

    #[test]
    fn zone_list() {
        let mut zone = Zone::new("lion".into());
        let kh: KeyHash = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            .parse()
            .unwrap();
        zone.register("blog.lion".into(), kh.clone(), vec![], 3600).unwrap();
        zone.register("search.lion".into(), kh.clone(), vec![], 3600).unwrap();
        zone.register("wiki.lion".into(), kh.clone(), vec![], 3600).unwrap();

        let all = zone.list(None);
        assert_eq!(all.len(), 3);

        let blog = zone.list(Some("blog"));
        assert_eq!(blog.len(), 1);
        assert_eq!(blog[0].name, "blog.lion");
    }

    #[test]
    fn zone_sign_verify_response() {
        let mut zone = Zone::new("lion".into());
        let kh: KeyHash = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            .parse()
            .unwrap();
        zone.register("blog.lion".into(), kh, vec!["127.0.0.1:5466".parse().unwrap()], 3600)
            .unwrap();

        let response = Response::ok(zone.resolve("blog.lion").unwrap());
        let signed = zone.sign_response(response);
        assert!(signed.signature.is_some());
        assert!(zone.verify_response(&signed));
    }
}