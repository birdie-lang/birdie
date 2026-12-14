use crate::diagnostic::quote;
use crate::{Diagnostic, Token, TokenKind, TokenKind::*};

pub const INDENT_WIDTH: usize = 4;

pub fn lex(source: &str) -> (Vec<Token<'_>>, Vec<Diagnostic>) {
    let mut lexer = Lexer {
        source,
        pos: 0,
        level: 0,
        depth: 0,
        tokens: Vec::new(),
        diagnostics: Vec::new(),
    };
    lexer.scan();
    (lexer.tokens, lexer.diagnostics)
}

struct Lexer<'src> {
    source: &'src str,
    pos: usize,
    level: usize,
    depth: usize,
    tokens: Vec<Token<'src>>,
    diagnostics: Vec<Diagnostic>,
}

impl Lexer<'_> {
    fn byte(&self) -> u8 {
        self.source.as_bytes().get(self.pos).copied().unwrap_or(0)
    }

    fn scan(&mut self) {
        self.indentation();
        while self.byte() != 0 {
            let start = self.pos;
            let byte = self.byte();
            self.pos += 1;

            let kind = match byte {
                b' ' => continue,
                b'\n' if self.depth > 0 => continue,
                b'\n' => Eol,
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => self.identifier(start),
                b'0'..=b'9' => {
                    while self.byte().is_ascii_digit() {
                        self.pos += 1;
                    }
                    Integer
                }
                b'"' => {
                    while !matches!(self.byte(), b'"' | 0) {
                        self.pos += 1;
                    }
                    let text = &self.source[start + 1..self.pos];
                    if self.pos < self.source.len() {
                        self.pos += 1;
                    }
                    self.tokens.push(Token {
                        kind: StringLiteral,
                        text,
                        span: start..self.pos,
                    });
                    continue;
                }
                b'=' if self.eat(b'=') => Eq,
                b'!' if self.eat(b'=') => Ne,
                b'/' if self.eat(b'/') => FloorDiv,
                b'=' => Assign,
                b'!' => Not,
                b'+' => Plus,
                b'-' => Minus,
                b'*' => Star,
                b'/' => Slash,
                b'<' => Lt,
                b'>' => Gt,
                b',' => Comma,
                b':' => Colon,
                b'.' => Dot,
                b'(' => LParen,
                b')' => RParen,
                b'[' => LBracket,
                b']' => RBracket,
                b'{' => LBrace,
                b'}' => RBrace,
                _ => {
                    let ch = self.source[start..].chars().next().unwrap();
                    self.pos = start + ch.len_utf8();
                    let text = quote(&self.source[start..self.pos]);
                    self.diagnostics.push(Diagnostic::new(
                        "unexpected-character",
                        format!("unexpected character {text}"),
                        start..self.pos,
                    ));
                    Illegal
                }
            };
            self.tokens.push(Token {
                kind,
                text: &self.source[start..self.pos],
                span: start..self.pos,
            });
            match kind {
                LParen | LBracket | LBrace => self.depth += 1,
                RParen | RBracket | RBrace => self.depth = self.depth.saturating_sub(1),
                Eol => self.indentation(),
                _ => {}
            }
        }
        self.dedent_to(0);
        self.structural(Eof);
    }

    fn identifier(&mut self, start: usize) -> TokenKind {
        while self.byte().is_ascii_alphanumeric() || self.byte() == b'_' {
            self.pos += 1;
        }
        match &self.source[start..self.pos] {
            "fn" => Fn,
            "if" => If,
            "else" => Else,
            "return" => Return,
            "true" => True,
            "false" => False,
            "for" => For,
            "in" => In,
            _ => Identifier,
        }
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.byte() != byte {
            return false;
        }
        self.pos += 1;
        true
    }

    fn indentation(&mut self) {
        loop {
            let start = self.pos;
            while matches!(self.byte(), b' ' | b'\t') {
                self.pos += 1;
            }
            let whitespace = &self.source[start..self.pos];
            let tab = whitespace.find('\t');
            if let Some(i) = tab {
                let pos = start + i;
                self.diagnostics.push(Diagnostic::new(
                    "tabs-in-indentation",
                    "tabs are not allowed in indentation",
                    pos..pos + 1,
                ));
            }
            if self.eat(b'\n') {
                continue;
            }
            if self.byte() == 0 || tab.is_some() {
                return;
            }

            let level = whitespace.len() / INDENT_WIDTH;
            if !whitespace.len().is_multiple_of(INDENT_WIDTH) {
                self.diagnostics.push(Diagnostic::new(
                    "invalid-indentation",
                    "indentation must use multiples of four spaces",
                    start..self.pos,
                ));
            } else if level > self.level + 1 {
                self.diagnostics.push(Diagnostic::new(
                    "invalid-indentation",
                    "indentation can only increase by four spaces at a time",
                    start..self.pos,
                ));
            } else if level > self.level {
                self.level = level;
                self.structural(Indent);
            } else {
                self.dedent_to(level);
            }
            return;
        }
    }

    fn dedent_to(&mut self, level: usize) {
        while self.level > level {
            self.level -= 1;
            self.structural(Dedent);
        }
    }

    fn structural(&mut self, kind: TokenKind) {
        self.tokens.push(Token {
            kind,
            text: "",
            span: self.pos..self.pos,
        });
    }
}
