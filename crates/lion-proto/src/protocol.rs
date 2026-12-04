//! `LION/1.0` — the browser protocol.
//!
//! The connection has two phases:
//!
//! ```text
//! client                                server
//!   | ---------- TCP connect :5466 ------> |
//!   | ------ LION/1.0 HELLO -------------> |   cleartext: version, host, UA, caps, nonce
//!   | <----- LION/1.0 HELLO-ACK --------- |   cleartext: version, 101, cert-key
//!   | <===== TLS 1.3 handshake ==========> |   everything below is encrypted
//!   | ------ LION/1.0 GET / -------------> |
//!   | <----- LION/1.0 200 OK ------------- |
//! ```
//!
//! The cleartext phase exists so a server can refuse an incompatible client
//! before spending CPU on a TLS handshake, and so the client can see the
//! server's certificate-key hash before trusting a single encrypted byte.
//!
//! Because `101` is sent in the clear, an active attacker can strip the
//! upgrade. Lion closes that hole by signing the server's certificate-key hash
//! into DNS: a TLS certificate whose key is not the one DNS vouched for is
//! rejected even if it chains to a trusted CA. `lion+tls://` skips the
//! cleartext phase entirely for hostile networks.

use std::fmt;

use crate::error::{Error, Result};
use crate::headers::Headers;
use crate::status::Status;
use crate::version::Version;

/// Protocol name as it appears in start lines.
pub const NAME: &str = "LION";
/// The version every Lion component speaks.
pub const VERSION: Version = Version::new(1, 0);
/// Default TCP port for `lion://`.
pub const DEFAULT_PORT: u16 = 5466;
/// TLS ALPN identifier; mismatches are rejected during the handshake.
pub const ALPN: &[u8] = b"lion/1";
/// The value of the `upgrade` header that ends the cleartext phase.
pub const UPGRADE_TLS13: &str = "tls/1.3";
/// How long a peer may take to send a complete head, in seconds.
pub const HEAD_TIMEOUT_SECS: u64 = 15;
/// Largest head (start line + headers) we will buffer, in bytes.
pub const MAX_HEAD_BYTES: usize = 32 * 1024;

/// HTTP-style method. Unknown methods are preserved so a future extension does
/// not need a protocol version bump to be routed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Delete,
    Options,
    Patch,
    Other(String),
}

impl Method {
    pub fn as_str(&self) -> &str {
        match self {
            Method::Get => "GET",
            Method::Head => "HEAD",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Delete => "DELETE",
            Method::Options => "OPTIONS",
            Method::Patch => "PATCH",
            Method::Other(other) => other,
        }
    }

    pub fn parse(text: &str) -> Result<Self> {
        if text.is_empty() || !text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(Error::malformed(format!("bad method `{text}`")));
        }
        Ok(match text {
            "GET" => Method::Get,
            "HEAD" => Method::Head,
            "POST" => Method::Post,
            "PUT" => Method::Put,
            "DELETE" => Method::Delete,
            "OPTIONS" => Method::Options,
            "PATCH" => Method::Patch,
            other => Method::Other(other.to_owned()),
        })
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Position just past the blank line that ends a head, if it has arrived.
pub fn end_of_head(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4)
}

fn head_text(buf: &[u8]) -> Result<(&str, usize)> {
    if buf.len() > MAX_HEAD_BYTES {
        return Err(Error::malformed("head exceeds 32 KiB"));
    }
    let end = end_of_head(buf).ok_or_else(|| Error::malformed("incomplete head"))?;
    let text = std::str::from_utf8(&buf[..end])
        .map_err(|_| Error::malformed("head is not valid UTF-8"))?;
    Ok((text, end))
}

