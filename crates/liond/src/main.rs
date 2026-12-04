//! `liond` — the reference Lion origin server.
//!
//! M1 exists to prove the transport end to end: a real socket, a cleartext
//! `HELLO`, a TLS 1.3 upgrade, and a document the browser can ask for. The
//! documents are deliberately ordinary LionHTML so M3's parser can take over
//! without changing the server.

#![forbid(unsafe_code)]

use std::net::{IpAddr, SocketAddr, TcpListener};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;

use lion_ca::{Identity, Paths};
use lion_dns::{DnsServer, ServerConfig, Zone};
use lion_net::{serve_listener, Reply, ServerTls};
use lion_proto::protocol::{Request, DEFAULT_PORT};
use lion_proto::Status;

const DEFAULT_HOSTS: &[&str] = &["localhost", "127.0.0.1", "blog.lion"];

struct Options {
    bind: IpAddr,
    port: u16,
    dns_port: Option<u16>,
    hosts: Vec<String>,
    home: Option<PathBuf>,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("liond: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let options = parse_args(std::env::args().skip(1))?;
    let paths = match &options.home {
        Some(dir) => Paths::new(dir),
        None => Paths::default_home(),
    };

    let identity = lion_ca::ensure_in(&paths, &options.hosts).map_err(|e| e.to_string())?;
    if identity.root_created {
        println!("liond: created LIONCA root at {}", identity.root_cert.display());
    }

    let tls = Arc::new(
        ServerTls::from_files(&identity.cert, &identity.key).map_err(|e| e.to_string())?,
    );
    print_identity(&identity, tls.cert_key());

    // Start LIONDNS server if requested
    if let Some(dns_port) = options.dns_port {
        let mut zone = Zone::new("lion".into());
        // Pre-populate with the hosts from the certificate
        let keyhash: lion_dns::records::KeyHash = tls.cert_key().parse().unwrap();
        for host in &options.hosts {
            let _ = zone.register(
                host.clone(),
                keyhash.clone(),
                vec![format!("{}:{}", options.bind, options.port).parse().unwrap()],
                3600,
            );
        }
        let dns_config = ServerConfig::new(
            SocketAddr::new(options.bind, dns_port),
            zone,
        );
        let dns_server = DnsServer::new(dns_config);
        let _dns_thread = thread::spawn(move || {
            if let Err(e) = dns_server.run() {
                eprintln!("liondns: {e}");
            }
        });
        println!("liondns: listening on lion://{}:{}", display_host(&options.bind.to_string()), dns_port);
    }

    let address = SocketAddr::new(options.bind, options.port);
    let listener = TcpListener::bind(address)
        .map_err(|e| format!("cannot listen on {address}: {e}"))?;
    println!(
        "liond: listening on lion://{}:{}",
        display_host(&options.hosts[0]),
        options.port
    );
    println!("liond: press Ctrl+C to stop");

    serve_listener(listener, tls, handle)
}

fn print_identity(identity: &Identity, cert_key: &str) {
    println!("liond: certificate {}", identity.cert.display());
    println!("liond: key hash    {cert_key}");
    println!("liond: names       {}", identity.domains.join(", "));
}

/// A host that is safe to paste into a URL bar.
fn display_host(host: &str) -> String {
    if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_owned()
    }
}

fn handle(request: &Request) -> Reply {
    let path = request.target.split('?').next().unwrap_or("/");

    let (status, title, body) = match path {
        "/" | "/index.lion" | "/index.html" => (
            Status::Ok,
            "Hello from liond",
            index_body(),
        ),
        "/transport" => (
            Status::Ok,
            "Transport check",
            transport_body(&request.target),
        ),
        _ => (
            Status::NotFound,
            "Not found",
            not_found_body(path),
        ),
    };

    let html = document(title, &body);
    Reply::text(status, "text/lion-html; charset=utf-8", html)
        .with_header("server", "liond/0.1")
        .with_header("cache-control", "no-store")
}

