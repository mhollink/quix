use crate::ast::{Expr, LocatedStatement, Operator, Program, Statement, Type};
use crate::error::{Error, Location, Phase};
use crate::lexer;
use crate::source;
use crate::token::Token;

pub(crate) fn parse(text: &str) -> Result<Program, Error> {
    let lines = source::read(text)?;
    let eof = Location {
        physical_line: lines.len() + 1,
        line_number: None,
    };
    let mut lines = lines
        .into_iter()
        .filter(|line| !line.body.trim_matches(' ').is_empty());
    let mut next = || {
        lines
            .next()
            .ok_or_else(|| Error::new(Phase::Parser, eof, "unexpected end of program"))
    };

    let identification = next()?;
    if identification.body != "IDENTIFICATION DIVISION;" {
        return Err(Error::new(
            Phase::Parser,
            identification.location,
            "expected IDENTIFICATION DIVISION;",
        ));
    }

    let id = next()?;
    let name = id
        .body
        .strip_prefix("PROGRAM-ID. ")
        .and_then(|tail| tail.strip_suffix(';'))
        .filter(|name| valid_program_name(name))
        .ok_or_else(|| Error::new(Phase::Parser, id.location, "expected PROGRAM-ID. Name;"))?;

    let procedure = next()?;
    if procedure.body != "PROCEDURE DIVISION;" {
        return Err(Error::new(
            Phase::Parser,
            procedure.location,
            "expected PROCEDURE DIVISION;",
        ));
    }

    let mut statements = Vec::new();
    let mut exited = false;
    let end = loop {
        let line = next()?;
        if line.body.starts_with("END PROGRAM ") {
            let expected = format!("END PROGRAM {name};");
            if line.body != expected {
                return Err(Error::new(
                    Phase::Parser,
                    line.location,
                    format!("expected {expected}"),
                ));
            }
            break line.location;
        }
        if exited {
            return Err(Error::new(
                Phase::Parser,
                line.location,
                "EXIT PROGRAM must be the final statement",
            ));
        }
        let body = line
            .body
            .strip_prefix("    ")
            .filter(|body| !body.starts_with(' '))
            .ok_or_else(|| {
                Error::new(
                    Phase::Layout,
                    line.location,
                    "statements require exactly four indentation spaces",
                )
            })?;
        let tokens = lexer::lex(body, line.location)?;
        let statement = StatementParser::new(tokens, line.location).statement()?;
        exited = matches!(&statement, Statement::Exit(_));
        statements.push(LocatedStatement {
            location: line.location,
            statement,
        });
    };

    if !exited {
        return Err(Error::new(
            Phase::Parser,
            end,
            "mandatory EXIT PROGRAM WITH expression; is missing",
        ));
    }
    if let Some(extra) = lines.next() {
        return Err(Error::new(
            Phase::Parser,
            extra.location,
            "unexpected content after END PROGRAM",
        ));
    }
    Ok(Program { statements })
}

fn valid_program_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

struct StatementParser {
    tokens: std::vec::IntoIter<Token>,
    current: Option<Token>,
    location: Location,
}

impl StatementParser {
    fn new(tokens: Vec<Token>, location: Location) -> Self {
        let mut tokens = tokens.into_iter();
        let current = tokens.next();
        Self {
            tokens,
            current,
            location,
        }
    }

    fn error(&self, message: impl Into<String>) -> Error {
        Error::new(Phase::Parser, self.location, message)
    }

    fn advance(&mut self) -> Option<Token> {
        std::mem::replace(&mut self.current, self.tokens.next())
    }

    fn expect(&mut self, expected: Token) -> Result<(), Error> {
        if self.current.as_ref() == Some(&expected) {
            self.advance();
            Ok(())
        } else {
            Err(self.error(format!("expected {expected:?}, found {:?}", self.current)))
        }
    }

    fn word(&mut self, expected: &str) -> Result<(), Error> {
        self.expect(Token::Word(expected.to_owned()))
    }

    fn statement(&mut self) -> Result<Statement, Error> {
        let statement = match self.advance() {
            Some(Token::Word(word)) if word == "LET" => {
                let name = match self.advance() {
                    Some(Token::Variable(name)) => name,
                    _ => return Err(self.error("expected a $variable after LET")),
                };
                self.expect(Token::Colon)?;
                let kind = match self.advance() {
                    Some(Token::Word(word)) if word == "INTEGER" => Type::Integer,
                    Some(Token::Word(word)) if word == "STRING" => Type::String,
                    _ => return Err(self.error("expected INTEGER or STRING")),
                };
                self.expect(Token::Equals)?;
                Statement::Let {
                    name,
                    kind,
                    value: self.expression(0)?,
                }
            }
            Some(Token::Word(word)) if word == "DISPLAY" => Statement::Display(self.expression(0)?),
            Some(Token::Word(word)) if word == "EXIT" => {
                self.word("PROGRAM")?;
                self.word("WITH")?;
                Statement::Exit(self.expression(0)?)
            }
            _ => return Err(self.error("expected LET, DISPLAY or EXIT PROGRAM")),
        };
        self.expect(Token::Semicolon)?;
        if self.current.is_some() {
            return Err(self.error("only one statement per numbered line is permitted"));
        }
        Ok(statement)
    }

    /// Precedence climbing: larger values bind more tightly.
    /// The right side starts at precedence + 1, making binary operators left-associative.
    fn expression(&mut self, minimum: u8) -> Result<Expr, Error> {
        let mut left = match self.advance() {
            Some(Token::Integer(value)) => Expr::Integer(value),
            Some(Token::String(value)) => Expr::String(value),
            Some(Token::Variable(name)) => Expr::Variable(name),
            Some(Token::Minus) => Expr::Negate(Box::new(self.expression(4)?)),
            Some(Token::OpenParen) => {
                let expr = self.expression(0)?;
                self.expect(Token::CloseParen)?;
                expr
            }
            other => return Err(self.error(format!("expected an expression, found {other:?}"))),
        };
        while let Some((operator, precedence)) = self.infix() {
            if precedence < minimum {
                break;
            }
            self.advance();
            let right = self.expression(precedence + 1)?;
            left = Expr::Binary(Box::new(left), operator, Box::new(right));
        }
        Ok(left)
    }

    fn infix(&self) -> Option<(Operator, u8)> {
        match self.current.as_ref()? {
            Token::Dot => Some((Operator::Concat, 1)),
            Token::Plus => Some((Operator::Add, 2)),
            Token::Minus => Some((Operator::Subtract, 2)),
            Token::Multiply => Some((Operator::Multiply, 3)),
            Token::Divide => Some((Operator::Divide, 3)),
            Token::Modulo => Some((Operator::Modulo, 3)),
            _ => None,
        }
    }
}
