//! Recursive descent for the line-oriented grammar; precedence climbing for
//! expressions. Splitting the two is useful because line layout is part of
//! Quix syntax, whereas expression precedence is independent of indentation.

use crate::ast::{Expr, LocatedStatement, Operator, Program, Statement, Truth, Type};
use crate::error::{Error, Location, Phase};
use crate::lexer;
use crate::source::{self, SourceLine};
use crate::token::Token;

pub(crate) fn parse(text: &str) -> Result<Program, Error> {
    let mut parser = ProgramParser::new(text)?;
    parser.exact("IDENTIFICATION DIVISION;")?;
    let id = parser.next()?;
    let name = id
        .body
        .strip_prefix("PROGRAM-ID. ")
        .and_then(|tail| tail.strip_suffix(';'))
        .filter(|name| valid_program_name(name))
        .ok_or_else(|| Error::new(Phase::Parser, id.location, "expected PROGRAM-ID. Name;"))?;

    parser.exact("PROCEDURE DIVISION;")?;
    let statements = parser.block(1)?;
    let end = parser.exact(&format!("END PROGRAM {name};"))?;
    if !matches!(statements.last().map(|line| &line.statement), Some(Statement::Exit(_))) {
        return Err(Error::new(Phase::Parser, end, "mandatory EXIT PROGRAM WITH expression; is missing"));
    }
    if let Some(extra) = parser.peek() {
        return Err(Error::new(Phase::Parser, extra.location, "unexpected content after END PROGRAM"));
    }
    Ok(Program { statements })
}

fn valid_program_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Owns the iterator, not the source text. SourceLine borrows slices from the
/// original string; the AST instead owns its names and literal values.
struct ProgramParser<'a> {
    lines: std::iter::Peekable<std::vec::IntoIter<SourceLine<'a>>>,
    eof: Location,
}

impl<'a> ProgramParser<'a> {
    fn new(text: &'a str) -> Result<Self, Error> {
        let mut lines = source::read(text)?;
        let eof = Location { physical_line: lines.len() + 1, line_number: None };
        lines.retain(|line| !line.body.trim_matches(' ').is_empty());
        Ok(Self { lines: lines.into_iter().peekable(), eof })
    }

    fn next(&mut self) -> Result<SourceLine<'a>, Error> {
        self.lines.next().ok_or_else(|| Error::new(Phase::Parser, self.eof, "unexpected end of program"))
    }

    fn peek(&mut self) -> Option<SourceLine<'a>> {
        self.lines.peek().copied()
    }

    fn exact(&mut self, expected: &str) -> Result<Location, Error> {
        let line = self.next()?;
        if line.body == expected {
            Ok(line.location)
        } else {
            Err(Error::new(Phase::Parser, line.location, format!("expected {expected}")))
        }
    }

    /// A block consumes lines at one indentation level. Dedentation returns
    /// control to its parent, which must then consume the correct END marker.
    /// This deliberately requires both significant indentation and delimiters.
    fn block(&mut self, depth: usize) -> Result<Vec<LocatedStatement>, Error> {
        let mut result = Vec::new();
        let mut exited = false;
        while let Some(line) = self.peek() {
            let spaces = indentation(line.body);
            if spaces % 4 != 0 || spaces > depth * 4 {
                return Err(Error::new(Phase::Layout, line.location, "statements require exactly four indentation spaces per level"));
            }
            if spaces < depth * 4 {
                break;
            }
            if exited {
                return Err(Error::new(Phase::Parser, line.location, "EXIT PROGRAM must be the final statement"));
            }
            self.next()?;
            let mut parser = StatementParser::new(lexer::lex(&line.body[spaces..], line.location)?, line.location);
            let statement = if parser.take_word("IF") {
                let condition = parser.expression(0)?;
                parser.word("THEN")?;
                parser.finish()?;
                let then_body = self.block(depth + 1)?;
                let otherwise = format!("{}OTHERWISE;", " ".repeat(spaces));
                let else_body = if self.peek().is_some_and(|next| next.body == otherwise) {
                    self.next()?;
                    self.block(depth + 1)?
                } else {
                    Vec::new()
                };
                self.exact(&format!("{}END IF;", " ".repeat(spaces)))?;
                Statement::If { condition, then_body, else_body }
            } else if parser.take_word("PERFORM") {
                parser.word("VARYING")?;
                let variable = parser.variable()?;
                parser.word("FROM")?;
                let start = parser.expression(0)?;
                parser.word("BY")?;
                let step = parser.expression(0)?;
                parser.word("UNTIL")?;
                let until = parser.expression(0)?;
                parser.finish()?;
                let body = self.block(depth + 1)?;
                self.exact(&format!("{}END PERFORM;", " ".repeat(spaces)))?;
                Statement::Perform { variable, start, step, until, body }
            } else {
                parser.statement()?
            };
            exited = matches!(&statement, Statement::Exit(_));
            if exited && depth != 1 {
                return Err(Error::new(Phase::Parser, line.location, "EXIT PROGRAM is only valid at procedure level"));
            }
            result.push(LocatedStatement { location: line.location, statement });
        }
        Ok(result)
    }
}

fn indentation(body: &str) -> usize {
    body.bytes().take_while(|byte| *byte == b' ').count()
}

/// One token of lookahead is sufficient for our expression grammar. Tokens
/// are moved out of the iterator, avoiding copies of literal strings.
struct StatementParser {
    tokens: std::vec::IntoIter<Token>,
    current: Option<Token>,
    location: Location,
}

