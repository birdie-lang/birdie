use std::fmt::Display;
use std::io::Write;
use std::rc::Rc;

use num_bigint::Sign;
use num_integer::Integer;

use crate::ast::{BinaryOp, Expr, ExprKind, Stmt, UnaryOp};
use crate::environment::Environment;
use crate::value::Value;
use crate::{Diagnostic, Span, parse};

#[derive(Default)]
pub struct Session {
    globals: Rc<Environment>,
}

impl Session {
    pub fn with_print() -> Self {
        let session = Self::default();
        session.globals.set("print", Value::Print);
        session
    }

    /// Evaluate one entry. File execution can discard the result without formatting it.
    pub fn run(
        &self,
        source: &str,
        output: &mut dyn Write,
    ) -> Result<Option<impl Display>, Vec<Diagnostic>> {
        let (program, diagnostics) = parse(source);
        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }
        // Only file-level declarations are visible before their first execution.
        for stmt in &program.0 {
            if let Stmt::Expr(Expr {
                kind: ExprKind::Function(function),
                ..
            }) = stmt
            {
                self.globals.declare(function);
            }
        }
        Interpreter { output }
            .statements(&program.0, &self.globals)
            .map_err(|d| vec![d])
    }
}

struct Interpreter<'a> {
    output: &'a mut dyn Write,
}

// A procedure has no value. An unmatched conditional produces Birdie's None.
type EvalResult = Result<Option<Value>, Diagnostic>;

impl Interpreter<'_> {
    fn statements(&mut self, statements: &[Stmt], env: &Rc<Environment>) -> EvalResult {
        let mut result = None;
        for stmt in statements {
            result = match stmt {
                Stmt::Assign { name, value, span } => {
                    let value = self.value(value, env, span)?;
                    env.set(name, value);
                    None
                }
                Stmt::Return { value, span } => {
                    let value = self.value(value, env, span)?;
                    return Ok(Some(Value::Return(Rc::new(value))));
                }
                Stmt::Expr(expr) => self.eval(expr, env)?,
            };
            if matches!(result, Some(Value::Return(_))) {
                break;
            }
        }
        Ok(result)
    }

    fn value(
        &mut self,
        expr: &Expr,
        env: &Rc<Environment>,
        span: &Span,
    ) -> Result<Value, Diagnostic> {
        self.eval(expr, env)?
            .ok_or_else(|| Diagnostic::new("expected-value", "expected a value", span.clone()))
    }

    fn values(
        &mut self,
        exprs: &[Expr],
        env: &Rc<Environment>,
        span: &Span,
    ) -> Result<Vec<Value>, Diagnostic> {
        exprs
            .iter()
            .map(|expr| self.value(expr, env, span))
            .collect()
    }

    fn eval(&mut self, expr: &Expr, env: &Rc<Environment>) -> EvalResult {
        let span = &expr.span;
        let result = match &expr.kind {
            ExprKind::Invalid => unreachable!("programs with syntax errors are never evaluated"),
            ExprKind::Integer(n) => Value::Integer(n.clone()),
            ExprKind::Boolean(b) => Value::Boolean(*b),
            ExprKind::Variable(name) => env.get(name).ok_or_else(|| {
                Diagnostic::new(
                    "unbound-variable",
                    format!("identifier not found: {name}"),
                    span.clone(),
                )
            })?,
            ExprKind::Prefix { op, right } => {
                let right = self.value(right, env, span)?;
                match (op, right) {
                    (UnaryOp::Not, value) => Value::Boolean(!value.truthy()),
                    (UnaryOp::Neg, Value::Integer(n)) => Value::Integer(-n),
                    (UnaryOp::Neg, other) => {
                        return Err(Diagnostic::new(
                            "unknown-operator",
                            format!("unknown operator: -{}", other.ty()),
                            span.clone(),
                        ));
                    }
                }
            }
            ExprKind::Infix { left, op, right } => {
                let left = self.value(left, env, span)?;
                let right = self.value(right, env, span)?;
                binary(left, *op, right, span)?
            }
            ExprKind::If {
                branches,
                otherwise,
            } => {
                for (condition, body) in branches {
                    if self.value(condition, env, span)?.truthy() {
                        return self.statements(body, env);
                    }
                }
                if let Some(body) = otherwise {
                    return self.statements(body, env);
                }
                Value::None
            }
            ExprKind::Function(function) => {
                env.declare(function);
                return Ok(None);
            }
            ExprKind::Call { callee, args } => {
                let callee = self.value(callee, env, span)?;
                let args = self.values(args, env, span)?;
                return self.call(callee, args, span);
            }
            ExprKind::List(items) => {
                Value::List(Rc::new(self.values(items, env, span)?), Vec::new())
            }
            ExprKind::Index { list, index } => {
                let list = self.value(list, env, span)?;
                let index = self.value(index, env, span)?;
                list_index(list, index, span)?
            }
        };
        Ok(Some(result))
    }

    fn call(&mut self, callee: Value, args: Vec<Value>, span: &Span) -> EvalResult {
        match callee {
            Value::Print => {
                check_arity("print", 1, args.len(), span)?;
                writeln!(self.output, "{}", args[0]).map_err(|e| {
                    Diagnostic::new("builtin-error", format!("print: {e}"), span.clone())
                })?;
                Ok(None)
            }
            Value::Function(closure, captured) => {
                let function = &closure.function;
                check_arity(&function.name, function.parameters.len(), args.len(), span)?;
                let frame = Environment::call(&closure, args);
                let Some(result) = self.statements(&function.body, &frame)? else {
                    return Ok(None);
                };
                let mut value = match result {
                    Value::Return(inner) => Rc::unwrap_or_clone(inner),
                    value => value,
                };
                if Rc::weak_count(&frame) > 0 {
                    value.capture(&[frame]);
                }
                value.capture(&captured);
                Ok(Some(value))
            }
            other => Err(Diagnostic::new(
                "no-function",
                format!("not a function: {}", other.ty()),
                span.clone(),
            )),
        }
    }
}

