//! Parse a raw HTTP request string and print its parts.
//!
//! ```bash
//! cargo run --example parse_request
//! ```

use http_1_1::request::Request;
use tokio::io::BufReader;

#[tokio::main]
async fn main() {
    let raw = "\
GET /index.html HTTP/1.1\r\n\
Host: example.com\r\n\
User-Agent: demo\r\n\
Accept: text/html\r\n\
\r\n";

    let mut reader = BufReader::new(raw.as_bytes());
    match Request::parse(&mut reader).await {
        Ok(req) => {
            println!("method:   {:?}", req.method);
            println!("target:   {}", req.target);
            println!("version:  {:?}", req.version);
            println!("headers:");
            for (name, value) in req.headers.iter() {
                println!("  {name}: {value}");
            }
            println!("body len: {}", req.body.len());
        }
        Err(e) => eprintln!("parse error: {e}"),
    }
}
