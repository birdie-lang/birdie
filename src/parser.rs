use std::rc::Rc;

use num_bigint::BigInt;

use crate::ast::{BinaryOp, Expr, ExprKind, Function, Parameter, Program, Stmt, UnaryOp};
use crate::{Diagnostic, Token, TokenKind, TokenKind::*, lex};

pub fn parse(source: &str) -> (Program, Vec<Diagnostic>) {
    let (tokens, diagnostics) = lex(source);
    let mut parser = Parser {
        tokens: &tokens,
        pos: 0,
        diagnostics,
    };
    let program = Program(parser.statements(Eof));
    (program, parser.diagnostics)
}

struct Parser<'a> {
    tokens: &'a [Token<'a>],
    pos: usize,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Parser<'a> {
    fn current(&self) -> &'a Token<'a> {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> &'a Token<'a> {
        let token = self.current();
        if token.kind != Eof {
            self.pos += 1;
        }
        token
    }

    fn eat(&mut self, kind: TokenKind) -> bool {
        if self.current().kind != kind {
            return false;
        }
        self.advance();
        true
    }

    fn expect(&mut self, kind: TokenKind) -> Option<&'a Token<'a>> {
        let token = self.current();
        if token.kind == kind {
            return Some(self.advance());
        }
        let expected = match kind {
            Identifier => "an identifier",
            Eol => "end of line",
            Colon => "\":\"",
            LParen => "\"(\"",
            RParen => "\")\"",
            RBracket => "\"]\"",
            Indent => "\"\"",
            _ => unreachable!(),
        };
        self.diagnostics.push(Diagnostic::new(
            "unexpected-token",
            format!("expected {expected}, found {}", token.describe()),
            token.span.clone(),
        ));
        None
    }

    fn statements(&mut self, end: TokenKind) -> Vec<Stmt> {
        let mut statements = Vec::new();
        while self.current().kind != end && self.current().kind != Eof {
            if self.eat(Eol) {
                continue;
            }
            if let Some(stmt) = self.statement() {
                statements.push(stmt);
            } else if end == Eof {
                // Top-level recovery skips the rest of the bad statement. In a
                // block, resume at the next token so we don't skip its dedent.
                while !matches!(self.tokens[self.pos - 1].kind, Eol | Dedent)
                    && self.current().kind != Eof
                {
                    self.advance();
                }
            }
        }
        statements
    }

    fn statement(&mut self) -> Option<Stmt> {
        let start = self.current().span.clone();
        if self.eat(Return) {
            return Some(Stmt::Return {
                value: self.expression(0)?,
                span: start,
            });
        }

        let left = self.expression(0)?;
        if self.current().kind != Assign {
            return Some(Stmt::Expr(left));
        }
        let ExprKind::Variable(name) = left.kind else {
            let end = self.tokens[self.pos - 1].span.end;
            self.diagnostics.push(Diagnostic::new(
                "invalid-assignment-target",
                "cannot assign to this expression; expected a variable name",
                start.start..end,
            ));
            return None;
        };
        self.advance();
        Some(Stmt::Assign {
            name,
            value: self.expression(0)?,
            span: start,
        })
    }

    // Calls and indexing always bind tighter than prefix and infix operators.
    fn expression(&mut self, min_precedence: u8) -> Option<Expr> {
        let mut left = self.prefix()?;
        loop {
            let token = self.current();
            let kind = match token.kind {
                LParen => {
                    self.advance();
                    ExprKind::Call {
                        callee: Box::new(left),
                        args: self.arguments(RParen)?,
                    }
                }
                LBracket => {
                    self.advance();
                    let index = self.expression(0)?;
                    self.expect(RBracket)?;
                    ExprKind::Index {
                        list: Box::new(left),
                        index: Box::new(index),
                    }
                }
                kind => {
                    let Some((op, precedence)) = infix_operator(kind) else {
                        break;
                    };
                    if precedence <= min_precedence {
                        break;
                    }
                    self.advance();
                    let right = self.expression(precedence)?;
                    ExprKind::Infix {
                        left: Box::new(left),
                        op,
                        right: Box::new(right),
                    }
                }
            };
            left = Expr {
                kind,
                span: token.span.clone(),
            };
        }
        Some(left)
    }

    fn prefix(&mut self) -> Option<Expr> {
        let token = self.advance();
        let span = token.span.clone();
        let kind = match token.kind {
            Identifier => ExprKind::Variable(token.text.to_owned()),
            Integer => {
                // Birdie reads leading-zero literals as octal.
                let base = if token.text.starts_with('0') { 8 } else { 10 };
                let Some(value) = BigInt::parse_bytes(token.text.as_bytes(), base) else {
                    self.diagnostics.push(Diagnostic::new(
                        "invalid-integer",
                        format!("invalid integer literal {:?}", token.text),
                        span,
                    ));
                    return None;
                };
                ExprKind::Integer(value)
            }
            True | False => ExprKind::Boolean(token.kind == True),
            Minus | Not => {
                let op = if token.kind == Minus {
                    UnaryOp::Neg
                } else {
                    UnaryOp::Not
                };
                // After a bad prefix operand, keep parsing the enclosing
                // expression so its closing delimiter is checked too.
                match self.expression(PREFIX_PRECEDENCE) {
                    Some(right) => ExprKind::Prefix {
                        op,
                        right: Box::new(right),
                    },
                    None => ExprKind::Invalid,
                }
            }
            LBracket => ExprKind::List(self.arguments(RBracket)?),
            If => self.conditional()?,
            Fn => ExprKind::Function(Rc::new(self.function()?)),
            Illegal => return None, // Already diagnosed by the lexer.
            _ => {
                self.diagnostics.push(Diagnostic::new(
                    "expected-expression",
                    format!("expected an expression, found {}", token.describe()),
                    span,
                ));
                return None;
            }
        };
        Some(Expr { kind, span })
    }

    fn arguments(&mut self, end: TokenKind) -> Option<Vec<Expr>> {
        let mut args = Vec::new();
        if !self.eat(end) {
            loop {
                args.push(self.expression(0)?);
                if !self.eat(Comma) || (end == RBracket && self.current().kind == end) {
                    break;
                }
            }
            self.expect(end)?;
        }
        Some(args)
    }

    fn block(&mut self) -> Option<Vec<Stmt>> {
        self.expect(Colon)?;
        self.expect(Eol)?;
        self.expect(Indent)?;
        let body = self.statements(Dedent);
        self.eat(Dedent);
        Some(body)
    }

    fn conditional(&mut self) -> Option<ExprKind> {
        let mut branches = Vec::new();
        let mut otherwise = None;
        loop {
            branches.push((self.expression(0)?, self.block()?));
            if !self.eat(Else) {
                break;
            }
            if !self.eat(If) {
                otherwise = Some(self.block()?);
                break;
            }
        }
        Some(ExprKind::If {
            branches,
            otherwise,
        })
    }

    fn function(&mut self) -> Option<Function> {
        let name = self.expect(Identifier)?.text.to_owned();
        self.expect(LParen)?;
        let mut parameters = Vec::new();
        if !self.eat(RParen) {
            loop {
                let name = self.expect(Identifier)?.text.to_owned();
                self.expect(Colon)?;
                let ty = self.expect(Identifier)?.text.to_owned();
                parameters.push(Parameter { name, ty });
                if !self.eat(Comma) {
                    break;
                }
            }
            self.expect(RParen)?;
        }
        let return_type =
            (self.current().kind == Identifier).then(|| self.advance().text.to_owned());
        let body = self.block()?;
        Some(Function {
            name,
            parameters,
            return_type,
            body,
        })
    }
}

const PREFIX_PRECEDENCE: u8 = 5;

fn infix_operator(kind: TokenKind) -> Option<(BinaryOp, u8)> {
    match kind {
        Eq => Some((BinaryOp::Eq, 1)),
        Ne => Some((BinaryOp::Ne, 1)),
        Lt => Some((BinaryOp::Lt, 2)),
        Gt => Some((BinaryOp::Gt, 2)),
        Plus => Some((BinaryOp::Add, 3)),
        Minus => Some((BinaryOp::Sub, 3)),
        Star => Some((BinaryOp::Mul, 4)),
        Slash => Some((BinaryOp::Div, 4)),
        FloorDiv => Some((BinaryOp::FloorDiv, 4)),
        _ => None,
    }
}
