//! `nexus serve`: a site with the documentation of packages, and a
//! proxy that `nexus get` can fetch them from.
//!
//! It is one program with one cache, the cache of `nexus get`
//! (`package::cache_dir`). A version that is asked for and is not there
//! is fetched from its repository, once, and kept. So the site shows
//! every package that anyone asked it for, and the proxy still has a
//! version after its repository is gone.
//!
//! ```text
//! /                                   the packages in the cache
//! /<path>                             documentation of the highest version
//! /<path>@<version>                   documentation of one version
//! /<path>/@v/list                     its versions, one on a line
//! /<path>/@v/<version>.files          its files: SHA-256, two spaces, path
//! /<path>/@v/<version>/file/<file>    one file
//! ```
//!
//! The last three are what `nexus get` reads when `NEXUS_PROXY` names
//! this server. The SHA-256 of the list of files is the sum that
//! `nexus.sum` keeps, so a client that has the sum can tell a proxy
//! that sends something else.
//!
//! It answers `GET` over HTTP/1.1 and nothing more: no TLS, which a
//! server in front of it provides. It fetches only from the hosts it
//! is told to, a package of a size it is told to accept, and so many
//! new versions in a minute, for everyone and for one client. A
//! request has one time limit for its head and one for its answer, so
//! a client that sends or reads a byte at a time does not keep a place.

use crate::package::{self, Package};
use crate::{doc, fetch};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The hosts that packages are fetched from when none are named.
pub const HOSTS: &str = "github.com,gitlab.com,codeberg.org,bitbucket.org";

/// How many requests are answered at one time.
const BUSY: usize = 64;

/// How long a client has to send the head of its request, and to take
/// the answer: the whole of each, not each read or write of it.
const HEAD_TIME: Duration = Duration::from_secs(10);
const ANSWER_TIME: Duration = Duration::from_secs(120);

/// What the server refuses to do too much of.
#[derive(Clone, Copy)]
pub struct Limits {
    /// The most that one version may weigh, in bytes and in files.
    pub bytes: u64,
    pub files: usize,
    /// How many versions are fetched in a minute, for all clients and
    /// for one.
    pub fetches: usize,
    pub fetches_of_one: usize,
    /// Whether a server on this machine adds TLS in front, so that the
    /// client is the last address in `X-Forwarded-For`. A peer that is
    /// not on this machine is not believed.
    pub forwarded: bool,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { bytes: 20 * 1024 * 1024, files: 2000, fetches: 30, fetches_of_one: 6, forwarded: false }
    }
}

pub struct Server {
    /// The hosts that a package may be fetched from; `None` for any.
    pub hosts: Option<Vec<String>>,
    pub limits: Limits,
    /// The fetches of the last minute: when, and for which client.
    recent: Mutex<Vec<(std::time::Instant, String)>>,
    /// The versions of a repository as it was last asked, and when:
    /// for a minute the answer is given again without asking.
    lists: Mutex<BTreeMap<String, (std::time::Instant, Vec<String>)>>,
    /// Held while a version is fetched, so that two requests for one
    /// version do not write it at the same time.
    fetching: Mutex<()>,
    busy: AtomicUsize,
}

/// What a request is answered with.
struct Answer {
    status: &'static str,
    kind: &'static str,
    body: Vec<u8>,
    location: Option<String>,
}

impl Answer {
    fn text(status: &'static str, body: String) -> Answer {
        Answer { status, kind: "text/plain; charset=utf-8", body: body.into_bytes(), location: None }
    }

    fn page(status: &'static str, title: &str, body: String) -> Answer {
        Answer { status, kind: "text/html; charset=utf-8", body: page(title, &body).into_bytes(), location: None }
    }

    fn problem(status: &'static str, message: &str) -> Answer {
        let body = format!("<h1>{}</h1>\n<p>{}</p>\n<p><a href=\"/\">All packages</a></p>\n", doc::escape(status), doc::escape(message));
        Answer::page(status, status, body)
    }
}

impl Server {
    pub fn new(hosts: &str) -> Server {
        let hosts = match hosts {
            "any" => None,
            hosts => Some(hosts.split(',').map(|host| host.trim().to_string()).filter(|host| !host.is_empty()).collect()),
        };
        Server { hosts, limits: Limits::default(), recent: Mutex::new(Vec::new()), lists: Mutex::new(BTreeMap::new()), fetching: Mutex::new(()), busy: AtomicUsize::new(0) }
    }

