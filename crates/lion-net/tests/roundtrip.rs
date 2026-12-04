//! End-to-end transport test: a real socket, a real LIONCA chain, real TLS.

use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use lion_ca::Paths;
use lion_net::{client_config, fetch, serve_connection, FetchRequest, Reply, ServerTls};
use lion_proto::Status;

fn temp_home(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "lion-net-{name}-{}-{nanos}",
        std::process::id()
    ))
}

fn identity(home: &PathBuf) -> lion_ca::Identity {
    let paths = Paths::new(home);
    lion_ca::ensure_in(&paths, &["localhost".to_string()]).unwrap()
}

#[test]
fn fetches_a_document_over_tls() {
    let home = temp_home("roundtrip");
    let id = identity(&home);
    let tls = Arc::new(ServerTls::from_files(&id.cert, &id.key).unwrap());
    let announced = tls.cert_key().to_owned();

    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = {
        let tls = tls.clone();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            serve_connection(stream, &tls, |request| {
                assert_eq!(request.target, "/hello");
                Reply::text(Status::Ok, "text/lion-html; charset=utf-8", "<h1>hi</h1>")
                    .with_header("server", "lion-test")
            })
            .unwrap();
        })
    };

    let root_pem = std::fs::read(&id.root_cert).unwrap();
    let config = client_config(&root_pem).unwrap();
    let mut request = FetchRequest::get("localhost", "/hello");
    request.port = port;
    request.timeout = std::time::Duration::from_secs(5);
    let response = fetch(&config, &request).unwrap();

    assert_eq!(response.status, Status::Ok);
    assert_eq!(response.body, b"<h1>hi</h1>");
    assert_eq!(response.text.as_deref(), Some("<h1>hi</h1>"));
    assert_eq!(response.header("server"), Some("lion-test"));
    assert_eq!(response.cert_key, announced);

    server.join().unwrap();
    std::fs::remove_dir_all(&home).ok();
}

#[test]
fn refuses_a_server_signed_by_another_root() {
    let home = temp_home("real");
    let id = identity(&home);
    let tls = Arc::new(ServerTls::from_files(&id.cert, &id.key).unwrap());

    let other_home = temp_home("other");
    let other = identity(&other_home);

    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = {
        let tls = tls.clone();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let _ = serve_connection(stream, &tls, |_| {
                Reply::text(Status::Ok, "text/lion-html", "should not arrive")
            });
        })
    };

    let wrong_root = std::fs::read(&other.root_cert).unwrap();
    let config = client_config(&wrong_root).unwrap();
    let mut request = FetchRequest::get("localhost", "/");
    request.port = port;
    request.timeout = std::time::Duration::from_secs(5);
    let error = fetch(&config, &request).unwrap_err();
    let text = error.to_string();
    assert!(
        text.contains("certificate") || text.contains("tls"),
        "expected a TLS rejection, got {text}"
    );

    server.join().unwrap();
    std::fs::remove_dir_all(&home).ok();
    std::fs::remove_dir_all(&other_home).ok();
}