fn check_arity(name: &str, expected: usize, actual: usize, span: &Span) -> Result<(), Diagnostic> {
    if actual != expected {
        return Err(Diagnostic::new(
            "argument-count-mismatch",
            format!("{name} expects {expected} arguments, but got {actual}"),
            span.clone(),
        ));
    }
    Ok(())
}

fn binary(left: Value, op: BinaryOp, right: Value, span: &Span) -> Result<Value, Diagnostic> {
    use BinaryOp::*;
    use Value::{Boolean, Integer};

    Ok(match (op, left, right) {
        (Eq, a, b) => Boolean(a.equals(&b)),
        (Ne, a, b) => Boolean(!a.equals(&b)),
        (Add, Integer(a), Integer(b)) => Integer(a + b),
        (Sub, Integer(a), Integer(b)) => Integer(a - b),
        (Mul, Integer(a), Integer(b)) => Integer(a * b),
        (Div | FloorDiv, Integer(_), Integer(b)) if b.sign() == Sign::NoSign => {
            return Err(Diagnostic::new(
                "division-by-zero",
                "division by zero",
                span.clone(),
            ));
        }
        (Div, Integer(a), Integer(b)) => Integer(a / b),
        (FloorDiv, Integer(a), Integer(b)) => Integer(a.div_floor(&b)),
        (Lt, Integer(a), Integer(b)) => Boolean(a < b),
        (Gt, Integer(a), Integer(b)) => Boolean(a > b),
        (_, a, b) => {
            let reason = if a.ty() == b.ty() {
                "unknown operator"
            } else {
                "type mismatch"
            };
            return Err(Diagnostic::new(
                "unknown-operator",
                format!("{reason}: {} {op} {}", a.ty(), b.ty()),
                span.clone(),
            ));
        }
    })
}

fn list_index(list: Value, index: Value, span: &Span) -> Result<Value, Diagnostic> {
    let Value::List(items, captured) = list else {
        return Err(Diagnostic::new(
            "unknown-operator",
            format!("index operator not supported: {}", list.ty()),
            span.clone(),
        ));
    };
    let Value::Integer(index) = index else {
        return Err(Diagnostic::new(
            "unknown-operator",
            format!("list index must be an integer, got {}", index.ty()),
            span.clone(),
        ));
    };
    let Some(item) = usize::try_from(&index).ok().and_then(|i| items.get(i)) else {
        return Err(Diagnostic::new(
            "index-out-of-bounds",
            format!(
                "list index {index} out of bounds for length {}",
                items.len()
            ),
            span.clone(),
        ));
    };
    let mut value = item.clone();
    value.capture(&captured);
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_escaping_closures_keep_a_call_alive() {
        let session = Session::default();
        let global = Rc::downgrade(&session.globals);
        let source = "\
fn make(n: int):
    fn read():
        return n
    return [read]
fn ignore(x: list):
    fn local():
        return x
    return []
a = make(4)
b = a[0]
a = 0";
        let mut out = std::io::sink();
        session.run(source, &mut out).unwrap();
        let Some(Value::Function(f, _)) = session.globals.get("b") else {
            panic!()
        };
        assert!(f.scope.upgrade().is_some());
        session.run("x = ignore(b)\nb = 0", &mut out).unwrap();
        assert!(f.scope.upgrade().is_none());
        drop(session);
        assert!(global.upgrade().is_none());
    }
}
