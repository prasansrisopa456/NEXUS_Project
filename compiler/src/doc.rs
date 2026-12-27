//! `nexus doc`: the documentation of a package, from its source.
//!
//! What a package offers is what its files declare with `pub`. For each
//! file that can be imported, this lists those declarations as they are
//! written, each with the comment above it. The comment at the top of a
//! file, before its first declaration or import, is what the file says
//! about itself.
//!
//! It reads tokens and text, not the checked program, so a package
//! that does not compile still has documentation, and no file is
//! skipped because nothing imports it. The output is Markdown.

use crate::fetch;
use crate::lexer::{self, Tok, Token};
use crate::package::{self, Package};
use std::path::Path;

/// One `pub` declaration.
struct Entry {
    /// "Constants", "Types", "Traits", or "Functions".
    kind: &'static str,
    name: String,
    /// The declaration as it is written: all of a type, a function
    /// without its body.
    code: String,
    comment: String,
}

/// The documentation of one file.
struct File {
    /// What is written after `import` to get it.
    import: String,
    overview: String,
    /// The paths that it passes on with `pub import`.
    passes_on: Vec<String>,
    entries: Vec<Entry>,
}

/// The `//` lines that end at the line before `line`, without the
/// slashes. An empty line ends them.
fn comment_above(lines: &[&str], line: usize) -> String {
    let mut first = line;
    while first > 0 && lines[first - 1].trim_start().starts_with("//") {
        first -= 1;
    }
    text_of(&lines[first..line])
}

fn text_of(lines: &[&str]) -> String {
    let lines: Vec<&str> = lines.iter().map(|line| line.trim_start().trim_start_matches('/')).map(|line| line.strip_prefix(' ').unwrap_or(line)).collect();
    lines.join("\n").trim().to_string()
}

/// Reads one file. `import` is how the file is imported.
fn read(text: &str, import: String) -> Result<File, String> {
    let tokens = lexer::lex(text).map_err(|diag| diag.msg)?;
    let lines: Vec<&str> = text.lines().collect();
    // The number of the line that an offset is in.
    let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1)).collect();
    let line_of = |offset: usize| starts.partition_point(|start| *start <= offset) - 1;

    // The comment that opens the file: the `//` lines from its first
    // line, if an empty line or the end of the file follows them.
    let opening = lines.iter().take_while(|line| line.trim_start().starts_with("//")).count();
    let stands_alone = lines.get(opening).is_none_or(|line| line.trim().is_empty());
    let overview = if stands_alone { text_of(&lines[..opening]) } else { String::new() };

    let mut file = File { import, overview, passes_on: Vec::new(), entries: Vec::new() };
    let word = |token: &Token| match &token.tok {
        Tok::Ident(word) => word.clone(),
        _ => String::new(),
    };
    let mut depth = 0usize;
    let mut index = 0;
    while index < tokens.len() {
        match tokens[index].tok {
            Tok::LBrace => depth += 1,
            Tok::RBrace => depth = depth.saturating_sub(1),
            Tok::Pub if depth == 0 => {
                let Some(next) = tokens.get(index + 1) else { break };
                let start = tokens[index].span.start;
                let name_at = |offset: usize| tokens.get(index + offset).map(word).unwrap_or_default();
                // Where the declaration ends: the brace that closes it,
                // the brace that opens a body, or the end of the line.
                let closing_brace = || {
                    let mut depth = 0usize;
                    for token in &tokens[index..] {
                        match token.tok {
                            Tok::LBrace => depth += 1,
                            Tok::RBrace if depth <= 1 => return token.span.end,
                            Tok::RBrace => depth -= 1,
                            _ => {}
                        }
                    }
                    text.len()
                };
                let opening_brace = || tokens[index..].iter().find(|token| token.tok == Tok::LBrace).map_or(text.len(), |token| token.span.start);
                let end_of_line = || text[start..].find('\n').map_or(text.len(), |at| start + at);
                let (kind, name, end) = match &next.tok {
                    Tok::Import => {
                        // From `import`, which may be on a later line than `pub`.
                        let end = text[next.span.end..].find('\n').map_or(text.len(), |at| next.span.end + at);
                        let written = text[next.span.end..end].split(" as ").next().unwrap_or("").trim().trim_matches('"');
                        file.passes_on.push(written.to_string());
                        index += 1;
                        continue;
                    }
                    Tok::Fn => ("Functions", name_at(2), opening_brace()),
                    Tok::Struct | Tok::Enum => ("Types", name_at(2), closing_brace()),
                    Tok::Ident(word) if word == "trait" => ("Traits", name_at(2), closing_brace()),
                    Tok::Ident(word) if word == "const" => ("Constants", name_at(2), end_of_line()),
                    Tok::Ident(word) if word == "extern" => {
                        // `pub extern "header.h" fn name(...)`.
                        let at = tokens[index..].iter().position(|token| token.tok == Tok::Fn).unwrap_or(0);
                        ("Functions", name_at(at + 1), end_of_line())
                    }
                    _ => {
                        index += 1;
                        continue;
                    }
                };
                let code = text[start..end].trim_end().to_string();
                file.entries.push(Entry { kind, name, code, comment: comment_above(&lines, line_of(start)) });
            }
            _ => {}
        }
        index += 1;
    }
    Ok(file)
}

