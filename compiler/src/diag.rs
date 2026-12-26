//! Source spans and diagnostics.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Span {
        Span { start, end }
    }

    pub fn to(self, other: Span) -> Span {
        Span { start: self.start, end: other.end.max(self.end) }
    }
}

#[derive(Clone, Debug)]
pub struct Diag {
    pub msg: String,
    pub span: Span,
}

pub type Result<T> = std::result::Result<T, Diag>;

pub fn err<T>(span: Span, msg: impl Into<String>) -> Result<T> {
    Err(Diag { msg: msg.into(), span })
}

/// Separates the files of a program in the text that spans refer to.
pub const FILE_SEPARATOR: char = '\0';

/// Index of the file that a byte offset lies in; the main file is 0.
pub fn file_index(src: &str, offset: usize) -> usize {
    src[..offset.min(src.len())].matches(FILE_SEPARATOR).count()
}

/// 1-based line and column of a byte offset, within its file.
pub fn line_col(src: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(src.len());
    let file_start = src[..offset].rfind(FILE_SEPARATOR).map_or(0, |i| i + 1);
    let before = &src[file_start..offset];
    let line = before.matches('\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[line_start..].chars().count() + 1)
}

/// The file and the line of every position in `src`, found once, so
/// that asking for the line of a position does not read the text from
/// its start every time.
pub struct Lines {
    /// Where each line starts, with the index of its file and its
    /// number within that file, in the order of the text.
    starts: Vec<(usize, usize, usize)>,
}

impl Lines {
    pub fn new(src: &str) -> Lines {
        let mut starts = vec![(0, 0, 1)];
        let (mut file, mut line) = (0, 1);
        for (at, c) in src.char_indices() {
            if c == FILE_SEPARATOR {
                file += 1;
                line = 1;
                starts.push((at + c.len_utf8(), file, line));
            } else if c == '\n' {
                line += 1;
                starts.push((at + 1, file, line));
            }
        }
        Lines { starts }
    }

    /// What `file_index` and `line_col` give for this position.
    pub fn file_and_line(&self, offset: usize) -> (usize, usize) {
        let after = self.starts.partition_point(|&(start, _, _)| start <= offset);
        let (_, file, line) = self.starts[after - 1];
        (file, line)
    }
}

/// Formats a diagnostic with the offending source line and a caret marker.
/// `src` is the text of every file, joined by `FILE_SEPARATOR`.
pub fn render(d: &Diag, files: &[String], src: &str) -> String {
    let start = d.span.start.min(src.len());
    let file = &files[file_index(src, start).min(files.len() - 1)];
    let (line, col) = line_col(src, start);
    let is_break = |c: char| c == '\n' || c == FILE_SEPARATOR;
    let line_start = src[..start].rfind(is_break).map_or(0, |i| i + 1);
    let line_end = src[start..].find(is_break).map_or(src.len(), |i| start + i);
    let text = &src[line_start..line_end];
    let end = d.span.end.clamp(start, line_end);
    let width = src[start..end].chars().count().max(1);
    let pad = " ".repeat(line.to_string().len());
    format!(
        "error: {msg}\n{pad}--> {file}:{line}:{col}\n{pad} |\n{line} | {text}\n{pad} | {indent}{carets}\n",
        msg = d.msg,
        indent = " ".repeat(col - 1),
        carets = "^".repeat(width),
    )
}