/// Splits `LION/1.0 rest-of-line` into the version and everything after it.
fn parse_brand(line: &str) -> Result<(Version, &str)> {
    let brand = line
        .split(' ')
        .next()
        .filter(|brand| !brand.is_empty())
        .ok_or_else(|| Error::malformed("missing start line"))?;
    let rest = line[brand.len()..].trim_start();
    let (name, version) = brand
        .split_once('/')
        .ok_or_else(|| Error::malformed(format!("bad start line `{line}`")))?;
    if !name.eq_ignore_ascii_case(NAME) {
        return Err(Error::malformed(format!("not a Lion message: `{name}`")));
    }
    Ok((Version::parse(version)?, rest))
}

fn expect_start<'a>(line: &'a str, action: &str) -> Result<(Version, &'a str)> {
    let (version, rest) = parse_brand(line)?;
    let action_text = rest.split(' ').next().unwrap_or("");
    if !action_text.eq_ignore_ascii_case(action) {
        return Err(Error::malformed(format!(
            "expected `{action}`, got `{action_text}`"
        )));
    }
    Ok((version, rest))
}

/// Client's opening message, sent in the clear.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hello {
    pub version: Version,
    pub host: String,
    pub user_agent: String,
    pub capabilities: Vec<String>,
    pub nonce: String,
}

impl Hello {
    pub fn new(host: impl Into<String>, user_agent: impl Into<String>) -> Self {
        Self {
            version: VERSION,
            host: host.into(),
            user_agent: user_agent.into(),
            capabilities: vec!["tls1.3".into(), "lua".into(), "ws".into(), "ranges".into()],
            nonce: String::new(),
        }
    }

    pub fn encode(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push_str(&format!("{NAME}/{} HELLO\r\n", self.version));
        out.push_str(&format!("host: {}\r\n", self.host));
        out.push_str(&format!("version: {}\r\n", self.version));
        out.push_str(&format!("ua: {}\r\n", self.user_agent));
        out.push_str(&format!("caps: {}\r\n", self.capabilities.join(", ")));
        if !self.nonce.is_empty() {
            out.push_str(&format!("nonce: {}\r\n", self.nonce));
        }
        out.push_str("\r\n");
        out
    }

    /// Returns the message and how many bytes it consumed.
    pub fn parse(buf: &[u8]) -> Result<(Self, usize)> {
        let (text, consumed) = head_text(buf)?;
        let mut lines = text.split("\r\n");
        let start = lines
            .next()
            .ok_or_else(|| Error::malformed("empty Hello"))?;
        let (start_version, _) = expect_start(start, "HELLO")?;
        let headers = Headers::parse_lines(lines)?;

        let version = match headers.get("version") {
            Some(text) => Version::parse(text)?,
            None => start_version,
        };
        let host = headers
            .get("host")
            .ok_or_else(|| Error::malformed("Hello without host"))?
            .to_owned();
        let user_agent = headers.get("ua").unwrap_or("").to_owned();
        let capabilities = headers
            .get("caps")
            .map(|caps| {
                caps.split(',')
                    .map(|c| c.trim().to_owned())
                    .filter(|c| !c.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let nonce = headers.get("nonce").unwrap_or("").to_owned();

        Ok((
            Self {
                version,
                host,
                user_agent,
                capabilities,
                nonce,
            },
            consumed,
        ))
    }

    pub fn supports(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|c| c == capability)
    }
}

/// Server's reply to `Hello`, still in the clear.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelloAck {
    pub version: Version,
    pub status: Status,
    pub upgrade: Option<String>,
    /// SHA-256 of the leaf certificate's public key, as `sha256:<hex>`.
    pub cert_key: Option<String>,
    pub capabilities: Vec<String>,
}

impl HelloAck {
    pub fn new(version: Version) -> Self {
        Self {
            version,
            status: Status::SwitchingProtocols,
            upgrade: Some(UPGRADE_TLS13.to_owned()),
            cert_key: None,
            capabilities: vec!["tls1.3".into(), "lua".into(), "ws".into()],
        }
    }

    pub fn reject(version: Version, status: Status) -> Self {
        Self {
            version,
            status,
            upgrade: None,
            cert_key: None,
            capabilities: Vec::new(),
        }
    }

    pub fn accepted(&self) -> bool {
        self.status == Status::SwitchingProtocols
    }

