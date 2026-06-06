use clap::Parser;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

#[derive(Parser)]
struct Args {
    #[arg(short, long, default_value = ".")]
    directory: String,
}

fn main() {
    let args = Args::parse(); // parse ONCE in main, not per connection
    let directory = Arc::new(args.directory);
    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();

    for stream in listener.incoming() {
        let directory = Arc::clone(&directory);
        match stream {
            Ok(stream) => {
                std::thread::spawn(move || handle_connection(stream, &directory));
            }
            Err(e) => eprintln!("Connection error: {e}"),
        }
    }
}

fn handle_connection(mut stream: TcpStream, directory: &str) {
    let buf_reader = BufReader::new(&stream);

    let http_request: Vec<String> = buf_reader
        .lines()
        .map(|l| l.unwrap())
        .take_while(|l| !l.is_empty())
        .collect();

    let request_line = match http_request.first() {
        Some(l) => l.as_str(),
        None => return,
    };

    let mut parts = request_line.split_whitespace();
    let _method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");

    let (status, content_type, body) = match path {
        "/" => handle_index(),
        p if p.starts_with("/echo/") => handle_echo(p),
        "/user-agent" => handle_user_agent(&http_request),
        p if p.starts_with("/files/") => handle_file(p, directory),
        _ => handle_404(),
    };

    let response = format!(
        "{status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );

    if let Err(e) = stream.write_all(response.as_bytes()) {
        eprintln!("Write error: {e}");
    }
}

fn handle_index() -> (&'static str, &'static str, String) {
    ("HTTP/1.1 200 OK", "text/plain", String::new())
}

fn handle_404() -> (&'static str, &'static str, String) {
    ("HTTP/1.1 404 Not Found", "text/plain", String::new())
}

fn handle_echo(path: &str) -> (&'static str, &'static str, String) {
    (
        "HTTP/1.1 200 OK",
        "text/plain",
        path.trim_start_matches("/echo/").to_string(),
    )
}

fn handle_user_agent(headers: &[String]) -> (&'static str, &'static str, String) {
    let ua = headers
        .iter()
        .find(|h| h.to_lowercase().starts_with("user-agent:"))
        .map(|h| h[h.find(':').unwrap() + 1..].trim().to_string())
        .unwrap_or_default();
    ("HTTP/1.1 200 OK", "text/plain", ua)
}

fn handle_file(path: &str, directory: &str) -> (&'static str, &'static str, String) {
    let file_name = path.trim_start_matches("/files/");
    let file_path = format!("{}/{}", directory, file_name);

    match fs::read_to_string(&file_path) {
        Ok(content) => ("HTTP/1.1 200 OK", "application/octet-stream", content),
        Err(_) => ("HTTP/1.1 404 Not Found", "text/plain", String::new()),
    }
}
