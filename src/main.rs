use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};

fn main() {
    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => handle_connection(stream),
            Err(e) => eprintln!("Connection error: {e}"),
        }
    }
}

fn handle_connection(mut stream: TcpStream) {
    let buf_reader = BufReader::new(&stream);
    let request_line = match buf_reader.lines().next() {
        Some(Ok(line)) => line,
        _ => return,
    };
    let mut parts = request_line.split_whitespace();
    let _method = parts.next().unwrap_or("");
    let path    = parts.next().unwrap_or("/");
    let (status, body) = match path {
        "/"                          => ("HTTP/1.1 200 OK", String::new()),
        p if p.starts_with("/echo/") => ("HTTP/1.1 200 OK", p.trim_start_matches("/echo/").to_string()),
        _                            => ("HTTP/1.1 404 Not Found", String::new()),
    };

    let response = format!(
        "{status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );

    if let Err(e) = stream.write_all(response.as_bytes()) {
        eprintln!("Write error: {e}");
    }
}