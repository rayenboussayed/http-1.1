//! TCP connection handling and keep-alive logic.

use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use crate::error::HttpError;
use crate::request::{Request, Version};
use crate::response::{Response, StatusCode};

/// Reads requests from `stream` in a loop, calls `handler`, and writes responses.
/// Handles keep-alive semantics and errors per RFC 7230.
pub async fn handle_connection<F>(stream: TcpStream, handler: F)
where
    F: Fn(&Request) -> Response,
{
    let mut reader = BufReader::new(stream);

    loop {
        match Request::parse(&mut reader).await {
            Ok(request) => {
                let client_wants_close = wants_close(&request);
                let keep_alive = !client_wants_close;

                let response = handler(&request);
                let bytes = response.serialize(keep_alive);

                if let Err(e) = reader.get_mut().write_all(&bytes).await {
                    eprintln!("write error: {e}");
                    return;
                }

                if !keep_alive {
                    return;
                }
            }
            Err(HttpError::UnexpectedEof) => {
                return;
            }
            Err(e) => {
                eprintln!("request error: {e}");
                let response = Response::text(StatusCode::BAD_REQUEST, format!("{e}\n"));
                let _ = reader.get_mut().write_all(&response.serialize(false)).await;
                return;
            }
        }
    }
}

fn wants_close(request: &Request) -> bool {
    if request.headers.has_token("connection", "close") {
        return true;
    }

    match request.version {
        Version::Http_1_1 => false,
        Version::Http_1_0 => !request.headers.has_token("connection", "keep-alive"),
    }
}
