//! A tree-walking interpreter executes AST nodes directly. Only the CLI deals
//! with terminal I/O; output is collected here so a program is easy to test.

use crate::ast::{Expr, LocatedStatement, Operator, Program, Statement, Truth};
use crate::environment::{runtime, Environment};
use crate::error::{Error, Location};
use crate::value::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Execution {
    pub output: String,
    pub exit_code: u8,
}

pub(crate) fn execute(program: &Program) -> Result<Execution, Error> {
    let mut interpreter = Interpreter { environment: Environment::new(), output: String::new() };
    let exit_code = interpreter.block(&program.statements)?.ok_or_else(|| {
        runtime(program.statements.last().map(|line| line.location).unwrap_or(Location {
            physical_line: 1, line_number: None,
        }), "program terminated without EXIT PROGRAM")
    })?;
    Ok(Execution { output: interpreter.output, exit_code })
}

struct Interpreter {
    environment: Environment,
    output: String,
}

impl Interpreter {
    /// Option represents normal fallthrough versus an explicit exit. Result
    /// represents success versus a language error; the two concerns differ.
    fn block(&mut self, statements: &[LocatedStatement]) -> Result<Option<u8>, Error> {
        for line in statements {
            let location = line.location;
            match &line.statement {
                Statement::Let { name, kind, value } => {
                    let value = self.evaluate(value, location)?;
                    self.environment.declare(name, kind, value, location)?;
                }
                Statement::Set { name, value } => {
                    let value = self.evaluate(value, location)?;
                    self.environment.set(name, value, location)?;
                }
                Statement::Display(expr) => {
                    let value = self.evaluate(expr, location)?;
                    self.output.push_str(&value.to_string());
                    self.output.push('\n');
                }
                Statement::Exit(expr) => {
                    let code = self.evaluate(expr, location)?.integer(location)?;
                    return Ok(Some(u8::try_from(code).map_err(|_| runtime(location, "exit code must be between 0 and 255"))?));
                }
                Statement::If { condition, then_body, else_body } => {
                    let body = if self.evaluate(condition, location)?.condition(location)? { then_body } else { else_body };
                    if let Some(code) = self.scoped(body)? {
                        return Ok(Some(code));
                    }
                }
                Statement::Perform { variable, start, step, until, body } => {
                    let start = self.evaluate(start, location)?.integer(location)?;
                    let step = self.evaluate(step, location)?.integer(location)?;
                    if step == 0 {
                        return Err(runtime(location, "PERFORM step cannot be zero"));
                    }
                    self.environment.set(variable, Value::Integer(start), location)?;
                    // Test the condition before the body, even on the first
                    // iteration; evaluate the step expression only once.
                    while !self.evaluate(until, location)?.condition(location)? {
                        if let Some(code) = self.scoped(body)? {
                            return Ok(Some(code));
                        }
                        let current = self.environment.get(variable, location)?.integer(location)?;
                        let next = current.checked_add(step).ok_or_else(|| runtime(location, "loop counter overflow"))?;
                        self.environment.set(variable, Value::Integer(next), location)?;
                    }
                }
            }
        }
        Ok(None)
    }

    fn scoped(&mut self, statements: &[LocatedStatement]) -> Result<Option<u8>, Error> {
        self.environment.push();
        let result = self.block(statements);
        // Do not use ? before pop: that would leak this scope on an error.
        self.environment.pop();
        result
    }

    fn evaluate(&self, expr: &Expr, location: Location) -> Result<Value, Error> {
        match expr {
            Expr::Integer(value) => Ok(Value::Integer(*value)),
            Expr::String(value) => Ok(Value::String(value.clone())),
            Expr::Boolean(value) => Ok(Value::Boolean(*value)),
            Expr::Variable(name) => self.environment.get(name, location),
            Expr::Negate(expr) => self.evaluate(expr, location)?.integer(location)?
                .checked_neg().map(Value::Integer).ok_or_else(|| runtime(location, "integer overflow")),
            Expr::Binary(left, operator, right) => {
                let left = self.evaluate(left, location)?;
                let right = self.evaluate(right, location)?;
                binary(left, *operator, right, location)
            }
        }
    }
}

fn boolean(value: bool) -> Value {
    Value::Boolean(if value { Truth::Yes } else { Truth::No })
}

/// Centralize operator semantics so every expression uses the same checked
/// arithmetic and type rules, rather than depending on Rust's build mode.
fn binary(left: Value, operator: Operator, right: Value, location: Location) -> Result<Value, Error> {
    match operator {
        Operator::Concat => Ok(Value::String(format!("{left}{right}"))),
        Operator::Equal | Operator::NotEqual => {
            if left.kind() != right.kind() {
                return Err(runtime(location, "equality requires matching types"));
            }
            Ok(boolean(if operator == Operator::Equal { left == right } else { left != right }))
        }
        operator => {
            let left = left.integer(location)?;
            let right = right.integer(location)?;
            let result = match operator {
                Operator::Add => left.checked_add(right),
                Operator::Subtract => left.checked_sub(right),
                Operator::Multiply => left.checked_mul(right),
                Operator::Divide if right == 0 => return Err(runtime(location, "division by zero")),
                Operator::Divide => left.checked_div(right),
                Operator::Modulo if right == 0 => return Err(runtime(location, "remainder by zero")),
                Operator::Modulo => left.checked_rem(right),
                Operator::Less => return Ok(boolean(left < right)),
                Operator::LessEqual => return Ok(boolean(left <= right)),
                Operator::Greater => return Ok(boolean(left > right)),
                Operator::GreaterEqual => return Ok(boolean(left >= right)),
                _ => unreachable!("non-integer operators handled above"),
            };
            result.map(Value::Integer).ok_or_else(|| runtime(location, "integer overflow"))
        }
    }
}
