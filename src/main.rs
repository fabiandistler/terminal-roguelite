use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

fn main() -> io::Result<()> {
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port = std::env::var("PORT").unwrap_or_else(|_| "8000".into());
    let listener = TcpListener::bind(format!("{host}:{port}"))?;
    eprintln!("Hollow Crown — http://{}", listener.local_addr()?);
    for incoming in listener.incoming() {
        let stream = incoming?;
        std::thread::spawn(move || match serve(stream) {
            Err(error)
                if !matches!(
                    error.kind(),
                    io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
                ) =>
            {
                eprintln!("HTTP request failed: {error}")
            }
            _ => {}
        });
    }
    Ok(())
}

fn serve(mut stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;

    let mut request = Vec::new();
    let mut reader = BufReader::new(&stream).take(8192);
    reader.read_until(b'\n', &mut request)?;
    let mut header = Vec::new();
    loop {
        header.clear();
        if reader.read_until(b'\n', &mut header)? == 0 || header == b"\r\n" || header == b"\n" {
            break;
        }
    }
    let line = String::from_utf8_lossy(&request);
    let mut request_parts = line.split_ascii_whitespace();
    let method = request_parts.next();
    let path = request_parts.next();
    let (content_type, body): (&str, &[u8]) = match path {
        Some("/") => (
            "text/html; charset=utf-8",
            include_bytes!("../web/index.html"),
        ),
        Some("/game.js") => (
            "text/javascript; charset=utf-8",
            include_bytes!("../web/game.js"),
        ),
        Some("/legacy.mjs") => (
            "text/javascript; charset=utf-8",
            include_bytes!("../web/legacy.mjs"),
        ),
        Some("/style.css") => (
            "text/css; charset=utf-8",
            include_bytes!("../web/style.css"),
        ),
        Some("/game.wasm") => (
            "application/wasm",
            include_bytes!(concat!(env!("OUT_DIR"), "/hollow_crown.wasm")),
        ),
        Some("/arena.webp") => ("image/webp", include_bytes!("../web/art/arena.webp")),
        Some("/sprites.webp") => ("image/webp", include_bytes!("../web/art/sprites.webp")),
        Some("/health") => ("text/plain; charset=utf-8", b"ok\n"),
        _ => ("text/plain; charset=utf-8", b"Not found\n"),
    };
    let status = match method {
        Some("GET" | "HEAD") if body == b"Not found\n" => "404 Not Found",
        Some("GET" | "HEAD") => "200 OK",
        _ => "405 Method Not Allowed",
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    if method == Some("GET") {
        stream.write_all(body)?;
    }
    Ok(())
}
