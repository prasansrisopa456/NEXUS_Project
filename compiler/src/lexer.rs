//! Lexer. Turns source text into tokens.
//!
//! Statements end at a line break. The lexer emits a `Newline` token only
//! after a token that can end a statement, and never inside parentheses, so
//! the parser does not have to consider line breaks anywhere else.

use crate::diag::{err, Result, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(u128),
    /// A number written in base 16 or 2, which may name the bits of
    /// its type: `0xffffffff` is -1 as an `i32`.
    Bits(u128),
    Float(f64),
    Str(String),
    Fn,
    Import,
    Pub,
    Let,
    Mut,
    If,
    Else,
    While,
    Loop,
    Break,
    Continue,
    Return,
    Struct,
    Enum,
    Match,
    True,
    False,
    As,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Question,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Semi,
    Dot,
    Arrow,
    FatArrow,
    Eq,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    Amp,
    AndAnd,
    OrOr,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PercentEq,
    Pipe,
    Caret,
    PlusPercent,
    MinusPercent,
    StarPercent,
    AmpEq,
    PipeEq,
    CaretEq,
    Newline,
    Eof,
}

impl Tok {
    /// Text used in "expected X, found Y" messages.
    pub fn describe(&self) -> String {
        match self {
            Tok::Ident(name) => format!("`{name}`"),
            Tok::Int(_) | Tok::Bits(_) | Tok::Float(_) => "a number".into(),
            Tok::Str(_) => "a string".into(),
            Tok::Newline => "end of line".into(),
            Tok::Eof => "end of file".into(),
            other => format!("`{}`", other.text()),
        }
    }

