//! End-to-end tests: real TCP connections against the running server.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;
use std::time::Duration;

use http_1_1::connection;
use http_1_1::request::{Method, Request};
use http_1_1::response::{Response, StatusCode};
use tokio::net::TcpListener;

/// Starts the server on a random port and returns the bound address.
async fn spawn_server() -> std::net::SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    eprintln!("test server on {addr}");

    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                connection::handle_connection(stream, route).await;
            });
        }
    });

    addr
}

fn route(request: &Request) -> Response {
    match (&request.method, request.target.as_str()) {
        (Method::Get, "/") => Response::text(StatusCode::OK, "hello\n"),
        (Method::Get, "/echo") => {
            let body = String::from_utf8_lossy(&request.body).to_string();
            Response::text(
                StatusCode::OK,
                format!("{} bytes: {}\n", request.body.len(), body),
            )
        }
        (Method::Post, "/echo") => {
            let mut resp = Response::with_body(StatusCode::OK, request.body.clone());
            resp.headers
                .append("content-type", "application/octet-stream");
            resp
        }
        _ => Response::text(StatusCode::NOT_FOUND, "not found\n"),
    }
}

/// Helper: sends raw bytes over TCP and reads the full response.
fn http_exchange(addr: &str, request: &str) -> String {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    stream.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    stream.shutdown(std::net::Shutdown::Write).unwrap();

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).unwrap();
    String::from_utf8(buf).unwrap()
}

#[test]
fn test_get_root() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let addr = rt.block_on(spawn_server()).to_string();

    let resp = http_exchange(&addr, "GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    assert!(resp.starts_with("HTTP/1.1 200 OK"));
    assert!(resp.contains("hello\n"));
    assert!(resp.contains("Connection: close"));
}

#[test]
fn test_get_echo() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let addr = rt.block_on(spawn_server()).to_string();

    let resp = http_exchange(&addr, "GET /echo HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    assert!(resp.starts_with("HTTP/1.1 200 OK"));
    assert!(resp.contains("0 bytes: "));
}

#[test]
fn test_post_echo() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let addr = rt.block_on(spawn_server()).to_string();

    let resp = http_exchange(
        &addr,
        "POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello",
    );
    assert!(resp.starts_with("HTTP/1.1 200 OK"));
    assert!(resp.contains("hello"));
    assert!(resp.contains("application/octet-stream"));
}

#[test]
fn test_404() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let addr = rt.block_on(spawn_server()).to_string();

    let resp = http_exchange(
        &addr,
        "GET /nope HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
    );
    assert!(resp.starts_with("HTTP/1.1 404 Not Found"));
    assert!(resp.contains("not found"));
}

#[test]
fn test_connection_close() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let addr = rt.block_on(spawn_server()).to_string();

    let resp = http_exchange(
        &addr,
        "GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
    );
    assert!(resp.contains("Connection: close"));
}

#[test]
fn test_http10_keep_alive() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let addr = rt.block_on(spawn_server()).to_string();

    let mut stream = TcpStream::connect(&addr).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

    let req1 = "GET / HTTP/1.0\r\nHost: x\r\n\r\n";
    stream.write_all(req1.as_bytes()).unwrap();

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).unwrap();
    let resp1 = String::from_utf8(buf).unwrap();
    assert!(resp1.starts_with("HTTP/1.1 200 OK"));
}

#[test]
fn test_http11_keep_alive_by_default() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let addr = rt.block_on(spawn_server()).to_string();

    let mut stream = TcpStream::connect(&addr).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

    let req1 = "GET / HTTP/1.1\r\nHost: x\r\n\r\n";
    stream.write_all(req1.as_bytes()).unwrap();
    thread::sleep(Duration::from_millis(100));

    let req2 = "GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n";
    stream.write_all(req2.as_bytes()).unwrap();

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).unwrap();
    let resp = String::from_utf8(buf).unwrap();

    assert!(resp.contains("HTTP/1.1 200 OK"));
    assert_eq!(resp.matches("HTTP/1.1 200 OK").count(), 2);
}

#[test]
fn test_post_chunked_body() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let addr = rt.block_on(spawn_server()).to_string();

    let resp = http_exchange(
        &addr,
        "POST /echo HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n5\r\nhello\r\n0\r\n\r\n",
    );
    assert!(resp.starts_with("HTTP/1.1 200 OK"));
    assert!(resp.contains("hello"));
}

#[test]
fn test_bad_request_returns_400() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let addr = rt.block_on(spawn_server()).to_string();

    let resp = http_exchange(&addr, "GET / \r\n\r\n");
    assert!(resp.starts_with("HTTP/1.1 400 Bad Request"));
}

#[test]
fn test_multiple_headers() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let addr = rt.block_on(spawn_server()).to_string();

    let resp = http_exchange(
        &addr,
        "GET / HTTP/1.1\r\nHost: x\r\nAccept: text/html\r\nAccept: application/json\r\nConnection: close\r\n\r\n",
    );
    assert!(resp.starts_with("HTTP/1.1 200 OK"));
}
