//! DNS record types and encoding.

use std::fmt;
use std::str::FromStr;

use lion_proto::Error;
use serde::{Deserialize, Serialize};
use std::result::Result as StdResult;

/// A network address (IP:port).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Address {
    V4(std::net::SocketAddrV4),
    V6(std::net::SocketAddrV6),
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Address::V4(addr) => write!(f, "{addr}"),
            Address::V6(addr) => write!(f, "{addr}"),
        }
    }
}

impl FromStr for Address {
    type Err = Error;
    fn from_str(s: &str) -> StdResult<Self, Error> {
        if s.starts_with('[') {
            // Input format: "[::1]:5466" - SocketAddrV6 expects brackets
            let addr = s
                .parse::<std::net::SocketAddrV6>()
                .map_err(|_| Error::malformed("invalid IPv6 address"))?;
            Ok(Address::V6(addr))
        } else {
            let addr = s
                .parse::<std::net::SocketAddrV4>()
                .map_err(|_| Error::malformed("invalid IPv4 address"))?;
            Ok(Address::V4(addr))
        }
    }
}

/// SHA-256 key hash as used in LION protocol.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyHash(pub [u8; 32]);

impl fmt::Display for KeyHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "sha256:{}", hex::encode(self.0))
    }
}

impl FromStr for KeyHash {
    type Err = Error;
    fn from_str(s: &str) -> StdResult<Self, Error> {
        let hex = s
            .strip_prefix("sha256:")
            .ok_or_else(|| Error::malformed("keyhash must start with sha256:"))?;
        if hex.len() != 64 {
            return Err(Error::malformed("keyhash must be 64 hex chars"));
        }
        let mut bytes = [0u8; 32];
        for (i, chunk) in hex.as_bytes().chunks(2).enumerate() {
            let byte = std::str::from_utf8(chunk)
                .ok()
                .and_then(|s| u8::from_str_radix(s, 16).ok())
                .ok_or_else(|| Error::malformed("invalid hex in keyhash"))?;
            bytes[i] = byte;
        }
        Ok(KeyHash(bytes))
    }
}

/// DNS record types supported by LIONDNS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordType {
    /// IPv4 or IPv6 address + port.
    A,
    /// SHA-256 of the server's TLS certificate public key.
    KeyHash,
    /// Text record (arbitrary data).
    TXT,
    /// Delegation to another zone (NS record).
    NS,
}

impl fmt::Display for RecordType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                RecordType::A => "A",
                RecordType::KeyHash => "KEYHASH",
                RecordType::TXT => "TXT",
                RecordType::NS => "NS",
            }
        )
    }
}

impl FromStr for RecordType {
    type Err = Error;
    fn from_str(s: &str) -> StdResult<Self, Error> {
        Ok(match s.to_ascii_uppercase().as_str() {
            "A" => RecordType::A,
            "KEYHASH" => RecordType::KeyHash,
            "TXT" => RecordType::TXT,
            "NS" => RecordType::NS,
            _ => return Err(Error::malformed(format!("unknown record type: {s}"))),
        })
    }
}

/// A single DNS record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub name: String,
    pub rtype: RecordType,
    pub value: String,
    pub ttl: u32,
}

impl Record {
    pub fn new(name: impl Into<String>, rtype: RecordType, value: impl Into<String>, ttl: u32) -> Self {
        Self {
            name: name.into(),
            rtype,
            value: value.into(),
            ttl,
        }
    }

    pub fn a(name: impl Into<String>, addr: Address, ttl: u32) -> Self {
        Self::new(name, RecordType::A, addr.to_string(), ttl)
    }

    pub fn keyhash(name: impl Into<String>, kh: KeyHash, ttl: u32) -> Self {
        Self::new(name, RecordType::KeyHash, kh.to_string(), ttl)
    }

    pub fn txt(value: impl Into<String>) -> Self {
        Self::new("", RecordType::TXT, value.into(), 0)
    }

    pub fn ns(name: impl Into<String>, target: impl Into<String>, ttl: u32) -> Self {
        Self::new(name, RecordType::NS, target.into(), ttl)
    }

    /// Encode to wire format: `name TYPE value TTL`
    pub fn encode(&self) -> String {
        format!("{} {} {} {}", self.name, self.rtype, self.value, self.ttl)
    }

    /// Parse from wire format.
    pub fn parse(line: &str) -> StdResult<Self, Error> {
        let parts: Vec<&str> = line.splitn(4, ' ').collect();
        if parts.len() != 4 {
            return Err(Error::malformed("record must have 4 fields"));
        }
        let name = parts[0].to_string();
        let rtype = parts[1].parse()?;
        let value = parts[2].to_string();
        let ttl = parts[3]
            .parse()
            .map_err(|_| Error::malformed("invalid TTL"))?;
        Ok(Self {
            name,
            rtype,
            value,
            ttl,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_v4_parse_display() {
        let addr: Address = "127.0.0.1:5466".parse().unwrap();
        assert_eq!(addr.to_string(), "127.0.0.1:5466");
    }

    #[test]
    fn address_v6_parse_display() {
        let addr: Address = "[::1]:5466".parse().unwrap();
        assert_eq!(addr.to_string(), "[::1]:5466");
    }

    #[test]
    fn keyhash_parse_display() {
        let kh: KeyHash = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            .parse()
            .unwrap();
        assert_eq!(kh.to_string(), "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef");
    }

    #[test]
    fn record_encode_parse() {
        let rec = Record::a("blog.lion", "127.0.0.1:5466".parse().unwrap(), 3600);
        let encoded = rec.encode();
        let parsed = Record::parse(&encoded).unwrap();
        assert_eq!(rec, parsed);
    }

    #[test]
    fn keyhash_record() {
        let kh: KeyHash = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            .parse()
            .unwrap();
        let rec = Record::keyhash("blog.lion", kh, 3600);
        let encoded = rec.encode();
        assert!(encoded.contains("KEYHASH"));
    }
}