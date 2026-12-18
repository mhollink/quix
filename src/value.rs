//! Runtime values are separate from expressions: an expression such as
//! 1 + 2 is syntax, while Value::Integer(3) is the result of evaluating it.

use crate::ast::{Truth, Type};
use crate::error::{runtime, Error, Location};
use crate::memory::Pointer;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    Integer(i64),
    String(String),
    Boolean(Truth),
    Array { element: Type, items: Vec<Value> },
    Pointer(Pointer),
    Exception(Error),
}

impl Value {
    pub(crate) fn kind(&self) -> Type {
        match self {
            Self::Integer(_) => Type::Integer,
            Self::String(_) => Type::String,
            Self::Boolean(_) => Type::Boolean,
            Self::Array { element, .. } => Type::Array(Box::new(element.clone())),
            Self::Pointer(pointer) => pointer.kind(),
            Self::Exception(_) => Type::Exception,
        }
    }

    pub(crate) fn pointer(self, location: Location) -> Result<Pointer, Error> {
        match self {
            Self::Pointer(pointer) => Ok(pointer),
            _ => Err(runtime(location, "dereference requires a POINTER")),
        }
    }

    pub(crate) fn integer(self, location: Location) -> Result<i64, Error> {
        match self {
            Self::Integer(value) => Ok(value),
            _ => Err(runtime(location, "expected an integer")),
        }
    }

    pub(crate) fn index(&self, index: i64, location: Location) -> Result<Value, Error> {
        match self {
            Self::Array { items, .. } => {
                let index = usize::try_from(index)
                    .map_err(|_| runtime(location, "array index out of bounds"))?;
                items
                    .get(index)
                    .cloned()
                    .ok_or_else(|| runtime(location, "array index out of bounds"))
            }
            Self::String(value) => {
                // In Quix, arrays count from 0, but strings count from 1.
                // Rust's chars iterator prevents splitting a UTF-8 character.
                let offset = index
                    .checked_sub(1)
                    .and_then(|i| usize::try_from(i).ok())
                    .ok_or_else(|| runtime(location, "string index out of bounds (one-based)"))?;
                value
                    .chars()
                    .nth(offset)
                    .map(|c| Value::String(c.to_string()))
                    .ok_or_else(|| runtime(location, "string index out of bounds (one-based)"))
            }
            _ => Err(runtime(location, "only arrays and strings can be indexed")),
        }
    }

    pub(crate) fn length(&self, location: Location) -> Result<Value, Error> {
        let length = match self {
            Self::Array { items, .. } => items.len(),
            Self::String(value) => value.chars().count(),
            _ => return Err(runtime(location, "LENGTH requires an array or string")),
        };
        i64::try_from(length)
            .map(Value::Integer)
            .map_err(|_| runtime(location, "length exceeds INTEGER range"))
    }

    /// PERHAPS is a valid value, but not permission to guess which branch runs.
    pub(crate) fn condition(self, location: Location) -> Result<bool, Error> {
        match self {
            Self::Boolean(Truth::Yes) => Ok(true),
            Self::Boolean(Truth::No) => Ok(false),
            Self::Boolean(Truth::Perhaps) => Err(runtime(location, "PERHAPS is not a decision")),
            _ => Err(runtime(location, "expected a BOOLEAN condition")),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(value) => write!(f, "{value}"),
            Self::String(value) => write!(f, "{value}"),
            Self::Boolean(Truth::Yes) => write!(f, "YES"),
            Self::Boolean(Truth::No) => write!(f, "NO"),
            Self::Boolean(Truth::Perhaps) => write!(f, "PERHAPS"),
            Self::Pointer(pointer) => write!(f, "{pointer}"),
            Self::Exception(error) => write!(f, "{error}"),
            Self::Array { items, .. } => {
                write!(f, "[")?;
                for (index, item) in items.iter().enumerate() {
                    if index != 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{item}")?;
                }
                write!(f, "]")
            }
        }
    }
}

/// Centralize exact type checking for assignments, values and function calls.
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
