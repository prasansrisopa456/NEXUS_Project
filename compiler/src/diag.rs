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

/// 1-based line and column of a byte offset.
pub fn line_col(src: &str, offset: usize) -> (usize, usize) {
    let before = &src[..offset.min(src.len())];
    let line = before.matches('\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[line_start..].chars().count() + 1)
}

/// Formats a diagnostic with the offending source line and a caret marker.
pub fn render(d: &Diag, file: &str, src: &str) -> String {
    let start = d.span.start.min(src.len());
    let (line, col) = line_col(src, start);
    let line_start = src[..start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = src[start..].find('\n').map_or(src.len(), |i| start + i);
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
