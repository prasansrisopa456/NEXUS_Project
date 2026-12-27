//! `nexus get`: fetching the packages that a package requires.
//!
//! As in Go, there is no registry. The path of a package is the address
//! of its repository, `github.com/someone/textkit` is fetched from
//! `https://github.com/someone/textkit` with `git`, and a version is a
//! tag of the form `v1.2.0`. A package may also be a directory of a
//! repository: if nothing answers at the whole path, the path is tried
//! without its last part, and so on.
//!
//! A version that was fetched is kept in the cache (`package::cache_dir`)
//! without its history, and is not fetched again. `nexus.sum`, beside
//! `nexus.mod`, has one line for each version that the program uses:
//!
//! ```text
//! github.com/someone/textkit v1.2.0 sha256:8f43...
//! ```
//!
//! The sum is over the names and the bytes of the files of the package.
//! `nexus get` refuses a package whose sum is not the one in the file,
//! whether it comes from the network or from the cache, so a tag that
//! was moved and a cache that was changed are both noticed. A build does
//! not look at the sums.

use crate::lexer::{self, Tok};
use crate::package::{self, Package};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// The name of the file with the sums.
pub const SUMS: &str = "nexus.sum";

/// What `nexus get` says about one package.
pub struct Fetched {
    pub path: String,
    pub version: String,
    /// False if it was in the cache already.
    pub new: bool,
    pub unsafe_code: Unsafe,
}

/// What in a package the compiler cannot check: the code in `unsafe`
/// blocks, and the C code that it brings.
#[derive(Default)]
pub struct Unsafe {
    /// Files with `unsafe` blocks, and how many.
    pub blocks: Vec<(String, usize)>,
    /// The headers, libraries, and C files that `extern` names.
    pub foreign: Vec<String>,
}

impl Unsafe {
    pub fn describe(&self) -> String {
        if self.blocks.is_empty() && self.foreign.is_empty() {
            return "no `unsafe` code".to_string();
        }
        let count: usize = self.blocks.iter().map(|(_, count)| count).sum();
        let mut out = match count {
            0 => "no `unsafe` blocks".to_string(),
            1 => format!("1 `unsafe` block ({})", self.blocks[0].0),
            _ => format!("{count} `unsafe` blocks in {}", self.blocks.iter().map(|(file, _)| file.as_str()).collect::<Vec<_>>().join(", ")),
        };
        if !self.foreign.is_empty() {
            out.push_str(&format!("; C code: {}", self.foreign.join(", ")));
        }
        out
    }
}

/// `nexus get` in the package `root`: with `target`, `path` or
/// `path@v1.2.0`, adds that package to `nexus.mod`; then fetches every
/// version that the package and the packages it requires name, and
/// checks or writes their sums.
pub fn get(root: &Package, target: Option<&str>) -> Result<Vec<Fetched>, String> {
    // If the package that was asked for cannot be added, `nexus.mod`
    // stays as it was.
    let file = root.dir.join(package::FILE);
    let before = std::fs::read(&file);
    let result = get_all(root, target);
    if let (Err(_), Some(_), Ok(before)) = (&result, target, before) {
        let _ = std::fs::write(&file, before);
    }
    result
}

