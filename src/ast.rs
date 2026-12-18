//! The abstract syntax tree (AST) describes *what* a program means without
//! deciding how to execute it. Keeping this separate from tokens means the
//! interpreter never has to know about line numbers, semicolons or spelling.

use crate::error::Location;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Type {
    Integer,
    String,
    Boolean,
}

/// Unlike Rust's bool, Quix admits uncertainty as a first-class value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Truth {
    Yes,
    No,
    Perhaps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Concat,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Expr {
    Integer(i64),
    String(String),
    Boolean(Truth),
    Variable(String),
    // Box gives recursive expressions a finite size. Without this indirection,
    // Rust could not determine how much memory an Expr occupies.
    Negate(Box<Expr>),
    Binary(Box<Expr>, Operator, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Statement {
    Let {
        name: String,
        kind: Type,
        value: Expr,
    },
    Set { name: String, value: Expr },
    Display(Expr),
    Exit(Expr),
    If {
        condition: Expr,
        then_body: Vec<LocatedStatement>,
        else_body: Vec<LocatedStatement>,
    },
    Perform {
        variable: String,
        start: Expr,
        step: Expr,
        until: Expr,
        body: Vec<LocatedStatement>,
    },
}

/// Location is stored alongside, rather than inside, each statement variant.
/// That makes diagnostics consistent without repeating a field everywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocatedStatement {
    pub location: Location,
    pub statement: Statement,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Program {
    pub statements: Vec<LocatedStatement>,
}
