use birdie::{Diagnostic, TokenKind::*, lex, parse};

#[test]
fn indentation_ignores_blank_lines_and_delimited_expressions() {
    let source = "if a:\n    if b:\n  \n        f(\n  [1, 2],\n  {3: 4})\nx\n";
    let (tokens, errors) = lex(source);
    assert!(errors.is_empty());
    assert_eq!(
        tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
        [
            If, Identifier, Colon, Eol, Indent, If, Identifier, Colon, Eol, Indent, Identifier,
            LParen, LBracket, Integer, Comma, Integer, RBracket, Comma, LBrace, Integer, Colon,
            Integer, RBrace, RParen, Eol, Dedent, Dedent, Identifier, Eol, Eof
        ]
    );
    let (tokens, errors) = lex("if x:\n    \"é[(\"");
    assert!(errors.is_empty());
    assert_eq!(tokens[4].span, 10..10);
    assert_eq!(tokens[5].text, "é[(");
    assert_eq!(tokens[5].span, 10..16);
    assert_eq!(tokens[6].kind, Dedent);
    assert_eq!(tokens[6].span, 16..16);
}

#[test]
fn indentation_errors_do_not_hide_following_lines() {
    for (whitespace, code, span) in [
        ("  ", "invalid-indentation", 6..8),
        ("        ", "invalid-indentation", 6..14),
        (" \t ", "tabs-in-indentation", 7..8),
    ] {
        let input = format!("if x:\n{whitespace}1\nafter");
        let (tokens, errors) = lex(&input);
        assert_eq!(errors.len(), 1);
        assert_eq!((errors[0].code, &errors[0].span), (code, &span));
        assert!(tokens.iter().any(|t| t.text == "after"));
    }
}

#[test]
fn pratt_precedence_and_parse_mode_formatting() {
    let function = "fn choose(x: bool) int:\n    if x:\n        return 1\n    else if false:\n        return 2\n    else:\n        return 3";
    for (input, expected) in [
        ("x = 010\nx + 2 * 3 - 1", "x = 8((x + (2 * 3)) - 1)"),
        ("-a[1 + 2] * f(3)[0]", "((-(a[(1 + 2)])) * (f(3)[0]))"),
        ("!!x == 1 < 2 != false", "(((!(!x)) == (1 < 2)) != false)"),
        ("12 / 3 // 2 * 4", "(((12 / 3) // 2) * 4)"),
        ("[\n    [], [3,],\n]", "[[], [3]]"),
        (function, function),
    ] {
        let (program, errors) = parse(input);
        assert!(errors.is_empty(), "{input}: {errors:?}");
        assert_eq!(program.to_string(), expected);
    }
}

#[test]
fn syntax_errors_recover_at_statement_boundaries() {
    for (input, code, span) in [
        ("x = 1 +", "expected-expression", 7..8),
        ("x = * 2", "expected-expression", 4..5),
        ("nums[]", "expected-expression", 5..6),
        ("f(1,)", "expected-expression", 4..5),
        ("1 + 2 = 3", "invalid-assignment-target", 0..5),
        ("08", "invalid-integer", 0..2),
        ("x = é", "unexpected-character", 4..6),
        ("(1 + 2)", "expected-expression", 0..1),
        ("if true", "unexpected-token", 7..8),
    ] {
        let (program, errors) = parse(&format!("{input}\ny = 3"));
        assert_eq!(errors.len(), 1, "{input}: {errors:?}");
        assert_eq!((errors[0].code, &errors[0].span), (code, &span), "{input}");
        assert_eq!(program.to_string(), "y = 3");
    }
    let (_, errors) = parse("x =\n@\n[1, 2");
    assert_eq!(
        errors,
        [
            Diagnostic::new("unexpected-character", "unexpected character \"@\"", 4..5),
            Diagnostic::new(
                "expected-expression",
                "expected an expression, found end of line",
                3..4
            ),
            Diagnostic::new(
                "unexpected-token",
                "expected \"]\", found end of input",
                11..11
            ),
        ]
    );
}

#[test]
fn diagnostic_columns_count_characters_and_expand_tabs_in_the_marker() {
    for (source, span, expected) in [
        ("é @", 3..4, "1:3\n  |\n1 | é @\n  |   ^"),
        (" \tx", 1..2, "1:2\n  |\n1 |     x\n  |  ^^^"),
        ("one\r\ntwo", 1..7, "1:2\n  |\n1 | one\n  |  ^^"),
        ("a\n", 2..2, "2:1\n  |\n2 | \n  | ^"),
    ] {
        let d = Diagnostic::new("expected-expression", "missing", span);
        assert_eq!(
            d.render("test", source, false),
            format!("error[expected-expression]: missing\n --> test:{expected}")
        );
    }
}

#[test]
fn malformed_prefix_checks_the_surrounding_delimiter() {
    let (_, errors) = parse("[!]");
    assert_eq!(
        errors,
        [
            Diagnostic::new(
                "expected-expression",
                "expected an expression, found \"]\"",
                2..3
            ),
            Diagnostic::new(
                "unexpected-token",
                "expected \"]\", found end of input",
                3..3
            ),
        ]
    );
}

#[test]
fn unicode_diagnostics_keep_byte_offsets_and_printable_marks() {
    let (_, errors) = lex("é\u{301}\u{200d}");
    assert_eq!(
        errors,
        [
            Diagnostic::new("unexpected-character", "unexpected character \"é\"", 0..2),
            Diagnostic::new(
                "unexpected-character",
                "unexpected character \"\u{301}\"",
                2..4
            ),
            Diagnostic::new(
                "unexpected-character",
                "unexpected character \"\\u200d\"",
                4..7
            ),
        ]
    );
}