/// The `.nx` files of a directory and below, as paths from it, sorted.
fn sources(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let path = format!("{prefix}{name}");
            let Ok(kind) = entry.file_type() else { continue };
            // A directory with a `nexus.mod` is another package.
            if kind.is_dir() && !name.starts_with('.') && !entry.path().join(package::FILE).is_file() {
                walk(&entry.path(), &format!("{path}/"), out);
            } else if kind.is_file() && name.ends_with(".nx") && !name.ends_with("_test.nx") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, "", &mut out);
    out.sort_by_key(|path| (path != "lib.nx", path.clone()));
    out
}

/// The files of a package that offer something, the entry file first.
fn load(package: &Package) -> Result<Vec<File>, String> {
    let mut files = Vec::new();
    for path in sources(&package.dir) {
        if path == package.main {
            continue;
        }
        let text = std::fs::read_to_string(package.dir.join(&path)).map_err(|error| format!("error: cannot read `{path}`: {error}\n"))?;
        let inner = path.trim_end_matches(".nx");
        let inner = inner.strip_suffix("/lib").unwrap_or(if inner == "lib" { "" } else { inner });
        let import = match inner {
            "" => package.path.clone(),
            inner => format!("{}/{inner}", package.path),
        };
        let file = read(&text, import).map_err(|message| format!("error: {message}\n --> {}\n", package.dir.join(&path).display()))?;
        if !file.entries.is_empty() || !file.passes_on.is_empty() {
            files.push(file);
        }
    }
    Ok(files)
}

/// The documentation of a package, as Markdown.
pub fn of_package(package: &Package) -> Result<String, String> {
    let files = load(package)?;
    let mut out = format!("# {}\n\n", package.path);
    if let Some(first) = files.first().filter(|file| file.import == package.path && !file.overview.is_empty()) {
        out.push_str(&format!("{}\n\n", first.overview));
    }
    if !package.requires.is_empty() {
        out.push_str("Requires:\n\n");
        for require in &package.requires {
            out.push_str(&format!("- `{}` {}\n", require.path, require.version.as_deref().unwrap_or("(a directory)")));
        }
        out.push('\n');
    }
    out.push_str(&format!("Outside what the compiler checks: {}.\n", fetch::unsafe_in(&package.dir).describe()));
    if files.is_empty() {
        out.push_str("\nNo file of this package declares anything with `pub`.\n");
    }
    for file in &files {
        out.push_str(&render(file, file.import != package.path));
    }
    Ok(out)
}

/// The documentation of one file that is not in a package.
pub fn of_file(path: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("error: cannot read `{}`: {error}\n", path.display()))?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let file = read(&text, name.clone()).map_err(|message| format!("error: {message}\n --> {}\n", path.display()))?;
    let mut out = format!("# {name}\n");
    if !file.overview.is_empty() {
        out.push_str(&format!("\n{}\n", file.overview));
    }
    if file.entries.is_empty() {
        out.push_str("\nThis file declares nothing with `pub`.\n");
    }
    out.push_str(&render(&file, false).replacen(&format!("\n## import \"{name}\"\n"), "", 1));
    Ok(out)
}

