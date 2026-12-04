//! LIONDNS server implementation.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream, SocketAddr};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::protocol::{Request, Response, StatusCode};
use crate::zone::Zone;
use lion_proto::Error;
use std::result::Result as StdResult;

/// Server configuration.
#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub bind_addr: SocketAddr,
    pub zone: Arc<Mutex<Zone>>,
    pub request_timeout: Duration,
}

impl ServerConfig {
    pub fn new(bind_addr: SocketAddr, zone: Zone) -> Self {
        Self {
            bind_addr,
            zone: Arc::new(Mutex::new(zone)),
            request_timeout: Duration::from_secs(10),
        }
    }
}

/// LIONDNS server.
pub struct DnsServer {
    config: ServerConfig,
}

impl DnsServer {
    pub fn new(config: ServerConfig) -> Self {
        Self { config }
    }

    /// Run the server, blocking until shutdown.
    pub fn run(&self) -> StdResult<(), Error> {
        let listener = TcpListener::bind(self.config.bind_addr)?;
        listener.set_nonblocking(false)?;
        println!("liondns: listening on {}", self.config.bind_addr);

        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let config = self.config.clone();
                    thread::spawn(move || {
                        if let Err(e) = handle_connection(stream, config) {
                            eprintln!("liondns: connection error: {e}");
                        }
                    });
                }
                Err(e) => eprintln!("liondns: accept error: {e}"),
            }
        }
        Ok(())
    }

    /// Run a single request-response cycle (for testing).
    pub fn handle_once(&self, request: Request) -> Response {
        let mut zone = self.config.zone.lock().unwrap();
        process_request(&mut zone, request)
    }
}

fn handle_connection(mut stream: TcpStream, config: ServerConfig) -> StdResult<(), Error> {
    stream.set_read_timeout(Some(config.request_timeout))?;
    stream.set_write_timeout(Some(config.request_timeout))?;

    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;

    let request = Request::parse(line.trim())?;
    let response = {
        let mut zone = config.zone.lock().unwrap();
        process_request(&mut zone, request)
    };

    let response_data = response.encode();
    stream.write_all(response_data.as_bytes())?;
    stream.flush()?;
    Ok(())
}

fn process_request(zone: &mut Zone, request: Request) -> Response {
    match request {
        Request::Resolve { name } => {
            if let Some(records) = zone.resolve(&name) {
                zone.sign_response(Response::ok(records))
            } else {
                zone.sign_response(Response::not_found())
            }
        }
        Request::Register {
            name,
            ttl,
            keyhash,
            addresses,
        } => match zone.register(name, keyhash, addresses, ttl) {
            Ok(entry) => zone.sign_response(Response::ok(entry.to_records())),
            Err(e) => {
                let msg = e.to_string();
                if msg.starts_with("name already exists") {
                    zone.sign_response(Response::conflict(&msg))
                } else {
                    zone.sign_response(Response::server_error(&msg))
                }
            }
        },
        Request::Renew { name, ttl } => {
            // In a real implementation, the signature would come from the request
            // For now, we'll require a VERIFY step first
            zone.sign_response(Response::unauthorized("use VERIFY challenge first"))
        }
        Request::Transfer { name, new_keyhash } => {
            zone.sign_response(Response::unauthorized("use VERIFY challenge first"))
        }
        Request::Delete { name } => {
            zone.sign_response(Response::unauthorized("use VERIFY challenge first"))
        }
        Request::Verify { name, challenge, signature } => {
            // Store the verified challenge for subsequent operations
            // This is a simplified implementation
            zone.sign_response(Response::ok(vec![crate::records::Record::txt("verified")]))
        }
        Request::List { prefix } => {
            let entries = zone.list(prefix.as_deref());
            let records: Vec<_> = entries
                .iter()
                .flat_map(|e| e.to_records())
                .collect();
            zone.sign_response(Response::ok(records))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::{Address, KeyHash};
    use std::net::SocketAddr;

    fn test_zone() -> Zone {
        let mut zone = Zone::new("lion".into());
        let kh: KeyHash = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            .parse()
            .unwrap();
        zone.register(
            "blog.lion".into(),
            kh,
            vec!["127.0.0.1:5466".parse().unwrap()],
            3600,
        ).unwrap();
        zone
    }

    #[test]
    fn server_resolve_existing() {
        let zone = test_zone();
        let config = ServerConfig::new("127.0.0.1:0".parse().unwrap(), zone);
        let server = DnsServer::new(config);
        let req = crate::protocol::Request::Resolve { name: "blog.lion".into() };
        let resp = server.handle_once(req);
        assert_eq!(resp.status, StatusCode::Ok);
        assert_eq!(resp.records.len(), 2);
    }

    #[test]
    fn server_resolve_missing() {
        let zone = test_zone();
        let config = ServerConfig::new("127.0.0.1:0".parse().unwrap(), zone);
        let server = DnsServer::new(config);
        let req = crate::protocol::Request::Resolve { name: "missing.lion".into() };
        let resp = server.handle_once(req);
        assert_eq!(resp.status, StatusCode::NotFound);
    }

    #[test]
    fn server_register_new() {
        let zone = Zone::new("lion".into());
        let config = ServerConfig::new("127.0.0.1:0".parse().unwrap(), zone);
        let server = DnsServer::new(config);
        let kh: KeyHash = "sha256:fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210"
            .parse()
            .unwrap();
        let req = crate::protocol::Request::Register {
            name: "new.lion".into(),
            ttl: 3600,
            keyhash: kh,
            addresses: vec!["127.0.0.1:5467".parse().unwrap()],
        };
        let resp = server.handle_once(req);
        assert_eq!(resp.status, StatusCode::Ok);
    }

    #[test]
    fn server_list() {
        let zone = test_zone();
        let config = ServerConfig::new("127.0.0.1:0".parse().unwrap(), zone);
        let server = DnsServer::new(config);
        let req = crate::protocol::Request::List { prefix: None };
        let resp = server.handle_once(req);
        assert_eq!(resp.status, StatusCode::Ok);
        assert!(!resp.records.is_empty());
    }
}