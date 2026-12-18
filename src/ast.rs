use crate::error::Location;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Type {
    Integer,
    String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Concat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Expr {
    Integer(i64),
    String(String),
    Variable(String),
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
    Display(Expr),
    Exit(Expr),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocatedStatement {
    pub location: Location,
    pub statement: Statement,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Program {
    pub statements: Vec<LocatedStatement>,
}