fn render(file: &File, with_overview: bool) -> String {
    let mut out = format!("\n## import \"{}\"\n", file.import);
    if with_overview && !file.overview.is_empty() {
        out.push_str(&format!("\n{}\n", file.overview));
    }
    if !file.passes_on.is_empty() {
        let list: Vec<String> = file.passes_on.iter().map(|path| format!("`{path}`")).collect();
        out.push_str(&format!("\nPasses on what these export: {}.\n", list.join(", ")));
    }
    for kind in ["Constants", "Types", "Traits", "Functions"] {
        let mut entries: Vec<&Entry> = file.entries.iter().filter(|entry| entry.kind == kind).collect();
        if entries.is_empty() {
            continue;
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        out.push_str(&format!("\n### {kind}\n"));
        for entry in entries {
            out.push_str(&format!("\n#### {}\n\n```nexus\n{}\n```\n", entry.name, entry.code));
            if !entry.comment.is_empty() {
                out.push_str(&format!("\n{}\n", entry.comment));
            }
        }
    }
    out
}

/// Text as it can stand in a page: nothing in it is markup.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// A comment as paragraphs, with what stands between backticks as code.
fn prose(text: &str) -> String {
    let mut out = String::new();
    for paragraph in text.split("\n\n").filter(|paragraph| !paragraph.trim().is_empty()) {
        out.push_str("<p>");
        for (index, part) in paragraph.split('`').enumerate() {
            match index % 2 {
                0 => out.push_str(&escape(part)),
                _ => out.push_str(&format!("<code>{}</code>", escape(part))),
            }
        }
        out.push_str("</p>\n");
    }
    out
}

/// A name as the target of a link inside a page.
fn anchor(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// The documentation of a package as the body of a page: what stands
/// between `<main>` and `</main>`. Everything that comes from the
/// package is escaped.
pub fn html_of_package(package: &Package) -> Result<String, String> {
    let files = load(package)?;
    let mut out = String::new();
    if let Some(first) = files.first().filter(|file| file.import == package.path && !file.overview.is_empty()) {
        out.push_str(&prose(&first.overview));
    }
    if !package.requires.is_empty() {
        out.push_str("<h2>Requires</h2>\n<ul>\n");
        for require in &package.requires {
            let path = escape(&require.path);
            match &require.version {
                Some(version) => out.push_str(&format!("<li><a href=\"/{path}@{}\">{path}</a> {}</li>\n", escape(version), escape(version))),
                None => out.push_str(&format!("<li>{path} (a directory)</li>\n")),
            }
        }
        out.push_str("</ul>\n");
    }
    let unchecked = fetch::unsafe_in(&package.dir);
    let class = if unchecked.blocks.is_empty() && unchecked.foreign.is_empty() { "checked" } else { "unchecked" };
    out.push_str(&format!("<p class=\"{class}\">Outside what the compiler checks: {}.</p>\n", prose(&unchecked.describe()).replace("<p>", "").replace("</p>\n", "")));
    if files.is_empty() {
        out.push_str("<p>No file of this package declares anything with <code>pub</code>.</p>\n");
    }
    for file in &files {
        let import = escape(&file.import);
        out.push_str(&format!("<section>\n<h2 id=\"{}\"><code>import \"{import}\"</code></h2>\n", anchor(&file.import)));
        if file.import != package.path && !file.overview.is_empty() {
            out.push_str(&prose(&file.overview));
        }
        if !file.passes_on.is_empty() {
            let list: Vec<String> = file.passes_on.iter().map(|path| format!("<code>{}</code>", escape(path))).collect();
            out.push_str(&format!("<p>Passes on what these export: {}.</p>\n", list.join(", ")));
        }
        for kind in ["Constants", "Types", "Traits", "Functions"] {
            let mut entries: Vec<&Entry> = file.entries.iter().filter(|entry| entry.kind == kind).collect();
            if entries.is_empty() {
                continue;
            }
            entries.sort_by(|a, b| a.name.cmp(&b.name));
            out.push_str(&format!("<h3>{kind}</h3>\n"));
            for entry in entries {
                let id = anchor(&format!("{}.{}", file.import, entry.name));
                out.push_str(&format!("<h4 id=\"{id}\"><a href=\"#{id}\">{}</a></h4>\n<pre><code>{}</code></pre>\n", escape(&entry.name), escape(&entry.code)));
                out.push_str(&prose(&entry.comment));
            }
        }
        out.push_str("</section>\n");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_import_on_the_line_after_pub() {
        let file = read("pub\nimport \"x\"\n", String::new()).unwrap();
        assert_eq!(file.passes_on, ["x"]);
    }
}
