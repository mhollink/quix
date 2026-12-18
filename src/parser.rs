//! Recursive descent for the line-oriented grammar; precedence climbing for
//! expressions. Splitting the two is useful because line layout is part of
//! Quix syntax, whereas expression precedence is independent of indentation.

use crate::ast::{
    CatchArm, CatchKind, ExceptionField, Expr, Function, Import, LocatedStatement, MatchArm,
    Operator, Parameter, ParameterType, PassingMode, Pattern, Program, Signature, Statement, Truth,
    Type,
};
use crate::error::{Error, Location, Phase};
use crate::lexer;
use crate::source::{self, SourceLine};
use crate::token::Token;
use std::collections::{BTreeMap, HashSet};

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

    let mut imports = Vec::new();
    let mut imported_names = HashSet::new();
    while parser
        .peek()
        .is_some_and(|line| line.body.starts_with("INCLUDE "))
    {
        let line = parser.next()?;
        let mut statement =
            StatementParser::new(lexer::lex(line.body, line.location)?, line.location);
        statement.word("INCLUDE")?;
        let filename = match statement.advance() {
            Some(Token::String(filename)) => filename,
            _ => return Err(statement.error("expected a quoted .qxh header filename")),
        };
        statement.finish()?;
        let name = filename
            .strip_suffix(".qxh")
            .filter(|name| valid_program_name(name) && !reserved_function_name(name))
            .ok_or_else(|| {
                statement.error("header filename must be ModuleName.qxh (no directories)")
            })?;
        if !imported_names.insert(name.to_owned()) {
            return Err(statement.error(format!("duplicate include of {name}")));
        }
        imports.push(Import {
            name: name.to_owned(),
            location: line.location,
        });
    }

    let mut declarations = BTreeMap::new();
    if parser
        .peek()
        .is_some_and(|line| line.body == "DECLARATION DIVISION;")
    {
        parser.next()?;
        declarations = parser.declarations()?;
    }
    parser.exact("PROCEDURE DIVISION;")?;
    let statements = parser.block(1, Context::Procedure)?;
    let mut functions = BTreeMap::new();
    while parser
        .peek()
        .is_some_and(|line| line.body.starts_with("FUNCTION "))
    {
        let (function_name, function, location) = parser.function()?;
        validate_definition(
            &declarations,
            &mut functions,
            function_name,
            function,
            location,
        )?;
    }
    validate_declarations(&declarations, &functions)?;
    let end = parser.exact(&format!("END PROGRAM {name};"))?;
    if !matches!(
        statements.last().map(|line| &line.statement),
        Some(Statement::Exit(_))
    ) {
        return Err(Error::new(
            Phase::Parser,
            end,
            "mandatory EXIT PROGRAM WITH expression; is missing",
        ));
    }
    if let Some(extra) = parser.peek() {
        return Err(Error::new(
            Phase::Parser,
            extra.location,
            "unexpected content after END PROGRAM",
        ));
    }
    Ok(Program {
        statements,
        functions,
        imports,
    })
}

/// Parse two deliberately separate files. The header defines the public
/// signatures, while the implementation supplies exactly one matching
/// function body per declaration. Attach the originating filename to errors.
pub(crate) fn parse_module(
    name: &str,
    header: &str,
    implementation: &str,
) -> Result<BTreeMap<String, Function>, Error> {
    let declarations = (|| {
        let mut parser = ProgramParser::new(header)?;
        parser.exact(&format!("HEADER-ID. {name};"))?;
        parser.exact("DECLARATION DIVISION;")?;
        let declarations = parser.declarations()?;
        parser.exact(&format!("END HEADER {name};"))?;
        parser.eof()?;
        Ok::<_, Error>(declarations)
    })()
    .map_err(|error| error.in_file(format!("{name}.qxh")))?;

    (|| {
        let mut parser = ProgramParser::new(implementation)?;
        parser.exact(&format!("MODULE-ID. {name};"))?;
        let mut functions = BTreeMap::new();
        while parser
            .peek()
            .is_some_and(|line| line.body.starts_with("FUNCTION "))
        {
            let (function_name, mut function, location) = parser.function()?;
            function.module = Some(name.to_owned());
            validate_definition(
                &declarations,
                &mut functions,
                function_name,
                function,
                location,
            )?;
        }
        validate_declarations(&declarations, &functions)
            .map_err(|error| error.in_file(format!("{name}.qxh")))?;
        parser.exact(&format!("END MODULE {name};"))?;
        parser.eof()?;
        Ok::<_, Error>(functions)
    })()
    .map_err(|error| error.in_file(format!("{name}.qxm")))
}

