use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Fixture {
    entry: String,
    #[serde(default)]
    check: String,
    #[serde(default)]
    arg_adapters: Vec<String>,
    #[serde(default)]
    result_adapter: String,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    args: Vec<Value>,
    calls: Option<Vec<Call>>,
    expected: Value,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Call {
    method: String,
    args: Vec<Value>,
}

// The examples use proposed syntax. Validate their fixtures independently
// of the interpreter and optionally run each reference in a fresh process.
#[test]
fn example_fixtures() {
    let python = env::var("BIRDIE_TEST_PYTHON")
        .ok()
        .filter(|s| !s.is_empty());
    let mut examples = 0;
    let mut cases = 0;
    for entry in fs::read_dir("examples/leetcode").unwrap() {
        let dir = entry.unwrap().path();
        let bd = dir.join("solution.bd");
        let py = dir.join("solution.py");
        if !dir.is_dir() || (!bd.exists() && !py.exists()) {
            continue;
        }
        for file in [bd, py.clone()] {
            let code = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{file:?}: {e}"));
            assert!(!code.trim().is_empty(), "{file:?} is empty");
        }
        let path = dir.join("tests.json");
        let fixture: Fixture = serde_json::from_slice(&fs::read(&path).unwrap())
            .unwrap_or_else(|e| panic!("{path:?}: {e}"));
        check_fixture(&fixture, &py, python.as_deref());
        examples += 1;
        cases += fixture.cases.len();
    }
    assert!(examples > 0);
    println!("Validated {cases} cases for {examples} examples");
}

fn check_fixture(f: &Fixture, solution: &Path, python: Option<&str>) {
    assert!(!f.entry.is_empty() && !f.cases.is_empty(), "{solution:?}");
    let first = &f.cases[0];
    assert!(
        f.arg_adapters.is_empty() || f.arg_adapters.len() == first.args.len(),
        "{solution:?}"
    );
    for adapter in f.arg_adapters.iter().chain([&f.result_adapter]) {
        assert!(
            matches!(adapter.as_str(), "" | "json" | "node" | "tree"),
            "{solution:?}: {adapter}"
        );
    }
    let decoder = match (f.check.as_str(), f.entry.as_str()) {
        ("codec-round-trip", "encode") => Some("decode"),
        ("codec-round-trip", "serialize") => Some("deserialize"),
        ("codec-round-trip", _) => panic!("{solution:?}: unknown codec"),
        _ => None,
    };
    let mut names = HashSet::new();
    for case in &f.cases {
        let id = format!("{} / {}", solution.display(), case.name);
        assert!(!case.name.is_empty() && names.insert(&case.name), "{id}");
        assert_eq!(case.args.len(), first.args.len(), "{id}");
        assert_eq!(case.calls.is_some(), first.calls.is_some(), "{id}");
        if let Some(calls) = &case.calls {
            assert!(matches!(f.check.as_str(), "" | "exact"), "{id}");
            assert!(
                f.arg_adapters.is_empty() && f.result_adapter.is_empty(),
                "{id}"
            );
            assert_eq!(case.expected.as_array().unwrap().len(), calls.len(), "{id}");
            assert!(calls.iter().all(|c| !c.method.is_empty()), "{id}");
        }
        let expected = normalized(case.expected.clone(), &f.check);
        if decoder.is_some() {
            assert_eq!(case.args.len(), 1, "{id}");
            assert_eq!(normalized(case.args[0].clone(), "exact"), expected, "{id}");
        }

        let Some(python) = python else { continue };
        let request = json!({
            "entry": f.entry,
            "args": case.args,
            "calls": case.calls,
            "argAdapters": f.arg_adapters,
            "resultAdapter": if decoder.is_some() { "" } else { &f.result_adapter },
        });
        let mut actual =
            run_python(python, solution, request).unwrap_or_else(|e| panic!("{id}: {e}"));
        if let Some(entry) = decoder {
            assert!(actual.is_string(), "{id}: encoded value must be a string");
            actual = run_python(
                python,
                solution,
                json!({
                    "entry": entry, "args": [actual], "resultAdapter": f.result_adapter
                }),
            )
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        }
        assert_eq!(normalized(actual, &f.check), expected, "{id}");
    }
}

fn normalized(value: Value, check: &str) -> Value {
    match check {
        "unordered" | "unordered-groups" => {
            let Value::Array(values) = value else {
                panic!("{check} requires an array")
            };
            let inner = if check == "unordered-groups" {
                "unordered"
            } else {
                "exact"
            };
            let mut items: Vec<_> = values.into_iter().map(|v| normalized(v, inner)).collect();
            // Sorting preserves duplicates and nested group boundaries.
            items.sort_by_cached_key(Value::to_string);
            Value::Array(items)
        }
        "" | "exact" | "codec-round-trip" => match value {
            Value::Number(n) => {
                let digits = n.as_str();
                assert!(
                    !digits.contains(['.', 'e', 'E']),
                    "expected integer, got {n}"
                );
                if digits == "-0" {
                    json!(0)
                } else {
                    Value::Number(n)
                }
            }
            Value::Array(items) => {
                Value::Array(items.into_iter().map(|v| normalized(v, "exact")).collect())
            }
            Value::Object(map) => Value::Object(
                map.into_iter()
                    .map(|(k, v)| (k, normalized(v, "exact")))
                    .collect(),
            ),
            other => other,
        },
        _ => panic!("unknown check {check}"),
    }
}

fn run_python(python: &str, solution: &Path, request: Value) -> Result<Value, String> {
    let mut child = Command::new(python)
        .arg("tests/testdata/python_runner.py")
        .arg(solution)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("PYTHONUTF8", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{python}: {e}"));
    serde_json::to_writer(child.stdin.take().unwrap(), &request).unwrap();
    let output = child.wait_with_output().unwrap();
    if !output.status.success() {
        return Err(format!(
            "{}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}

#[test]
fn comparisons_preserve_exact_values_and_multiplicity() {
    for (check, left, right, equal) in [
        ("exact", "[2,1]", "[1,2]", false),
        ("unordered", "[2,1]", "[1,2]", true),
        ("unordered", "[1,2,2]", "[1,1,2]", false),
        ("unordered-groups", "[[3],[1,2]]", "[[2,1],[3]]", true),
        ("unordered-groups", "[[1,1],[2]]", "[[1],[2]]", false),
        ("unordered-groups", "[[1],[2,3]]", "[[1,2],[3]]", false),
        (
            "exact",
            "123456789012345678901234567890",
            "123456789012345678901234567891",
            false,
        ),
        ("exact", "123", "\"123\"", false),
        ("exact", "-0", "0", true),
        ("exact", r#"{"a":1,"b":2}"#, r#"{"b":2,"a":1}"#, true),
        ("exact", "\"é\"", "\"e\\u0301\"", false),
    ] {
        let key = |s| normalized(serde_json::from_str(s).unwrap(), check);
        assert_eq!(key(left) == key(right), equal, "{left} and {right}");
    }
}

#[test]
fn python_adapters_preserve_node_identity_and_method_state() {
    let Ok(python) = env::var("BIRDIE_TEST_PYTHON") else {
        return;
    };
    if python.is_empty() {
        return;
    }
    let path = env::temp_dir().join(format!("birdie-adapters-{}.py", std::process::id()));
    for (body, args, expected) in [
        ("p if p is root.left else root", json!([[2, 1, 3], 1]), ""),
        (
            "TreeNode(p.val)",
            json!([[2, 1, 3], 1]),
            "original input node",
        ),
        ("p", json!([[2, 1, 3], 4]), "node selector not found"),
        ("p", json!([[2, 1, 1], 1]), "unique integer values"),
    ] {
        fs::write(
            &path,
            format!("class Solution:\n    def select(self, root, p):\n        return {body}\n"),
        )
        .unwrap();
        let result = run_python(
            &python,
            &path,
            json!({
                "entry": "select", "argAdapters": ["tree","node"], "resultAdapter": "node", "args": args,
            }),
        );
        fs::remove_file(&path).unwrap();
        if expected.is_empty() {
            assert_eq!(result.unwrap(), 1);
        } else {
            assert!(result.unwrap_err().contains(expected));
        }
    }

    fs::write(
        &path,
        "\
class Counter:
    def __init__(self, value):
        self.value = value
    def add(self, n):
        self.value += n
    def get(self):
        return self.value
",
    )
    .unwrap();
    let get = json!({"method": "get", "args": []});
    for (calls, expected) in [
        (
            json!([{"method":"add", "args":[3]}, get]),
            json!([null, 13]),
        ),
        (json!([get]), json!([10])),
        (json!([]), json!([])),
    ] {
        let request = json!({"entry": "Counter", "args": [10], "calls": calls});
        assert_eq!(run_python(&python, &path, request).unwrap(), expected);
    }
    fs::remove_file(path).unwrap();
}
