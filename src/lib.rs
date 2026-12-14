mod ast;
mod diagnostic;
mod environment;
mod interpreter;
mod lexer;
mod parser;
mod token;
mod value;

#[cfg(target_arch = "wasm32")]
mod wasm;

pub use ast::Program;
pub use diagnostic::{Diagnostic, Span};
pub use interpreter::Session;
pub use lexer::{INDENT_WIDTH, lex};
pub use parser::parse;
pub use token::{Token, TokenKind};