    /// Answers requests on `address` until the process is stopped.
    pub fn run(self, address: &str) -> Result<(), String> {
        let listener = TcpListener::bind(address).map_err(|error| format!("error: cannot listen on `{address}`: {error}\n"))?;
        let local = listener.local_addr().map(|address| address.to_string()).unwrap_or(address.to_string());
        println!("serving packages on http://{local} (cache: {})", package::cache_root().display());
        let server = Arc::new(self);
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let server = Arc::clone(&server);
            if server.busy.fetch_add(1, Ordering::SeqCst) >= BUSY {
                server.busy.fetch_sub(1, Ordering::SeqCst);
                let _ = send(&stream, &Answer::text("503 Service Unavailable", "busy\n".to_string()));
                continue;
            }
            let place = Place(server);
            std::thread::spawn(move || place.0.connection(stream));
        }
        Ok(())
    }

    fn connection(&self, mut stream: TcpStream) {
        let until = Instant::now() + HEAD_TIME;
        // The head of the request: up to the empty line, and not long.
        let mut head = Vec::new();
        let mut buffer = [0u8; 1024];
        while !head.windows(4).any(|window| window == b"\r\n\r\n") && head.len() < 8192 {
            let Some(left) = left_until(until) else { break };
            let _ = stream.set_read_timeout(Some(left));
            match stream.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(count) => head.extend_from_slice(&buffer[..count]),
            }
        }
        let head = String::from_utf8_lossy(&head);
        let peer = stream.peer_addr().ok().map(|address| address.ip());
        let client = client_of(peer, &head, self.limits.forwarded);
        let mut words = head.lines().next().unwrap_or("").split(' ');
        let answer = match (words.next(), words.next()) {
            (Some("GET"), Some(target)) => self.answer(target, &client),
            (Some(_), Some(_)) => Answer::text("405 Method Not Allowed", "this server answers GET\n".to_string()),
            _ => Answer::text("400 Bad Request", "not a request\n".to_string()),
        };
        let _ = send(&stream, &answer);
    }

    fn answer(&self, target: &str, client: &str) -> Answer {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let Some(path) = decode(path) else {
            return Answer::problem("400 Bad Request", "the address has a `%` that is not followed by two hex digits");
        };
        let path = path.trim_start_matches('/').trim_end_matches('/');
        if path.is_empty() {
            // The box on the front page asks for a package by its path.
            let asked = query.split('&').find_map(|pair| pair.strip_prefix("q=")).and_then(decode).unwrap_or_default();
            let asked = asked.trim().trim_start_matches("https://").trim_matches('/').to_string();
            return match asked.is_empty() {
                true => self.front(),
                false => Answer { status: "303 See Other", kind: "text/plain; charset=utf-8", body: Vec::new(), location: Some(format!("/{}", encode(&asked))) },
            };
        }
        if let Some((package, rest)) = path.split_once("/@v/") {
            return self.proxy(package, rest, client);
        }
        let (package, version) = match path.rsplit_once('@') {
            Some((package, version)) => (package, Some(version)),
            None => (path, None),
        };
        self.documentation(package, version, client)
    }

    /// The directory of a version in the cache, fetched if it is not
    /// there yet.
    fn version(&self, path: &str, version: &str, client: &str) -> Result<PathBuf, Answer> {
        self.allowed(path)?;
        if package::version_of(version).is_none() {
            return Err(Answer::problem("400 Bad Request", "a version is written `v1.2.0`"));
        }
        let dir = package::cache_dir(path, version);
        if !dir.join(package::FILE).is_file() {
            let _held = self.fetching.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if !dir.join(package::FILE).is_file() {
                self.may_fetch(client)?;
                fetch::fetch_direct(path, version, &dir).map_err(|error| Answer::problem("404 Not Found", &error))?;
                let (files, bytes) = fetch::weight_of(&dir);
                if files > self.limits.files || bytes > self.limits.bytes {
                    let _ = std::fs::remove_dir_all(&dir);
                    let message = format!(
                        "`{path}` {version} has {files} files and {bytes} bytes; this server keeps a version of at most {} files and {} bytes",
                        self.limits.files, self.limits.bytes
                    );
                    return Err(Answer::problem("413 Content Too Large", &message));
                }
            }
        }
        Ok(dir)
    }

    /// Counts a fetch for a client, or refuses it if the last minute
    /// had too many.
    fn may_fetch(&self, client: &str) -> Result<(), Answer> {
        let mut recent = self.recent.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = std::time::Instant::now();
        recent.retain(|(when, _)| now.duration_since(*when).as_secs() < 60);
        let of_one = recent.iter().filter(|(_, who)| who == client).count();
        if recent.len() >= self.limits.fetches || of_one >= self.limits.fetches_of_one {
            return Err(Answer::problem("429 Too Many Requests", "this server has fetched as many new versions as it does in a minute; ask again in a minute"));
        }
        recent.push((now, client.to_string()));
        Ok(())
    }

    /// Refuses a path that is not one, and a host that is not served.
    fn allowed(&self, path: &str) -> Result<(), Answer> {
        if !package::valid(path) || path.starts_with('-') || !path.contains('/') {
            return Err(Answer::problem("400 Bad Request", "the path of a package is written as `github.com/someone/textkit`"));
        }
        let host = path.split('/').next().unwrap_or("");
        match &self.hosts {
            Some(hosts) if !hosts.iter().any(|known| known == host) => {
                Err(Answer::problem("403 Forbidden", &format!("this server does not fetch from `{host}`; it fetches from: {}", hosts.join(", "))))
            }
            _ => Ok(()),
        }
    }

    fn proxy(&self, path: &str, rest: &str, client: &str) -> Answer {
        if let Err(answer) = self.allowed(path) {
            return answer;
        }
        if rest == "list" {
            // The versions of the repository, and those that are only
            // in the cache because the repository lost them.
            let known = self.lists.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(path).filter(|(when, _)| when.elapsed().as_secs() < 60).map(|(_, versions)| versions.clone());
            let mut versions = match known {
                Some(versions) => versions,
                None => {
                    // Asking the repository counts as a fetch.
                    if let Err(answer) = self.may_fetch(client) {
                        return answer;
                    }
                    let versions = fetch::versions_direct(path).unwrap_or_default();
                    let mut lists = self.lists.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                    lists.retain(|_, (when, _)| when.elapsed().as_secs() < 60);
                    lists.insert(path.to_string(), (std::time::Instant::now(), versions.clone()));
                    versions
                }
            };
            versions.extend(cached().remove(path).unwrap_or_default());
            versions.sort_by_key(|version| package::version_of(version));
            versions.dedup();
            return Answer::text("200 OK", versions.iter().map(|version| format!("{version}\n")).collect());
        }
        if let Some(version) = rest.strip_suffix(".files") {
            let dir = match self.version(path, version, client) {
                Ok(dir) => dir,
                Err(answer) => return answer,
            };
            return match fetch::list_of(&dir) {
                Ok(list) => Answer::text("200 OK", list),
                Err(error) => Answer::problem("500 Internal Server Error", &error),
            };
        }
        if let Some((version, file)) = rest.split_once("/file/") {
            let dir = match self.version(path, version, client) {
                Ok(dir) => dir,
                Err(answer) => return answer,
            };
            // Only a file that the list names is read, so the name
            // cannot lead out of the directory.
            let known = fetch::files(&dir).unwrap_or_default();
            return match known.iter().find(|known| known.as_str() == file).map(|file| std::fs::read(dir.join(file))) {
                Some(Ok(body)) => Answer { status: "200 OK", kind: "application/octet-stream", body, location: None },
                _ => Answer::problem("404 Not Found", "this version has no such file"),
            };
        }
        Answer::problem("404 Not Found", "after `/@v/` comes `list`, `<version>.files`, or `<version>/file/<file>`")
    }

    fn documentation(&self, path: &str, version: Option<&str>, client: &str) -> Answer {
        if let Err(answer) = self.allowed(path) {
            return answer;
        }
        let known = cached().remove(path).unwrap_or_default();
        let version = match version {
            Some(version) => version.to_string(),
            // The highest version that is here; the repository is asked
            // only for a package that is new to this server.
            None => match known.last() {
                Some(version) => version.clone(),
                None => {
                    if let Err(answer) = self.may_fetch(client) {
                        return answer;
                    }
                    match fetch::latest_direct(path) {
                        Ok(version) => version,
                        Err(error) => return Answer::problem("404 Not Found", &error),
                    }
                }
            },
        };
        let dir = match self.version(path, &version, client) {
            Ok(dir) => dir,
            Err(answer) => return answer,
        };
        let documented = Package::read(&dir).and_then(|package| doc::html_of_package(&package));
        let body = match documented {
            Ok(body) => body,
            Err(error) => return Answer::problem("500 Internal Server Error", &error),
        };
        let (name, tag) = (doc::escape(path), doc::escape(&version));
        let mut versions = cached().remove(path).unwrap_or_default();
        versions.reverse();
        let others: Vec<String> = versions
            .iter()
            .map(|other| match *other == version {
                true => format!("<strong>{}</strong>", doc::escape(other)),
                false => format!("<a href=\"/{name}@{}\">{}</a>", doc::escape(other), doc::escape(other)),
            })
            .collect();
        let head = format!(
            "<h1>{name}</h1>\n<p class=\"meta\">Version {tag} · sum <code>{}</code></p>\n<pre class=\"get\"><code>nexus get {name}@{tag}</code></pre>\n<p class=\"meta\">Versions here: {}</p>\n",
            doc::escape(&fetch::sum_of(&dir).unwrap_or_default()),
            others.join(" · ")
        );
        Answer::page("200 OK", path, head + &body)
    }

    fn front(&self) -> Answer {
        let packages = cached();
        let mut body = String::from(
            "<h1>NEXUS packages</h1>\n<p>The path of a package is the address of its repository. Ask for one, and this server fetches it and shows what it declares.</p>\n<form action=\"/\" method=\"get\"><input name=\"q\" placeholder=\"github.com/someone/textkit\" aria-label=\"The path of a package\" autofocus> <button>Show</button></form>\n",
        );
        match packages.is_empty() {
            true => body.push_str("<p class=\"meta\">No package has been asked for yet.</p>\n"),
            false => {
                body.push_str("<h2>Packages here</h2>\n<ul class=\"packages\">\n");
                for (path, versions) in &packages {
                    let name = doc::escape(path);
                    body.push_str(&format!("<li><a href=\"/{name}\">{name}</a> <span class=\"meta\">{}</span></li>\n", doc::escape(versions.last().map_or("", |version| version.as_str()))));
                }
                body.push_str("</ul>\n");
            }
        }
        if let Some(hosts) = &self.hosts {
            body.push_str(&format!("<p class=\"meta\">Fetches from: {}.</p>\n", doc::escape(&hosts.join(", "))));
        }
        Answer::page("200 OK", "NEXUS packages", body)
    }
}

