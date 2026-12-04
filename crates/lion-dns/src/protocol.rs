//! Wire protocol for LIONDNS (TCP 5467).
//!
//! Requests are single-line commands terminated by `\n`.
//! Responses are a status line followed by optional data lines,
//! terminated by a blank line. The entire response is signed.

use std::fmt;

use crate::records::{Address, KeyHash, Record, RecordType};
use lion_proto::Error;
use serde::{Deserialize, Serialize};
use std::result::Result as StdResult;

/// DNS request from a client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    /// Resolve a name to its records.
    Resolve { name: String },
    /// Register or update a name (requires valid signature).
    Register {
        name: String,
        ttl: u32,
        keyhash: KeyHash,
        addresses: Vec<Address>,
    },
    /// Verify a signature for a name (challenge-response).
    Verify { name: String, challenge: String, signature: String },
    /// Renew TTL for an existing registration.
    Renew { name: String, ttl: u32 },
    /// Transfer ownership to a new key.
    Transfer { name: String, new_keyhash: KeyHash },
    /// Delete a registration.
    Delete { name: String },
    /// List names matching a prefix.
    List { prefix: Option<String> },
}

impl Request {
    /// Encode to wire format (single line + newline).
    pub fn encode(&self) -> String {
        match self {
            Request::Resolve { name } => format!("RESOLVE {name}"),
            Request::Register {
                name,
                ttl,
                keyhash,
                addresses,
            } => {
                let addrs = addresses.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(" ");
                format!("REGISTER {name} {ttl} {keyhash} {addrs}")
            }
            Request::Verify {
                name,
                challenge,
                signature,
            } => format!("VERIFY {name} {challenge} {signature}"),
            Request::Renew { name, ttl } => format!("RENEW {name} {ttl}"),
            Request::Transfer {
                name,
                new_keyhash,
            } => format!("TRANSFER {name} {new_keyhash}"),
            Request::Delete { name } => format!("DELETE {name}"),
            Request::List { prefix } => {
                if let Some(p) = prefix {
                    format!("LIST {p}")
                } else {
                    "LIST".to_string()
                }
            }
        }
    }

    /// Parse from a wire line.
    pub fn parse(line: &str) -> StdResult<Self, Error> {
        let line = line.trim();
        if line.is_empty() {
            return Err(Error::malformed("empty request"));
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        let cmd = parts[0].to_ascii_uppercase();
        let args = &parts[1..];

        match cmd.as_str() {
            "RESOLVE" => {
                if args.len() != 1 {
                    return Err(Error::malformed("RESOLVE takes 1 argument"));
                }
                Ok(Request::Resolve {
                    name: args[0].to_string(),
                })
            }
            "REGISTER" => {
                if args.len() < 4 {
                    return Err(Error::malformed(
                        "REGISTER takes at least 4 arguments",
                    ));
                }
                let name = args[0].to_string();
                let ttl = args[1]
                    .parse()
                    .map_err(|_| Error::malformed("invalid TTL"))?;
                let keyhash = args[2]
                    .parse()
                    .map_err(|_| Error::malformed("invalid keyhash"))?;
                let addresses = args[3..]
                    .iter()
                    .map(|s| s.parse())
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Request::Register {
                    name,
                    ttl,
                    keyhash,
                    addresses,
                })
            }
            "VERIFY" => {
                if args.len() != 3 {
                    return Err(Error::malformed("VERIFY takes 3 arguments"));
                }
                Ok(Request::Verify {
                    name: args[0].to_string(),
                    challenge: args[1].to_string(),
                    signature: args[2].to_string(),
                })
            }
            "RENEW" => {
                if args.len() != 2 {
                    return Err(Error::malformed("RENEW takes 2 arguments"));
                }
                let name = args[0].to_string();
                let ttl = args[1]
                    .parse()
                    .map_err(|_| Error::malformed("invalid TTL"))?;
                Ok(Request::Renew { name, ttl })
            }
            "TRANSFER" => {
                if args.len() != 2 {
                    return Err(Error::malformed("TRANSFER takes 2 arguments"));
                }
                let name = args[0].to_string();
                let new_keyhash = args[1]
                    .parse()
                    .map_err(|_| Error::malformed("invalid keyhash"))?;
                Ok(Request::Transfer {
                    name,
                    new_keyhash,
                })
            }
            "DELETE" => {
                if args.len() != 1 {
                    return Err(Error::malformed("DELETE takes 1 argument"));
                }
                Ok(Request::Delete {
                    name: args[0].to_string(),
                })
            }
            "LIST" => Ok(Request::List {
                prefix: args.first().map(|s| s.to_string()),
            }),
            _ => Err(Error::malformed(format!("unknown command: {cmd}"))),
        }
    }
}