fn document(title: &str, body: &str) -> String {
    format!(
        "<!doctype lion>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <title>{title}</title>\n</head>\n<body>\n{body}\n</body>\n</html>\n"
    )
}

fn index_body() -> String {
    let mut out = String::new();
    out.push_str("  <header>\n    <p class=\"eyebrow\">LION NETWORK</p>\n    <h1>Hello from liond</h1>\n  </header>\n");
    out.push_str("  <main>\n");
    out.push_str("    <p>This document crossed a real socket. The browser sent a cleartext <code>HELLO</code>, the server answered <code>101 Switching Protocols</code>, and everything after that arrived inside TLS 1.3 with the <code>lion/1</code> protocol.</p>\n");
    out.push_str("    <p>It was signed by LIONCA and checked against the key hash announced before encryption started. If the key in the certificate had not matched that hash, the connection would have been refused.</p>\n");
    out.push_str("    <h2>What is real now</h2>\n");
    out.push_str("    <ul>\n      <li>TCP 5466 and the cleartext handshake</li>\n      <li>TLS 1.3 only, ALPN lion/1</li>\n      <li>A seven-day LIONCA leaf, regenerated on start</li>\n      <li>Content-length framed bodies</li>\n    </ul>\n");
    out.push_str("    <p>The next milestone teaches the engine to parse this page instead of showing a transport report.</p>\n");
    out.push_str("  </main>\n");
    out
}

fn transport_body(target: &str) -> String {
    format!(
        "  <main>\n    <h1>Transport check</h1>\n    <p>Request target: <code>{target}</code></p>\n    <p>If you can read this, the cleartext handshake, the TLS upgrade and body framing all worked.</p>\n  </main>\n"
    )
}

fn not_found_body(path: &str) -> String {
    format!(
        "  <main>\n    <h1>Not found</h1>\n    <p>liond has no document at <code>{path}</code>.</p>\n    <p>Try <a href=\"lion://localhost:5466/\">the index</a>.</p>\n  </main>\n"
    )
}

fn parse_args(args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut options = Options {
        bind: "127.0.0.1".parse().expect("literal IP"),
        port: DEFAULT_PORT,
        dns_port: None,
        hosts: DEFAULT_HOSTS.iter().map(|host| (*host).to_owned()).collect(),
        home: None,
    };

    let mut args = args.peekable();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => {
                let value = args.next().ok_or("--port needs a value")?;
                options.port = value
                    .parse()
                    .map_err(|_| format!("`{value}` is not a port"))?;
            }
            "--bind" => {
                let value = args.next().ok_or("--bind needs a value")?;
                options.bind = value
                    .parse()
                    .map_err(|_| format!("`{value}` is not an IP address"))?;
            }
            "--host" => {
                let value = args.next().ok_or("--host needs a value")?;
                if options.hosts == DEFAULT_HOSTS.iter().map(|h| (*h).to_owned()).collect::<Vec<_>>() {
                    options.hosts.clear();
                }
                options
                    .hosts
                    .extend(value.split(',').map(|host| host.trim().to_owned()));
            }
            "--home" => {
                let value = args.next().ok_or("--home needs a value")?;
                options.home = Some(PathBuf::from(value));
            }
            "--dns-port" => {
                let value = args.next().ok_or("--dns-port needs a value")?;
                options.dns_port = Some(
                    value
                        .parse()
                        .map_err(|_| format!("`{value}` is not a port"))?,
                );
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument `{other}`\n\n{USAGE}")),
        }
    }

    options.hosts.retain(|host| !host.is_empty());
    if options.hosts.is_empty() {
        return Err("at least one --host is required".into());
    }
    Ok(options)
}

const USAGE: &str = "\
liond — the Lion origin server

  --bind <ip>       listen address (default 127.0.0.1)
  --port <port>     listen port (default 5466)
  --dns-port <port> LIONDNS port (default off)
  --host <names>    certificate names, comma separated; repeatable
  --home <dir>      Lion home holding the LIONCA root and leaf
  -h, --help        show this help";
