//! Tokens are lexical units, not expressions: the parser gives them meaning.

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
    Comma,
    Equals,
    EqualEqual,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Semicolon,
    OpenParen,
    CloseParen,
    OpenBracket,
    CloseBracket,
}
