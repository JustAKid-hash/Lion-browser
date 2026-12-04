//! `LIONDNS/1.0` — the Lion name service.
//!
//! LIONDNS is DNS with the ergonomics of HTTP: one request line, headers, a
//! status code, and human-readable records. It serves the `.lion` zone over
//! TCP 5467, and speaks classic DNS wire format on UDP/TCP 53 from the same
//! zone data so ordinary tools still work.
//!
//! Every record is signed by the zone that owns it. The chain is
//! root key → `.lion` key → per-domain key, and the browser validates it
//! before it will trust a record. A record of type `LION` publishes the
//! service endpoint *and* the certificate-key hash the browser must see during
//! its TLS handshake, which is what makes the cleartext `101` upgrade in
//! [`crate::protocol`] safe against downgrade attacks.

use std::{fmt, str::FromStr};

use crate::error::{Error, Result};
use crate::headers::Headers;
use crate::status::Status;
use crate::version::Version;

/// Default TCP port for LIONDNS.
pub const PORT: u16 = 5467;
/// Protocol name as it appears in start lines.
pub const NAME: &str = "LIONDNS";
/// The version every Lion component speaks.
pub const VERSION: Version = Version::new(1, 0);
/// The top-level zone Lion owns.
pub const ZONE: &str = "lion";

/// A validated domain name, lowercased and without a trailing dot.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DomainName(String);

impl DomainName {
    pub fn parse(text: &str) -> Result<Self> {
        let text = text.trim().trim_end_matches('.');
        if text.is_empty() {
            return Err(Error::malformed("empty domain name"));
        }
        if text.len() > 253 {
            return Err(Error::malformed("domain name longer than 253 bytes"));
        }
        let lowered = text.to_ascii_lowercase();
        for label in lowered.split('.') {
            if label.is_empty() {
                return Err(Error::malformed("domain name has an empty label"));
            }
            if label.len() > 63 {
                return Err(Error::malformed("label longer than 63 bytes"));
            }
            if label.starts_with('-') || label.ends_with('-') {
                return Err(Error::malformed("label starts or ends with a hyphen"));
            }
            if !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err(Error::malformed(format!(
                    "label `{label}` has characters outside a-z, 0-9, - and _"
                )));
            }
        }
        Ok(Self(lowered))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// True when this name sits inside `zone`, including the zone itself.
    pub fn is_in_zone(&self, zone: &str) -> bool {
        self.0 == zone || self.0.ends_with(&format!(".{zone}"))
    }
}

impl fmt::Display for DomainName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for DomainName {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        Self::parse(s)
    }
}

/// What the client wants done.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    Resolve,
    Register,
    Verify,
    Renew,
    Transfer,
    Delete,
    List,
}

impl Op {
    pub fn as_str(&self) -> &'static str {
        match self {
            Op::Resolve => "RESOLVE",
            Op::Register => "REGISTER",
            Op::Verify => "VERIFY",
            Op::Renew => "RENEW",
            Op::Transfer => "TRANSFER",
            Op::Delete => "DELETE",
            Op::List => "LIST",
        }
    }

    pub fn parse(text: &str) -> Result<Self> {
        Ok(match text {
            "RESOLVE" => Op::Resolve,
            "REGISTER" => Op::Register,
            "VERIFY" => Op::Verify,
            "RENEW" => Op::Renew,
            "TRANSFER" => Op::Transfer,
            "DELETE" => Op::Delete,
            "LIST" => Op::List,
            other => {
                return Err(Error::unsupported(format!("unknown LIONDNS op `{other}`")));
            }
        })
    }
}

impl fmt::Display for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Record types Lion understands. `LION` and `CERT` are ours; the rest mirror
/// DNS so existing mental models keep working.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecordType {
    A,
    Aaaa,
    Cname,
    Txt,
    Mx,
    Ns,
    Srv,
    Lion,
    Cert,
}

