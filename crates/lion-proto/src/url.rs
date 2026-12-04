//! Parsing a `lion://` address into its transport pieces.
//!
//! This lives with the wire formats because both the browser and the server
//! reason about the same address, and because a URL is data, not a socket.

use crate::error::{Error, Result};
use crate::protocol::DEFAULT_PORT;

/// The pieces of a `lion://` URL needed to open a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub host: String,
    pub port: u16,
    /// Always starts with `/`; query strings are preserved.
    pub path: String,
}

/// Parses `lion://host[:port][/path]`.
///
/// Deliberately strict: this is the transport, so a scheme it does not speak
/// is an error rather than a guess. `lion+tls://` is accepted as an alias for
/// the same transport; it only means "skip the cleartext phase", which M1 does
/// not do yet.
pub fn parse_url(url: &str) -> Result<Target> {
    let url = url.trim();
    let rest = url
        .strip_prefix("lion://")
        .or_else(|| url.strip_prefix("lion+tls://"))
        .ok_or_else(|| Error::malformed(format!("`{url}` is not a lion:// address")))?;

    // Fragments never travel on the wire.
    let rest = rest.split('#').next().unwrap_or(rest);
    let (authority, path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };

    let (host, port) = split_authority(authority)?;
    if host.is_empty() {
        return Err(Error::malformed("a Lion address needs a host"));
    }
    let path = if path.is_empty() { "/" } else { path };
    Ok(Target {
        host,
        port,
        path: path.to_owned(),
    })
}

fn split_authority(authority: &str) -> Result<(String, u16)> {
    if authority.contains('@') {
        return Err(Error::malformed(
            "user info is not allowed in a Lion address",
        ));
    }
    // Bare IPv6 is not supported yet; `[::1]:5466` is the shape to add when
    // local development needs it.
    if let Some((host, port)) = authority.rsplit_once(':') {
        if !host.contains(':') {
            let port = port.parse::<u16>().map_err(|_| {
                Error::malformed(format!("`{port}` is not a valid port"))
            })?;
            return Ok((host.to_ascii_lowercase(), port));
        }
    }
    Ok((authority.to_ascii_lowercase(), DEFAULT_PORT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_host_gets_default_port_and_root_path() {
        assert_eq!(
            parse_url("lion://blog.lion").unwrap(),
            Target {
                host: "blog.lion".into(),
                port: DEFAULT_PORT,
                path: "/".into(),
            }
        );
    }

    #[test]
    fn keeps_path_and_query() {
        let target = parse_url("lion://Blog.Lion:7000/posts/one?draft=1#top").unwrap();
        assert_eq!(target.host, "blog.lion");
        assert_eq!(target.port, 7000);
        assert_eq!(target.path, "/posts/one?draft=1");
    }

    #[test]
    fn lion_tls_is_the_same_transport() {
        assert_eq!(parse_url("lion+tls://x.lion/a").unwrap().path, "/a");
    }

    #[test]
    fn rejects_foreign_schemes_and_bad_ports() {
        assert!(parse_url("https://example.com").is_err());
        assert!(parse_url("lion://x.lion:99999").is_err());
        assert!(parse_url("lion://user@x.lion").is_err());
    }
}