/// Response status codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatusCode {
    Ok = 200,
    NotFound = 404,
    BadRequest = 400,
    Unauthorized = 401,
    Conflict = 409,
    ServerError = 500,
}

impl fmt::Display for StatusCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let code = *self as u16;
        let text = match self {
            StatusCode::Ok => "OK",
            StatusCode::NotFound => "NOT FOUND",
            StatusCode::BadRequest => "BAD REQUEST",
            StatusCode::Unauthorized => "UNAUTHORIZED",
            StatusCode::Conflict => "CONFLICT",
            StatusCode::ServerError => "SERVER ERROR",
        };
        write!(f, "{code} {text}")
    }
}

/// DNS response to a client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Response {
    pub status: StatusCode,
    pub records: Vec<Record>,
    /// Signature over the canonical response body (without this field).
    pub signature: Option<String>,
}

impl Response {
    pub fn ok(records: Vec<Record>) -> Self {
        Self {
            status: StatusCode::Ok,
            records,
            signature: None,
        }
    }

    pub fn not_found() -> Self {
        Self {
            status: StatusCode::NotFound,
            records: Vec::new(),
            signature: None,
        }
    }

    pub fn bad_request(msg: &str) -> Self {
        Self {
            status: StatusCode::BadRequest,
            records: vec![Record::txt(msg)],
            signature: None,
        }
    }

    pub fn unauthorized(msg: &str) -> Self {
        Self {
            status: StatusCode::Unauthorized,
            records: vec![Record::txt(msg)],
            signature: None,
        }
    }

    pub fn conflict(msg: &str) -> Self {
        Self {
            status: StatusCode::Conflict,
            records: vec![Record::txt(msg)],
            signature: None,
        }
    }

    pub fn server_error(msg: &str) -> Self {
        Self {
            status: StatusCode::ServerError,
            records: vec![Record::txt(msg)],
            signature: None,
        }
    }

    /// Encode to wire format (status line + records + blank line).
    pub fn encode(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("{}\n", self.status));
        for record in &self.records {
            out.push_str(&format!("{}\n", record.encode()));
        }
        out.push('\n');
        out
    }

    /// Canonical bytes for signing (without signature field).
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(format!("{}\n", self.status).as_bytes());
        for record in &self.records {
            out.extend_from_slice(record.encode().as_bytes());
            out.push(b'\n');
        }
        out.push(b'\n');
        out
    }

    /// Parse from wire format.
    pub fn parse(data: &str) -> StdResult<Self, Error> {
        let mut lines = data.lines().peekable();
        let status_line = lines
            .next()
            .ok_or_else(|| Error::malformed("empty response"))?;
        let status = parse_status(status_line)?;

        let mut records = Vec::new();
        for line in lines {
            if line.is_empty() {
                break;
            }
            records.push(Record::parse(line)?);
        }
        Ok(Self {
            status,
            records,
            signature: None,
        })
    }
}

fn parse_status(line: &str) -> StdResult<StatusCode, Error> {
    let parts: Vec<&str> = line.splitn(2, ' ').collect();
    let code = parts[0]
        .parse::<u16>()
        .map_err(|_| Error::malformed("invalid status code"))?;
    Ok(match code {
        200 => StatusCode::Ok,
        404 => StatusCode::NotFound,
        400 => StatusCode::BadRequest,
        401 => StatusCode::Unauthorized,
        409 => StatusCode::Conflict,
        500 => StatusCode::ServerError,
        _ => StatusCode::ServerError,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::{Address, KeyHash, RecordType};

    #[test]
    fn request_encode_parse_roundtrip() {
        let req = Request::Resolve {
            name: "blog.lion".into(),
        };
        let encoded = req.encode();
        let parsed = Request::parse(&encoded).unwrap();
        assert_eq!(req, parsed);
    }

    #[test]
    fn register_with_addresses() {
        let req = Request::Register {
            name: "blog.lion".into(),
            ttl: 3600,
            keyhash: "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                .parse()
                .unwrap(),
            addresses: vec!["127.0.0.1:5466".parse().unwrap(), "[::1]:5466".parse().unwrap()],
        };
        let encoded = req.encode();
        assert!(encoded.starts_with("REGISTER blog.lion 3600 sha256:0123456789abcdef"));
        let parsed = Request::parse(&encoded).unwrap();
        assert_eq!(req, parsed);
    }

    #[test]
    fn response_encode_parse() {
        let resp = Response::ok(vec![
            Record::new("blog.lion", RecordType::A, "127.0.0.1", 3600),
            Record::new("blog.lion", RecordType::KeyHash, "sha256:abc123", 3600),
        ]);
        let encoded = resp.encode();
        let parsed = Response::parse(&encoded).unwrap();
        assert_eq!(resp.status, parsed.status);
        assert_eq!(resp.records.len(), parsed.records.len());
    }
}