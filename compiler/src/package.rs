//! Packages: a directory with a file `nexus.mod`.
//!
//! ```text
//! module github.com/someone/shop
//! main cmd/shop.nx
//! require github.com/someone/textkit ../textkit
//! ```
//!
//! `module` is the path that other packages import this one by. `main`
//! is the file that `nexus build` starts from when no file is named;
//! without the line it is `main.nx`. `require` names a package that
//! this one imports and the directory where it is, relative to this
//! file. A `//` starts a comment.
//!
//! In a file of a package, `import a.b` is the file `a/b.nx` of the
//! same package, and `import "github.com/someone/textkit/words"` is a
//! path: the longest `module` path at its start says which package, and
//! the rest is a file of it, `words.nx` or `words/lib.nx`. The path of
//! a package alone is its file `lib.nx`.
//!
//! What follows the path after `require` is a directory, if it starts
//! with `.` or `/`, or a version, `v1.2.0`. A package with a version is
//! in the cache of this machine, where `nexus get` puts it; see
//! `fetch.rs`.

use std::path::{Path, PathBuf};

/// The name of the file that makes a directory a package.
pub const FILE: &str = "nexus.mod";

#[derive(Clone, Debug, Default)]
pub struct Package {
    /// The directory of `nexus.mod`, or of the main file of a program
    /// without one.
    pub dir: PathBuf,
    /// The path after `module`; empty for a program without `nexus.mod`.
    pub path: String,
    /// The file after `main`, relative to `dir`.
    pub main: String,
    /// The packages after `require`.
    pub requires: Vec<Require>,
}

/// One `require` line.
#[derive(Clone, Debug)]
pub struct Require {
    /// The path of the package.
    pub path: String,
    /// The version, or `None` for a directory that was written out.
    pub version: Option<String>,
    /// Where the package is: the directory, or its place in the cache.
    pub dir: PathBuf,
}

impl Package {
    /// A program that is not in a package: imports are files beside it.
    pub fn bare(dir: &Path) -> Package {
        Package { dir: dir.to_path_buf(), main: "main.nx".to_string(), ..Package::default() }
    }

    /// Reads `nexus.mod` in `dir`.
    pub fn read(dir: &Path) -> Result<Package, String> {
        let file = dir.join(FILE);
        let text = std::fs::read_to_string(&file).map_err(|error| format!("error: cannot read `{}`: {error}\n", file.display()))?;
        let mut package = Package::bare(dir);
        for (number, line) in text.lines().enumerate() {
            let line = line.split("//").next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let fail = |why: &str| format!("error: {why}\n --> {}:{}\n  |\n  | {line}\n", file.display(), number + 1);
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["module", path] if !package.path.is_empty() => return Err(fail(&format!("a package has one `module` line, and this is the second: `{path}`"))),
                ["module", path] => {
                    if !valid(path) {
                        return Err(fail("the path of a module is made of letters, digits, `.`, `-`, `_`, and `/` between its parts"));
                    }
                    package.path = path.to_string();
                }
                ["main", main] => package.main = main.to_string(),
                ["require", path, place] => {
                    if !valid(path) {
                        return Err(fail("the path of a module is made of letters, digits, `.`, `-`, `_`, and `/` between its parts"));
                    }
                    if package.requires.iter().any(|known| known.path == *path) {
                        return Err(fail(&format!("`{path}` is required twice")));
                    }
                    let require = match place.starts_with('.') || place.starts_with('/') {
                        true => Require { path: path.to_string(), version: None, dir: dir.join(place) },
                        false => {
                            if version_of(place).is_none() {
                                let why = format!("`{place}` is not a version and not a directory: write `v1.2.0`, or where the package is, as in `../name`");
                                return Err(fail(&why));
                            }
                            Require { path: path.to_string(), version: Some(place.to_string()), dir: cache_dir(path, place) }
                        }
                    };
                    package.requires.push(require);
                }
                _ => return Err(fail("expected `module <path>`, `main <file>`, or `require <path> <directory>`")),
            }
        }
        if package.path.is_empty() {
            return Err(format!("error: `{}` has no `module` line; write `module <path>` in it\n", file.display()));
        }
        Ok(package)
    }

    /// The package that `dir` is in: the nearest `nexus.mod` in it or
    /// above it.
    pub fn find(dir: &Path) -> Option<Result<Package, String>> {
        let start = std::fs::canonicalize(dir).unwrap_or(dir.to_path_buf());
        let root = start.ancestors().find(|dir| dir.join(FILE).is_file())?;
        Some(Package::read(root))
    }

    /// The name of the program that a build of this package writes.
    pub fn program_name(&self) -> String {
        self.path.rsplit('/').next().unwrap_or("").to_string()
    }
}

/// The three numbers of a version, `v1.2.0`.
pub fn version_of(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.strip_prefix('v')?.split('.');
    let mut number = || {
        let part = parts.next()?;
        match !part.is_empty() && part.len() <= 9 && part.bytes().all(|b| b.is_ascii_digit()) {
            true => part.parse::<u64>().ok(),
            false => None,
        }
    };
    let version = (number()?, number()?, number()?);
    match parts.next() {
        None => Some(version),
        Some(_) => None,
    }
}

/// Where the packages that were fetched are kept: `$NEXUS_HOME/pkg`,
/// and `~/.nexus/pkg` without that variable.
pub fn cache_root() -> PathBuf {
    let home = match std::env::var_os("NEXUS_HOME") {
        Some(home) => PathBuf::from(home),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".nexus"),
    };
    home.join("pkg")
}

/// The path of the package that comes with the compiler. Every
/// program may import from it without a `require`.
pub const STD: &str = "std";

/// The directory of the standard library: `NEXUS_STD` if that is set,
/// else `std` or `lib/nexus/std` beside the compiler or above it, which
/// finds it in the repository and where an installation puts it.
pub fn std_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("NEXUS_STD") {
        return Some(PathBuf::from(dir));
    }
    let exe = std::env::current_exe().ok()?;
    let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
    exe.ancestors().skip(1).flat_map(|dir| [dir.join("std"), dir.join("lib/nexus/std")]).find(|dir| dir.join(FILE).is_file())
}

/// The directory of one version of a package in the cache.
pub fn cache_dir(path: &str, version: &str) -> PathBuf {
    cache_root().join(format!("{path}@{version}"))
}

/// True for a path such as `github.com/go-sql-driver/mysql`.
pub fn valid(path: &str) -> bool {
    path.split('/').all(|part| {
        !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) && part.chars().any(|c| c != '.')
    })
}

/// A path as a name of the kind that `import a.b` gives a module, so
/// that the rest of the compiler sees one kind of name.
pub fn dotted(path: &str) -> String {
    path.chars().map(|c| if c == '/' { '.' } else if c.is_ascii_alphanumeric() || c == '.' { c } else { '_' }).collect()
}

/// If `import` starts with the path of a package, what follows it.
pub fn rest_of<'a>(import: &'a str, package: &str) -> Option<&'a str> {
    let rest = import.strip_prefix(package)?;
    match rest.is_empty() {
        true => Some(""),
        false => rest.strip_prefix('/'),
    }
}