/// BTreeMap gives deterministic missing-definition diagnostics and makes
/// signatures independent of source ordering.
type Declarations = BTreeMap<String, (Signature, Location)>;

fn validate_definition(
    declarations: &Declarations,
    functions: &mut BTreeMap<String, Function>,
    name: String,
    function: Function,
    location: Location,
) -> Result<(), Error> {
    let (signature, _) = declarations.get(&name).ok_or_else(|| {
        Error::new(
            Phase::Parser,
            location,
            format!("function {name} has no forward declaration"),
        )
    })?;
    if signature != &function.signature() {
        return Err(Error::new(
            Phase::Parser,
            location,
            format!("signature mismatch for {name}"),
        ));
    }
    if functions.contains_key(&name) {
        return Err(Error::new(
            Phase::Parser,
            location,
            format!("duplicate definition of {name}"),
        ));
    }
    functions.insert(name, function);
    Ok(())
}

fn validate_declarations(
    declarations: &Declarations,
    functions: &BTreeMap<String, Function>,
) -> Result<(), Error> {
    for (name, (_, location)) in declarations {
        if !functions.contains_key(name) {
            return Err(Error::new(
                Phase::Parser,
                *location,
                format!("function {name} has no definition"),
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    Procedure,
    Function,
}

fn valid_program_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn reserved_function_name(name: &str) -> bool {
    matches!(
        name,
        "YES" | "NO" | "PERHAPS" | "LENGTH" | "NULL" | "MESSAGE" | "PHASE" | "DIAGNOSTIC"
    )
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
        let eof = Location {
            physical_line: lines.len() + 1,
            line_number: None,
        };
        lines.retain(|line| !line.body.trim_matches(' ').is_empty());
        Ok(Self {
            lines: lines.into_iter().peekable(),
            eof,
        })
    }

    fn next(&mut self) -> Result<SourceLine<'a>, Error> {
        self.lines
            .next()
            .ok_or_else(|| Error::new(Phase::Parser, self.eof, "unexpected end of program"))
    }

    fn peek(&mut self) -> Option<SourceLine<'a>> {
        self.lines.peek().copied()
    }

    fn eof(&mut self) -> Result<(), Error> {
        if let Some(extra) = self.peek() {
            Err(Error::new(
                Phase::Parser,
                extra.location,
                "unexpected content after closing marker",
            ))
        } else {
            Ok(())
        }
    }

    fn exact(&mut self, expected: &str) -> Result<Location, Error> {
        let line = self.next()?;
        if line.body == expected {
            Ok(line.location)
        } else {
            Err(Error::new(
                Phase::Parser,
                line.location,
                format!("expected {expected}"),
            ))
        }
    }

    /// Declaration lines use two spaces rather than procedure indentation.
    /// This arbitrary inconsistency belongs here, not in the interpreter.
    fn declarations(&mut self) -> Result<Declarations, Error> {
        let mut result = BTreeMap::new();
        while let Some(line) = self.peek() {
            if indentation(line.body) == 0 {
                break;
            }
            self.next()?;
            if indentation(line.body) != 2 {
                return Err(Error::new(
                    Phase::Layout,
                    line.location,
                    "declarations require exactly two indentation spaces",
                ));
            }
            let mut parser =
                StatementParser::new(lexer::lex(&line.body[2..], line.location)?, line.location);
            parser.word("DECLARE")?;
            parser.word("FUNCTION")?;
            let name = parser.identifier()?;
            parser.expect(Token::OpenParen)?;
            let parameters = parser.list(Token::CloseParen, |parser| parser.parameter_type())?;
            parser.word("RETURNS")?;
            let result_type = parser.kind()?;
            parser.finish()?;
            if result
                .insert(
                    name.clone(),
                    (
                        Signature {
                            parameters,
                            result: result_type,
                        },
                        line.location,
                    ),
                )
                .is_some()
            {
                return Err(Error::new(
                    Phase::Parser,
                    line.location,
                    format!("duplicate declaration of {name}"),
                ));
            }
        }
        Ok(result)
    }

    fn function(&mut self) -> Result<(String, Function, Location), Error> {
        let line = self.next()?;
        let mut parser = StatementParser::new(lexer::lex(line.body, line.location)?, line.location);
        parser.word("FUNCTION")?;
        let name = parser.identifier()?;
        parser.expect(Token::OpenParen)?;
        let parameters = parser.list(Token::CloseParen, |parser| {
            let name = parser.variable()?;
            parser.expect(Token::Colon)?;
            Ok(Parameter {
                name,
                specification: parser.parameter_type()?,
            })
        })?;
        let mut names = HashSet::new();
        if parameters.iter().any(|p| !names.insert(p.name.clone())) {
            return Err(parser.error("duplicate parameter name"));
        }
        parser.word("RETURNS")?;
        let result = parser.kind()?;
        parser.finish()?;
        let body = self.block(1, Context::Function)?;
        self.exact(&format!("END FUNCTION {name};"))?;
        Ok((
            name,
            Function {
                parameters,
                result,
                body,
                module: None,
            },
            line.location,
        ))
    }

    fn match_arms(
        &mut self,
        depth: usize,
        context: Context,
        arity: usize,
    ) -> Result<Vec<MatchArm>, Error> {
        let mut arms = Vec::new();
        while let Some(line) = self.peek() {
            let spaces = indentation(line.body);
            if spaces < depth * 4 {
                break;
            }
            if spaces != depth * 4 {
                return Err(Error::new(
                    Phase::Layout,
                    line.location,
                    "match arms require exactly one extra indentation level",
                ));
            }
            self.next()?;
            let mut parser = StatementParser::new(
                lexer::lex(&line.body[spaces..], line.location)?,
                line.location,
            );
            parser.expect(Token::Pipe)?;
            let mut names = HashSet::new();
            let mut patterns = vec![parser.pattern(&mut names)?];
            while parser.take(&Token::Comma) {
                patterns.push(parser.pattern(&mut names)?);
            }
            if patterns.len() != arity {
                return Err(parser.error("match arm pattern count must match subject count"));
            }
            parser.expect(Token::Arrow)?;
            let body = if parser.take(&Token::Semicolon) {
                if parser.current.is_some() {
                    return Err(parser.error("unexpected content after =>;"));
                }
                self.block(depth + 1, context)?
            } else {
                // Compact arms are allowed, but still require their own
                // semicolon and may not hide a second inline statement.
                let statement = parser.statement()?;
                if matches!(&statement, Statement::Exit(_)) {
                    return Err(parser.error("EXIT PROGRAM cannot occur inside a match arm"));
                }
                if matches!(&statement, Statement::Return(_)) && context != Context::Function {
                    return Err(parser.error("RETURN is only valid inside a function"));
                }
                vec![LocatedStatement {
                    location: line.location,
                    statement,
                }]
            };
            arms.push(MatchArm {
                location: line.location,
                patterns,
                body,
            });
        }
        if arms.is_empty() {
            return Err(Error::new(
                Phase::Parser,
                self.peek().map(|line| line.location).unwrap_or(self.eof),
                "MATCH requires at least one arm",
            ));
        }
        Ok(arms)
    }

    /// ATTEMPT requires at least one explicitly classified handler. Reject
    /// unreachable duplicate selectors during parsing, even in dead code.
    fn catches(&mut self, depth: usize, context: Context) -> Result<Vec<CatchArm>, Error> {
        let mut arms = Vec::new();
        let mut selectors = HashSet::new();
        while let Some(line) = self.peek() {
            let spaces = indentation(line.body);
            if spaces != depth * 4 || !line.body[spaces..].starts_with("CATCH ") {
                break;
            }
            self.next()?;
            let mut parser = StatementParser::new(
                lexer::lex(&line.body[spaces..], line.location)?,
                line.location,
            );
            parser.word("CATCH")?;
            let kind = if parser.take_word("RUNTIME") {
                CatchKind::Runtime
            } else if parser.take_word("EXCEPTION") {
                CatchKind::Exception
            } else if parser.take_word("ANY") {
                CatchKind::Any
            } else {
                return Err(parser.error("expected CATCH RUNTIME, EXCEPTION or ANY"));
            };
            if selectors.contains(&CatchKind::Any) {
                return Err(parser.error("CATCH ANY must be the final handler"));
            }
            if !selectors.insert(kind) {
                return Err(parser.error("duplicate CATCH selector"));
            }
            parser.word("INTO")?;
            let name = parser.variable()?;
            parser.finish()?;
            let body = self.block(depth + 1, context)?;
            arms.push(CatchArm {
                location: line.location,
                kind,
                name,
                body,
            });
        }
        if arms.is_empty() {
            return Err(Error::new(
                Phase::Parser,
                self.peek().map(|line| line.location).unwrap_or(self.eof),
                "ATTEMPT requires at least one CATCH handler",
            ));
        }
        Ok(arms)
    }

    /// A block consumes lines at one indentation level. Dedentation returns
    /// control to its parent, which must then consume the correct END marker.
    /// This deliberately requires both significant indentation and delimiters.
    fn block(&mut self, depth: usize, context: Context) -> Result<Vec<LocatedStatement>, Error> {
        let mut result = Vec::new();
        let mut exited = false;
        while let Some(line) = self.peek() {
            let spaces = indentation(line.body);
            if spaces % 4 != 0 || spaces > depth * 4 {
                return Err(Error::new(
                    Phase::Layout,
                    line.location,
                    "statements require exactly four indentation spaces per level",
                ));
            }
            if spaces < depth * 4 {
                break;
            }
            if exited {
                return Err(Error::new(
                    Phase::Parser,
                    line.location,
                    "EXIT PROGRAM must be the final statement",
                ));
            }
            self.next()?;
            let mut parser = StatementParser::new(
                lexer::lex(&line.body[spaces..], line.location)?,
                line.location,
            );
            let statement = if parser.take_word("ATTEMPT") {
                parser.finish()?;
                let body = self.block(depth + 1, context)?;
                let catches = self.catches(depth, context)?;
                // FINALLY is obligatory, even if it has no statements.
                self.exact(&format!("{}FINALLY;", " ".repeat(spaces)))?;
                let finally = self.block(depth + 1, context)?;
                self.exact(&format!("{}END ATTEMPT;", " ".repeat(spaces)))?;
                Statement::Attempt {
                    body,
                    catches,
                    finally,
                }
            } else if parser.take_word("IF") {
                let condition = parser.expression(0)?;
                parser.word("THEN")?;
                parser.finish()?;
                let then_body = self.block(depth + 1, context)?;
                let otherwise = format!("{}OTHERWISE;", " ".repeat(spaces));
                let else_body = if self
                    .peek()
                    .is_some_and(|next| next.body == otherwise.as_str())
                {
                    self.next()?;
                    self.block(depth + 1, context)?
                } else {
                    Vec::new()
                };
                self.exact(&format!("{}END IF;", " ".repeat(spaces)))?;
                Statement::If {
                    condition,
                    then_body,
                    else_body,
                }
            } else if parser.take_word("MATCH") {
                let mut subjects = vec![parser.expression(0)?];
                while parser.take(&Token::Comma) {
                    subjects.push(parser.expression(0)?);
                }
                parser.word("WITH")?;
                parser.finish()?;
                let arms = self.match_arms(depth + 1, context, subjects.len())?;
                self.exact(&format!("{}END MATCH;", " ".repeat(spaces)))?;
                Statement::Match { subjects, arms }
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
                let body = self.block(depth + 1, context)?;
                self.exact(&format!("{}END PERFORM;", " ".repeat(spaces)))?;
                Statement::Perform {
                    variable,
                    start,
                    step,
                    until,
                    body,
                }
            } else {
                parser.statement()?
            };
            exited = matches!(&statement, Statement::Exit(_));
            if exited && (depth != 1 || context != Context::Procedure) {
                return Err(Error::new(
                    Phase::Parser,
                    line.location,
                    "EXIT PROGRAM is only valid at procedure level",
                ));
            }
            if matches!(&statement, Statement::Return(_)) && context != Context::Function {
                return Err(Error::new(
                    Phase::Parser,
                    line.location,
                    "RETURN is only valid inside a function",
                ));
            }
            result.push(LocatedStatement {
                location: line.location,
                statement,
            });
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

    fn identifier(&mut self) -> Result<String, Error> {
        match self.advance() {
            Some(Token::Word(name))
                if valid_program_name(&name) && !reserved_function_name(&name) =>
            {
                Ok(name)
            }
            _ => Err(self.error("expected a case-sensitive identifier")),
        }
    }

    /// Parse comma-separated items with a shared closing delimiter. The
    /// closure specifies the element grammar (types, parameters or arguments).
    fn list<T>(
        &mut self,
        end: Token,
        mut parse_item: impl FnMut(&mut Self) -> Result<T, Error>,
    ) -> Result<Vec<T>, Error> {
        let mut items = Vec::new();
        if self.take(&end) {
            return Ok(items);
        }
        loop {
            items.push(parse_item(self)?);
            if self.take(&end) {
                return Ok(items);
            }
            self.expect(Token::Comma)?;
        }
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
            Some(Token::Word(word)) if word == "EXCEPTION" => Ok(Type::Exception),
            Some(Token::Word(word)) if word == "ARRAY" => {
                self.word("OF")?;
                Ok(Type::Array(Box::new(self.kind()?)))
            }
            Some(Token::Word(word)) if word == "POINTER" => {
                self.word("TO")?;
                Ok(Type::Pointer(Box::new(self.kind()?)))
            }
            _ => Err(self.error(
                "expected INTEGER, STRING, BOOLEAN, EXCEPTION, ARRAY OF or POINTER TO type",
            )),
        }
    }

    fn parameter_type(&mut self) -> Result<ParameterType, Error> {
        let kind = self.kind()?;
        let mode = if self.take_word("BY") {
            if self.take_word("VALUE") {
                PassingMode::Value
            } else {
                if !self.take_word("REF") {
                    self.word("REFERENCE")?;
                }
                PassingMode::Reference
            }
        } else if kind == Type::String {
            PassingMode::ReferenceOrTemporary
        } else {
            // Preserve v0.6 array value semantics; reference passing must
            // be requested explicitly. STRING alone has the peculiar default.
            PassingMode::Value
        };
        Ok(ParameterType { kind, mode })
    }

    fn pattern(&mut self, names: &mut HashSet<String>) -> Result<Pattern, Error> {
        match self.advance() {
            Some(Token::Word(word)) if word == "_" => Ok(Pattern::Wildcard),
            Some(Token::Word(word)) if word == "YES" => Ok(Pattern::Boolean(Truth::Yes)),
            Some(Token::Word(word)) if word == "NO" => Ok(Pattern::Boolean(Truth::No)),
            Some(Token::Word(word)) if word == "PERHAPS" => Ok(Pattern::Boolean(Truth::Perhaps)),
            Some(Token::Variable(name)) => {
                if !names.insert(name.clone()) {
                    return Err(self.error(format!("duplicate pattern binding ${name}")));
                }
                Ok(Pattern::Bind(name))
            }
            Some(Token::Integer(value)) => Ok(Pattern::Integer(value)),
            Some(Token::String(value)) => Ok(Pattern::String(value)),
            Some(Token::Minus) => match self.advance() {
                Some(Token::Integer(value)) => Ok(Pattern::Integer(-value)),
                _ => Err(self.error("negative pattern requires an integer literal")),
            },
            Some(Token::OpenBracket) => Ok(Pattern::Array(
                self.list(Token::CloseBracket, |parser| parser.pattern(names))?,
            )),
            _ => Err(self.error("expected a literal, _, $binding or array pattern")),
        }
    }

    fn finish(&mut self) -> Result<(), Error> {
        // '*' has become a valid prefix token. Infix '*' is still illegal.
        if self.current == Some(Token::Star) {
            return Err(self.error("'*' dereferences a pointer; multiply with ×"));
        }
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
                Statement::Let {
                    name,
                    kind,
                    value: self.expression(0)?,
                }
            }
            Some(Token::Word(word)) if word == "SET" => {
                let target = self.expression(0)?;
                if !target.is_assignment_target() {
                    return Err(self.error("SET requires a variable, dereference or single indexed binding"));
                }
                self.word("TO")?;
                Statement::Set { target, value: self.expression(0)? }
            }
            Some(Token::Word(word)) if word == "DISPLAY" => Statement::Display(self.expression(0)?),
            Some(Token::Word(word)) if word == "ACCEPT" => {
                self.word("INPUT")?;
                self.word("INTO")?;
                Statement::Accept(self.variable()?)
            }
            Some(Token::Word(word)) if word == "RETURN" => Statement::Return(self.expression(0)?),
            Some(Token::Word(word)) if word == "THROW" => {
                self.word("EXCEPTION")?;
                self.word("WITH")?;
                Statement::Throw(self.expression(0)?)
            }
            Some(Token::Word(word)) if word == "EXIT" => {
                self.word("PROGRAM")?;
                self.word("WITH")?;
                Statement::Exit(self.expression(0)?)
            }
            _ => {
                return Err(self.error(
                    "expected LET, SET, DISPLAY, ACCEPT, RETURN, THROW, ATTEMPT, IF, MATCH, PERFORM or EXIT PROGRAM",
                ))
            }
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
            Some(Token::Word(word)) if word == "NULL" => {
                self.expect(Token::OpenParen)?;
                let kind = self.kind()?;
                self.expect(Token::CloseParen)?;
                Expr::Null(kind)
            }
            Some(Token::Ampersand) => {
                let place = self.expression(5)?;
                if !place.is_place() {
                    return Err(self.error("& requires an addressable variable or dereference"));
                }
                Expr::AddressOf(Box::new(place))
            }
            Some(Token::Star) => Expr::Dereference(Box::new(self.expression(5)?)),
            Some(Token::Word(word))
                if matches!(word.as_str(), "MESSAGE" | "PHASE" | "DIAGNOSTIC") =>
            {
                let field = match word.as_str() {
                    "MESSAGE" => ExceptionField::Message,
                    "PHASE" => ExceptionField::Phase,
                    _ => ExceptionField::Diagnostic,
                };
                self.expect(Token::OpenParen)?;
                let expression = self.expression(0)?;
                self.expect(Token::CloseParen)?;
                Expr::ExceptionField(field, Box::new(expression))
            }
            Some(Token::Word(word)) if word == "LENGTH" => {
                self.expect(Token::OpenParen)?;
                let expression = self.expression(0)?;
                self.expect(Token::CloseParen)?;
                Expr::Length(Box::new(expression))
            }
            Some(Token::OpenBracket) => {
                let element = self.kind()?;
                self.expect(Token::Colon)?;
                let items = self.list(Token::CloseBracket, |parser| parser.expression(0))?;
                Expr::Array { element, items }
            }
            Some(Token::Word(mut name)) if valid_program_name(&name) => {
                if self.take(&Token::Scope) {
                    let function = self.identifier()?;
                    name = format!("{name}::{function}");
                }
                self.expect(Token::OpenParen)?;
                let arguments = self.list(Token::CloseParen, |parser| parser.expression(0))?;
                Expr::Call { name, arguments }
            }
            Some(Token::Minus) => Expr::Negate(Box::new(self.expression(5)?)),
            Some(Token::OpenParen) => {
                let expr = self.expression(0)?;
                self.expect(Token::CloseParen)?;
                expr
            }
            other => return Err(self.error(format!("expected an expression, found {other:?}"))),
        };
        // Indexing is a postfix expression and binds more tightly than
        // every binary operator. Repetition permits indexing nested arrays.
        while self.take(&Token::OpenBracket) {
            let index = self.expression(0)?;
            self.expect(Token::CloseBracket)?;
            left = Expr::Index(Box::new(left), Box::new(index));
        }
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
