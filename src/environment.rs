//! A stack of lexical scopes. Scopes now map names to storage slots rather
//! than storing values directly. A normal declaration owns a new slot; a
//! reference parameter owns another handle to an existing slot.

use crate::ast::Type;
use crate::error::{runtime, Error, Location};
use crate::memory::Slot;
use crate::value::Value;
use std::collections::HashMap;

pub(crate) struct Environment {
    scopes: Vec<HashMap<String, Slot>>,
}

impl Environment {
    pub(crate) fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }

    pub(crate) fn push(&mut self) {
        self.scopes.push(HashMap::new());
    }

    pub(crate) fn pop(&mut self) {
        // Dropping a scope releases its strong references. Weak pointers to
        // slots with no other owners become dangling automatically.
        assert!(self.scopes.len() > 1);
        self.scopes.pop();
    }

    pub(crate) fn declare(
        &mut self,
        name: &str,
        kind: &Type,
        value: Value,
        location: Location,
    ) -> Result<(), Error> {
        let slot = Slot::new(kind, value, location)?;
        self.insert(name, slot, location)
    }

    pub(crate) fn alias(
        &mut self,
        name: &str,
        expected: &Type,
        slot: Slot,
        location: Location,
    ) -> Result<(), Error> {
        if slot.kind() != *expected {
            return Err(runtime(
                location,
                format!("reference parameter ${name} requires {expected:?}"),
            ));
        }
        self.insert(name, slot, location)
    }

    fn insert(&mut self, name: &str, slot: Slot, location: Location) -> Result<(), Error> {
        let scope = self.scopes.last_mut().expect("root scope");
        if scope.contains_key(name) {
            return Err(runtime(
                location,
                format!("variable ${name} has already been declared"),
            ));
        }
        scope.insert(name.to_owned(), slot);
        Ok(())
    }

    pub(crate) fn slot(&self, name: &str, location: Location) -> Result<Slot, Error> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .cloned()
            .ok_or_else(|| runtime(location, format!("variable ${name} has not been declared")))
    }

    pub(crate) fn get(&self, name: &str, location: Location) -> Result<Value, Error> {
        Ok(self.slot(name, location)?.read())
    }

    pub(crate) fn set(&self, name: &str, value: Value, location: Location) -> Result<(), Error> {
        self.slot(name, location)?.write(value, location)
    }
}
