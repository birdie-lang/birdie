use std::env;
use std::io::{self, IsTerminal, Write};

use rustyline::error::ReadlineError;
use rustyline::{
    Cmd, ConditionalEventHandler, Config, DefaultEditor, Event, EventContext, EventHandler,
    KeyCode, KeyEvent, Modifiers, Movement, RepeatCount,
};

use birdie::{Diagnostic, INDENT_WIDTH, Session, Token, TokenKind::*, lex, parse};

#[derive(Clone, Copy)]
enum Mode {
    Eval,
    Tokens,
    Parse,
}

impl Mode {
    fn prompt(self) -> &'static str {
        match self {
            Self::Eval => "> ",
            Self::Tokens => "tokens> ",
            Self::Parse => "parse> ",
        }
    }
}

pub fn start() {
    if let Err(error) = run() {
        println!("input error: {error}");
    }
}

fn run() -> rustyline::Result<()> {
    let terminal = io::stdin().is_terminal() && io::stdout().is_terminal();
    if terminal {
        println!("Birdie\n/help for commands. Ctrl+D to exit.\nEmpty line finishes a block.\n");
    }
    let mut editor = if terminal && env::var("TERM").as_deref() != Ok("dumb") {
        Some(editor()?)
    } else {
        None
    };
    let mut mode = Mode::Eval;
    let session = Session::with_print();
    loop {
        let (source, eof) = if let Some(editor) = &mut editor {
            match editor.readline(mode.prompt()) {
                Ok(text) => (text, false),
                Err(ReadlineError::Interrupted) => continue,
                Err(ReadlineError::Eof) => break,
                Err(e) => return Err(e),
            }
        } else {
            read_entry(mode.prompt())?
        };
        if eof && source.is_empty() {
            break;
        }
        let errors = match source.trim() {
            _ if eof && !complete(&format!("{source}\n")) => vec![Diagnostic::new(
                "unexpected-eof",
                "unexpected end of input in a multiline entry",
                source.len()..source.len(),
            )],
            "/exit" | "/quit" => {
                println!("Goodbye!");
                break;
            }
            "/tokens" => {
                mode = Mode::Tokens;
                continue;
            }
            "/parse" => {
                mode = Mode::Parse;
                continue;
            }
            "/eval" => {
                mode = Mode::Eval;
                continue;
            }
            "/help" => {
                println!("{HELP}");
                continue;
            }
            cmd if cmd.starts_with('/') => {
                println!("Unknown command {cmd:?}. Use /help for commands.");
                continue;
            }
            _ => submit(mode, &source, &session),
        };
        if !errors.is_empty() {
            println!(
                "{}",
                super::diagnostics("<repl>", &source, errors, io::stdout().is_terminal())
            );
        }
        if eof {
            break;
        }
    }
    Ok(())
}

fn submit(mode: Mode, source: &str, session: &Session) -> Vec<Diagnostic> {
    match mode {
        Mode::Eval => match session.run(source, &mut io::stdout()) {
            Ok(value) => {
                if let Some(value) = value {
                    println!("{value}");
                }
                Vec::new()
            }
            Err(errors) => errors,
        },
        Mode::Parse => {
            let (program, errors) = parse(source);
            if errors.is_empty() {
                println!("{program}");
            }
            errors
        }
        Mode::Tokens => {
            let (tokens, errors) = lex(source);
            for token in tokens.iter().take_while(|t| t.kind != Eof) {
                print_token(token);
            }
            errors
        }
    }
}

fn print_token(token: &Token<'_>) {
    let (name, literal) = match token.kind {
        Identifier => ("IDENT", token.text),
        StringLiteral => ("STRING", token.text),
        Integer => ("INT", token.text),
        Illegal => ("ILLEGAL", token.text),
        Fn => ("FUN", ""),
        Eol => ("EOL", ""),
        Indent => ("INDENT", ""),
        Dedent => ("DEDENT", ""),
        True => ("TRUE", ""),
        False => ("FALSE", ""),
        If => ("IF", ""),
        Else => ("ELSE", ""),
        Return => ("RETURN", ""),
        For => ("FOR", ""),
        In => ("IN", ""),
        _ => (token.text, ""),
    };
    println!(
        "{{Type:{name} Literal:{literal} Span:{{Start:{} End:{}}}}}",
        token.span.start, token.span.end
    );
}

