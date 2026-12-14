use std::fmt::{self, Display, Formatter};
use std::rc::Rc;

use num_bigint::BigInt;

use crate::Span;

#[derive(Debug)]
pub struct Program(pub(crate) Vec<Stmt>);

#[derive(Debug)]
pub(crate) enum Stmt {
    Assign {
        name: String,
        value: Expr,
        span: Span,
    },
    Return {
        value: Expr,
        span: Span,
    },
    Expr(Expr),
}

#[derive(Debug)]
pub(crate) struct Function {
    pub name: String,
    pub parameters: Vec<Parameter>,
    pub return_type: Option<String>,
    pub body: Vec<Stmt>,
}

#[derive(Debug)]
pub(crate) struct Parameter {
    pub name: String,
    pub ty: String,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Eq,
    Ne,
    Lt,
    Gt,
}

#[derive(Debug)]
pub(crate) struct Expr {
    pub kind: ExprKind,
    /// The token responsible for runtime errors, e.g. the operator or opening bracket.
    pub span: Span,
}

#[derive(Debug)]
pub(crate) enum ExprKind {
    Invalid,
    Integer(BigInt),
    Boolean(bool),
    Variable(String),
    Prefix {
        op: UnaryOp,
        right: Box<Expr>,
    },
    Infix {
        left: Box<Expr>,
        op: BinaryOp,
        right: Box<Expr>,
    },
    If {
        branches: Vec<(Expr, Vec<Stmt>)>,
        otherwise: Option<Vec<Stmt>>,
    },
    Function(Rc<Function>),
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    List(Vec<Expr>),
    Index {
        list: Box<Expr>,
        index: Box<Expr>,
    },
}

impl Display for BinaryOp {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::FloorDiv => "//",
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Lt => "<",
            Self::Gt => ">",
        })
    }
}

impl Display for Program {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for stmt in &self.0 {
            write!(f, "{stmt}")?;
        }
        Ok(())
    }
}

impl Display for Stmt {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Assign { name, value, .. } => write!(f, "{name} = {value}"),
            Self::Return { value, .. } => write!(f, "return {value}"),
            Self::Expr(expr) => write!(f, "{expr}"),
        }
    }
}

fn write_block(f: &mut Formatter<'_>, body: &[Stmt]) -> fmt::Result {
    for stmt in body {
        write!(f, "\n    {}", stmt.to_string().replace('\n', "\n    "))?;
    }
    Ok(())
}

pub(crate) fn write_items(f: &mut Formatter<'_>, items: &[impl Display]) -> fmt::Result {
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            f.write_str(", ")?;
        }
        write!(f, "{item}")?;
    }
    Ok(())
}

impl Display for Parameter {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.ty)
    }
}

impl Display for Function {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "fn {}(", self.name)?;
        write_items(f, &self.parameters)?;
        f.write_str(")")?;
        if let Some(ty) = &self.return_type {
            write!(f, " {ty}")?;
        }
        f.write_str(":")?;
        write_block(f, &self.body)
    }
}

impl Display for Expr {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.kind {
            ExprKind::Invalid => Ok(()),
            ExprKind::Integer(value) => write!(f, "{value}"),
            ExprKind::Boolean(value) => write!(f, "{value}"),
            ExprKind::Variable(name) => f.write_str(name),
            ExprKind::Prefix { op, right } => {
                let symbol = match op {
                    UnaryOp::Neg => "-",
                    UnaryOp::Not => "!",
                };
                write!(f, "({symbol}{right})")
            }
            ExprKind::Infix { left, op, right } => write!(f, "({left} {op} {right})"),
            ExprKind::If {
                branches,
                otherwise,
            } => {
                for (i, (condition, body)) in branches.iter().enumerate() {
                    if i > 0 {
                        f.write_str("\nelse ")?;
                    }
                    write!(f, "if {condition}:")?;
                    write_block(f, body)?;
                }
                if let Some(body) = otherwise {
                    f.write_str("\nelse:")?;
                    write_block(f, body)?;
                }
                Ok(())
            }
            ExprKind::Function(function) => write!(f, "{function}"),
            ExprKind::Call { callee, args } => {
                write!(f, "{callee}(")?;
                write_items(f, args)?;
                f.write_str(")")
            }
            ExprKind::List(items) => {
                f.write_str("[")?;
                write_items(f, items)?;
                f.write_str("]")
            }
            ExprKind::Index { list, index } => write!(f, "({list}[{index}])"),
        }
    }
}
