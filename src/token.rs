use crate::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Fn,
    Return,
    If,
    Else,
    True,
    False,
    For,
    In,
    Identifier,
    Integer,
    StringLiteral,
    Assign,
    Comma,
    Colon,
    Dot,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Plus,
    Minus,
    Star,
    Slash,
    FloorDiv,
    Not,
    Eq,
    Ne,
    Lt,
    Gt,
    Indent,
    Dedent,
    Eol,
    Eof,
    Illegal,
}

#[derive(Debug)]
pub struct Token<'src> {
    pub kind: TokenKind,
    pub text: &'src str,
    pub span: Span,
}

impl Token<'_> {
    pub(crate) fn describe(&self) -> String {
        match self.kind {
            TokenKind::Eof => "end of input".into(),
            TokenKind::Eol => "end of line".into(),
            TokenKind::Indent => "an indentation increase".into(),
            TokenKind::Dedent => "an indentation decrease".into(),
            _ => crate::diagnostic::quote(self.text),
        }
    }
}
