use clap::Parser;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

#[derive(Parser)]
struct Args {
    #[arg(short, long, default_value = ".")]
    directory: String,
}

struct Request {
    method: String,
    path: String,
    headers: HashMap<String, String>,
}

struct Response {
    status: &'static str,
    content_type: &'static str,
    extra_headers: Vec<&'static str>,
    body: Vec<u8>,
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
    let req = match parse_request(&mut reader) {
        Some(r) => r,
        None => return,
    };

    println!("Request: {} {} {:#?}", req.method, req.path, req.headers);

    let resp = match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") => handle_get_index(),
        ("GET", p) if p.starts_with("/echo/") => handle_get_echo(p, &req.headers),
        ("GET", "/user-agent") => handle_get_user_agent(&req.headers),
        ("GET", p) if p.starts_with("/files/") => handle_get_file(p, directory),
        ("POST", p) if p.starts_with("/files/") => {
            let body = read_body(&mut reader, &req.headers);
            handle_post_file(p, directory, &body)
        }
        _ => handle_get_404(),
    };

    let mut header_str = format!(
        "{}\r\nContent-Type: {}\r\nContent-Length: {}",
        resp.status,
        resp.content_type,
        resp.body.len()
    );
    for h in &resp.extra_headers {
        header_str.push_str("\r\n");
        header_str.push_str(h);
    }
    header_str.push_str("\r\n\r\n");

    let mut response = header_str.into_bytes();
    response.extend_from_slice(&resp.body);

    if let Err(e) = stream.write_all(&response) {
        eprintln!("Write error: {e}");
    }
}

fn parse_request(reader: &mut BufReader<&TcpStream>) -> Option<Request> {
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.trim_end().split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();

    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let trimmed = line.trim_end();
                if trimmed.is_empty() {
                    break;
                }
                if let Some((key, value)) = trimmed.split_once(':') {
                    headers.insert(key.trim().to_lowercase(), value.trim().to_string());
                }
            }
        }
    }

    Some(Request {
        method,
        path,
        headers,
    })
}

fn read_body(reader: &mut BufReader<&TcpStream>, headers: &HashMap<String, String>) -> Vec<u8> {
    let content_length = headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);

    let mut body = vec![0u8; content_length];
    reader.read_exact(&mut body).unwrap_or(());
    body
}
fn handle_get_index() -> Response {
    Response {
        status: "HTTP/1.1 200 OK",
        content_type: "text/plain",
        extra_headers: vec![],
        body: vec![],
    }
}

fn handle_get_404() -> Response {
    Response {
        status: "HTTP/1.1 404 Not Found",
        content_type: "text/plain",
        extra_headers: vec![],
        body: vec![],
    }
}

fn handle_get_echo(path: &str, headers: &HashMap<String, String>) -> Response {
    let text = path.trim_start_matches("/echo/").as_bytes().to_vec();
    let accepts_gzip = headers
        .get("accept-encoding")
        .map(|v| v.contains("gzip"))
        .unwrap_or(false);

    if accepts_gzip {
        Response {
            status: "HTTP/1.1 200 OK",
            content_type: "text/plain",
            extra_headers: vec!["Content-Encoding: gzip"],
            body: gzip_compress(&text),
        }
    } else {
        Response {
            status: "HTTP/1.1 200 OK",
            content_type: "text/plain",
            extra_headers: vec![],
            body: text,
        }
    }
}

fn handle_get_user_agent(headers: &HashMap<String, String>) -> Response {
    let ua = headers.get("user-agent").cloned().unwrap_or_default();
    Response {
        status: "HTTP/1.1 200 OK",
        content_type: "text/plain",
        extra_headers: vec![],
        body: ua.into_bytes(),
    }
}

fn handle_get_file(path: &str, directory: &str) -> Response {
    let file_path = std::path::Path::new(directory).join(path.trim_start_matches("/files/"));
    match fs::read(&file_path) {
        Ok(bytes) => Response {
            status: "HTTP/1.1 200 OK",
            content_type: "application/octet-stream",
            extra_headers: vec![],
            body: bytes,
        },
        Err(_) => Response {
            status: "HTTP/1.1 404 Not Found",
            content_type: "text/plain",
            extra_headers: vec![],
            body: vec![],
        },
    }
}

fn handle_post_file(path: &str, directory: &str, data: &[u8]) -> Response {
    let file_path = std::path::Path::new(directory).join(path.trim_start_matches("/files/"));
    match fs::write(&file_path, data) {
        Ok(_) => Response {
            status: "HTTP/1.1 201 Created",
            content_type: "text/plain",
            extra_headers: vec![],
            body: vec![],
        },
        Err(_) => Response {
            status: "HTTP/1.1 500 Internal Server Error",
            content_type: "text/plain",
            extra_headers: vec![],
            body: vec![],
        },
    }
}
fn gzip_compress(data: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn gzip_decompress(data: &[u8]) -> Vec<u8> {
    let mut decoder = GzDecoder::new(data);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).unwrap();
    out
}
