//! A minimal hand-rolled HTTP/1.1 server built on Tokio.
//!
//! Supports GET, POST, and other standard methods with keep-alive,
//! chunked transfer-encoding, and content-length bodies.
//!
//! # Routes
//! - `GET /` — hello message
//! - `GET /echo` — echoes back the request body
//! - `POST /echo` — echoes back the posted body
//! - Everything else — 404

use tokio::net::TcpListener;

use http_1_1::{
    connection,
    request::{Method, Request},
    response::{Response, StatusCode},
};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let addr = "127.0.0.1:7878";
    let listener = TcpListener::bind(addr).await?;
    println!("listener on http://{addr}");

    loop {
        let (stream, _) = listener.accept().await?;
        tokio::spawn(async move {
            connection::handle_connection(stream, route).await;
        });
    }
}

fn route(request: &Request) -> Response {
    match (&request.method, request.target.as_str()) {
        (Method::Get, "/") => Response::text(
            StatusCode::OK,
            "hello from a hand-rolled HTTP/1.1 server\n",
        ),
        (Method::Get, "/echo") => {
            let body = String::from_utf8_lossy(&request.body).to_string();
            Response::text(
                StatusCode::OK,
                format!("you sent {} bytes: {}\n", request.body.len(), body),
            )
        }
        (Method::Post, "/echo") => {
            let mut response = Response::with_body(StatusCode::OK, request.body.clone());
            response
                .headers
                .append("content-type", "application/octet-stream");
            response
        }
        _ => Response::text(StatusCode::NOT_FOUND, "not found\n"),
    }
}
