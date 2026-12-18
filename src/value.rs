//! Runtime values are separate from expressions: an expression such as
//! 1 + 2 is syntax, while Value::Integer(3) is the result of evaluating it.

use crate::ast::{Truth, Type};
use crate::environment::runtime;
use crate::error::{Error, Location};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    Integer(i64),
    String(String),
    Boolean(Truth),
}

impl Value {
    pub(crate) fn kind(&self) -> Type {
        match self {
            Self::Integer(_) => Type::Integer,
            Self::String(_) => Type::String,
            Self::Boolean(_) => Type::Boolean,
        }
    }

    pub(crate) fn integer(self, location: Location) -> Result<i64, Error> {
        match self {
            Self::Integer(value) => Ok(value),
            _ => Err(runtime(location, "expected an integer")),
        }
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
        }
    }
}