    pub fn encode(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push_str(&format!("{NAME}/{} HELLO-ACK\r\n", self.version));
        out.push_str(&format!("version: {}\r\n", self.version));
        out.push_str(&format!("status: {}\r\n", self.status));
        if let Some(upgrade) = &self.upgrade {
            out.push_str(&format!("upgrade: {upgrade}\r\n"));
        }
        if let Some(cert_key) = &self.cert_key {
            out.push_str(&format!("cert-key: {cert_key}\r\n"));
        }
        if !self.capabilities.is_empty() {
            out.push_str(&format!("caps: {}\r\n", self.capabilities.join(", ")));
        }
        out.push_str("\r\n");
        out
    }

    pub fn parse(buf: &[u8]) -> Result<(Self, usize)> {
        let (text, consumed) = head_text(buf)?;
        let mut lines = text.split("\r\n");
        let start = lines
            .next()
            .ok_or_else(|| Error::malformed("empty HelloAck"))?;
        let (start_version, _) = expect_start(start, "HELLO-ACK")?;
        let headers = Headers::parse_lines(lines)?;

        let version = match headers.get("version") {
            Some(text) => Version::parse(text)?,
            None => start_version,
        };
        let status = match headers.get("status") {
            Some(text) => Status::parse(text)?,
            None => Status::Ok,
        };
        let capabilities = headers
            .get("caps")
            .map(|caps| {
                caps.split(',')
                    .map(|c| c.trim().to_owned())
                    .filter(|c| !c.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        Ok((
            Self {
                version,
                status,
                upgrade: headers.get("upgrade").map(str::to_owned),
                cert_key: headers.get("cert-key").map(str::to_owned),
                capabilities,
            },
            consumed,
        ))
    }
}

/// An encrypted request, sent after the TLS handshake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    pub target: String,
    pub headers: Headers,
}

impl Request {
    pub fn get(target: impl Into<String>, host: impl Into<String>) -> Self {
        let mut headers = Headers::new();
        headers.set("host", host).expect("literal header is valid");
        headers
            .set(
                "accept",
                "text/lion-html, text/lioncss, script/lua, image/*",
            )
            .expect("literal header is valid");
        Self {
            method: Method::Get,
            target: target.into(),
            headers,
        }
    }

    pub fn encode(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push_str(&format!(
            "{NAME}/{} {} {}\r\n",
            VERSION,
            self.method.as_str(),
            self.target
        ));
        self.headers.write_to(&mut out);
        out.push_str("\r\n");
        out
    }

    pub fn parse(buf: &[u8]) -> Result<(Self, usize)> {
        let (text, consumed) = head_text(buf)?;
        let mut lines = text.split("\r\n");
        let start = lines
            .next()
            .ok_or_else(|| Error::malformed("empty request"))?;
        let (_, rest) = parse_brand(start)?;

        let mut parts = rest.splitn(2, ' ');
        let method = Method::parse(parts.next().unwrap_or(""))?;
        let target = parts
            .next()
            .ok_or_else(|| Error::malformed("request without target"))?
            .trim()
            .to_owned();
        if target.is_empty() {
            return Err(Error::malformed("empty request target"));
        }
        let headers = Headers::parse_lines(lines)?;
        Ok((
            Self {
                method,
                target,
                headers,
            },
            consumed,
        ))
    }
}

/// An encrypted response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: Status,
    pub headers: Headers,
}

impl Response {
    pub fn new(status: Status) -> Self {
        Self {
            status,
            headers: Headers::new(),
        }
    }

    pub fn encode(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push_str(&format!("{NAME}/{} {}\r\n", VERSION, self.status));
        self.headers.write_to(&mut out);
        out.push_str("\r\n");
        out
    }