impl StatementParser {
    fn new(tokens: Vec<Token>, location: Location) -> Self {
        let mut tokens = tokens.into_iter();
        let current = tokens.next();
        Self { tokens, current, location }
    }

    fn error(&self, message: impl Into<String>) -> Error {
        Error::new(Phase::Parser, self.location, message)
    }

    fn advance(&mut self) -> Option<Token> {
        std::mem::replace(&mut self.current, self.tokens.next())
    }

    fn take(&mut self, expected: &Token) -> bool {
        if self.current.as_ref() == Some(expected) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, expected: Token) -> Result<(), Error> {
        if self.take(&expected) {
            Ok(())
        } else {
            Err(self.error(format!("expected {expected:?}, found {:?}", self.current)))
        }
    }

    fn take_word(&mut self, expected: &str) -> bool {
        self.take(&Token::Word(expected.to_owned()))
    }

    fn word(&mut self, expected: &str) -> Result<(), Error> {
        self.expect(Token::Word(expected.to_owned()))
    }

    fn variable(&mut self) -> Result<String, Error> {
        match self.advance() {
            Some(Token::Variable(name)) => Ok(name),
            _ => Err(self.error("expected a $variable")),
        }
    }

    fn kind(&mut self) -> Result<Type, Error> {
        match self.advance() {
            Some(Token::Word(word)) if word == "INTEGER" => Ok(Type::Integer),
            Some(Token::Word(word)) if word == "STRING" => Ok(Type::String),
            Some(Token::Word(word)) if word == "BOOLEAN" => Ok(Type::Boolean),
            _ => Err(self.error("expected INTEGER, STRING or BOOLEAN")),
        }
    }

    fn finish(&mut self) -> Result<(), Error> {
        self.expect(Token::Semicolon)?;
        if self.current.is_some() {
            return Err(self.error("only one statement per numbered line is permitted"));
        }
        Ok(())
    }

    fn statement(&mut self) -> Result<Statement, Error> {
        let statement = match self.advance() {
            Some(Token::Word(word)) if word == "LET" => {
                let name = self.variable()?;
                self.expect(Token::Colon)?;
                let kind = self.kind()?;
                self.expect(Token::Equals)?;
                Statement::Let { name, kind, value: self.expression(0)? }
            }
            Some(Token::Word(word)) if word == "SET" => {
                let name = self.variable()?;
                self.word("TO")?;
                Statement::Set { name, value: self.expression(0)? }
            }
            Some(Token::Word(word)) if word == "DISPLAY" => Statement::Display(self.expression(0)?),
            Some(Token::Word(word)) if word == "EXIT" => {
                self.word("PROGRAM")?;
                self.word("WITH")?;
                Statement::Exit(self.expression(0)?)
            }
            _ => return Err(self.error("expected LET, SET, DISPLAY, IF, PERFORM or EXIT PROGRAM")),
        };
        self.finish()?;
        Ok(statement)
    }

    /// Precedence climbing avoids duplicating a parsing routine for every
    /// precedence level. The right operand starts at precedence + 1 so
    /// operators of equal precedence associate left to right.
    fn expression(&mut self, minimum: u8) -> Result<Expr, Error> {
        let mut left = match self.advance() {
            Some(Token::Integer(value)) => Expr::Integer(value),
            Some(Token::String(value)) => Expr::String(value),
            Some(Token::Variable(name)) => Expr::Variable(name),
            Some(Token::Word(word)) if word == "YES" => Expr::Boolean(Truth::Yes),
            Some(Token::Word(word)) if word == "NO" => Expr::Boolean(Truth::No),
            Some(Token::Word(word)) if word == "PERHAPS" => Expr::Boolean(Truth::Perhaps),
            Some(Token::Minus) => Expr::Negate(Box::new(self.expression(5)?)),
            Some(Token::OpenParen) => {
                let expr = self.expression(0)?;
                self.expect(Token::CloseParen)?;
                expr
            }
            other => return Err(self.error(format!("expected an expression, found {other:?}"))),
        };
        while let Some((mut operator, precedence)) = self.infix() {
            if precedence < minimum {
                break;
            }
            // COBOL spelling is a second way to express equality. It is
            // parsed as one logical operator despite occupying several tokens.
            if self.take_word("IS") {
                if self.take_word("NOT") {
                    operator = Operator::NotEqual;
                }
                self.word("EQUAL")?;
                self.word("TO")?;
            } else {
                self.advance();
            }
            let right = self.expression(precedence + 1)?;
            left = Expr::Binary(Box::new(left), operator, Box::new(right));
        }
        Ok(left)
    }

    fn infix(&self) -> Option<(Operator, u8)> {
        match self.current.as_ref()? {
            Token::Word(word) if word == "IS" => Some((Operator::Equal, 1)),
            Token::EqualEqual => Some((Operator::Equal, 1)),
            Token::NotEqual => Some((Operator::NotEqual, 1)),
            Token::Less => Some((Operator::Less, 1)),
            Token::LessEqual => Some((Operator::LessEqual, 1)),
            Token::Greater => Some((Operator::Greater, 1)),
            Token::GreaterEqual => Some((Operator::GreaterEqual, 1)),
            Token::Dot => Some((Operator::Concat, 2)),
            Token::Plus => Some((Operator::Add, 3)),
            Token::Minus => Some((Operator::Subtract, 3)),
            Token::Multiply => Some((Operator::Multiply, 4)),
            Token::Divide => Some((Operator::Divide, 4)),
            Token::Modulo => Some((Operator::Modulo, 4)),
            _ => None,
        }
    }
}
