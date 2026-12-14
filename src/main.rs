mod cli;
mod repl;

use std::env;
use std::fs;
use std::io::{self, IsTerminal, Read};
use std::process::ExitCode;

use birdie::{Diagnostic, Session};

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    match execute(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn execute(args: &[String]) -> Result<(), String> {
    let command = args.first().map_or("", String::as_str);
    if matches!(command, "__complete" | "__completeNoDesc") {
        let words: Vec<_> = args[1..].iter().map(String::as_str).collect();
        cli::complete(&words, command == "__complete");
        return Ok(());
    }

    let mut positional = Vec::new();
    let mut flags = true;
    let mut descriptions = true;
    for arg in args.iter().map(String::as_str) {
        if flags && arg == "--" {
            flags = false;
        } else if flags && matches!(arg, "-h" | "--help") {
            println!("{}", cli::help(&positional));
            return Ok(());
        } else if flags && matches!(arg, "-v" | "--version") && positional.is_empty() {
            println!("birdie version dev");
            return Ok(());
        } else if flags
            && matches!(
                positional.as_slice(),
                ["completion", "bash" | "zsh" | "fish" | "powershell"]
            )
            && arg == "--no-descriptions"
        {
            descriptions = false;
        } else if flags && arg.starts_with("--") {
            return Err(format!("unknown flag: {}", arg.split('=').next().unwrap()));
        } else if flags && arg.starts_with('-') && arg != "-" {
            let flag = arg.chars().nth(1).unwrap();
            return Err(format!("unknown shorthand flag: '{flag}' in {arg}"));
        } else {
            positional.push(arg);
        }
    }

    match positional.as_slice() {
        [] | ["repl"] => repl::start(),
        ["repl", other, ..] => {
            return Err(format!("unknown command {other:?} for \"birdie repl\""));
        }
        ["run", path] => return run(path),
        ["run", rest @ ..] => {
            return Err(format!(
                "accepts 1 arg(s), received {}\nUsage: birdie run <file> [flags]",
                rest.len()
            ));
        }
        ["help", path @ ..] => println!("{}", cli::help(path)),
        ["completion", shell, extra, ..] => {
            return Err(format!(
                "unknown command {extra:?} for \"birdie completion {shell}\""
            ));
        }
        ["completion", shell] => println!("{}", cli::completion(shell, descriptions)),
        ["completion"] => println!("{}", cli::help(&positional)),
        [other, ..] => return Err(format!("unknown command {other:?} for \"birdie\"")),
    }
    Ok(())
}

fn run(path: &str) -> Result<(), String> {
    let (name, source) = if path == "-" {
        let mut source = String::new();
        io::stdin()
            .read_to_string(&mut source)
            .map_err(|e| format!("read source: {e}"))?;
        ("<stdin>", source)
    } else {
        let source = fs::read_to_string(path).map_err(|e| {
            let action = if e.kind() == io::ErrorKind::IsADirectory {
                "read"
            } else {
                "open"
            };
            let message = e.to_string();
            let reason = message.split(" (os error").next().unwrap().to_lowercase();
            format!("read source: {action} {path}: {reason}")
        })?;
        (path, source)
    };
    Session::with_print()
        .run(&source, &mut io::stdout())
        .map(|_| ())
        .map_err(|errors| diagnostics(name, &source, errors, io::stderr().is_terminal()))
}

fn diagnostics(name: &str, source: &str, mut errors: Vec<Diagnostic>, terminal: bool) -> String {
    let color = terminal
        && env::var("TERM").as_deref() != Ok("dumb")
        && env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
    errors.sort_by_key(|d| d.span.start);
    errors
        .iter()
        .map(|d| d.render(name, source, color))
        .collect::<Vec<_>>()
        .join("\n")
}
