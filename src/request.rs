//! HTTP request parsing.

use crate::error::HttpError;
use crate::headers::Headers;
use tokio::io::{AsyncBufRead, AsyncReadExt};

/// HTTP request method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Delete,
    Connect,
    Options,
    Trace,
    Patch,
    /// A non-standard method not listed in RFC 7231.
    Other(String),
}

impl Method {
    fn parse(s: &str) -> Method {
        match s {
            "GET" => Method::Get,
            "HEAD" => Method::Head,
            "POST" => Method::Post,
            "PUT" => Method::Put,
            "DELETE" => Method::Delete,
            "CONNECT" => Method::Connect,
            "OPTIONS" => Method::Options,
            "TRACE" => Method::Trace,
            "PATCH" => Method::Patch,
            other => Method::Other(other.to_string()),
        }
    }
}

/// HTTP version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(non_camel_case_types)]
pub enum Version {
    Http_1_0,
    Http_1_1,
}

/// A parsed HTTP request.
#[derive(Debug)]
pub struct Request {
    pub method: Method,
    pub target: String,
    pub version: Version,
    pub headers: Headers,
    pub body: Vec<u8>,
}

const MAX_HEADER_BYTES: usize = 64 * 1024;

const MAX_BODY_BYTES: usize = 10 * 1024 * 1024;

impl Request {
    /// Parses a full HTTP request from an async buffered reader.
    pub async fn parse<R: AsyncBufRead + Unpin>(reader: &mut R) -> Result<Request, HttpError> {
        let mut budget = MAX_HEADER_BYTES;

        let request_line = read_line_limited(reader, &mut budget).await?;
        let (method, target, version) = parse_request_line(&request_line)?;

        let mut headers = Headers::new();
        loop {
            let line = read_line_limited(reader, &mut budget).await?;
            if line.is_empty() {
                break;
            }
            let (name, value) = parse_header_line(&line)?;
            headers.append(name, value);
        }

        let body = read_body(reader, &headers).await?;
        Ok(Request {
            method,
            target,
            version,
            headers,
            body,
        })
    }
}

async fn read_line_limited<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    budget: &mut usize,
) -> Result<String, HttpError> {
    let mut raw = Vec::new();
    loop {
        let mut byte = [0u8; 1];
        let n = reader.read(&mut byte).await.map_err(HttpError::Io)?;

        if n == 0 {
            return Err(HttpError::UnexpectedEof);
        }
        if *budget == 0 {
            return Err(HttpError::HeadersTooLarge);
        }

        *budget -= 1;
        raw.push(byte[0]);
        if raw.ends_with(b"\r\n") {
            raw.truncate(raw.len() - 2);
            break;
        }
    }
    String::from_utf8(raw).map_err(|_| HttpError::MalformedHeader("non-UTF-8 line".into()))
}

/// Parses `METHOD SP TARGET SP VERSION`.
fn parse_request_line(line: &str) -> Result<(Method, String, Version), HttpError> {
    let mut parts = line.splitn(3, ' ');
    let method = parts
        .next()
        .ok_or_else(|| HttpError::MalformedHeader(line.to_string()))?;
    let target = parts
        .next()
        .ok_or_else(|| HttpError::MalformedHeader(line.to_string()))?;
    let version_str = parts
        .next()
        .ok_or_else(|| HttpError::MalformedHeader(line.to_string()))?;

    let version = match version_str {
        "HTTP/1.1" => Version::Http_1_1,
        "HTTP/1.0" => Version::Http_1_0,
        _ => return Err(HttpError::MalformedHeader(line.to_string())),
    };

    Ok((Method::parse(method), target.to_string(), version))
}

/// Parses `Name: Value`.
fn parse_header_line(line: &str) -> Result<(String, String), HttpError> {
    let idx = line
        .find(':')
        .ok_or_else(|| HttpError::MalformedHeader(line.to_string()))?;
    let name = &line[..idx];
    let value = line[idx + 1..].trim();

    if name.is_empty() || name.contains(' ') {
        return Err(HttpError::MalformedRequestLine(line.to_string()));
    }

    Ok((name.to_string(), value.to_string()))
}

