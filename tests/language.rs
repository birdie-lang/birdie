use birdie::{Diagnostic, Session};

fn evaluate(input: &str) -> String {
    Session::default()
        .run(input, &mut std::io::sink())
        .unwrap()
        .expect("expression should produce a value")
        .to_string()
}

#[test]
fn arithmetic_and_comparisons() {
    for (input, expected) in [
        ("[5 + 2 * 10, 20 - 5 - 3, 50 // 5 // 2]", "[25, 12, 5]"),
        ("[-7 / 2, 7 / -2, -7 / -2]", "[-3, -3, 3]"),
        (
            "[7 // 2, -7 // 2, 7 // -2, -7 // -2, -4 // 2]",
            "[3, -4, -4, 3, -2]",
        ),
        ("9223372036854775807 + 1", "9223372036854775808"),
        ("-9223372036854775808 // -1", "9223372036854775808"),
        ("-9223372036854775808 - 1", "-9223372036854775809"),
        (
            "9223372036854775808 * 9223372036854775808",
            "85070591730234615865843651857942052864",
        ),
        ("-18446744073709551617 // 2", "-9223372036854775809"),
        ("-18446744073709551617 / 2", "-9223372036854775808"),
        ("-9223372036854775808 > -9223372036854775809", "true"),
        (
            "[!false, true != false, 1 == true, 1 < 2 == !false]",
            "[true, true, false, true]",
        ),
        ("[!0, ![], !true]", "[false, false, false]"),
        (
            "a = [1]\nb = a\n[a == b, a == [1], [] != []]",
            "[true, false, true]",
        ),
        (
            "\
rows = [[10, 20], [30]]
rows[0][9223372036854775808 - 9223372036854775807]",
            "20",
        ),
    ] {
        assert_eq!(evaluate(input), expected, "{input}");
    }
}

#[test]
fn branches_calls_and_returns() {
    for (input, expected) in [
        ("if false:\n    1 // 0", "None"),
        (
            "\
if false:
    0
else if 2 < 3:
    x = 4
else if missing:
    0
x + 1",
            "5",
        ),
        ("if false:\n    missing\nelse:\n    5", "5"),
        (
            "answer = twice(4)\nfn twice(x: int):\n    x * 2\nanswer",
            "8",
        ),
        (
            "\
x = 10
fn read():
    return x
fn call(x: int):
    return read()
call(20)",
            "10",
        ),
        (
            "\
fn fact(n: int) int:
    if n == 0:
        return 1
    return n * fact(n - 1)
fact(20)",
            "2432902008176640000",
        ),
        (
            "\
fn inner():
    if true:
        if true:
            return 7
        missing
    return 9
fn outer():
    return inner() + 1
outer() + 1",
            "9",
        ),
        (
            "\
fn even(n: int):
    if n == 0:
        return true
    return odd(n - 1)
fn odd(n: int):
    return !even(n)
even(8)",
            "true",
        ),
        (
            "fn f():\n    return 1\nalias = f\n[alias == f, f != f]",
            "[true, false]",
        ),
        ("return 23\nmissing", "23"),
    ] {
        assert_eq!(evaluate(input), expected, "{input}");
    }
}

#[test]
fn closures_capture_bindings_and_survive_their_call() {
    let source = "\
fn make(n: int):
    fn read(i: int):
        if i > 0:
            return read(i - 1)
        return n + offset
    n = n + 1
    return [read, read]
offset = 1
a = make(4)
b = make(9)
offset = 5";
    let session = Session::default();
    let mut out = Vec::new();
    session.run(source, &mut out).unwrap();
    let result = session.run("[a[0](3), b[1](0), a[0] == a[1], a[0] == b[0]]", &mut out);
    assert_eq!(
        result.unwrap().unwrap().to_string(),
        "[10, 15, true, false]"
    );
}

#[test]
fn callbacks_can_escape_through_another_functions_scope() {
    let source = "\
fn wrap(f: function):
    fn holder():
        return f
    return holder
fn outer(n: int):
    fn read():
        return n
    return wrap(read)
outer(7)()()";
    assert_eq!(evaluate(source), "7");
}

#[test]
fn errors_stop_at_the_first_failing_operand() {
    for (input, code, span, message) in [
        (
            "5 + true",
            "unknown-operator",
            2..3,
            "type mismatch: INTEGER + BOOLEAN",
        ),
        (
            "1 + true * false",
            "unknown-operator",
            9..10,
            "unknown operator: BOOLEAN * BOOLEAN",
        ),
        (
            "-true",
            "unknown-operator",
            0..1,
            "unknown operator: -BOOLEAN",
        ),
        ("x = x", "unbound-variable", 4..5, "identifier not found: x"),
        (
            "missing[1 // 0]",
            "unbound-variable",
            0..7,
            "identifier not found: missing",
        ),
        (
            "[1, 2 // 0, missing]",
            "division-by-zero",
            6..8,
            "division by zero",
        ),
        ("[10][1 / 0]", "division-by-zero", 7..8, "division by zero"),
        (
            "1[0]",
            "unknown-operator",
            1..2,
            "index operator not supported: INTEGER",
        ),
        (
            "[10][false]",
            "unknown-operator",
            4..5,
            "list index must be an integer, got BOOLEAN",
        ),
        (
            "[10][-1]",
            "index-out-of-bounds",
            4..5,
            "list index -1 out of bounds for length 1",
        ),
        (
            "[10][18446744073709551616]",
            "index-out-of-bounds",
            4..5,
            "list index 18446744073709551616 out of bounds for length 1",
        ),
        ("1(1 // 0)", "division-by-zero", 4..6, "division by zero"),
        ("1()", "no-function", 1..2, "not a function: INTEGER"),
        (
            "fn f(a: int):\n    a\nf()",
            "argument-count-mismatch",
            21..22,
            "f expects 1 arguments, but got 0",
        ),
        (
            "fn f():\n    return 1 // 0\nf()",
            "division-by-zero",
            21..23,
            "division by zero",
        ),
        (
            "fn f():\n    return g()\n    fn g():\n        1\nf()",
            "unbound-variable",
            19..20,
            "identifier not found: g",
        ),
    ] {
        let errors = Session::default()
            .run(input, &mut Vec::new())
            .err()
            .unwrap();
        assert_eq!(errors, [Diagnostic::new(code, message, span)], "{input}");
    }
}

#[test]
fn failed_assignments_preserve_bindings_and_earlier_effects() {
    let session = Session::with_print();
    let mut out = Vec::new();
    session
        .run("x = 9223372036854775808\ny = x\nx = -x", &mut out)
        .unwrap();
    let errors = session.run("x = print(1)\ny = 0", &mut out).err().unwrap();
    assert_eq!(
        errors,
        [Diagnostic::new("expected-value", "expected a value", 0..1)]
    );
    assert_eq!(out, b"1\n");
    let result = session.run("[x, y]", &mut out).unwrap();
    assert_eq!(
        result.unwrap().to_string(),
        "[-9223372036854775808, 9223372036854775808]"
    );
}