impl RecordType {
    pub fn as_str(self) -> &'static str {
        match self {
            RecordType::A => "A",
            RecordType::Aaaa => "AAAA",
            RecordType::Cname => "CNAME",
            RecordType::Txt => "TXT",
            RecordType::Mx => "MX",
            RecordType::Ns => "NS",
            RecordType::Srv => "SRV",
            RecordType::Lion => "LION",
            RecordType::Cert => "CERT",
        }
    }

    pub fn parse(text: &str) -> Result<Self> {
        Ok(match text.trim().to_ascii_uppercase().as_str() {
            "A" => RecordType::A,
            "AAAA" => RecordType::Aaaa,
            "CNAME" => RecordType::Cname,
            "TXT" => RecordType::Txt,
            "MX" => RecordType::Mx,
            "NS" => RecordType::Ns,
            "SRV" => RecordType::Srv,
            "LION" => RecordType::Lion,
            "CERT" => RecordType::Cert,
            other => return Err(Error::unsupported(format!("unknown record type `{other}`"))),
        })
    }
}

impl fmt::Display for RecordType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One resource record.
///
/// `value` is the type's payload. Structured payloads (currently `LION`) use
/// comma-separated `key=value` pairs. `ttl` is in seconds. `sig` is an Ed25519
/// signature over the canonical record text, as `ed25519:<hex>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub rtype: RecordType,
    pub value: String,
    pub ttl: u32,
    pub sig: Option<String>,
}

impl Record {
    pub fn new(rtype: RecordType, value: impl Into<String>, ttl: u32) -> Self {
        Self {
            rtype,
            value: value.into(),
            ttl,
            sig: None,
        }
    }

    pub fn signed(mut self, sig: impl Into<String>) -> Self {
        self.sig = Some(sig.into());
        self
    }

    pub fn encode(&self) -> String {
        let mut out = format!("record: {} {}", self.rtype, self.value);
        out.push_str(&format!("; ttl={}", self.ttl));
        if let Some(sig) = &self.sig {
            out.push_str(&format!("; sig={sig}"));
        }
        out
    }

    /// Parses `TYPE value; ttl=300; sig=...`.
    pub fn parse(text: &str) -> Result<Self> {
        let mut parts = text.split(';');
        let head = parts
            .next()
            .ok_or_else(|| Error::malformed("empty record"))?
            .trim();
        let (rtype, value) = head
            .split_once(' ')
            .ok_or_else(|| Error::malformed(format!("record `{head}` has no value")))?;
        let rtype = RecordType::parse(rtype)?;
        let value = value.trim();
        if value.is_empty() {
            return Err(Error::malformed(format!(
                "{rtype} record has an empty value"
            )));
        }

        let mut ttl = 300u32;
        let mut sig = None;
        for attr in parts {
            let attr = attr.trim();
            if attr.is_empty() {
                continue;
            }
            let (key, val) = attr
                .split_once('=')
                .ok_or_else(|| Error::malformed(format!("record attribute `{attr}` has no =")))?;
            match key.trim() {
                "ttl" => {
                    ttl = val
                        .trim()
                        .parse()
                        .map_err(|_| Error::malformed(format!("bad ttl `{val}`")))?
                }
                "sig" => sig = Some(val.trim().to_owned()),
                other => {
                    return Err(Error::unsupported(format!(
                        "unknown record attribute `{other}`"
                    )));
                }
            }
        }

        Ok(Self {
            rtype,
            value: value.to_owned(),
            ttl,
            sig,
        })
    }
}

/// A LIONDNS request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DnsRequest {
    pub op: Op,
    pub name: DomainName,
    /// Only meaningful for `RESOLVE`.
    pub rtype: Option<RecordType>,
    pub headers: Headers,
}

impl DnsRequest {
    pub fn resolve(name: impl AsRef<str>, rtype: RecordType) -> Result<Self> {
        let mut headers = Headers::new();
        headers.set("client", "lion/0.1")?;
        Ok(Self {
            op: Op::Resolve,
            name: DomainName::parse(name.as_ref())?,
            rtype: Some(rtype),
            headers,
        })
    }

    pub fn register(name: impl AsRef<str>, key: impl Into<String>) -> Result<Self> {
        let mut headers = Headers::new();
        headers.set("client", "lion/0.1")?;
        headers.set("key", key.into())?;
        Ok(Self {
            op: Op::Register,
            name: DomainName::parse(name.as_ref())?,
            rtype: None,
            headers,
        })
    }

