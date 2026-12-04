//! Wire formats for the Lion network.
//!
//! Two sibling protocols live here:
//!
//! * [`protocol`] — `LION/1.0`, the browser protocol. A cleartext
//!   `HELLO`/`HELLO-ACK` negotiation, a `101 Switching Protocols` upgrade,
//!   then TLS 1.3 for everything else over TCP port 5466.
//! * [`dns`] — `LIONDNS/1.0`, a request/response lookalike of HTTP serving
//!   the signed `.lion` zone over TCP port 5467.
//!
//! Both are line oriented and use the same header syntax, so the same parser
//! primitives power both. Nothing here does I/O: this crate is pure data, which
//! keeps it testable and reusable by the browser, the server and the tools.

pub mod dns;
pub mod headers;
pub mod protocol;
pub mod status;
pub mod url;
pub mod version;

pub use error::{Error, ErrorKind, Result};
pub use headers::Headers;
pub use status::Status;
pub use version::Version;

mod error;
