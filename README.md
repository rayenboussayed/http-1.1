# http-1-1

> **Educational purpose only.** This project is a learning exercise to understand
> how HTTP/1.1 works at a low level. It is **not** intended for production use,
> is not hardened against malicious input, and lacks many features and security
> protections of real server software. Do not expose it to untrusted networks.

A minimal hand-rolled HTTP/1.1 server written in Rust using Tokio.

## Features

- HTTP/1.0 and HTTP/1.1 support
- Keep-alive connections (HTTP/1.1 default, opt-in for HTTP/1.0)
- `Content-Length` and `Transfer-Encoding: chunked` body parsing
- Case-insensitive header lookups
- Configurable route handler

## Quick Start

```bash
cargo run
```

Server listens on `http://127.0.0.1:7878`.

## Routes

| Method | Path     | Description                        |
|--------|----------|------------------------------------|
| GET    | `/`      | Hello message                      |
| GET    | `/echo`  | Echoes back the request body       |
| POST   | `/echo`  | Echoes back the posted body        |
| *      | *        | 404 Not Found                      |

## Usage

```bash
cargo run          # starts server on http://127.0.0.1:7878
```

## Examples

```bash
# Basic GET
curl http://127.0.0.1:7878/

# Echo request body
curl -d "hello" http://127.0.0.1:7878/echo
```

### Running the library examples

```bash
cargo run --example custom_server   # server with custom routes on :7879
cargo run --example parse_request   # parse a raw HTTP request string
cargo run --example build_response  # build and serialize an HTTP response
```

See the `examples/` directory for each.

## Architecture

```
src/
  main.rs          Entry point, TCP listener, routing
  lib.rs           Library re-exports
  connection.rs    TCP connection handling, keep-alive
  request.rs       HTTP request parsing (request line, headers, body)
  response.rs      HTTP response building and serialization
  headers.rs       Case-insensitive header storage
  error.rs         Error types
examples/
  custom_server.rs    Server with custom routes using the library
  parse_request.rs    Parse a raw HTTP request string
  build_response.rs   Build and serialize an HTTP response
tests/
  integration.rs      End-to-end TCP tests
```

## Testing

```bash
cargo test
```

## License

MIT