    pub fn encode(&self) -> String {
        let mut out = String::with_capacity(128);
        out.push_str(&format!("{NAME}/{} {}", VERSION, self.op.as_str()));
        if let Some(rtype) = self.rtype {
            out.push_str(&format!(" {rtype}"));
        }
        out.push_str(&format!(" {}\r\n", self.name));
        self.headers.write_to(&mut out);
        out.push_str("\r\n");
        out
    }

    pub fn parse(buf: &[u8]) -> Result<(Self, usize)> {
        let (text, consumed) = crate::protocol::end_of_head(buf)
            .map(|end| {
                std::str::from_utf8(&buf[..end])
                    .map(|t| (t, end))
                    .map_err(|_| Error::malformed("head is not valid UTF-8"))
            })
            .unwrap_or_else(|| Err(Error::malformed("incomplete head")))?;
        let mut lines = text.split("\r\n");
        let start = lines
            .next()
            .ok_or_else(|| Error::malformed("empty LIONDNS request"))?;
        let brand = start.split(' ').next().unwrap_or("");
        let (name, version) = brand
            .split_once('/')
            .ok_or_else(|| Error::malformed(format!("bad start line `{start}`")))?;
        if !name.eq_ignore_ascii_case(NAME) {
            return Err(Error::malformed(format!("not LIONDNS: `{name}`")));
        }
        if Version::parse(version)? != VERSION {
            return Err(Error::malformed("unsupported LIONDNS version"));
        }

        let rest = start[brand.len()..].trim();
        let mut tokens = rest.split_whitespace();
        let op = Op::parse(tokens.next().unwrap_or(""))?;
        let (rtype, name) = match op {
            Op::Resolve => {
                let rtype = RecordType::parse(
                    tokens
                        .next()
                        .ok_or_else(|| Error::malformed("RESOLVE without record type"))?,
                )?;
                let name = tokens
                    .next()
                    .ok_or_else(|| Error::malformed("RESOLVE without name"))?;
                (Some(rtype), name)
            }
            _ => (
                None,
                tokens
                    .next()
                    .ok_or_else(|| Error::malformed("request without name"))?,
            ),
        };
        if tokens.next().is_some() {
            return Err(Error::malformed("trailing tokens in start line"));
        }

        Ok((
            Self {
                op,
                name: DomainName::parse(name)?,
                rtype,
                headers: Headers::parse_lines(lines)?,
            },
            consumed,
        ))
    }
}

/// A LIONDNS response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DnsResponse {
    pub status: Status,
    pub headers: Headers,
    pub records: Vec<Record>,
}

impl DnsResponse {
    pub fn new(status: Status) -> Self {
        Self {
            status,
            headers: Headers::new(),
            records: Vec::new(),
        }
    }

    pub fn ok(name: &DomainName) -> Result<Self> {
        let mut response = Self::new(Status::Ok);
        response.headers.set("name", name.as_str())?;
        Ok(response)
    }

    pub fn record(mut self, record: Record) -> Self {
        self.records.push(record);
        self
    }

    pub fn encode(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push_str(&format!("{NAME}/{} {}\r\n", VERSION, self.status));
        self.headers.write_to(&mut out);
        for record in &self.records {
            out.push_str(&record.encode());
            out.push_str("\r\n");
        }
        out.push_str("\r\n");
        out
    }

