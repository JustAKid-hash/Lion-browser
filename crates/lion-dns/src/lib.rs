//! LIONDNS — authoritative name service for the Lion network.
//!
//! Wire protocol (TCP 5467):
//!   RESOLVE name
//!   REGISTER name ttl keyhash [addresses...]
//!   VERIFY name signature
//!   RENEW name ttl
//!   TRANSFER name new_key
//!   DELETE name
//!   LIST [prefix]
//!
//! Responses are signed by the zone's Ed25519 key. The root zone is signed
//! by the LIONCA root, so a client that trusts the CA can verify any answer.

#![forbid(unsafe_code)]

pub mod protocol;
pub mod records;
pub mod zone;
pub mod server;

pub use protocol::{Request, Response, StatusCode};
pub use records::{Record, RecordType, KeyHash, Address};
pub use zone::{Zone, ZoneError, SignedZone};
pub use server::{DnsServer, ServerConfig};