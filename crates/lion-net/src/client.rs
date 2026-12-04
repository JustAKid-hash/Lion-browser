//! The browser side: announce, upgrade, ask, read.

use std::io::{self, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use lion_proto::protocol::{Hello, HelloAck, Method, Request, Response};
use lion_proto::{Headers, Status, Version};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, StreamOwned};

use crate::tls::cert_key_of;
use crate::{framed_body, url, HeadReader, NetError, Result};

/// Everything needed to ask a Lion server for one document.
#[derive(Clone, Debug)]
pub struct FetchRequest {
    pub host: String,
    pub port: u16,
    pub path: String,
    pub method: Method,
    pub user_agent: String,
    pub body: Vec<u8>,
    pub timeout: Duration,
}

impl FetchRequest {
    pub fn get(host: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            port: lion_proto::protocol::DEFAULT_PORT,
            path: path.into(),
            method: Method::Get,
            user_agent: format!("Lion/{}", env!("CARGO_PKG_VERSION")),
            body: Vec::new(),
            timeout: Duration::from_secs(20),
        }
    }

    /// Builds a request from `lion://host[:port]/path`.
    pub fn from_url(url: &str) -> Result<Self> {
        let target = url::parse_url(url)?;
        Ok(Self {
            host: target.host,
            port: target.port,
            path: target.path,
            ..Self::get("", "/")
        })
    }
}

/// A complete response, body included.
#[derive(Clone, Debug)]
pub struct FetchResponse {
    pub status: Status,
    pub headers: Headers,
    pub body: Vec<u8>,
    /// The server's certificate key, checked against the cleartext `HELLO-ACK`.
    pub cert_key: String,
    pub version: Version,
    /// True when the body is text and decodes as UTF-8.
    pub text: Option<String>,
}

impl FetchResponse {
    pub fn content_type(&self) -> &str {
        self.headers.get("content-type").unwrap_or("")
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)
    }
}

/// Fetches one document from a Lion server.
///
/// The cleartext `cert-key` is remembered before the handshake and compared to
/// the key in the certificate afterwards. That check is what makes the
/// cleartext `101` safe on its own; M2 adds the DNS signature that keeps a
/// compromised LIONCA from substituting both at once.
pub fn fetch(config: &Arc<ClientConfig>, request: &FetchRequest) -> Result<FetchResponse> {
    let mut addresses: Vec<_> = (request.host.as_str(), request.port)
        .to_socket_addrs()?
        .collect();
    if addresses.is_empty() {
        return Err(NetError::InvalidName(request.host.clone()));
    }
    // On Windows a refused loopback IPv6 attempt can stall for ~2 seconds
    // before the IPv4 answer is tried. Lion prefers IPv4 until LIONDNS and a
    // proper Happy Eyeballs race exist; both families still work.
    addresses.sort_by_key(|address| address.is_ipv6());
    let mut last_error = None;
    let mut connected = None;
    for address in addresses {
        match TcpStream::connect_timeout(&address, request.timeout) {
            Ok(stream) => {
                connected = Some(stream);
                break;
            }
            Err(error) => last_error = Some(error),
        }
    }
    let stream = connected.ok_or_else(|| {
        NetError::Io(last_error.unwrap_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "no address for host")
        }))
    })?;
    stream.set_read_timeout(Some(request.timeout))?;
    stream.set_write_timeout(Some(request.timeout))?;
    stream.set_nodelay(true)?;

    // --- cleartext phase -------------------------------------------------
    let hello = Hello::new(request.host.clone(), request.user_agent.clone());
    let mut stream = stream;
    stream.write_all(hello.encode().as_bytes())?;
    stream.flush()?;

    let mut reader = HeadReader::new(stream);
    let ack_bytes = reader.read_head()?;
    let (ack, consumed) = HelloAck::parse(&ack_bytes)?;
    if consumed != ack_bytes.len() {
        return Err(NetError::Protocol(lion_proto::Error::malformed(
            "trailing bytes after HELLO-ACK",
        )));
    }
    if !ack.accepted() {
        return Err(NetError::Rejected {
            status: ack.status,
            message: format!("server speaks LION/{}", ack.version),
        });
    }
    let announced = ack.cert_key.clone().ok_or(NetError::MissingCertKey)?;
    let (stream, leftover) = reader.into_parts();
    let stream = crate::Prefixed::new(leftover, stream);

    // --- encrypted phase -------------------------------------------------
    let server_name = ServerName::try_from(request.host.clone())
        .map_err(|_| NetError::InvalidName(request.host.clone()))?;
    let conn = ClientConnection::new(config.clone(), server_name)?;
    let mut stream = StreamOwned::new(conn, stream);

    let mut wire = Request {
        method: request.method.clone(),
        target: request.path.clone(),
        headers: Headers::new(),
    };
    wire.headers
        .set("host", request.host.clone())
        .map_err(NetError::Protocol)?;
    wire.headers
        .set("accept", "text/lion-html, text/lion-css, script/lua, image/*")
        .map_err(NetError::Protocol)?;
    if !request.body.is_empty() {
        wire.headers
            .set("content-length", request.body.len().to_string())
            .map_err(NetError::Protocol)?;
    }
    stream.write_all(wire.encode().as_bytes())?;
    stream.write_all(&request.body)?;
    stream.flush()?;

    let mut reader = HeadReader::new(stream);
    let head = reader.read_head()?;
    let (response, _) = Response::parse(&head)?;
    let body = framed_body(&mut reader, &response.headers, &request.method)?;

    let stream = reader.into_parts().0;
    if stream.conn.alpn_protocol() != Some(lion_proto::protocol::ALPN) {
        return Err(NetError::Tls(rustls::Error::NoApplicationProtocol));
    }
    let presented = stream
        .conn
        .peer_certificates()
        .and_then(|certs| certs.first())
        .ok_or_else(|| NetError::InvalidCertificate("the server sent no certificate".into()))
        .and_then(|cert| cert_key_of(cert.as_ref()))?;
    if presented != announced {
        return Err(NetError::CertKeyMismatch {
            announced,
            presented,
        });
    }

    let text = if response
        .headers
        .get("content-type")
        .map(|value| {
            let value = value.to_ascii_lowercase();
            value.starts_with("text/")
                || value.starts_with("application/json")
                || value.starts_with("script/")
        })
        .unwrap_or(false)
    {
        String::from_utf8(body.clone()).ok()
    } else {
        None
    };

    Ok(FetchResponse {
        status: response.status,
        headers: response.headers,
        body,
        cert_key: presented,
        version: ack.version,
        text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_can_be_built_from_a_bare_url() {
        let request = FetchRequest::from_url("lion://blog.lion/posts").unwrap();
        assert_eq!(request.host, "blog.lion");
        assert_eq!(request.port, 5466);
        assert_eq!(request.path, "/posts");
    }
}
