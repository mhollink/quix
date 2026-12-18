#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Token {
    Word(String),
    Variable(String),
    Integer(i64),
    String(String),
    Plus,
    Minus,
    Multiply,
    Divide,
    Modulo,
    Dot,
    Colon,
    Equals,
    Semicolon,
    OpenParen,
    CloseParen,
}
