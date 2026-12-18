//! The abstract syntax tree (AST) describes *what* a program means without
//! deciding how to execute it. Keeping this separate from tokens means the
//! interpreter never has to parse line numbers, semicolons or spelling.

use crate::error::Location;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Type {
    Integer,
    String,
    Boolean,
    Array(Box<Type>),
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
    Call { name: String, arguments: Vec<Expr> },
    Array { element: Type, items: Vec<Expr> },
    Index(Box<Expr>, Box<Expr>),
    Length(Box<Expr>),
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
    Set {
        name: String,
        index: Option<Expr>,
        value: Expr,
    },
    Display(Expr),
    Exit(Expr),
    Return(Expr),
    If {
        condition: Expr,
        then_body: Vec<LocatedStatement>,
        else_body: Vec<LocatedStatement>,
    },
    Match {
        subjects: Vec<Expr>,
        arms: Vec<MatchArm>,
    },
    Perform {
        variable: String,
        start: Expr,
        step: Expr,
        until: Expr,
        body: Vec<LocatedStatement>,
    },
}

/// Patterns select an arm rather than evaluate arbitrary expressions. The
/// separate enum prevents a pattern from accidentally performing side effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pattern {
    Wildcard,
    Bind(String),
    Integer(i64),
    String(String),
    Boolean(Truth),
    Array(Vec<Pattern>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MatchArm {
    pub location: Location,
    pub patterns: Vec<Pattern>,
    pub body: Vec<LocatedStatement>,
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
    pub functions: BTreeMap<String, Function>,
    pub imports: Vec<Import>,
}

/// An include stores only a validated module name, never an arbitrary path.
/// The linker resolves it through the caller-supplied source loader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Import {
    pub name: String,
    pub location: Location,
}

/// Declarations describe types only. Definition parameters supply local names.
/// Comparing signatures lets the parser enforce C++-style bureaucracy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Signature {
    pub parameters: Vec<Type>,
    pub result: Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Parameter {
    pub name: String,
    pub kind: Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Function {
    pub parameters: Vec<Parameter>,
    pub result: Type,
    pub body: Vec<LocatedStatement>,
    pub module: Option<String>,
}

impl Function {
    pub(crate) fn signature(&self) -> Signature {
        Signature {
            parameters: self.parameters.iter().map(|p| p.kind.clone()).collect(),
            result: self.result.clone(),
        }
    }
}
