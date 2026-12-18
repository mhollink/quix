//! Quix pointers refer to interpreter-owned storage, never actual machine
//! addresses. Rc owns a slot, RefCell permits shared mutation at runtime,
//! and Weak observes a slot without keeping it alive. No unsafe Rust needed.

use crate::ast::Type;
use crate::error::{runtime, Error, Location};
use crate::value::{require_type, Value};
use std::cell::RefCell;
use std::fmt;
use std::rc::{Rc, Weak};

#[derive(Debug)]
struct Binding {
    kind: Type,
    value: Value,
}

/// Cloning a Slot creates another name for the same mutable binding. Cloning
/// a Value is different: ordinary integers, strings and arrays are copied.
#[derive(Debug, Clone)]
pub(crate) struct Slot(Rc<RefCell<Binding>>);

impl Slot {
    pub(crate) fn new(kind: &Type, value: Value, location: Location) -> Result<Self, Error> {
        require_type(kind, &value, location)?;
        Ok(Self(Rc::new(RefCell::new(Binding {
            kind: kind.clone(),
            value,
        }))))
    }

    pub(crate) fn kind(&self) -> Type {
        self.0.borrow().kind.clone()
    }

    pub(crate) fn read(&self) -> Value {
        // Never hold a RefCell borrow while evaluating another expression.
        self.0.borrow().value.clone()
    }

    pub(crate) fn write(&self, value: Value, location: Location) -> Result<(), Error> {
        let mut binding = self.0.borrow_mut();
        require_type(&binding.kind, &value, location)?;
        binding.value = value;
        Ok(())
    }

    pub(crate) fn write_index(
        &self,
        index: i64,
        value: Value,
        location: Location,
    ) -> Result<(), Error> {
        let mut binding = self.0.borrow_mut();
        match &mut binding.value {
            Value::Array { element, items } => {
                require_type(element, &value, location)?;
                let offset = usize::try_from(index)
                    .map_err(|_| runtime(location, "array index out of bounds"))?;
                let item = items
                    .get_mut(offset)
                    .ok_or_else(|| runtime(location, "array index out of bounds"))?;
                *item = value;
                Ok(())
            }
            _ => Err(runtime(
                location,
                "indexed assignment requires an ARRAY variable",
            )),
        }
    }

    pub(crate) fn address(&self) -> Pointer {
        Pointer {
            pointee: self.kind(),
            target: Some(Rc::downgrade(&self.0)),
        }
    }
}

/// A typed, non-owning reference to a variable. Weak retains its identity
/// even after the last strong owner disappears; upgrade then returns None.
/// This gives Quix real dangling-pointer behavior without undefined behavior.
#[derive(Debug, Clone)]
pub(crate) struct Pointer {
    pointee: Type,
    target: Option<Weak<RefCell<Binding>>>,
}

impl Pointer {
    pub(crate) fn null(pointee: Type) -> Self {
        Self {
            pointee,
            target: None,
        }
    }

    pub(crate) fn kind(&self) -> Type {
        Type::Pointer(Box::new(self.pointee.clone()))
    }

    pub(crate) fn resolve(&self, location: Location) -> Result<Slot, Error> {
        self.target
            .as_ref()
            .ok_or_else(|| runtime(location, "null pointer dereference"))?
            .upgrade()
            .map(Slot)
            .ok_or_else(|| runtime(location, "dangling pointer dereference"))
    }
}

impl PartialEq for Pointer {
    fn eq(&self, other: &Self) -> bool {
        self.pointee == other.pointee
            && match (&self.target, &other.target) {
                (None, None) => true,
                (Some(left), Some(right)) => Weak::ptr_eq(left, right),
                _ => false,
            }
    }
}

impl Eq for Pointer {}

impl fmt::Display for Pointer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Deliberately do not print host addresses: identity is a language
        // concept, not a dependency on allocator or operating-system details.
        match &self.target {
            None => write!(f, "NULL"),
            Some(target) if target.strong_count() == 0 => write!(f, "DANGLING"),
            Some(_) => write!(f, "POINTER"),
        }
    }
}
