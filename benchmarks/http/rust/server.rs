// The server of the HTTP benchmark in Rust, with the standard library
// only: a thread for every connection. (The NEXUS server it is compared
// with holds one for a connection only while it has a request.)
// It listens on this machine only, on the port in the environment
// variable `PORT`, and answers `GET /hello?name=...` the same way, with
// the same headers.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{SystemTime, UNIX_EPOCH};

const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// The time now, as the header `Date` writes it.
fn date() -> String {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rest) = (seconds / 86400, seconds % 86400);
    // The date of a day number, by the usual rule for the calendar.
    let z = days + 719468;
    let era = z / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    format!(
        "{}, {:02} {} {} {:02}:{:02}:{:02} GMT",
        DAYS[(days % 7) as usize],
        day,
        MONTHS[(month - 1) as usize],
        year,
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The value of `name` in the query of a path, if it is there.
fn query_value<'a>(target: &'a str, name: &str) -> Option<&'a str> {
    let (_, query) = target.split_once('?')?;
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == name).then_some(value)
    })
}

fn respond(stream: &mut TcpStream, status: &str, body: &str, keep: bool) -> bool {
    let answer = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nDate: {}\r\nServer: rust\r\nConnection: {}\r\n\r\n{body}",
        body.len(),
        date(),
        if keep { "keep-alive" } else { "close" }
    );
    stream.write_all(answer.as_bytes()).is_ok()
}

fn serve(mut stream: TcpStream) {
    let Ok(read_half) = stream.try_clone() else { return };
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let mut words = line.split_whitespace();
        let (Some(method), Some(target)) = (words.next(), words.next()) else { return };
        let (method, target) = (method.to_string(), target.to_string());
        let mut keep = true;
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            let header = line.trim_end();
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                if name.eq_ignore_ascii_case("Connection") && value.trim().eq_ignore_ascii_case("close") {
                    keep = false;
                }
            }
        }
        let path = target.split('?').next().unwrap_or("");
        let sent = if path != "/hello" {
            respond(&mut stream, "404 Not Found", "", keep)
        } else if method != "GET" {
            respond(&mut stream, "405 Method Not Allowed", "", keep)
        } else {
            let body = format!("Hello, {}!\n", query_value(&target, "name").unwrap_or("world"));
            respond(&mut stream, "200 OK", &body, keep)
        };
        if !sent || !keep {
            return;
        }
    }
}

fn main() {
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".to_string());
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).expect("cannot listen");
    for stream in listener.incoming().flatten() {
        std::thread::spawn(move || serve(stream));
    }
}