fn read_entry(prompt: &str) -> io::Result<(String, bool)> {
    let mut entry = String::new();
    loop {
        print!("{}", if entry.is_empty() { prompt } else { "| " });
        io::stdout().flush()?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            return Ok((entry, true));
        }
        let eof = !line.ends_with('\n');
        if !entry.is_empty() {
            entry.push('\n');
        }
        let line = line.strip_suffix('\n').unwrap_or(&line);
        entry.push_str(line.strip_suffix('\r').unwrap_or(line));
        if complete(&entry) {
            return Ok((entry, false));
        }
        if eof {
            return Ok((entry, true));
        }
    }
}

fn complete(source: &str) -> bool {
    if source.trim_start().starts_with('/') {
        return true;
    }
    let (tokens, errors) = lex(source);
    if !errors.is_empty() {
        return true;
    }
    let mut closing = Vec::new();
    let mut block = false;
    let mut colon = false;
    for token in tokens {
        match token.kind {
            Eof | Indent | Dedent => continue,
            Eol => block |= colon,
            LParen => closing.push(RParen),
            LBracket => closing.push(RBracket),
            LBrace => closing.push(RBrace),
            RParen | RBracket | RBrace if closing.pop() != Some(token.kind) => return true,
            _ => {}
        }
        colon = token.kind == Colon;
    }
    closing.is_empty() && (!(block || colon) || last_line(source).trim().is_empty())
}

fn last_line(text: &str) -> &str {
    text.rsplit('\n').next().unwrap()
}

fn continuation_indent(prefix: &str) -> usize {
    let line = last_line(prefix);
    let spaces = line.len() - line.trim_start_matches(' ').len();
    let mut depth = 0;
    let mut colon = false;
    for token in lex(prefix).0 {
        match token.kind {
            Eof | Indent | Dedent => continue,
            LParen | LBracket | LBrace => depth += 1,
            RParen | RBracket | RBrace => depth -= 1,
            _ => {}
        }
        colon = token.kind == Colon;
    }
    if colon && depth == 0 {
        spaces + INDENT_WIDTH
    } else {
        spaces
    }
}

struct Editing;

impl ConditionalEventHandler for Editing {
    fn handle(&self, event: &Event, _: RepeatCount, _: bool, ctx: &EventContext) -> Option<Cmd> {
        let prefix = &ctx.line()[..ctx.pos()];
        if event.get(0) == Some(&KeyEvent::from('\t')) {
            let spaces = INDENT_WIDTH - last_line(prefix).chars().count() % INDENT_WIDTH;
            Some(Cmd::Insert(1, " ".repeat(spaces)))
        } else if complete(ctx.line()) {
            Some(Cmd::AcceptLine)
        } else {
            Some(Cmd::Insert(
                1,
                format!("\n{}", " ".repeat(continuation_indent(prefix))),
            ))
        }
    }
}

fn editor() -> rustyline::Result<DefaultEditor> {
    let config = Config::builder()
        .auto_add_history(true)
        .indent_size(INDENT_WIDTH as u8)
        .build();
    let mut editor = DefaultEditor::with_config(config)?;
    for ch in ['\r', '\n', '\t'] {
        editor.bind_sequence(
            KeyEvent::from(ch),
            EventHandler::Conditional(Box::new(Editing)),
        );
    }
    editor.bind_sequence(
        KeyEvent(KeyCode::BackTab, Modifiers::NONE),
        Cmd::Dedent(Movement::WholeLine),
    );
    Ok(editor)
}

const HELP: &str = "Commands:
  /eval          Evaluate input (default)
  /tokens        Show lexer tokens
  /parse         Show the parsed AST
  /help          Show commands and editing shortcuts
  /exit, /quit   Exit the REPL

Editing:
  Enter          Submit input or continue an unfinished entry
  Empty line     Submit an indented block
  Tab            Insert spaces to the next four-space boundary
  Shift+Tab      Remove one indentation level
  Up / Down      Navigate multiline input and session history
  Ctrl+C         Cancel the current entry
  Ctrl+D         Exit when input is empty";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuation_indents_blocks_but_not_delimiters_or_strings() {
        for (prefix, spaces) in [
            ("if true:\n    if false:", 8),
            ("fn f(\n    x: int\n):", 4),
            ("if true:\n    x = \"value:\"", 4),
            ("fn f(x:", 0),
            ("xs = [\n    1,", 4),
        ] {
            assert!(!complete(prefix), "{prefix}");
            assert_eq!(continuation_indent(prefix), spaces, "{prefix}");
        }
        assert!(complete("if true:\n    1\n    "));
        assert!(complete("f(]"));
    }
}
