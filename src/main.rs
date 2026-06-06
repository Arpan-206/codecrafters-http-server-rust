use clap::Parser;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

#[derive(Parser)]
struct Args {
    #[arg(short, long, default_value = ".")]
    directory: String,
}

fn main() {
    let args = Args::parse();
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
    let mut reader = BufReader::new(&stream);

    let http_request = read_headers(&mut reader);

    let request_line = match http_request.first() {
        Some(l) => l.as_str(),
        None => return,
    };

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path   = parts.next().unwrap_or("/");

    let (status, content_type, body) = match (method, path) {
        ("GET", "/")                             => handle_get_index(),
        ("GET", p) if p.starts_with("/echo/")   => handle_get_echo(p),
        ("GET", "/user-agent")                  => handle_get_user_agent(&http_request),
        ("GET", p) if p.starts_with("/files/")  => handle_get_file(p, directory),
        ("POST", p) if p.starts_with("/files/") => {
            let body = read_body(&mut reader, &http_request);
            handle_post_file(p, directory, &body)
        }
        _ => handle_get_404(),
    };

    let headers = format!(
        "{status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let mut response = headers.into_bytes();
    response.extend_from_slice(&body);

    if let Err(e) = stream.write_all(&response) {
        eprintln!("Write error: {e}");
    }
}

fn read_headers(reader: &mut BufReader<&TcpStream>) -> Vec<String> {
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let trimmed = line
                    .trim_end_matches("\r\n")
                    .trim_end_matches('\n')
                    .to_string();
                if trimmed.is_empty() { break; }
                headers.push(trimmed);
            }
        }
    }
    headers
}

fn read_body(reader: &mut BufReader<&TcpStream>, headers: &[String]) -> Vec<u8> {
    let content_length = headers
        .iter()
        .find(|h| h.to_lowercase().starts_with("content-length:"))
        .and_then(|h| h[h.find(':').unwrap() + 1..].trim().parse::<usize>().ok())
        .unwrap_or(0);

    let mut body = vec![0u8; content_length];
    reader.read_exact(&mut body).unwrap_or(());
    body
}

fn handle_get_index() -> (&'static str, &'static str, Vec<u8>) {
    ("HTTP/1.1 200 OK", "text/plain", vec![])
}

fn handle_get_404() -> (&'static str, &'static str, Vec<u8>) {
    ("HTTP/1.1 404 Not Found", "text/plain", vec![])
}

fn handle_get_echo(path: &str) -> (&'static str, &'static str, Vec<u8>) {
    (
        "HTTP/1.1 200 OK",
        "text/plain",
        path.trim_start_matches("/echo/").as_bytes().to_vec(),
    )
}

fn handle_get_user_agent(headers: &[String]) -> (&'static str, &'static str, Vec<u8>) {
    let ua = headers
        .iter()
        .find(|h| h.to_lowercase().starts_with("user-agent:"))
        .map(|h| h[h.find(':').unwrap() + 1..].trim().to_string())
        .unwrap_or_default();
    ("HTTP/1.1 200 OK", "text/plain", ua.into_bytes())
}

fn handle_get_file(path: &str, directory: &str) -> (&'static str, &'static str, Vec<u8>) {
    let file_name = path.trim_start_matches("/files/");
    let file_path = std::path::Path::new(directory).join(file_name);

    match fs::read(&file_path) {
        Ok(bytes) => ("HTTP/1.1 200 OK", "application/octet-stream", bytes),
        Err(_)    => ("HTTP/1.1 404 Not Found", "text/plain", vec![]),
    }
}

fn handle_post_file(path: &str, directory: &str, data: &[u8]) -> (&'static str, &'static str, Vec<u8>) {
    let file_name = path.trim_start_matches("/files/");
    let file_path = std::path::Path::new(directory).join(file_name);

    match fs::write(&file_path, data) {
        Ok(_)  => ("HTTP/1.1 201 Created", "text/plain", vec![]),
        Err(_) => ("HTTP/1.1 500 Internal Server Error", "text/plain", vec![]),
    }
}