    pub fn parse(buf: &[u8]) -> Result<(Self, usize)> {
        let (text, consumed) = crate::protocol::end_of_head(buf)
            .map(|end| {
                std::str::from_utf8(&buf[..end])
                    .map(|t| (t, end))
                    .map_err(|_| Error::malformed("head is not valid UTF-8"))
            })
            .unwrap_or_else(|| Err(Error::malformed("incomplete head")))?;
        let mut lines = text.split("\r\n");
        let start = lines
            .next()
            .ok_or_else(|| Error::malformed("empty LIONDNS response"))?;
        let brand = start.split(' ').next().unwrap_or("");
        let (name, version) = brand
            .split_once('/')
            .ok_or_else(|| Error::malformed(format!("bad start line `{start}`")))?;
        if !name.eq_ignore_ascii_case(NAME) {
            return Err(Error::malformed(format!("not LIONDNS: `{name}`")));
        }
        if Version::parse(version)? != VERSION {
            return Err(Error::malformed("unsupported LIONDNS version"));
        }
        let status = Status::parse(start[brand.len()..].trim())?;

        let mut headers = Headers::new();
        let mut records = Vec::new();
        for line in lines {
            if line.is_empty() {
                break;
            }
            if let Some(value) = line.strip_prefix("record:") {
                records.push(Record::parse(value.trim())?);
            } else {
                let (key, value) = line
                    .split_once(':')
                    .ok_or_else(|| Error::malformed(format!("bad line `{line}`")))?;
                headers.push(key.trim(), value.trim())?;
            }
        }

        Ok((
            Self {
                status,
                headers,
                records,
            },
            consumed,
        ))
    }

    pub fn first(&self, rtype: RecordType) -> Option<&Record> {
        self.records.iter().find(|r| r.rtype == rtype)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_round_trips() {
        let req = DnsRequest::resolve("Blog.Lion", RecordType::A).unwrap();
        assert_eq!(req.name.as_str(), "blog.lion");
        let wire = req.encode();
        let (parsed, consumed) = DnsRequest::parse(wire.as_bytes()).unwrap();
        assert_eq!(consumed, wire.len());
        assert_eq!(parsed, req);
    }

    #[test]
    fn register_round_trips() {
        let req = DnsRequest::register("new.lion", "ed25519:7f01").unwrap();
        let wire = req.encode();
        let (parsed, _) = DnsRequest::parse(wire.as_bytes()).unwrap();
        assert_eq!(parsed.op, Op::Register);
        assert_eq!(parsed.headers.get("key"), Some("ed25519:7f01"));
    }

    #[test]
    fn records_round_trip_with_signature() {
        let record = Record::new(
            RecordType::Lion,
            "host=blog.lion, port=5466, cert=sha256:4c2e",
            300,
        )
        .signed("ed25519:9ab3");
        let parsed = Record::parse(record.encode().trim_start_matches("record: ")).unwrap();
        assert_eq!(parsed, record);
        assert_eq!(parsed.ttl, 300);
    }

    #[test]
    fn response_round_trips() {
        let mut res = DnsResponse::ok(&DomainName::parse("blog.lion").unwrap()).unwrap();
        res.headers.set("zone", "lion").unwrap();
        res = res
            .record(Record::new(RecordType::A, "10.0.0.12", 300))
            .record(Record::new(RecordType::Cert, "sha256:4c2e", 300));
        let wire = res.encode();
        let (parsed, consumed) = DnsResponse::parse(wire.as_bytes()).unwrap();
        assert_eq!(consumed, wire.len());
        assert_eq!(parsed, res);
        assert_eq!(parsed.first(RecordType::A).unwrap().value, "10.0.0.12");
    }

    #[test]
    fn nxdomain_is_expressible() {
        let mut res = DnsResponse::new(Status::NotFound);
        res.headers.set("name", "nope.lion").unwrap();
        let (parsed, _) = DnsResponse::parse(res.encode().as_bytes()).unwrap();
        assert_eq!(parsed.status, Status::NotFound);
    }

    #[test]
    fn domain_names_are_validated() {
        assert!(DomainName::parse("example.lion").is_ok());
        assert!(DomainName::parse("a-b.lion").is_ok());
        assert!(DomainName::parse("-bad.lion").is_err());
        assert!(DomainName::parse("bad-.lion").is_err());
        assert!(DomainName::parse("x..lion").is_err());
        assert!(DomainName::parse("bad name.lion").is_err());
        assert!(DomainName::parse(&"a".repeat(64)).is_err());
    }

    #[test]
    fn zone_membership_checks_suffixes_not_substrings() {
        let name = DomainName::parse("blog.lion").unwrap();
        assert!(name.is_in_zone("lion"));
        assert!(!DomainName::parse("evilnotlion").unwrap().is_in_zone("lion"));
    }
}
