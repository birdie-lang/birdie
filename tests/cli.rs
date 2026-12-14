use std::io::Write;
use std::process::{Command, Stdio};

fn birdie(args: &[&str], input: &str) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_birdie"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    (
        result.status.code().unwrap(),
        String::from_utf8(result.stdout).unwrap(),
        String::from_utf8(result.stderr).unwrap(),
    )
}

#[test]
fn file_execution_prints_only_explicit_output() {
    let file = std::env::temp_dir().join(format!("birdie-{}.bd", std::process::id()));
    std::fs::write(
        &file,
        "fn add(a: int, b: int):\n    return a + b\nprint(add(1, 2))\n42",
    )
    .unwrap();
    let result = birdie(&["run", file.to_str().unwrap()], "");
    std::fs::remove_file(file).unwrap();
    assert_eq!(result, (0, "3\n".into(), String::new()));
    assert_eq!(
        birdie(&["run", "-"], "1 + 2"),
        (0, String::new(), String::new())
    );
}

#[test]
fn parse_errors_prevent_execution_and_runtime_errors_preserve_output() {
    for (input, output, error) in [
        ("print(1)\nx =\n", "", "expected-expression"),
        ("print(1)\n1 // 0", "1\n", "division-by-zero"),
        ("print()", "", "argument-count-mismatch"),
        ("print(1) + 2", "1\n", "expected-value"),
    ] {
        let (status, stdout, stderr) = birdie(&["run", "-"], input);
        assert_eq!((status, stdout.as_str()), (1, output));
        assert!(stderr.starts_with(&format!("error[{error}]")), "{stderr}");
        assert!(stderr.contains("--> <stdin>:") && stderr.contains('^'));
        assert!(!stderr.contains('\x1b'));
    }
}

#[test]
fn repl_preserves_state_and_modes_across_entries() {
    for (input, expected) in [
        (
            "x = 5\n/parse\nx = 2 + 3\n/eval\nx\n/quit\n0",
            "> > parse> x = (2 + 3)\nparse> > 5\n> Goodbye!\n",
        ),
        (
            "fn f(x: int):\n    return x + 1\n\nf(\n3\n)\n",
            "> | | > | | 4\n> ",
        ),
        ("[1,\n2,\n][1]\n", "> | | 2\n> "),
        (
            "/tokens\n1\n/exit\n",
            "> tokens> {Type:INT Literal:1 Span:{Start:0 End:1}}\ntokens> Goodbye!\n",
        ),
        ("if true:\n    23", "> | 23\n"),
        (
            "/parse\n/foo(\n1+2\n",
            "> parse> Unknown command \"/foo(\". Use /help for commands.\nparse> (1 + 2)\nparse> ",
        ),
    ] {
        assert_eq!(
            birdie(&[], input),
            (0, expected.to_owned(), String::new()),
            "{input}"
        );
    }
}

#[test]
fn repl_resumes_after_errors_and_rejects_unclosed_delimiters_at_eof() {
    let (_, output, _) = birdie(&["repl"], "x = 3\nx = 1 // 0\nx\n/tokens\n(\n@\n(\n1");
    assert!(output.contains("error[division-by-zero]"));
    assert!(output.contains("> 3\n> tokens> | "));
    assert!(output.contains("error[unexpected-character]"));
    assert!(output.contains("error[unexpected-eof]"));
    assert!(output.contains("--> <repl>:2:2"));
    assert!(!output.contains("Type:INT"));
}

#[test]
fn shell_completions_filter_commands_and_birdie_files() {
    for (args, expected) in [
        (vec!["__completeNoDesc", "r"], "repl\nrun\n:4\n"),
        (vec!["__complete", "run", "file"], "bd\n:8\n"),
        (
            vec!["__complete", "run", "--h"],
            "--help\thelp for run\n:4\n",
        ),
    ] {
        let (status, out, _) = birdie(&args, "");
        assert_eq!(status, 0);
        assert_eq!(out, expected);
    }
}
