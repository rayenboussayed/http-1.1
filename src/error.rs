//! HTTP error types.

use std::fmt;

/// Errors that can occur while parsing or handling an HTTP request.
#[derive(Debug)]
pub enum HttpError {
    /// The request line didn't look like `METHOD SP TARGET SP VERSION CRLF`.
    MalformedRequestLine(String),
    /// A header line didn't look like `Name: Value`.
    MalformedHeader(String),
    /// Headers exceeded the size limit.
    HeadersTooLarge,
    /// `Content-Length` header value wasn't a valid non-negative integer.
    InvalidContentLength,
    /// A chunk size line in a chunked body wasn't valid hex.
    InvalidChunkSize,
    /// The connection was closed (EOF) while we still expected more data.
    UnexpectedEof,
    /// Wraps a lower-level I/O failure.
    Io(std::io::Error),
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HttpError::MalformedRequestLine(s) => write!(f, "malformed request line: {s}"),
            HttpError::MalformedHeader(s) => write!(f, "malformed header: {s}"),
            HttpError::HeadersTooLarge => write!(f, "headers exceeded size limit"),
            HttpError::InvalidContentLength => write!(f, "invalid Content-Length"),
            HttpError::InvalidChunkSize => write!(f, "invalid chunk size"),
            HttpError::UnexpectedEof => write!(f, "connection closed unexpectedly"),
            HttpError::Io(e) => write!(f, "io error: {e}"),
        }
    }
}

impl std::error::Error for HttpError {}

impl From<std::io::Error> for HttpError {
    fn from(e: std::io::Error) -> Self {
        HttpError::Io(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_malformed_request_line() {
        let err = HttpError::MalformedRequestLine("bad line".into());
        assert_eq!(err.to_string(), "malformed request line: bad line");
    }

    #[test]
    fn display_malformed_header() {
        let err = HttpError::MalformedHeader("no-value".into());
        assert_eq!(err.to_string(), "malformed header: no-value");
    }

    #[test]
    fn display_headers_too_large() {
        assert_eq!(
            HttpError::HeadersTooLarge.to_string(),
            "headers exceeded size limit"
        );
    }

    #[test]
    fn display_invalid_content_length() {
        assert_eq!(
            HttpError::InvalidContentLength.to_string(),
            "invalid Content-Length"
        );
    }

    #[test]
    fn display_invalid_chunk_size() {
        assert_eq!(
            HttpError::InvalidChunkSize.to_string(),
            "invalid chunk size"
        );
    }

    #[test]
    fn display_unexpected_eof() {
        assert_eq!(
            HttpError::UnexpectedEof.to_string(),
            "connection closed unexpectedly"
        );
    }

    #[test]
    fn display_io_error() {
        let io_err = std::io::Error::new(std::io::ErrorKind::BrokenPipe, "pipe broke");
        let err = HttpError::Io(io_err);
        assert_eq!(err.to_string(), "io error: pipe broke");
    }

    #[test]
    fn from_io_error_conversion() {
        let io_err = std::io::Error::new(std::io::ErrorKind::ConnectionReset, "reset");
        let err: HttpError = io_err.into();
        assert!(matches!(err, HttpError::Io(_)));
    }
}