fn get_all(root: &Package, target: Option<&str>) -> Result<Vec<Fetched>, String> {
    let fail = |message: String| format!("error: {message}\n");
    if root.path.is_empty() {
        return Err(fail(format!("`nexus get` works in a package: there is no `{}` in this directory or above it", package::FILE)));
    }
    let mut sums = read_sums(&root.dir)?;
    let mut fetched = Vec::new();
    let mut root = root.clone();

    if let Some(target) = target {
        let (path, version) = match target.split_once('@') {
            Some((path, version)) => (path, Some(version.to_string())),
            None => (target, None),
        };
        if !package::valid(path) || path.starts_with('-') {
            return Err(fail(format!("`{path}` is not the path of a package, as `github.com/someone/textkit` is")));
        }
        if let Some(version) = &version {
            if package::version_of(version).is_none() {
                return Err(fail(format!("`{version}` is not a version; a version is written `v1.2.0`")));
            }
        }
        if path == root.path {
            return Err(fail(format!("`{path}` is this package")));
        }
        let version = match version {
            Some(version) => version,
            None => latest(path).map_err(fail)?,
        };
        write_require(&root.dir, path, &version).map_err(fail)?;
        root = Package::read(&root.dir)?;
    }

    // Every version that is named, by this package or by one it requires.
    let mut todo: Vec<Package> = vec![root.clone()];
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    while let Some(package) = todo.pop() {
        for require in &package.requires {
            let Some(version) = &require.version else {
                // A directory that was written out: only what it requires.
                if require.dir.join(package::FILE).is_file() {
                    todo.push(Package::read(&require.dir)?);
                }
                continue;
            };
            match seen.get(&require.path) {
                Some(known) if known == version => continue,
                Some(known) => {
                    let message = format!(
                        "`{}` is required as {known} and as {version}; one program has one version of a package, so make the packages that require it agree",
                        require.path
                    );
                    return Err(fail(message));
                }
                None => {}
            }
            seen.insert(require.path.clone(), version.clone());
            let new = !require.dir.join(package::FILE).is_file();
            if new {
                fetch(&require.path, version, &require.dir).map_err(fail)?;
            }
            let sum = sum_of(&require.dir).map_err(fail)?;
            let key = (require.path.clone(), version.clone());
            match sums.get(&key) {
                Some(known) if *known != sum => {
                    if new {
                        let _ = std::fs::remove_dir_all(&require.dir);
                    }
                    let from = if new { "what was fetched" } else { "what is in the cache" };
                    let message = format!(
                        "`{}` {version} is not what `{SUMS}` says: {from} has the sum\n    {sum}\nand the file has\n    {known}\nThe tag may have been moved, or the files changed. Nothing was added.",
                        require.path
                    );
                    return Err(fail(message));
                }
                Some(_) => {}
                None => {
                    sums.insert(key, sum);
                }
            }
            let found = Package::read(&require.dir)?;
            if found.path != require.path {
                return Err(fail(format!("the package at `{}` {version} is `{}`", require.path, found.path)));
            }
            fetched.push(Fetched { path: require.path.clone(), version: version.clone(), new, unsafe_code: unsafe_in(&require.dir) });
            todo.push(found);
        }
    }
    write_sums(&root.dir, &sums).map_err(fail)?;
    fetched.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(fetched)
}

/// Where versions come from: the proxies of `NEXUS_PROXY`, in order,
/// and `direct` for the repository itself. Without the variable it is
/// the repository.
///
/// A proxy is a `nexus serve` (see `serve.rs`). The next source is
/// asked only if one cannot be reached or does not have the package.
fn sources() -> Vec<String> {
    let setting = std::env::var("NEXUS_PROXY").unwrap_or_default();
    let listed: Vec<String> = setting.split(',').map(|part| part.trim().trim_end_matches('/').to_string()).filter(|part| !part.is_empty()).collect();
    match listed.is_empty() {
        true => vec!["direct".to_string()],
        false => listed,
    }
}

/// Reads a URL with `curl`, which is how the compiler speaks https
/// without a dependency.
fn http(url: &str) -> Result<Vec<u8>, String> {
    let output = Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--location", "--max-time", "120", "--proto", "=http,https", "--", url])
        .output()
        .map_err(|error| format!("cannot run `curl`: {error}"))?;
    match output.status.success() {
        true => Ok(output.stdout),
        false => Err(String::from_utf8_lossy(&output.stderr).trim().lines().next().unwrap_or("").to_string()),
    }
}