/// A place among the `BUSY` requests, given back when it is dropped:
/// after the answer, and also if answering panicked.
struct Place(Arc<Server>);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.busy.fetch_sub(1, Ordering::SeqCst);
    }
}

fn left_until(until: Instant) -> Option<Duration> {
    until.checked_duration_since(Instant::now()).filter(|left| !left.is_zero())
}

/// Who a request is counted for: the peer, or, if the peer is a server
/// on this machine that adds TLS, the address that it saw and added
/// last, in the last `X-Forwarded-For`. What a client wrote itself
/// comes before that. One IPv6 user has a whole /64, so it counts as one.
fn client_of(peer: Option<IpAddr>, head: &str, behind_proxy: bool) -> String {
    let Some(peer) = peer.map(|peer| peer.to_canonical()) else { return String::new() };
    let forwarded = match behind_proxy && peer.is_loopback() {
        true => head
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(':'))
            .filter(|(name, _)| name.eq_ignore_ascii_case("x-forwarded-for"))
            .last()
            .and_then(|(_, value)| value.rsplit(',').next()?.trim().parse::<IpAddr>().ok()),
        false => None,
    };
    match forwarded.map_or(peer, |address| address.to_canonical()) {
        IpAddr::V4(address) => address.to_string(),
        IpAddr::V6(address) => {
            let part = address.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", part[0], part[1], part[2], part[3])
        }
    }
}

