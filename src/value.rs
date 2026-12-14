use std::fmt::{self, Display, Formatter};
use std::rc::{Rc, Weak};

use num_bigint::BigInt;

use crate::ast::write_items;
use crate::environment::{Closure, Environment};

#[derive(Clone)]
pub(crate) enum Value {
    Integer(BigInt),
    Boolean(bool),
    None,
    List(Rc<Vec<Value>>, Vec<Rc<Environment>>),
    Function(Rc<Closure>, Vec<Rc<Environment>>),
    Print,
    Return(Rc<Value>),
}

impl Value {
    pub fn ty(&self) -> &'static str {
        match self {
            Self::Integer(_) => "INTEGER",
            Self::Boolean(_) => "BOOLEAN",
            Self::None => "NONE",
            Self::List(..) => "ARRAY",
            Self::Function(..) => "FUNCTION",
            Self::Print => "BUILTIN",
            Self::Return(_) => "RETURN_VALUE",
        }
    }

    pub fn truthy(&self) -> bool {
        !matches!(self, Self::None | Self::Boolean(false))
    }

    pub fn equals(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::Boolean(a), Self::Boolean(b)) => a == b,
            (Self::None, Self::None) | (Self::Print, Self::Print) => true,
            (Self::List(a, _), Self::List(b, _)) => Rc::ptr_eq(a, b),
            (Self::Function(a, _), Self::Function(b, _)) => Rc::ptr_eq(a, b),
            (Self::Return(a), Self::Return(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    // Follow owned values only. Links back into the defining scope are weak.
    pub fn references(&self, scope: &Weak<Environment>) -> bool {
        match self {
            Self::Function(closure, saved) => {
                closure.scope.ptr_eq(scope) || saved.iter().any(|env| env.references(scope))
            }
            Self::List(items, saved) => {
                items.iter().any(|v| v.references(scope))
                    || saved.iter().any(|env| env.references(scope))
            }
            Self::Return(value) => value.references(scope),
            _ => false,
        }
    }

    // Only a return can move a nested function outside its defining call.
    // The escaping value owns the finished scopes. Bindings inside them
    // retain only weak links back, even for recursion and aliases in lists.
    pub fn capture(&mut self, frames: &[Rc<Environment>]) {
        if !frames
            .iter()
            .any(|env| self.references(&Rc::downgrade(env)))
        {
            return;
        }
        let saved = match self {
            Self::Function(_, saved) | Self::List(_, saved) => saved,
            Self::Return(value) => return Rc::make_mut(value).capture(frames),
            _ => return,
        };
        for frame in frames {
            if !saved.iter().any(|other| Rc::ptr_eq(frame, other)) {
                saved.push(frame.clone());
            }
        }
    }
}

impl Display for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(n) => write!(f, "{n}"),
            Self::Boolean(b) => write!(f, "{b}"),
            Self::None => f.write_str("None"),
            Self::List(items, _) => {
                f.write_str("[")?;
                write_items(f, items)?;
                f.write_str("]")
            }
            Self::Function(closure, _) => write!(f, "{}", closure.function),
            Self::Print => f.write_str("builtin function"),
            Self::Return(value) => write!(f, "{value}"),
        }
    }
}