    pub fn parse(buf: &[u8]) -> Result<(Self, usize)> {
        let (text, consumed) = head_text(buf)?;
        let mut lines = text.split("\r\n");
        let start = lines
            .next()
            .ok_or_else(|| Error::malformed("empty response"))?;
        let (_, rest) = parse_brand(start)?;
        let status = Status::parse(rest)?;
        let headers = Headers::parse_lines(lines)?;
        Ok((Self { status, headers }, consumed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_round_trips() {
        let mut hello = Hello::new("blog.lion", "Lion/0.1 (Windows 11; x64) LionCSS/1");
        hello.nonce = "a91f".into();
        let wire = hello.encode();
        let (parsed, consumed) = Hello::parse(wire.as_bytes()).unwrap();
        assert_eq!(consumed, wire.len());
        assert_eq!(parsed, hello);
        assert!(parsed.supports("lua"));
        assert!(!parsed.supports("http3"));
    }

    #[test]
    fn ack_round_trips() {
        let mut ack = HelloAck::new(VERSION);
        ack.cert_key = Some("sha256:4c2e".into());
        let wire = ack.encode();
        let (parsed, consumed) = HelloAck::parse(wire.as_bytes()).unwrap();
        assert_eq!(consumed, wire.len());
        assert_eq!(parsed, ack);
        assert!(parsed.accepted());
    }

    #[test]
    fn rejection_is_not_accepted() {
        let ack = HelloAck::reject(VERSION, Status::ProtocolVersionMismatch);
        let (parsed, _) = HelloAck::parse(ack.encode().as_bytes()).unwrap();
        assert!(!parsed.accepted());
        assert_eq!(parsed.status, Status::ProtocolVersionMismatch);
    }

    #[test]
    fn version_mismatch_is_detectable_before_tls() {
        let hello = Hello::new("x.lion", "Lion/0.1");
        let mut ack = HelloAck::new(Version::new(2, 0));
        ack.status = Status::ProtocolVersionMismatch;
        ack.upgrade = None;
        let (parsed, _) = HelloAck::parse(ack.encode().as_bytes()).unwrap();
        assert_ne!(parsed.version, hello.version);
        assert!(!parsed.accepted());
    }

    #[test]
    fn request_round_trips() {
        let mut req = Request::get("/index.lion", "blog.lion");
        req.headers.push("lion-keep", "60").unwrap();
        let wire = req.encode();
        let (parsed, consumed) = Request::parse(wire.as_bytes()).unwrap();
        assert_eq!(consumed, wire.len());
        assert_eq!(parsed, req);
        assert_eq!(parsed.method, Method::Get);
    }

    #[test]
    fn response_round_trips() {
        let mut res = Response::new(Status::Ok);
        res.headers
            .set("content-type", "text/lion-html; charset=utf-8")
            .unwrap();
        res.headers.set("content-length", "5123").unwrap();
        let wire = res.encode();
        let (parsed, consumed) = Response::parse(wire.as_bytes()).unwrap();
        assert_eq!(consumed, wire.len());
        assert_eq!(parsed.status, Status::Ok);
        assert_eq!(
            parsed.headers.get("content-type"),
            Some("text/lion-html; charset=utf-8")
        );
    }

    #[test]
    fn leaves_trailing_bytes_untouched() {
        // The server may have read the TLS ClientHello together with the Hello.
        let hello = Hello::new("x.lion", "Lion/0.1");
        let mut wire = hello.encode().into_bytes();
        let tail = wire.len();
        wire.extend_from_slice(&[0x16, 0x03, 0x01, 0x00, 0xf0]);
        let (_, consumed) = Hello::parse(&wire).unwrap();
        assert_eq!(consumed, tail);
        assert_eq!(&wire[consumed..], &[0x16, 0x03, 0x01, 0x00, 0xf0]);
    }

    #[test]
    fn reports_incomplete_heads() {
        let wire = Hello::new("x.lion", "Lion/0.1").encode();
        let half = &wire.as_bytes()[..wire.len() - 3];
        assert!(Hello::parse(half).is_err());
    }

    #[test]
    fn rejects_other_protocols() {
        let text = b"GET / HTTP/1.1\r\nhost: x\r\n\r\n";
        assert!(Hello::parse(text).is_err());
    }
}