    fn text(&self) -> &'static str {
        match self {
            Tok::Fn => "fn",
            Tok::Import => "import",
            Tok::Pub => "pub",
            Tok::Let => "let",
            Tok::Mut => "mut",
            Tok::If => "if",
            Tok::Else => "else",
            Tok::While => "while",
            Tok::Loop => "loop",
            Tok::Break => "break",
            Tok::Continue => "continue",
            Tok::Return => "return",
            Tok::Struct => "struct",
            Tok::Enum => "enum",
            Tok::Match => "match",
            Tok::True => "true",
            Tok::False => "false",
            Tok::As => "as",
            Tok::LParen => "(",
            Tok::RParen => ")",
            Tok::LBracket => "[",
            Tok::Question => "?",
            Tok::RBracket => "]",
            Tok::LBrace => "{",
            Tok::RBrace => "}",
            Tok::Comma => ",",
            Tok::Colon => ":",
            Tok::Semi => ";",
            Tok::Dot => ".",
            Tok::Arrow => "->",
            Tok::FatArrow => "=>",
            Tok::Eq => "=",
            Tok::EqEq => "==",
            Tok::NotEq => "!=",
            Tok::Lt => "<",
            Tok::Le => "<=",
            Tok::Gt => ">",
            Tok::Ge => ">=",
            Tok::Plus => "+",
            Tok::Minus => "-",
            Tok::Star => "*",
            Tok::Slash => "/",
            Tok::Percent => "%",
            Tok::Bang => "!",
            Tok::Amp => "&",
            Tok::AndAnd => "&&",
            Tok::OrOr => "||",
            Tok::PlusEq => "+=",
            Tok::MinusEq => "-=",
            Tok::StarEq => "*=",
            Tok::SlashEq => "/=",
            Tok::PercentEq => "%=",
            Tok::Pipe => "|",
            Tok::Caret => "^",
            Tok::PlusPercent => "+%",
            Tok::MinusPercent => "-%",
            Tok::StarPercent => "*%",
            Tok::AmpEq => "&=",
            Tok::PipeEq => "|=",
            Tok::CaretEq => "^=",
            _ => "?",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

fn ends_statement(tok: &Tok) -> bool {
    matches!(
        tok,
        Tok::Ident(_)
            | Tok::Int(_)
            | Tok::Bits(_)
            | Tok::Float(_)
            | Tok::Str(_)
            | Tok::True
            | Tok::False
            | Tok::Break
            | Tok::Continue
            | Tok::Return
            | Tok::RParen
            | Tok::RBracket
            | Tok::Question
            | Tok::RBrace
    )
}

fn keyword(word: &str) -> Option<Tok> {
    Some(match word {
        "fn" => Tok::Fn,
        "import" => Tok::Import,
        "pub" => Tok::Pub,
        "let" => Tok::Let,
        "mut" => Tok::Mut,
        "if" => Tok::If,
        "else" => Tok::Else,
        "while" => Tok::While,
        "loop" => Tok::Loop,
        "break" => Tok::Break,
        "continue" => Tok::Continue,
        "return" => Tok::Return,
        "struct" => Tok::Struct,
        "enum" => Tok::Enum,
        "match" => Tok::Match,
        "true" => Tok::True,
        "false" => Tok::False,
        "as" => Tok::As,
        _ => return None,
    })
}

pub fn lex(src: &str) -> Result<Vec<Token>> {
    let b = src.as_bytes();
    let mut out: Vec<Token> = Vec::new();
    // Parenthesis depth, with a fresh counter for each open brace so that a
    // block nested inside parentheses still gets its line breaks.
    let mut depth: Vec<u32> = vec![0];
    let mut i = 0;

    while i < b.len() {
        let start = i;
        let c = b[i];
        match c {
            b'\n' => {
                if *depth.last().unwrap() == 0 && out.last().is_some_and(|t| ends_statement(&t.tok)) {
                    out.push(Token { tok: Tok::Newline, span: Span::new(i, i + 1) });
                }
                i += 1;
            }
            b' ' | b'\t' | b'\r' => i += 1,
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'0' if matches!(b.get(i + 1), Some(b'x' | b'b')) => {
                // `0xff` and `0b1010`: a whole number in base 16 or 2.
                let (radix, name) = if b[i + 1] == b'x' { (16, "0x") } else { (2, "0b") };
                i += 2;
                let digits = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                let text: String = src[digits..i].chars().filter(|c| *c != '_').collect();
                if text.is_empty() {
                    return err(Span::new(start, i), format!("`{name}` needs digits after it"));
                }
                let Ok(value) = u128::from_str_radix(&text, radix) else {
                    let what = if text.len() > 32 { "is too large" } else { "has a character that is not a digit of its base" };
                    return err(Span::new(start, i), format!("the number `{}` {what}", &src[start..i]));
                };
                out.push(Token { tok: Tok::Bits(value), span: Span::new(start, i) });
            }
            b'0'..=b'9' => {
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                // A fraction, an exponent, or both make the literal an `f64`.
                let mut is_float = false;
                if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(|d| d.is_ascii_digit()) {
                    is_float = true;
                    i += 1;
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                if matches!(b.get(i), Some(b'e' | b'E')) {
                    let mut j = i + 1;
                    if matches!(b.get(j), Some(b'+' | b'-')) {
                        j += 1;
                    }
                    if b.get(j).is_some_and(|d| d.is_ascii_digit()) {
                        while j < b.len() && b[j].is_ascii_digit() {
                            j += 1;
                        }
                        is_float = true;
                        i = j;
                    }
                }
                if is_float {
                    let value: f64 = src[start..i].parse().unwrap();
                    out.push(Token { tok: Tok::Float(value), span: Span::new(start, i) });
                } else {
                    let Ok(value) = src[start..i].parse::<u128>() else {
                        return err(Span::new(start, i), "integer literal is too large");
                    };
                    out.push(Token { tok: Tok::Int(value), span: Span::new(start, i) });
                }
            }
            b'\'' => {
                // A character literal is the byte value of one ASCII
                // character, as an integer.
                let (value, len) = match (b.get(i + 1), b.get(i + 2)) {
                    (Some(b'\\'), Some(escaped)) => {
                        let value = match escaped {
                            b'n' => b'\n',
                            b't' => b'\t',
                            b'r' => b'\r',
                            b'0' => 0,
                            b'\\' => b'\\',
                            b'\'' => b'\'',
                            b'"' => b'"',
                            _ => {
                                return err(
                                    Span::new(i + 1, i + 2),
                                    "unknown escape; use \\n, \\t, \\r, \\0, \\\\, \\' or \\\"",
                                )
                            }
                        };
                        (value, 2)
                    }
                    (Some(&c), _) if c.is_ascii() && c != b'\'' && c != b'\n' => (c, 1),
                    _ => return err(Span::new(start, start + 1), "a character literal holds one ASCII character, as in 'a'"),
                };
                if b.get(i + 1 + len) != Some(&b'\'') {
                    return err(Span::new(start, start + 1), "a character literal holds one ASCII character, as in 'a'");
                }
                i += len + 2;
                out.push(Token { tok: Tok::Int(value as u128), span: Span::new(start, i) });
            }
            b'"' => {
                let mut bytes = Vec::new();
                i += 1;
                loop {
                    match b.get(i) {
                        None | Some(b'\n') => return err(Span::new(start, start + 1), "unterminated string literal"),
                        Some(b'"') => {
                            i += 1;
                            break;
                        }
                        Some(b'\\') => {
                            let escaped = match b.get(i + 1) {
                                Some(b'n') => b'\n',
                                Some(b't') => b'\t',
                                Some(b'r') => b'\r',
                                Some(b'\\') => b'\\',
                                Some(b'"') => b'"',
                                _ => return err(Span::new(i, i + 1), "unknown escape; use \\n, \\t, \\r, \\\\ or \\\""),
                            };
                            bytes.push(escaped);
                            i += 2;
                        }
                        Some(&other) => {
                            bytes.push(other);
                            i += 1;
                        }
                    }
                }
                let text = String::from_utf8(bytes).expect("source is valid UTF-8");
                out.push(Token { tok: Tok::Str(text), span: Span::new(start, i) });
            }
            c if c == b'_' || c.is_ascii_alphabetic() => {
                while i < b.len() && (b[i] == b'_' || b[i].is_ascii_alphanumeric()) {
                    i += 1;
                }
                let word = &src[start..i];
                let tok = keyword(word).unwrap_or_else(|| Tok::Ident(word.to_string()));
                out.push(Token { tok, span: Span::new(start, i) });
            }
            _ => {
                let two = if i + 1 < b.len() { &src.as_bytes()[i..i + 2] } else { &b[i..i + 1] };
                let (tok, len) = match two {
                    b"->" => (Tok::Arrow, 2),
                    b"=>" => (Tok::FatArrow, 2),
                    b"==" => (Tok::EqEq, 2),
                    b"!=" => (Tok::NotEq, 2),
                    b"<=" => (Tok::Le, 2),
                    b">=" => (Tok::Ge, 2),
                    b"&&" => (Tok::AndAnd, 2),
                    b"||" => (Tok::OrOr, 2),
                    b"+=" => (Tok::PlusEq, 2),
                    b"+%" => (Tok::PlusPercent, 2),
                    b"-%" => (Tok::MinusPercent, 2),
                    b"*%" => (Tok::StarPercent, 2),
                    b"&=" => (Tok::AmpEq, 2),
                    b"|=" => (Tok::PipeEq, 2),
                    b"^=" => (Tok::CaretEq, 2),
                    b"-=" => (Tok::MinusEq, 2),
                    b"*=" => (Tok::StarEq, 2),
                    b"/=" => (Tok::SlashEq, 2),
                    b"%=" => (Tok::PercentEq, 2),
                    _ => {
                        let tok = match c {
                            b'(' => Tok::LParen,
                            b')' => Tok::RParen,
                            b'?' => Tok::Question,
                            b'[' => Tok::LBracket,
                            b']' => Tok::RBracket,
                            b'{' => Tok::LBrace,
                            b'}' => Tok::RBrace,
                            b',' => Tok::Comma,
                            b':' => Tok::Colon,
                            b';' => Tok::Semi,
                            b'.' => Tok::Dot,
                            b'=' => Tok::Eq,
                            b'<' => Tok::Lt,
                            b'>' => Tok::Gt,
                            b'+' => Tok::Plus,
                            b'-' => Tok::Minus,
                            b'*' => Tok::Star,
                            b'/' => Tok::Slash,
                            b'%' => Tok::Percent,
                            b'!' => Tok::Bang,
                            b'&' => Tok::Amp,
                            b'|' => Tok::Pipe,
                            b'^' => Tok::Caret,
                            _ => {
                                let ch = src[i..].chars().next().unwrap();
                                return err(Span::new(i, i + ch.len_utf8()), format!("unexpected character `{ch}`"));
                            }
                        };
                        (tok, 1)
                    }
                };
                match tok {
                    Tok::LParen | Tok::LBracket => *depth.last_mut().unwrap() += 1,
                    Tok::RParen | Tok::RBracket => {
                        let top = depth.last_mut().unwrap();
                        *top = top.saturating_sub(1);
                    }
                    Tok::LBrace => depth.push(0),
                    Tok::RBrace if depth.len() > 1 => {
                        depth.pop();
                    }
                    _ => {}
                }
                i += len;
                out.push(Token { tok, span: Span::new(start, i) });
            }
        }
    }

    out.push(Token { tok: Tok::Eof, span: Span::new(b.len(), b.len()) });
    Ok(out)
}
