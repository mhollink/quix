use crate::ast::{Expr, Operator, Program, Statement, Type};
use crate::error::{Error, Location, Phase};
use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Value {
    Integer(i64),
    String(String),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(value) => write!(f, "{value}"),
            Self::String(value) => write!(f, "{value}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Execution {
    pub output: String,
    pub exit_code: u8,
}

pub(crate) fn execute(program: &Program) -> Result<Execution, Error> {
    let mut variables = HashMap::new();
    let mut output = String::new();

    for located in &program.statements {
        let location = located.location;
        let failure = |message| Error::new(Phase::Runtime, location, message);
        match &located.statement {
            Statement::Let { name, kind, value } => {
                if variables.contains_key(name) {
                    return Err(failure(format!(
                        "variable ${name} has already been declared"
                    )));
                }
                let value = evaluate(value, &variables, location)?;
                let actual_type = match &value {
                    Value::Integer(_) => Type::Integer,
                    Value::String(_) => Type::String,
                };
                if actual_type != *kind {
                    return Err(failure(format!("variable ${name} requires {kind:?}")));
                }
                variables.insert(name.clone(), value);
            }
            Statement::Display(expr) => {
                let value = evaluate(expr, &variables, location)?;
                output.push_str(&value.to_string());
                output.push('\n');
            }
            Statement::Exit(expr) => {
                let value = evaluate(expr, &variables, location)?;
                let exit_code = match value {
                    Value::Integer(code) => u8::try_from(code)
                        .map_err(|_| failure("exit code must be between 0 and 255".into()))?,
                    _ => return Err(failure("exit code must be an integer".into())),
                };
                return Ok(Execution { output, exit_code });
            }
        }
    }

    // The parser enforces this, but never silently succeed if the AST is malformed.
    Err(Error::new(
        Phase::Runtime,
        program
            .statements
            .last()
            .map(|line| line.location)
            .unwrap_or(Location {
                physical_line: 1,
                line_number: None,
            }),
        "program terminated without EXIT PROGRAM",
    ))
}

fn evaluate(
    expr: &Expr,
    variables: &HashMap<String, Value>,
    location: Location,
) -> Result<Value, Error> {
    let failure = |message| Error::new(Phase::Runtime, location, message);
    match expr {
        Expr::Integer(value) => Ok(Value::Integer(*value)),
        Expr::String(value) => Ok(Value::String(value.clone())),
        Expr::Variable(name) => variables
            .get(name)
            .cloned()
            .ok_or_else(|| failure(format!("variable ${name} has not been declared"))),
        Expr::Negate(expr) => match evaluate(expr, variables, location)? {
            Value::Integer(value) => value
                .checked_neg()
                .map(Value::Integer)
                .ok_or_else(|| failure("integer overflow".into())),
            _ => Err(failure("unary minus requires an integer".into())),
        },
        Expr::Binary(left, operator, right) => {
            let left = evaluate(left, variables, location)?;
            let right = evaluate(right, variables, location)?;
            if *operator == Operator::Concat {
                return Ok(Value::String(format!("{left}{right}")));
            }
            match (left, right) {
                (Value::Integer(left), Value::Integer(right)) => {
                    let result = match operator {
                        Operator::Add => left.checked_add(right),
                        Operator::Subtract => left.checked_sub(right),
                        Operator::Multiply => left.checked_mul(right),
                        Operator::Divide if right == 0 => {
                            return Err(failure("division by zero".into()))
                        }
                        Operator::Divide => left.checked_div(right),
                        Operator::Modulo if right == 0 => {
                            return Err(failure("remainder by zero".into()))
                        }
                        Operator::Modulo => left.checked_rem(right),
                        Operator::Concat => unreachable!("concatenation handled above"),
                    };
                    result
                        .map(Value::Integer)
                        .ok_or_else(|| failure("integer overflow".into()))
                }
                _ => Err(failure(
                    "arithmetic requires integers; use . for concatenation".into(),
                )),
            }
        }
    }
}