/// The packages in the cache, each with its versions, the lowest first.
fn cached() -> BTreeMap<String, Vec<String>> {
    fn walk(dir: &Path, prefix: &str, out: &mut BTreeMap<String, Vec<String>>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !entry.file_type().is_ok_and(|kind| kind.is_dir()) || name.starts_with('.') {
                continue;
            }
            match name.rsplit_once('@') {
                Some((last, version)) if package::version_of(version).is_some() => {
                    if entry.path().join(package::FILE).is_file() {
                        out.entry(format!("{prefix}{last}")).or_default().push(version.to_string());
                    }
                }
                _ => walk(&entry.path(), &format!("{prefix}{name}/"), out),
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(&package::cache_root(), "", &mut out);
    for versions in out.values_mut() {
        versions.sort_by_key(|version| package::version_of(version));
    }
    out
}

/// The text that `%41` and the like stand for, or `None` if the text
/// is not written that way or has a byte that no address needs.
fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                let pair = text.get(index + 1..index + 3)?;
                out.push(u8::from_str_radix(pair, 16).ok()?);
                index += 3;
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    let text = String::from_utf8(out).ok()?;
    match text.chars().any(|c| c.is_control()) {
        true => None,
        false => Some(text),
    }
}

/// A path as it can stand in an address.
fn encode(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"/.-_@".contains(&byte) { (byte as char).to_string() } else { format!("%{byte:02X}") }).collect()
}