async fn read_body<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    headers: &Headers,
) -> Result<Vec<u8>, HttpError> {
    if headers.has_token("transfer-encoding", "chunked") {
        return read_chunked_body(reader).await;
    }

    if let Some(len_str) = headers.get("content-length") {
        let len: usize = len_str
            .trim()
            .parse()
            .map_err(|_| HttpError::InvalidContentLength)?;
        if len > MAX_BODY_BYTES {
            return Err(HttpError::InvalidContentLength);
        }
        let mut body = vec![0u8; len];
        reader
            .read_exact(&mut body)
            .await
            .map_err(|_| HttpError::UnexpectedEof)?;
        return Ok(body);
    }

    Ok(Vec::new())
}

async fn read_chunked_body<R: AsyncBufRead + Unpin>(reader: &mut R) -> Result<Vec<u8>, HttpError> {
    let mut body = Vec::new();
    let mut budget = MAX_HEADER_BYTES;

    loop {
        let size_line = read_line_limited(reader, &mut budget).await?;
        let size_str = size_line.split(';').next().unwrap_or("").trim();
        let chunk_size =
            usize::from_str_radix(size_str, 16).map_err(|_| HttpError::InvalidChunkSize)?;

        if chunk_size == 0 {
            loop {
                let line = read_line_limited(reader, &mut budget).await?;
                if line.is_empty() {
                    break;
                }
            }
            break;
        }

        if body.len() + chunk_size > MAX_BODY_BYTES {
            return Err(HttpError::InvalidContentLength);
        }

        let mut chunk = vec![0u8; chunk_size];
        reader
            .read_exact(&mut chunk)
            .await
            .map_err(|_| HttpError::UnexpectedEof)?;
        body.extend_from_slice(&chunk);

        let mut crlf = [0u8; 2];
        reader
            .read_exact(&mut crlf)
            .await
            .map_err(|_| HttpError::UnexpectedEof)?;
        if &crlf != b"\r\n" {
            return Err(HttpError::InvalidChunkSize);
        }
    }

    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::BufReader;

    fn cursor(s: &str) -> BufReader<&[u8]> {
        BufReader::new(s.as_bytes())
    }

    // -- Method::parse --

    #[test]
    fn method_parse_standard() {
        assert_eq!(Method::parse("GET"), Method::Get);
        assert_eq!(Method::parse("HEAD"), Method::Head);
        assert_eq!(Method::parse("POST"), Method::Post);
        assert_eq!(Method::parse("PUT"), Method::Put);
        assert_eq!(Method::parse("DELETE"), Method::Delete);
        assert_eq!(Method::parse("CONNECT"), Method::Connect);
        assert_eq!(Method::parse("OPTIONS"), Method::Options);
        assert_eq!(Method::parse("TRACE"), Method::Trace);
        assert_eq!(Method::parse("PATCH"), Method::Patch);
    }

    #[test]
    fn method_parse_other() {
        assert_eq!(
            Method::parse("FOOBAR"),
            Method::Other("FOOBAR".to_string())
        );
    }

    // -- parse_request_line --

    #[test]
    fn parse_request_line_valid() {
        let (m, t, v) = parse_request_line("GET / HTTP/1.1").unwrap();
        assert_eq!(m, Method::Get);
        assert_eq!(t, "/");
        assert_eq!(v, Version::Http_1_1);
    }

    #[test]
    fn parse_request_line_http10() {
        let (m, t, v) = parse_request_line("POST /data HTTP/1.0").unwrap();
        assert_eq!(m, Method::Post);
        assert_eq!(t, "/data");
        assert_eq!(v, Version::Http_1_0);
    }

    #[test]
    fn parse_request_line_invalid_version() {
        assert!(parse_request_line("GET / HTTP/2.0").is_err());
    }

    #[test]
    fn parse_request_line_too_few_parts() {
        assert!(parse_request_line("GET /").is_err());
    }

    // -- parse_header_line --

    #[test]
    fn parse_header_line_valid() {
        let (n, v) = parse_header_line("Content-Type: text/html").unwrap();
        assert_eq!(n, "Content-Type");
        assert_eq!(v, "text/html");
    }

    #[test]
    fn parse_header_line_trims_value() {
        let (_, v) = parse_header_line("Host:   example.com   ").unwrap();
        assert_eq!(v, "example.com");
    }

    #[test]
    fn parse_header_line_no_colon() {
        assert!(parse_header_line("BadHeader").is_err());
    }

    #[test]
    fn parse_header_line_empty_name() {
        assert!(parse_header_line(": value").is_err());
    }

    #[test]
    fn parse_header_line_space_in_name() {
        assert!(parse_header_line("Bad Name: value").is_err());
    }

    // -- Request::parse (async) --

    #[tokio::test]
    async fn parse_simple_get() {
        let raw = "GET / HTTP/1.1\r\nHost: localhost\r\n\r\n";
        let mut r = cursor(raw);
        let req = Request::parse(&mut r).await.unwrap();
        assert_eq!(req.method, Method::Get);
        assert_eq!(req.target, "/");
        assert_eq!(req.version, Version::Http_1_1);
        assert_eq!(req.headers.get("Host"), Some("localhost"));
        assert!(req.body.is_empty());
    }

    #[tokio::test]
    async fn parse_get_with_path() {
        let raw = "GET /hello/world HTTP/1.1\r\nHost: x\r\n\r\n";
        let mut r = cursor(raw);
        let req = Request::parse(&mut r).await.unwrap();
        assert_eq!(req.target, "/hello/world");
    }

    #[tokio::test]
    async fn parse_post_with_content_length() {
        let raw = "POST /echo HTTP/1.1\r\nContent-Length: 5\r\n\r\nhello";
        let mut r = cursor(raw);
        let req = Request::parse(&mut r).await.unwrap();
        assert_eq!(req.method, Method::Post);
        assert_eq!(req.body, b"hello");
    }

    #[tokio::test]
    async fn parse_no_body_without_length() {
        let raw = "GET / HTTP/1.1\r\nHost: x\r\n\r\n";
        let mut r = cursor(raw);
        let req = Request::parse(&mut r).await.unwrap();
        assert!(req.body.is_empty());
    }

    #[tokio::test]
    async fn parse_chunked_body() {
        let raw = "POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n";
        let mut r = cursor(raw);
        let req = Request::parse(&mut r).await.unwrap();
        assert_eq!(req.body, b"hello");
    }

    #[tokio::test]
    async fn parse_body_too_large() {
        // Content-Length exceeds MAX_BODY_BYTES (10MB) but header fits in budget
        let raw = "POST / HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n";
        let mut r = cursor(raw);
        let err = Request::parse(&mut r).await;
        assert!(matches!(err, Err(HttpError::InvalidContentLength)));
    }

    #[tokio::test]
    async fn parse_invalid_content_length() {
        let raw = "POST / HTTP/1.1\r\nContent-Length: abc\r\n\r\n";
        let mut r = cursor(raw);
        assert!(Request::parse(&mut r).await.is_err());
    }

    #[tokio::test]
    async fn parse_unexpected_eof_mid_request() {
        let raw = "GET / HTTP/1.1\r\n";
        let mut r = cursor(raw);
        assert!(Request::parse(&mut r).await.is_err());
    }

    #[tokio::test]
    async fn parse_multiple_headers() {
        let raw = "GET / HTTP/1.1\r\nA: 1\r\nB: 2\r\nC: 3\r\n\r\n";
        let mut r = cursor(raw);
        let req = Request::parse(&mut r).await.unwrap();
        assert_eq!(req.headers.get("a"), Some("1"));
        assert_eq!(req.headers.get("b"), Some("2"));
        assert_eq!(req.headers.get("c"), Some("3"));
    }
}
