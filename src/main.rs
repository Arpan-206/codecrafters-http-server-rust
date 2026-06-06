use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};

fn main() {
    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                std::thread::spawn(|| handle_connection(stream));
            }
            Err(e) => eprintln!("Connection error: {e}"),
        }
    }
}

fn handle_connection(mut stream: TcpStream) {
    let buf_reader = BufReader::new(&stream);

    // Read all headers until blank line
    let http_request: Vec<String> = buf_reader
        .lines()
        .map(|l| l.unwrap())
        .take_while(|l| !l.is_empty())
        .collect();

    let request_line = match http_request.first() {
        Some(l) => l.as_str(),
        None    => return,
    };

    let mut parts = request_line.split_whitespace();
    let _method = parts.next().unwrap_or("");
    let path    = parts.next().unwrap_or("/");

    let (status, body) = match path {
        "/"                          => handle_index(),
        p if p.starts_with("/echo/") => handle_echo(p),
        "/user-agent"                => handle_user_agent(&http_request),
        _                            => handle_404(),
    };

    let response = format!(
        "{status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );

    if let Err(e) = stream.write_all(response.as_bytes()) {
        eprintln!("Write error: {e}");
    }
}

fn handle_index() -> (&'static str, String) {
    ("HTTP/1.1 200 OK", String::new())
}

fn handle_404() -> (&'static str, String) {
    ("HTTP/1.1 404 Not Found", String::new())
}

fn handle_echo(path: &str) -> (&'static str, String) {
    ("HTTP/1.1 200 OK", path.trim_start_matches("/echo/").to_string())
}

fn handle_user_agent(headers: &[String]) -> (&'static str, String) {
    // Headers look like "User-Agent: curl/7.64.1"
    let ua = headers.iter()
        .find(|h| h.to_lowercase().starts_with("user-agent:"))
        .map(|h| h[h.find(':').unwrap() + 1..].trim().to_string())
        .unwrap_or_default();

    ("HTTP/1.1 200 OK", ua)
}