fn send(mut stream: &TcpStream, answer: &Answer) -> std::io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'\r\n",
        answer.status,
        answer.kind,
        answer.body.len()
    );
    if let Some(location) = &answer.location {
        head.push_str(&format!("Location: {location}\r\n"));
    }
    head.push_str("\r\n");
    let until = Instant::now() + ANSWER_TIME;
    for mut part in [head.as_bytes(), &answer.body] {
        while !part.is_empty() {
            let Some(left) = left_until(until) else { return Err(std::io::ErrorKind::TimedOut.into()) };
            stream.set_write_timeout(Some(left))?;
            match stream.write(part)? {
                0 => return Err(std::io::ErrorKind::WriteZero.into()),
                count => part = &part[count..],
            }
        }
    }
    stream.flush()
}

const STYLE: &str = "
:root { color-scheme: light dark; --ink: #1c2024; --soft: #5b6470; --line: #d9dee4; --paper: #ffffff; --code: #f4f6f8; --link: #0b5cad; --warn: #8a4b00; --ok: #1a6b3c; }
@media (prefers-color-scheme: dark) { :root { --ink: #e6e9ed; --soft: #9aa4b0; --line: #2c333b; --paper: #14171a; --code: #1d2227; --link: #7ab8f5; --warn: #f0b060; --ok: #6fcf97; } }
* { box-sizing: border-box; }
body { margin: 0; background: var(--paper); color: var(--ink); font: 16px/1.6 -apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif; }
header { border-bottom: 1px solid var(--line); padding: 14px 24px; }
header a { color: var(--ink); font-weight: 700; letter-spacing: .04em; text-decoration: none; }
main { max-width: 860px; margin: 0 auto; padding: 24px; }
h1 { font-size: 1.7rem; margin: 8px 0 4px; overflow-wrap: anywhere; }
h2 { font-size: 1.25rem; margin: 40px 0 8px; padding-top: 16px; border-top: 1px solid var(--line); }
h3 { font-size: .8rem; letter-spacing: .08em; text-transform: uppercase; color: var(--soft); margin: 28px 0 0; }
h4 { font-size: 1.05rem; margin: 20px 0 6px; }
a { color: var(--link); }
h4 a { color: inherit; text-decoration: none; }
h4 a:hover { text-decoration: underline; }
code, pre { font: .9em/1.5 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
code { background: var(--code); padding: 1px 5px; border-radius: 4px; }
pre { background: var(--code); padding: 12px 14px; border-radius: 8px; overflow-x: auto; margin: 8px 0; }
pre code { background: none; padding: 0; }
.meta { color: var(--soft); font-size: .9rem; overflow-wrap: anywhere; }
.unchecked { color: var(--warn); }
.checked { color: var(--ok); }
form { display: flex; gap: 8px; margin: 20px 0; }
input { flex: 1; min-width: 0; padding: 9px 12px; font: inherit; color: inherit; background: var(--paper); border: 1px solid var(--line); border-radius: 8px; }
button { padding: 9px 18px; font: inherit; color: var(--paper); background: var(--link); border: 0; border-radius: 8px; cursor: pointer; }
.packages { list-style: none; padding: 0; }
.packages li { padding: 8px 0; border-bottom: 1px solid var(--line); overflow-wrap: anywhere; }
";

fn page(title: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n<header><a href=\"/\">NEXUS packages</a></header>\n<main>\n{body}</main>\n</body>\n</html>\n",
        doc::escape(title)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(decode("/a%2Fb%40v1.0.0").as_deref(), Some("/a/b@v1.0.0"));
        assert_eq!(decode("a+b").as_deref(), Some("a b"));
        for bad in ["%", "%4", "%zz", "a%00b", "a%0Ab", "%ff"] {
            assert_eq!(decode(bad), None, "{bad}");
        }
        assert_eq!(encode("github.com/a b/<x>"), "github.com/a%20b/%3Cx%3E");
    }

    #[test]
    fn paths_and_hosts() {
        let server = Server::new("example.test, github.com");
        assert!(server.allowed("github.com/someone/kit").is_ok());
        for bad in ["evil.test/someone/kit", "kit", "../kit", "github.com/../kit", "-x/y", "github.com//kit", "github.com/a b"] {
            assert!(server.allowed(bad).is_err(), "{bad}");
        }
        assert!(Server::new("any").allowed("evil.test/someone/kit").is_ok());
    }

    #[test]
    fn fetches_in_a_minute() {
        let mut server = Server::new("any");
        server.limits.fetches = 5;
        server.limits.fetches_of_one = 2;
        assert!(server.may_fetch("10.0.0.1").is_ok());
        assert!(server.may_fetch("10.0.0.1").is_ok());
        assert!(server.may_fetch("10.0.0.1").is_err(), "one client has its own limit");
        assert!(server.may_fetch("10.0.0.2").is_ok());
        assert!(server.may_fetch("10.0.0.3").is_ok());
        assert!(server.may_fetch("10.0.0.4").is_ok());
        assert!(server.may_fetch("10.0.0.5").is_err(), "and all of them have one together");
        // What is older than a minute no longer counts.
        let long_ago = std::time::Instant::now().checked_sub(Duration::from_secs(61)).unwrap();
        server.recent.lock().unwrap().iter_mut().for_each(|(when, _)| *when = long_ago);
        assert!(server.may_fetch("10.0.0.1").is_ok());
    }

    #[test]
    fn who_is_counted() {
        let ip = |text: &str| Some(text.parse().unwrap());
        let head = |lines: &str| format!("GET / HTTP/1.1\r\n{lines}\r\n");
        let two = head("X-Forwarded-For: 6.6.6.6\r\nx-forwarded-for: 7.7.7.7, 10.0.0.1\r\n");
        assert_eq!(client_of(ip("127.0.0.1"), &two, true), "10.0.0.1", "what the proxy added, the last of all");
        assert_eq!(client_of(ip("::1"), &two, true), "10.0.0.1");
        assert_eq!(client_of(ip("::ffff:127.0.0.1"), &two, true), "10.0.0.1");
        assert_eq!(client_of(ip("127.0.0.1"), &two, false), "127.0.0.1", "not asked to");
        assert_eq!(client_of(ip("203.0.113.5"), &two, true), "203.0.113.5", "not a server on this machine");
        for bad in ["X-Forwarded-For: \r\n", "X-Forwarded-For: junk\r\n", "X-Forwarded-For: 1.2.3.4:80\r\n", ""] {
            assert_eq!(client_of(ip("127.0.0.1"), &head(bad), true), "127.0.0.1", "{bad}");
        }
        assert_eq!(client_of(ip("2001:db8:1:2::9"), "", false), "2001:db8:1:2::/64");
        assert_eq!(client_of(ip("2001:db8:1:2:ffff::1"), "", false), "2001:db8:1:2::/64");
        assert_eq!(client_of(ip("127.0.0.1"), &head("X-Forwarded-For: 2001:db8:1:2::9\r\n"), true), "2001:db8:1:2::/64");
    }

    #[test]
    fn nothing_from_a_package_is_markup() {
        let answer = Answer::problem("404 Not Found", "<script>alert(1)</script>");
        let body = String::from_utf8(answer.body).unwrap();
        assert!(!body.contains("<script>") && body.contains("&lt;script&gt;"), "{body}");
    }
}
