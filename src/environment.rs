use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use crate::ast::Function;
use crate::value::Value;

#[derive(Default)]
pub(crate) struct Environment {
    bindings: RefCell<HashMap<String, Value>>,
    parent: Option<Weak<Environment>>,
}

pub(crate) struct Closure {
    pub function: Rc<Function>,
    pub scope: Weak<Environment>,
}

impl Environment {
    pub fn call(closure: &Closure, args: Vec<Value>) -> Rc<Self> {
        let bindings = closure
            .function
            .parameters
            .iter()
            .map(|param| param.name.clone())
            .zip(args)
            .collect();
        Rc::new(Self {
            bindings: RefCell::new(bindings),
            parent: Some(closure.scope.clone()),
        })
    }

    pub fn references(&self, scope: &Weak<Self>) -> bool {
        self.parent.as_ref().is_some_and(|p| p.ptr_eq(scope))
            || self.bindings.borrow().values().any(|v| v.references(scope))
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        if let Some(value) = self.bindings.borrow().get(name) {
            return Some(value.clone());
        }
        self.parent.as_ref()?.upgrade()?.get(name)
    }

    pub fn set(&self, name: &str, value: Value) {
        self.bindings.borrow_mut().insert(name.to_owned(), value);
    }

    pub fn declare(self: &Rc<Self>, function: &Rc<Function>) {
        // A function can be stored in its own scope, even through an alias or list.
        let closure = Closure {
            function: function.clone(),
            scope: Rc::downgrade(self),
        };
        self.set(
            &function.name,
            Value::Function(Rc::new(closure), Vec::new()),
        );
    }
}
