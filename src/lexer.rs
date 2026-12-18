//! Lex one physical line into tokens. Unicode iteration is deliberate:
//! indexing bytes would split mathematical operators such as × and ÷.

use crate::error::{Error, Location, Phase};
use crate::token::Token;

pub(crate) fn lex(input: &str, location: Location) -> Result<Vec<Token>, Error> {
    let mut chars = input.chars().peekable();
    let mut tokens = Vec::new();
    let fail = |message: String| Error::new(Phase::Lexer, location, message);
    while let Some(c) = chars.next() {
        let token = match c {
            ' ' => continue,
            '+' => Token::Plus,
            '-' => Token::Minus,
            '×' => Token::Multiply,
            '÷' => Token::Divide,
            '%' => Token::Modulo,
            '.' => Token::Dot,
            ':' if chars.next_if_eq(&':').is_some() => Token::Scope,
            ':' => Token::Colon,
            ',' => Token::Comma,
            '=' if chars.next_if_eq(&'>').is_some() => Token::Arrow,
            '=' if chars.next_if_eq(&'=').is_some() => Token::EqualEqual,
            '|' => Token::Pipe,
            '=' => Token::Equals,
            '!' if chars.next_if_eq(&'=').is_some() => Token::NotEqual,
            '<' if chars.next_if_eq(&'=').is_some() => Token::LessEqual,
            '<' => Token::Less,
            '>' if chars.next_if_eq(&'=').is_some() => Token::GreaterEqual,
            '>' => Token::Greater,
            ';' => Token::Semicolon,
            '(' => Token::OpenParen,
            ')' => Token::CloseParen,
            '[' => Token::OpenBracket,
            ']' => Token::CloseBracket,
            '*' => Token::Star,
            '&' => Token::Ampersand,
            '/' => {
                return Err(fail(format!("'{c}' is not arithmetic in Quix; use × or ÷")));
            }
            '"' => {
                let mut value = String::new();
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some('"') => value.push('"'),
                            Some('\\') => value.push('\\'),
                            Some('n') => value.push('\n'),
                            Some(other) => {
                                return Err(fail(format!("unknown string escape: \\{other}")))
                            }
                            None => return Err(fail("unfinished string escape".into())),
                        },
                        Some(other) => value.push(other),
                        None => return Err(fail("unterminated string".into())),
                    }
                }
                Token::String(value)
            }
            '$' => {
                let mut name = String::new();
                match chars.peek().copied() {
                    Some(first) if first.is_ascii_alphabetic() || first == '_' => {
                        name.push(chars.next().expect("peeked character"));
                    }
                    _ => return Err(fail("expected a variable name after '$'".into())),
                }
                while chars
                    .peek()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
                {
                    name.push(chars.next().expect("peeked character"));
                }
                // Normalize once here so every later lookup is case-insensitive.
                Token::Variable(name.to_ascii_uppercase())
            }
            first if first.is_ascii_digit() => {
                let mut digits = String::from(first);
                while chars.peek().is_some_and(|c| c.is_ascii_digit()) {
                    digits.push(chars.next().expect("peeked character"));
                }
                Token::Integer(
                    digits
                        .parse()
                        .map_err(|_| fail("integer literal out of range".into()))?,
                )
            }
            first if first.is_ascii_alphabetic() || first == '_' => {
                let mut word = String::from(first);
                while chars
                    .peek()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                {
                    word.push(chars.next().expect("peeked character"));
                }
                Token::Word(word)
            }
            other => return Err(fail(format!("unexpected character: '{other}'"))),
        };
        tokens.push(token);
    }
    Ok(tokens)
}
