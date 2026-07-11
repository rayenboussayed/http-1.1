//! A custom HTTP server using the http_1_1 library.
//!
//! Demonstrates how to wire up `handle_connection` with your own routes.
//!
//! ```bash
//! cargo run --example custom_server
//! curl http://127.0.0.1:7879/
//! curl http://127.0.0.1:7879/hello
//! curl -d "test" http://127.0.0.1:7879/echo
//! ```

use tokio::net::TcpListener;

use http_1_1::{
    connection,
    request::{Method, Request},
    response::{Response, StatusCode},
};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let addr = "127.0.0.1:7879";
    let listener = TcpListener::bind(addr).await?;
    println!("listening on http://{addr}");

    loop {
        let (stream, _) = listener.accept().await?;
        tokio::spawn(async move {
            connection::handle_connection(stream, route).await;
        });
    }
}

fn route(request: &Request) -> Response {
    match (&request.method, request.target.as_str()) {
        (Method::Get, "/") => Response::text(StatusCode::OK, "custom server home\n"),
        (Method::Get, "/hello") => Response::text(StatusCode::OK, "hello from custom server\n"),
        (Method::Post, "/echo") => {
            let body = String::from_utf8_lossy(&request.body).into_owned();
            Response::text(StatusCode::OK, format!("echo: {body}\n"))
        }
        _ => Response::text(StatusCode::NOT_FOUND, "not found\n"),
    }
}
