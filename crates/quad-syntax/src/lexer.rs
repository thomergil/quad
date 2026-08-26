//! Turns source text into tokens, each carrying the span it came from.

use crate::span::Span;
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arrow {
    /// `->`
    To,
    /// `<->`
    Both,
    /// `-->`
    Dashed,
    /// `~>`, the one edge released from I5.
    Free,
}

impl fmt::Display for Arrow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Arrow::To => "->",
            Arrow::Both => "<->",
            Arrow::Dashed => "-->",
            Arrow::Free => "~>",
        })
    }
}

/// The words the language reserves.
///
/// A reserved word can never be a node name, which is what lets a list of names end simply at
/// the next keyword: `row a b c` followed by `column d e` needs no terminator and no newline
/// rule, so a statement may be wrapped across lines wherever it reads better.
pub const KEYWORDS: &[&str] = &[
    "apart", "between", "box", "cell", "choice", "covers", "diagram", "down",
    "edge", "end", "face", "flow", "grid", "group", "gutter", "in", "io", "kind", "lane", "left",
    "lines", "mark",
    "note", "order", "out", "rhythm", "right", "role", "sameline", "samestep", "side",
    "spans",
    "unit", "up",
];

pub fn is_keyword(word: &str) -> bool {
    KEYWORDS.binary_search(&word).is_ok()
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Token {
    /// A reserved word.
    Keyword(String),
    /// An identifier: a node, group, lane, role or kind name.
    Ident(String),
    /// A quoted string, already unescaped.
    Text(String),
    /// A whole number.
    Int(i32),
    /// A length written with a unit, such as `8pt`, in thousandths of a point.
    Length(i32),
    Arrow(Arrow),
    OpenBrace,
    CloseBrace,
    OpenBracket,
    CloseBracket,
    Colon,
    Comma,
    Semicolon,
    /// `.`, which names the side of a node an edge leaves by or arrives at.
    Dot,
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Token::Keyword(w) => write!(f, "`{w}`"),
            Token::Ident(w) => write!(f, "name `{w}`"),
            Token::Text(_) => f.write_str("a quoted label"),
            Token::Int(n) => write!(f, "`{n}`"),
            Token::Length(_) => f.write_str("a length"),
            Token::Arrow(a) => write!(f, "`{a}`"),
            Token::OpenBrace => f.write_str("`{`"),
            Token::CloseBrace => f.write_str("`}`"),
            Token::OpenBracket => f.write_str("`[`"),
            Token::CloseBracket => f.write_str("`]`"),
            Token::Colon => f.write_str("`:`"),
            Token::Comma => f.write_str("`,`"),
            Token::Semicolon => f.write_str("`;`"),
            Token::Dot => f.write_str("`.`"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Spanned {
    pub token: Token,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct LexError {
    pub message: String,
    pub span: Span,
}

/// A comment, kept with where it was written.
///
/// The parser skips these, and `quadc fmt` puts them back where the author had them: a formatter
/// that dropped them would be losing the author's text rather than tidying it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Comment {
    pub text: String,
    pub span: Span,
}

/// Scans the whole source, or reports the first thing it could not read.
///
/// The comments come back beside the tokens rather than being dropped, because `quadc fmt` puts
/// them back and a formatter that lost them would be deleting the author's text.
pub fn lex_all(source: &str) -> Result<(Vec<Spanned>, Vec<Comment>), LexError> {
    let mut lexer = Lexer { bytes: source.as_bytes(), at: 0, comments: Vec::new() };
    let tokens = lexer.run()?;
    Ok((tokens, lexer.comments))
}

struct Lexer<'a> {
    bytes: &'a [u8],
    at: usize,
    comments: Vec<Comment>,
}

impl<'a> Lexer<'a> {
    fn run(&mut self) -> Result<Vec<Spanned>, LexError> {
        let mut out = Vec::new();
        loop {
            self.skip_trivia();
            if self.at >= self.bytes.len() {
                return Ok(out);
            }
            let start = self.at;
            let token = self.next_token()?;
            out.push(Spanned { token, span: Span::new(start, self.at) });
        }
    }

    fn skip_trivia(&mut self) {
        while self.at < self.bytes.len() {
            match self.bytes[self.at] {
                b' ' | b'\t' | b'\r' | b'\n' => self.at += 1,
                b'#' => {
                    let start = self.at;
                    while self.at < self.bytes.len() && self.bytes[self.at] != b'\n' {
                        self.at += 1;
                    }
                    let text = std::str::from_utf8(&self.bytes[start..self.at]).unwrap_or("");
                    self.comments.push(Comment {
                        text: text.trim_end().to_string(),
                        span: Span::new(start, self.at),
                    });
                }
                _ => return,
            }
        }
    }

    fn next_token(&mut self) -> Result<Token, LexError> {
        let start = self.at;
        let byte = self.bytes[self.at];
        match byte {
            b'{' => self.single(Token::OpenBrace),
            b'}' => self.single(Token::CloseBrace),
            b'[' => self.single(Token::OpenBracket),
            b']' => self.single(Token::CloseBracket),
            b':' => self.single(Token::Colon),
            b',' => self.single(Token::Comma),
            b';' => self.single(Token::Semicolon),
            b'.' => self.single(Token::Dot),
            b'"' => self.text(),
            b'-' | b'<' | b'~' => self.arrow(),
            b'0'..=b'9' => self.number(),
            b'_' | b'a'..=b'z' | b'A'..=b'Z' => self.word(),
            other => Err(LexError {
                message: format!("`{}` cannot start anything in a quad file", other as char),
                span: Span::new(start, start + 1),
            }),
        }
    }

    fn single(&mut self, token: Token) -> Result<Token, LexError> {
        self.at += 1;
        Ok(token)
    }

    fn arrow(&mut self) -> Result<Token, LexError> {
        let start = self.at;
        for (text, arrow) in
            [("<->", Arrow::Both), ("-->", Arrow::Dashed), ("->", Arrow::To), ("~>", Arrow::Free)]
        {
            if self.bytes[self.at..].starts_with(text.as_bytes()) {
                self.at += text.len();
                return Ok(Token::Arrow(arrow));
            }
        }
        self.at += 1;
        Err(LexError {
            message: "an arrow is written `->`, `<->`, `-->` or `~>`".into(),
            span: Span::new(start, self.at),
        })
    }

    fn text(&mut self) -> Result<Token, LexError> {
        let start = self.at;
        self.at += 1;
        let mut value = String::new();
        while self.at < self.bytes.len() {
            match self.bytes[self.at] {
                b'"' => {
                    self.at += 1;
                    return Ok(Token::Text(value));
                }
                b'\\' if self.at + 1 < self.bytes.len() => {
                    let escaped = self.bytes[self.at + 1];
                    match escaped {
                        b'"' | b'\\' => value.push(escaped as char),
                        other => {
                            return Err(LexError {
                                message: format!(
                                    "a label escapes only `\\\"` and `\\\\`, not `\\{}`",
                                    other as char
                                ),
                                span: Span::new(self.at, self.at + 2),
                            })
                        }
                    }
                    self.at += 2;
                }
                b'\n' => break,
                _ => {
                    let from = self.at;
                    while self.at < self.bytes.len()
                        && !matches!(self.bytes[self.at], b'"' | b'\\' | b'\n')
                    {
                        self.at += 1;
                    }
                    value.push_str(std::str::from_utf8(&self.bytes[from..self.at]).unwrap_or(""));
                }
            }
        }
        Err(LexError {
            message: "this label has no closing quote".into(),
            span: Span::new(start, self.at),
        })
    }

    fn number(&mut self) -> Result<Token, LexError> {
        let start = self.at;
        while self.at < self.bytes.len() && self.bytes[self.at].is_ascii_digit() {
            self.at += 1;
        }
        let digits = std::str::from_utf8(&self.bytes[start..self.at]).unwrap_or("0");
        let whole: i32 = digits.parse().map_err(|_| LexError {
            message: "this number is too large".into(),
            span: Span::new(start, self.at),
        })?;

        let suffix_start = self.at;
        while self.at < self.bytes.len() && self.bytes[self.at].is_ascii_alphabetic() {
            self.at += 1;
        }
        match std::str::from_utf8(&self.bytes[suffix_start..self.at]).unwrap_or("") {
            "" => Ok(Token::Int(whole)),
            // Widened, because the parser is what reports a length outside the range a diagram
            // can be drawn with, and this product would overflow before reaching it.
            "pt" => Ok(Token::Length(
                i64::from(whole).saturating_mul(1000).clamp(i32::MIN.into(), i32::MAX.into()) as i32,
            )),
            other => Err(LexError {
                message: format!("`{other}` is not a length unit; lengths are written in `pt`"),
                span: Span::new(suffix_start, self.at),
            }),
        }
    }

    fn word(&mut self) -> Result<Token, LexError> {
        let start = self.at;
        while self.at < self.bytes.len()
            && matches!(self.bytes[self.at], b'_' | b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9')
        {
            self.at += 1;
        }
        let word = std::str::from_utf8(&self.bytes[start..self.at]).unwrap_or("").to_string();
        Ok(if is_keyword(&word) { Token::Keyword(word) } else { Token::Ident(word) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lex(source: &str) -> Result<Vec<Spanned>, LexError> {
        lex_all(source).map(|(tokens, _)| tokens)
    }

    fn tokens(source: &str) -> Vec<Token> {
        lex(source).expect("lexes").into_iter().map(|s| s.token).collect()
    }

    #[test]
    fn a_node_declaration_lexes_to_keyword_name_and_label() {
        assert_eq!(
            tokens(r#"box place "Place order""#),
            vec![
                Token::Keyword("box".into()),
                Token::Ident("place".into()),
                Token::Text("Place order".into()),
            ]
        );
    }

    #[test]
    fn every_arrow_is_distinguished() {
        assert_eq!(
            tokens("a -> b <-> c --> d ~> e")
                .into_iter()
                .filter_map(|t| match t {
                    Token::Arrow(a) => Some(a),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            vec![Arrow::To, Arrow::Both, Arrow::Dashed, Arrow::Free]
        );
    }

    #[test]
    fn comments_and_newlines_are_trivia() {
        assert_eq!(tokens("# a comment\nsamestep  a\n# another\n b"), tokens("samestep a b"));
    }

    #[test]
    fn labels_unescape_quotes_and_backslashes() {
        assert_eq!(tokens(r#""a \"b\" c""#), vec![Token::Text(r#"a "b" c"#.into())]);
        assert_eq!(tokens(r#""back\\slash""#), vec![Token::Text(r"back\slash".into())]);
    }

    #[test]
    fn a_length_carries_its_unit_and_a_count_does_not() {
        assert_eq!(tokens("8pt 3"), vec![Token::Length(8000), Token::Int(3)]);
    }

    #[test]
    fn spans_point_at_the_text_they_came_from() {
        let source = r#"box place "Place order""#;
        let spanned = lex(source).expect("lexes");
        assert_eq!(&source[spanned[1].span.range()], "place");
        assert_eq!(&source[spanned[2].span.range()], r#""Place order""#);
    }

    #[test]
    fn an_unclosed_label_is_reported_where_it_opened() {
        let error = lex("box a \"unterminated").expect_err("fails");
        assert!(error.message.contains("no closing quote"));
        assert_eq!(error.span.start, 6);
    }

    #[test]
    fn an_unknown_length_unit_is_named() {
        let error = lex("grid { unit 8em }").expect_err("fails");
        assert!(error.message.contains("`em`"), "{}", error.message);
    }

    #[test]
    fn the_keyword_table_is_sorted_so_lookup_is_a_binary_search() {
        let mut sorted = KEYWORDS.to_vec();
        sorted.sort_unstable();
        assert_eq!(sorted, KEYWORDS);
    }
}
