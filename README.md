# Birdie

Birdie is an experimental programming language for solving algorithmic problems, implemented in Rust.

[Try Birdie in your browser](https://birdie.jakmaz.com/playground?example=factorial) or use the [current stable Rust toolchain](https://rustup.rs/) to run it locally.

## Run Birdie

Save this program as `factorial.bd`.

```python
fn factorial(n: int) int:
    if n == 0:
        return 1
    return n * factorial(n - 1)

print(factorial(5))
```

```sh
cargo run --quiet -- run factorial.bd
```

This prints `120`. Use `cargo run --quiet` for the REPL, or pass `run -` to read from stdin. In the REPL, enter an empty line to finish a block and use `/help` for commands. The browser playground displays the final expression, so use `factorial(5)` there.

## What works today

The interpreter supports arbitrary-precision integers, booleans, assignments, conditionals, functions, recursion, lists, and indexing. Type annotations are parsed but not checked.

Read the [guide](https://birdie.jakmaz.com/docs), [language philosophy](https://birdie.jakmaz.com/docs/philosophy), or [draft specification](https://birdie.jakmaz.com/docs/specification). The [roadmap](https://birdie.jakmaz.com/docs/roadmap) covers planned work, including static type checking, type inference, built-in collections, and operation counting.

## Proposed syntax

This Two Sum sketch uses planned features, including maps and loops.

```python
fn twoSum(nums: list[int], target: int) list[int]:
    seen = map()

    for i, num in nums:
        diff = target - num

        if diff in seen:
            return [seen[diff], i]

        seen[num] = i

    return []
```

## Development

Run `cargo test` for language tests and fixture validation, or `just check` to include formatting and Clippy. To check the example solutions against Python 3.10 or later, run `BIRDIE_TEST_PYTHON=python3 cargo test --test examples`. The Birdie solutions use proposed syntax and are not executed by those checks.

To refresh the playground, install the `wasm32-unknown-unknown` target with `rustup target add wasm32-unknown-unknown` and install `wasm-bindgen-cli` at the version of `wasm-bindgen` in `Cargo.lock`. Run `bun run sync:wasm` in the sibling [website repository](https://github.com/birdie-lang/website).
