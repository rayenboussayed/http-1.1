//! Build an HTTP response and print its wire format.
//!
//! ```bash
//! cargo run --example build_response
//! ```

use http_1_1::response::{Response, StatusCode};

fn main() {
    let response = Response::text(StatusCode::OK, "hello world");
    let bytes = response.serialize(true);
    let wire = String::from_utf8_lossy(&bytes);
    println!("{wire}");
}
