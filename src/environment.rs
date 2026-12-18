//! A stack of lexical scopes. Every nested block gets its own frame, so local
//! declarations do not leak and loop iterations can declare the same name.
//! Assignments search outward, but declarations only inspect the current frame.

use crate::ast::Type;
use crate::error::{Error, Location, Phase};
use crate::value::Value;
use std::collections::HashMap;

struct Binding {
    kind: Type,
    value: Value,
}

pub(crate) struct Environment {
    scopes: Vec<HashMap<String, Binding>>,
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
        // A root frame is an internal invariant. The interpreter pushes and
        // pops in pairs, even when execution returns an error.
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
        let scope = self.scopes.last_mut().expect("root scope");
        if scope.contains_key(name) {
            return Err(runtime(
                location,
                format!("variable ${name} has already been declared"),
            ));
        }
        require_type(kind, &value, location)?;
        scope.insert(
            name.to_owned(),
            Binding {
                kind: kind.clone(),
                value,
            },
        );
        Ok(())
    }

    pub(crate) fn get(&self, name: &str, location: Location) -> Result<Value, Error> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .map(|binding| binding.value.clone())
            .ok_or_else(|| runtime(location, format!("variable ${name} has not been declared")))
    }

    pub(crate) fn set(
        &mut self,
        name: &str,
        value: Value,
        location: Location,
    ) -> Result<(), Error> {
        let binding = self
            .scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
            .ok_or_else(|| runtime(location, format!("variable ${name} has not been declared")))?;
        require_type(&binding.kind, &value, location)?;
        binding.value = value;
        Ok(())
    }

    /// Mutate a single array element in the nearest visible binding. The
    /// binding retains its declared element type even when the array is empty.
    pub(crate) fn set_index(
        &mut self,
        name: &str,
        index: i64,
        value: Value,
        location: Location,
    ) -> Result<(), Error> {
        let binding = self
            .scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
            .ok_or_else(|| runtime(location, format!("variable ${name} has not been declared")))?;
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
}

pub(crate) fn require_type(kind: &Type, value: &Value, location: Location) -> Result<(), Error> {
    if value.kind() == *kind {
        Ok(())
    } else {
        Err(runtime(
            location,
            format!("expected {kind:?}, found {:?}", value.kind()),
        ))
    }
}

pub(crate) fn runtime(location: Location, message: impl Into<String>) -> Error {
    Error::new(Phase::Runtime, location, message)
}
