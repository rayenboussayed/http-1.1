//! HTTP response types.

use crate::headers::Headers;

/// An HTTP status code (e.g., `200`, `404`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusCode(pub u16);

impl StatusCode {
    pub const OK: StatusCode = StatusCode(200);
    pub const NO_CONTENT: StatusCode = StatusCode(204);
    pub const BAD_REQUEST: StatusCode = StatusCode(400);
    pub const NOT_FOUND: StatusCode = StatusCode(404);
    pub const LENGTH_REQUIRED: StatusCode = StatusCode(411);
    pub const PAYLOAD_TOO_LARGE: StatusCode = StatusCode(413);
    pub const INTERNAL_SERVER_ERROR: StatusCode = StatusCode(500);
    pub const HTTP_VERSION_NOT_SUPPORTED: StatusCode = StatusCode(505);

    /// Returns the standard reason phrase for this status code.
    pub fn reason_phrase(&self) -> &'static str {
        match self.0 {
            200 => "OK",
            204 => "No Content",
            400 => "Bad Request",
            404 => "Not Found",
            411 => "Length Required",
            413 => "Payload Too Large",
            500 => "Internal Server Error",
            505 => "HTTP Version Not Supported",
            _ => "Unknown",
        }
    }
}

/// An HTTP response with status, headers, and body.
#[derive(Debug)]
pub struct Response {
    pub status: StatusCode,
    pub headers: Headers,
    pub body: Vec<u8>,
}

impl Response {
    /// Creates a response with no body.
    pub fn new(status: StatusCode) -> Self {
        Response {
            status,
            headers: Headers::new(),
            body: Vec::new(),
        }
    }

    /// Creates a response with a body. Sets `content-length` automatically.
    pub fn with_body(status: StatusCode, body: impl Into<Vec<u8>>) -> Self {
        let body = body.into();
        let mut headers = Headers::new();
        headers.append("content-length", body.len().to_string());
        Response {
            status,
            headers,
            body,
        }
    }

    /// Creates a `text/plain` response.
    pub fn text(status: StatusCode, text: impl Into<String>) -> Self {
        let mut response = Response::with_body(status, text.into().into_bytes());
        response
            .headers
            .append("content-type", "text/plain; charset=utf-8");
        response
    }

    /// Serializes the response to bytes for sending over the wire.
    pub fn serialize(&self, keep_alive: bool) -> Vec<u8> {
        let mut out = Vec::with_capacity(256 + self.body.len());
        out.extend_from_slice(
            format!(
                "HTTP/1.1 {} {}\r\n",
                self.status.0,
                self.status.reason_phrase()
            )
            .as_bytes(),
        );

        for (name, value) in self.headers.iter() {
            out.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
        }

        out.extend_from_slice(
            format!(
                "Connection: {}\r\n",
                if keep_alive { "keep-alive" } else { "close" }
            )
            .as_bytes(),
        );

        out.extend_from_slice(b"\r\n");
        out.extend_from_slice(&self.body);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_code_constants() {
        assert_eq!(StatusCode::OK.0, 200);
        assert_eq!(StatusCode::NO_CONTENT.0, 204);
        assert_eq!(StatusCode::BAD_REQUEST.0, 400);
        assert_eq!(StatusCode::NOT_FOUND.0, 404);
        assert_eq!(StatusCode::LENGTH_REQUIRED.0, 411);
        assert_eq!(StatusCode::PAYLOAD_TOO_LARGE.0, 413);
        assert_eq!(StatusCode::INTERNAL_SERVER_ERROR.0, 500);
        assert_eq!(StatusCode::HTTP_VERSION_NOT_SUPPORTED.0, 505);
    }

    #[test]
    fn reason_phrase_known() {
        assert_eq!(StatusCode::OK.reason_phrase(), "OK");
        assert_eq!(StatusCode::NOT_FOUND.reason_phrase(), "Not Found");
        assert_eq!(
            StatusCode::INTERNAL_SERVER_ERROR.reason_phrase(),
            "Internal Server Error"
        );
    }

    #[test]
    fn reason_phrase_unknown() {
        assert_eq!(StatusCode(999).reason_phrase(), "Unknown");
    }

    #[test]
    fn new_creates_empty_body() {
        let r = Response::new(StatusCode::OK);
        assert_eq!(r.status, StatusCode::OK);
        assert!(r.body.is_empty());
        assert!(r.headers.get("content-length").is_none());
    }

    #[test]
    fn with_body_sets_content_length() {
        let r = Response::with_body(StatusCode::OK, b"hello");
        assert_eq!(r.headers.get("content-length"), Some("5"));
        assert_eq!(r.body, b"hello");
    }

    #[test]
    fn text_sets_content_type() {
        let r = Response::text(StatusCode::OK, "hi");
        assert_eq!(
            r.headers.get("content-type"),
            Some("text/plain; charset=utf-8")
        );
        assert_eq!(r.headers.get("content-length"), Some("2"));
        assert_eq!(r.body, b"hi");
    }

    #[test]
    fn serialize_keep_alive() {
        let r = Response::text(StatusCode::OK, "ok");
        let bytes = r.serialize(true);
        let s = String::from_utf8(bytes).unwrap();
        assert!(s.contains("HTTP/1.1 200 OK\r\n"));
        assert!(s.contains("Connection: keep-alive\r\n"));
        assert!(s.ends_with("ok"));
    }

    #[test]
    fn serialize_close() {
        let r = Response::text(StatusCode::NOT_FOUND, "nope");
        let bytes = r.serialize(false);
        let s = String::from_utf8(bytes).unwrap();
        assert!(s.contains("Connection: close\r\n"));
    }
}