/// The highest version of a package.
pub fn latest(path: &str) -> Result<String, String> {
    let mut last = String::new();
    for source in sources() {
        let found = match source.as_str() {
            "direct" => latest_direct(path),
            proxy => http(&format!("{proxy}/{path}/@v/list")).and_then(|listing| {
                let listing = String::from_utf8_lossy(&listing).into_owned();
                let versions = listing.lines().map(|line| line.trim()).filter(|line| package::version_of(line).is_some());
                match versions.max_by_key(|version| package::version_of(version)) {
                    Some(version) => Ok(version.to_string()),
                    None => Err(format!("`{proxy}` knows no version of `{path}`")),
                }
            }),
        };
        match found {
            Ok(version) => return Ok(version),
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// Puts one version of a package into the cache at `dir`.
pub fn fetch(path: &str, version: &str, dir: &Path) -> Result<(), String> {
    let mut last = String::new();
    for source in sources() {
        let done = match source.as_str() {
            "direct" => fetch_direct(path, version, dir),
            proxy => fetch_from_proxy(proxy, path, version, dir),
        };
        match done {
            Ok(()) => return Ok(()),
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// A path of a file inside a package, as a proxy may name it: parts
/// with `/` between them, none of them `.` or `..`.
fn inside(file: &str) -> bool {
    !file.is_empty() && file.len() < 1024 && !file.contains(['\\', '\0']) && file.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Fetches a version from a proxy: the list of its files with the
/// SHA-256 of each, and then each file, which must have that SHA-256.
fn fetch_from_proxy(proxy: &str, path: &str, version: &str, dir: &Path) -> Result<(), String> {
    let base = format!("{proxy}/{path}/@v/{version}");
    let listing = http(&format!("{base}.files")).map_err(|error| format!("cannot fetch `{path}` {version} from `{proxy}`: {error}"))?;
    let listing = String::from_utf8(listing).map_err(|_| format!("`{proxy}` sent a list of files that is not text"))?;
    let mut wanted = Vec::new();
    for line in listing.lines() {
        match line.split_once("  ") {
            Some((sum, file)) if sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()) && inside(file) => wanted.push((sum.to_string(), file.to_string())),
            _ => return Err(format!("`{proxy}` sent a list of files with a line that is not a sum and a path: `{line}`")),
        }
    }
    if !wanted.iter().any(|(_, file)| file == package::FILE) {
        return Err(format!("`{proxy}` sent `{path}` {version} without a `{}`", package::FILE));
    }
    let _ = std::fs::remove_dir_all(dir);
    let written = (|| {
        for (sum, file) in &wanted {
            let bytes = http(&format!("{base}/file/{file}"))?;
            if hex(&sha256(&bytes)) != *sum {
                return Err(format!("`{file}` of `{path}` {version} from `{proxy}` is not the file that its list names"));
            }
            let target = dir.join(file);
            let parent = target.parent().unwrap_or(dir);
            std::fs::create_dir_all(parent).and_then(|_| std::fs::write(&target, bytes)).map_err(|error| format!("cannot write `{}`: {error}", target.display()))?;
        }
        Ok(())
    })();
    if written.is_err() {
        let _ = std::fs::remove_dir_all(dir);
    }
    written
}

/// Runs `git` and gives what it printed, or what it said went wrong.
fn git(args: &[&str]) -> Result<String, String> {
    use std::io::Read;
    use std::process::Stdio;
    // No question is asked at a terminal: a repository that needs a
    // password is a repository that is not there.
    let mut child = Command::new("git")
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot run `git`: {error}"))?;
    // What it prints is read while it runs, so that it never waits for
    // a reader, and it is stopped if it takes longer than the limit.
    let read = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            let _ = pipe.read_to_end(&mut text);
            String::from_utf8_lossy(&text).into_owned()
        })
    };
    let printed = read(Box::new(child.stdout.take().expect("the output is a pipe")));
    let said = read(Box::new(child.stderr.take().expect("the errors are a pipe")));
    let limit = git_seconds();
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if start.elapsed().as_secs() < limit => std::thread::sleep(std::time::Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let (printed, said) = (printed.join().unwrap_or_default(), said.join().unwrap_or_default());
    match status {
        Some(status) if status.success() => Ok(printed),
        Some(_) => Err(said.trim().to_string()),
        None => Err(format!("`git` did not finish in {limit} seconds and was stopped")),
    }
}

/// How long one run of `git` may take: `NEXUS_GIT_SECONDS`, or 120.
fn git_seconds() -> u64 {
    std::env::var("NEXUS_GIT_SECONDS").ok().and_then(|text| text.parse().ok()).filter(|seconds| *seconds > 0).unwrap_or(120)
}

/// The number of files of a directory and below, and their bytes.
pub fn weight_of(dir: &Path) -> (usize, u64) {
    let names = files(dir).unwrap_or_default();
    let bytes = names.iter().filter_map(|file| std::fs::metadata(dir.join(file)).ok()).map(|data| data.len()).sum();
    (names.len(), bytes)
}

/// The most parts of a path, the host with them, that are tried as a
/// repository. Each try is a run of `git`, and a path can be as long as
/// a request to `nexus serve` lets it be.
const DEEPEST: usize = 10;

/// The repositories that a package may be in, the longest first, each
/// with the directory of the package inside it.
fn candidates(path: &str) -> Vec<(String, String)> {
    let parts: Vec<&str> = path.split('/').collect();
    (2..=parts.len().min(DEEPEST)).rev().map(|count| (format!("https://{}", parts[..count].join("/")), parts[count..].join("/"))).collect()
}

/// The versions that the repository of a package has tags for.
pub fn versions_direct(path: &str) -> Result<Vec<String>, String> {
    let mut last = String::new();
    for (url, _) in candidates(path) {
        match git(&["ls-remote", "--tags", "--", &url]) {
            Ok(listing) => {
                let mut versions: Vec<String> =
                    listing.lines().filter_map(|line| line.split("refs/tags/").nth(1)).filter(|tag| package::version_of(tag).is_some()).map(|tag| tag.to_string()).collect();
                versions.sort_by_key(|version| package::version_of(version));
                versions.dedup();
                return match versions.is_empty() {
                    true => Err(format!("`{url}` has no version: a version is a tag such as `v0.1.0`")),
                    false => Ok(versions),
                };
            }
            // What the whole path answered says most.
            Err(error) if last.is_empty() => last = error.lines().next().unwrap_or("").to_string(),
            Err(_) => {}
        }
    }
    Err(format!("cannot find a repository for `{path}`: {last}"))
}

/// The highest version that the repository of a package has a tag for.
pub fn latest_direct(path: &str) -> Result<String, String> {
    versions_direct(path).map(|mut versions| versions.pop().unwrap_or_default())
}

/// Puts one version of a package into the cache at `dir`, from its
/// repository.
pub fn fetch_direct(path: &str, version: &str, dir: &Path) -> Result<(), String> {
    let parent = dir.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(|error| format!("cannot write `{}`: {error}", parent.display()))?;
    let work = parent.join(format!(".fetch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let mut last = String::new();
    for (url, inside) in candidates(path) {
        let cloned = git(&["clone", "--quiet", "--depth", "1", "--branch", version, "--", &url, &work.display().to_string()]);
        if let Err(error) = cloned {
            if last.is_empty() {
                last = error.lines().next().unwrap_or("").to_string();
            }
            let _ = std::fs::remove_dir_all(&work);
            continue;
        }
        let source = work.join(&inside);
        let result = match source.join(package::FILE).is_file() && is_within(&source, &work) {
            false => Err(format!("`{url}` {version} has no `{}`{}", package::FILE, if inside.is_empty() { String::new() } else { format!(" in `{inside}`") })),
            true => {
                let _ = std::fs::remove_dir_all(dir);
                copy(&source, dir).map_err(|error| format!("cannot write `{}`: {error}", dir.display()))
            }
        };
        let _ = std::fs::remove_dir_all(&work);
        if result.is_err() {
            let _ = std::fs::remove_dir_all(dir);
        }
        return result;
    }
    Err(format!("cannot fetch `{path}` {version}: {last}"))
}

/// Whether a directory is in another one after its links are followed.
/// A repository can hold a link to anywhere on this machine.
fn is_within(dir: &Path, outer: &Path) -> bool {
    matches!((std::fs::canonicalize(dir), std::fs::canonicalize(outer)), (Ok(dir), Ok(outer)) if dir.starts_with(&outer))
}

/// Copies the files of a directory, without what `git` keeps for
/// itself and without links.
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            if entry.file_name() != ".git" {
                copy(&entry.path(), &target)?;
            }
        } else if kind.is_file() {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// The files of a directory and below, as paths from it, sorted.
pub fn files(dir: &Path) -> std::io::Result<Vec<String>> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            let kind = entry.file_type()?;
            if kind.is_dir() {
                walk(&entry.path(), &format!("{name}/"), out)?;
            } else if kind.is_file() {
                out.push(name);
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, "", &mut out)?;
    out.sort();
    Ok(out)
}

/// The list of the files of a package: one line for each, the SHA-256
/// of its bytes, two spaces, and its path, in the order of the paths.
pub fn list_of(dir: &Path) -> Result<String, String> {
    let problem = |error: std::io::Error| format!("cannot read `{}`: {error}", dir.display());
    let mut list = String::new();
    for file in files(dir).map_err(problem)? {
        let bytes = std::fs::read(dir.join(&file)).map_err(problem)?;
        list.push_str(&format!("{}  {file}\n", hex(&sha256(&bytes))));
    }
    Ok(list)
}

/// The sum of a package: the SHA-256 of the list of its files.
pub fn sum_of(dir: &Path) -> Result<String, String> {
    Ok(format!("sha256:{}", hex(&sha256(list_of(dir)?.as_bytes()))))
}

/// What in the package at `dir` is outside what the compiler checks.
pub fn unsafe_in(dir: &Path) -> Unsafe {
    let mut found = Unsafe::default();
    for file in files(dir).unwrap_or_default() {
        if !file.ends_with(".nx") {
            continue;
        }
        // A directory with a `nexus.mod` of its own is another package.
        let parents = Path::new(&file).ancestors().skip(1).filter(|parent| !parent.as_os_str().is_empty());
        if parents.into_iter().any(|parent| dir.join(parent).join(package::FILE).is_file()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(dir.join(&file)) else { continue };
        let Ok(tokens) = lexer::lex(&text) else { continue };
        let mut blocks = 0;
        for (index, token) in tokens.iter().enumerate() {
            match &token.tok {
                Tok::Ident(word) if word == "unsafe" && tokens.get(index + 1).is_some_and(|next| next.tok == Tok::LBrace) => blocks += 1,
                Tok::Ident(word) if word == "extern" => {
                    for next in &tokens[index + 1..] {
                        let Tok::Str(name) = &next.tok else { break };
                        if !found.foreign.contains(name) {
                            found.foreign.push(name.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        if blocks > 0 {
            found.blocks.push((file, blocks));
        }
    }
    found
}

fn read_sums(dir: &Path) -> Result<BTreeMap<(String, String), String>, String> {
    let file = dir.join(SUMS);
    let mut sums = BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(&file) else { return Ok(sums) };
    for (number, line) in text.lines().enumerate() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            [] => {}
            [path, version, sum] => {
                sums.insert((path.to_string(), version.to_string()), sum.to_string());
            }
            _ => return Err(format!("error: expected `<path> <version> <sum>`\n --> {}:{}\n  |\n  | {line}\n", file.display(), number + 1)),
        }
    }
    Ok(sums)
}

fn write_sums(dir: &Path, sums: &BTreeMap<(String, String), String>) -> Result<(), String> {
    let file = dir.join(SUMS);
    if sums.is_empty() && !file.exists() {
        return Ok(());
    }
    let text: String = sums.iter().map(|((path, version), sum)| format!("{path} {version} {sum}\n")).collect();
    std::fs::write(&file, text).map_err(|error| format!("cannot write `{}`: {error}", file.display()))
}

/// Writes `require path version` into `nexus.mod`, in place of a line
/// that requires the same path, or at the end.
fn write_require(dir: &Path, path: &str, version: &str) -> Result<(), String> {
    let file = dir.join(package::FILE);
    let text = std::fs::read_to_string(&file).map_err(|error| format!("cannot read `{}`: {error}", file.display()))?;
    let line = format!("require {path} {version}");
    let mut replaced = false;
    let mut lines: Vec<String> = Vec::new();
    for old in text.lines() {
        let words: Vec<&str> = old.split("//").next().unwrap_or("").split_whitespace().collect();
        match words.as_slice() {
            ["require", known, _] if *known == path => {
                lines.push(line.clone());
                replaced = true;
            }
            _ => lines.push(old.to_string()),
        }
    }
    if !replaced {
        lines.push(line);
    }
    std::fs::write(&file, lines.join("\n") + "\n").map_err(|error| format!("cannot write `{}`: {error}", file.display()))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// SHA-256 (FIPS 180-4). Written out here because the compiler has no
/// dependencies.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
        0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
        0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
        0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
        0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
        0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut state: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());

    for block in message.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choice = (e & f) ^ (!e & g);
            let t1 = h.wrapping_add(s1).wrapping_add(choice).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(majority);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (value, add) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *value = value.wrapping_add(add);
        }
    }
    let mut out = [0u8; 32];
    for (i, value) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&value.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_of_known_texts() {
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let long = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(hex(&sha256(long)), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
        assert_eq!(hex(&sha256(&vec![b'a'; 1_000_000])), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    }

    #[test]
    fn paths_that_a_proxy_may_name() {
        for good in ["lib.nx", "words/lib.nx", "a/b/c.txt", ".hidden", "nexus.mod"] {
            assert!(inside(good), "{good}");
        }
        for bad in ["", "/etc/passwd", "../x", "a/../../x", "a//b", "a/./b", "a\\b", "a/", "..", "."] {
            assert!(!inside(bad), "{bad}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_out_of_a_repository() {
        let scratch = std::env::temp_dir().join(format!("nexus-within-{}", std::process::id()));
        std::fs::create_dir_all(scratch.join("work/words")).unwrap();
        std::os::unix::fs::symlink(std::env::temp_dir(), scratch.join("work/out")).unwrap();
        let work = scratch.join("work");
        let (inside, itself, out) = (is_within(&work.join("words"), &work), is_within(&work, &work), is_within(&work.join("out"), &work));
        std::fs::remove_dir_all(&scratch).unwrap();
        assert!(inside && itself && !out);
    }

    #[test]
    fn versions() {
        assert_eq!(package::version_of("v1.2.0"), Some((1, 2, 0)));
        assert_eq!(package::version_of("v10.0.3"), Some((10, 0, 3)));
        for bad in ["1.2.0", "v1.2", "v1.2.0.1", "v1.x.0", "v1.2.0-rc1", "v", "../x", "v-1.0.0"] {
            assert_eq!(package::version_of(bad), None, "{bad}");
        }
        assert!(package::version_of("v1.10.0") > package::version_of("v1.9.9"));
    }

    #[test]
    fn repositories_of_a_path() {
        let found = candidates("github.com/someone/kit/words");
        assert_eq!(found[0], ("https://github.com/someone/kit/words".to_string(), String::new()));
        assert_eq!(found[1], ("https://github.com/someone/kit".to_string(), "words".to_string()));
        assert_eq!(found[2], ("https://github.com/someone".to_string(), "kit/words".to_string()));
        assert_eq!(found.len(), 3);
        let long = vec!["a"; 1000].join("/");
        assert_eq!(candidates(&long).len(), DEEPEST - 1);
        assert_eq!(candidates(&long)[0].1.split('/').count(), 1000 - DEEPEST, "the rest is a directory inside");
    }
}
