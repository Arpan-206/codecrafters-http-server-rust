use std::io::Write;
#[allow(unused_imports)]
use std::net::TcpListener;

fn main() {
    // You can use print statements as follows for debugging, they'll be visible when running tests.

    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();

    for stream in listener.incoming() {
        match stream {
            Ok(mut _stream) => {
                let response = b"HTTP/1.1 200 OK\r\n\r\n";
                _stream.write(response).unwrap();
            }
            Err(e) => {
                println!("error: {}", e);
            }
        }
    }
}
