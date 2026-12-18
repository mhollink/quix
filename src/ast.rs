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
    Pointer(Box<Type>),
    Exception,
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
    ExceptionField(ExceptionField, Box<Expr>),
    Null(Type),
    AddressOf(Box<Expr>),
    Dereference(Box<Expr>),
    // Box gives recursive expressions a finite size. Without this indirection,
    // Rust could not determine how much memory an Expr occupies.
    Negate(Box<Expr>),
    Binary(Box<Expr>, Operator, Box<Expr>),
}

impl Expr {
    /// Only complete bindings are addressable. Array elements remain values,
    /// so a pointer never depends on the layout or resizing of a Rust Vec.
    pub(crate) fn is_place(&self) -> bool {
        matches!(self, Self::Variable(_) | Self::Dereference(_))
    }

    pub(crate) fn is_assignment_target(&self) -> bool {
        self.is_place() || matches!(self, Self::Index(base, _) if base.is_place())
    }
}

/// Exception accessors read an immutable diagnostic, not global interpreter state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExceptionField {
    Message,
    Phase,
    Diagnostic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Statement {
    Let {
        name: String,
        kind: Type,
        value: Expr,
    },
    Set {
        target: Expr,
        value: Expr,
    },
    Display(Expr),
    Accept(String),
    Exit(Expr),
    Return(Expr),
    Throw(Expr),
    Attempt {
        body: Vec<LocatedStatement>,
        catches: Vec<CatchArm>,
        finally: Vec<LocatedStatement>,
    },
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

/// A catch selector is a closed enumeration rather than a free-form expression.
/// Only execution errors can reach these arms; syntax and linking cannot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum CatchKind {
    Runtime,
    Exception,
    Any,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CatchArm {
    pub location: Location,
    pub kind: CatchKind,
    pub name: String,
    pub body: Vec<LocatedStatement>,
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
    pub parameters: Vec<ParameterType>,
    pub result: Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Parameter {
    pub name: String,
    pub specification: ParameterType,
}

/// Quix intentionally has three parameter-passing modes. STRING's implicit
/// mode differs from the explicit reference mode because it permits temporaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PassingMode {
    Value,
    Reference,
    ReferenceOrTemporary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParameterType {
    pub kind: Type,
    pub mode: PassingMode,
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
            parameters: self
                .parameters
                .iter()
                .map(|p| p.specification.clone())
                .collect(),
            result: self.result.clone(),
        }
    }
}
