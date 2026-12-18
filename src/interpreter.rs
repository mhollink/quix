//! A tree-walking interpreter executes AST nodes directly. Only the CLI deals
//! with terminal handles; the core receives interchangeable input/output streams.

use crate::ast::{
    CatchArm, CatchKind, ExceptionField, Expr, Function, LocatedStatement, MatchArm, Operator,
    PassingMode, Pattern, Program, Statement, Truth, Type,
};
use crate::environment::Environment;
use crate::error::{runtime, Error, Location, Phase};
use crate::memory::{Pointer, Slot};
use crate::streams::Streams;
use crate::value::{require_type, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, Write};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Execution {
    pub output: String,
    pub exit_code: u8,
}

pub(crate) fn execute(
    program: &Program,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<u8, Error> {
    let mut interpreter = Interpreter {
        environment: Environment::new(),
        streams: Streams::new(input, output),
        functions: &program.functions,
        call_depth: 0,
        namespace: None,
    };
    match interpreter.block(&program.statements)? {
        Flow::Exit(code) => Ok(code),
        _ => Err(runtime(
            program
                .statements
                .last()
                .map(|line| line.location)
                .unwrap_or(Location {
                    physical_line: 1,
                    line_number: None,
                }),
            "program terminated without EXIT PROGRAM",
        )),
    }
}

/// A statement block can fall through, return a function value or exit the
/// program. An enum captures these distinct paths; Result still handles errors.
enum Flow {
    Continue,
    Exit(u8),
    Return(Value, Location),
}

struct Interpreter<'a> {
    environment: Environment,
    streams: Streams<'a>,
    functions: &'a BTreeMap<String, Function>,
    call_depth: usize,
    namespace: Option<String>,
}

impl Interpreter<'_> {
    fn block(&mut self, statements: &[LocatedStatement]) -> Result<Flow, Error> {
        for line in statements {
            let location = line.location;
            match &line.statement {
                Statement::Let { name, kind, value } => {
                    let value = self.evaluate(value, location)?;
                    self.environment.declare(name, kind, value, location)?;
                }
                Statement::Set { target, value } => {
                    // Resolve the target and any index before evaluating the
                    // right-hand side. Hold a slot handle, not a RefCell borrow.
                    let (slot, index) = match target {
                        Expr::Index(base, index) => {
                            let slot = self.resolve_place(base, location)?;
                            let index = self.evaluate(index, location)?.integer(location)?;
                            (slot, Some(index))
                        }
                        place => (self.resolve_place(place, location)?, None),
                    };
                    let value = self.evaluate(value, location)?;
                    if let Some(index) = index {
                        slot.write_index(index, value, location)?;
                    } else {
                        slot.write(value, location)?;
                    }
                }
                Statement::Display(expr) => {
                    let value = self.evaluate(expr, location)?;
                    self.streams.display(&value, location)?;
                }
                Statement::Accept(name) => {
                    // Lookup and validate the binding before consuming input.
                    // Write only after successful parsing, preserving the old
                    // value on an error and honoring existing alias semantics.
                    let slot = self.environment.slot(name, location)?;
                    let value = self.streams.accept(&slot.kind(), location)?;
                    slot.write(value, location)?;
                }
                Statement::Exit(expr) => {
                    let code = self.evaluate(expr, location)?.integer(location)?;
                    return Ok(Flow::Exit(u8::try_from(code).map_err(|_| {
                        runtime(location, "exit code must be between 0 and 255")
                    })?));
                }
                Statement::Return(expr) => {
                    return Ok(Flow::Return(self.evaluate(expr, location)?, location))
                }
                Statement::Throw(expr) => {
                    let error = match self.evaluate(expr, location)? {
                        Value::String(message) => Error::new(Phase::Exception, location, message),
                        // Rethrowing the entire diagnostic retains the original
                        // phase and location, including its originating file.
                        Value::Exception(error) => error,
                        _ => {
                            return Err(runtime(
                                location,
                                "THROW EXCEPTION WITH requires STRING or EXCEPTION",
                            ))
                        }
                    };
                    return Err(error);
                }
                Statement::Attempt {
                    body,
                    catches,
                    finally,
                } => match self.attempt(body, catches, finally)? {
                    Flow::Continue => {}
                    flow => return Ok(flow),
                },
                Statement::If {
                    condition,
                    then_body,
                    else_body,
                } => {
                    let body = if self.evaluate(condition, location)?.condition(location)? {
                        then_body
                    } else {
                        else_body
                    };
                    match self.scoped(body)? {
                        Flow::Continue => {}
                        flow => return Ok(flow),
                    }
                }
                Statement::Match { subjects, arms } => {
                    let mut values = Vec::new();
                    for subject in subjects {
                        values.push(self.evaluate(subject, location)?);
                    }
                    match self.match_values(&values, arms, location)? {
                        Flow::Continue => {}
                        flow => return Ok(flow),
                    }
                }
                Statement::Perform {
                    variable,
                    start,
                    step,
                    until,
                    body,
                } => {
                    let start = self.evaluate(start, location)?.integer(location)?;
                    let step = self.evaluate(step, location)?.integer(location)?;
                    if step == 0 {
                        return Err(runtime(location, "PERFORM step cannot be zero"));
                    }
                    self.environment
                        .set(variable, Value::Integer(start), location)?;
                    // Test the condition before the body, even on the first
                    // iteration; evaluate the step expression only once.
                    while !self.evaluate(until, location)?.condition(location)? {
                        match self.scoped(body)? {
                            Flow::Continue => {}
                            flow => return Ok(flow),
                        }
                        let current = self
                            .environment
                            .get(variable, location)?
                            .integer(location)?;
                        let next = current
                            .checked_add(step)
                            .ok_or_else(|| runtime(location, "loop counter overflow"))?;
                        self.environment
                            .set(variable, Value::Integer(next), location)?;
                    }
                }
            }
        }
        Ok(Flow::Continue)
    }

    fn scoped(&mut self, statements: &[LocatedStatement]) -> Result<Flow, Error> {
        self.environment.push();
        let result = self.block(statements);
        // Do not use ? before pop: that would leak this scope on an error.
        self.environment.pop();
        result
    }

    /// Capture the pending result before running FINALLY. Using ? on the
    /// attempted block here would skip cleanup, including on an error.
    fn attempt(
        &mut self,
        body: &[LocatedStatement],
        catches: &[CatchArm],
        finally: &[LocatedStatement],
    ) -> Result<Flow, Error> {
        let pending = match self.scoped(body) {
            Ok(flow) => Ok(flow),
            Err(error) => {
                // Capture the original source before exposing a diagnostic
                // as a value; later rethrows may cross module boundaries.
                let origin = match &self.namespace {
                    Some(module) => format!("{module}.qxm"),
                    None => "<main>".to_owned(),
                };
                let error = error.in_file(origin);
                let handler = catches.iter().find(|arm| match arm.kind {
                    CatchKind::Runtime => error.phase == Phase::Runtime,
                    CatchKind::Exception => error.phase == Phase::Exception,
                    CatchKind::Any => matches!(error.phase, Phase::Runtime | Phase::Exception),
                });
                if let Some(arm) = handler {
                    self.environment.push();
                    let result = (|| {
                        self.environment.declare(
                            &arm.name,
                            &Type::Exception,
                            Value::Exception(error),
                            arm.location,
                        )?;
                        self.block(&arm.body)
                    })();
                    self.environment.pop();
                    result
                } else {
                    Err(error)
                }
            }
        };
        // A normally completing FINALLY preserves the pending result.
        // An abrupt FINALLY (RETURN or error) deliberately supersedes it.
        match self.scoped(finally) {
            Ok(Flow::Continue) => pending,
            replacement => replacement,
        }
    }

    fn match_values(
        &mut self,
        values: &[Value],
        arms: &[MatchArm],
        location: Location,
    ) -> Result<Flow, Error> {
        for arm in arms {
            let mut bindings = Vec::new();
            // Bindings are staged locally. A partially matching arm must
            // not introduce variables into the environment of the next arm.
            if !arm
                .patterns
                .iter()
                .zip(values)
                .all(|(pattern, value)| matches_pattern(pattern, value, &mut bindings))
            {
                continue;
            }
            self.environment.push();
            let result = (|| {
                for (name, value) in bindings {
                    self.environment
                        .declare(&name, &value.kind(), value, arm.location)?;
                }
                self.block(&arm.body)
            })();
            self.environment.pop();
            return result;
        }
        Err(runtime(location, "MATCH had no applicable arm"))
    }

    /// Lvalues designate storage; rvalues describe the current value.
    /// Keeping resolution separate from evaluate is what lets aliases,
    /// dereferences and assignment share one source of truth.
    fn resolve_place(&mut self, place: &Expr, location: Location) -> Result<Slot, Error> {
        match place {
            Expr::Variable(name) => self.environment.slot(name, location),
            Expr::Dereference(pointer) => self
                .evaluate(pointer, location)?
                .pointer(location)?
                .resolve(location),
            _ => Err(runtime(
                location,
                "reference requires an addressable variable or dereference",
            )),
        }
    }

    fn call(&mut self, name: &str, arguments: &[Expr], location: Location) -> Result<Value, Error> {
        // This reference is to the immutable AST, not the mutable interpreter.
        let functions = self.functions;
        let qualified = if let Some(module) = &self.namespace {
            // Module functions see their own namespace, never the main
            // program's functions or another module's declarations.
            if let Some((explicit, _)) = name.split_once("::") {
                if explicit != module.as_str() {
                    return Err(runtime(location, "modules cannot call other namespaces"));
                }
                name.to_owned()
            } else {
                format!("{module}::{name}")
            }
        } else {
            name.to_owned()
        };
        let function = functions
            .get(&qualified)
            .ok_or_else(|| runtime(location, format!("undefined function {qualified}")))?;
        if arguments.len() != function.parameters.len() {
            return Err(runtime(
                location,
                format!("wrong number of arguments for {name}"),
            ));
        }
        // Limit recursion explicitly rather than risking a Rust stack overflow.
        if self.call_depth >= 64 {
            return Err(runtime(
                location,
                "maximum function call depth (64) exceeded",
            ));
        }
        let mut frame = Environment::new();
        // Each argument is evaluated/resolved once in the caller, left to
        // right. Only then do we replace the environment with the call frame.
        for (parameter, argument) in function.parameters.iter().zip(arguments) {
            let specification = &parameter.specification;
            match specification.mode {
                PassingMode::Reference => {
                    let slot = self.resolve_place(argument, location)?;
                    frame.alias(&parameter.name, &specification.kind, slot, location)?;
                }
                PassingMode::ReferenceOrTemporary if argument.is_place() => {
                    let slot = self.resolve_place(argument, location)?;
                    frame.alias(&parameter.name, &specification.kind, slot, location)?;
                }
                PassingMode::Value | PassingMode::ReferenceOrTemporary => {
                    let value = self.evaluate(argument, location)?;
                    frame.declare(&parameter.name, &specification.kind, value, location)?;
                }
            }
        }
        let previous = std::mem::replace(&mut self.environment, frame);
        let previous_namespace = std::mem::replace(&mut self.namespace, function.module.clone());
        self.call_depth += 1;
        let flow = self.block(&function.body);
        self.call_depth -= 1;
        self.environment = previous;
        self.namespace = previous_namespace;
        // Restore the caller before propagating a failure or checking the
        // return value. Each call, including recursion, is isolated.
        let annotate = |error: Error| match &function.module {
            Some(module) => error.in_file(format!("{module}.qxm")),
            None => error,
        };
        match flow.map_err(&annotate)? {
            Flow::Return(value, return_location) => {
                require_type(&function.result, &value, return_location).map_err(&annotate)?;
                Ok(value)
            }
            Flow::Continue => Err(runtime(location, format!("function {name} did not RETURN"))),
            Flow::Exit(_) => Err(runtime(location, "function cannot EXIT PROGRAM")),
        }
    }

    fn evaluate(&mut self, expr: &Expr, location: Location) -> Result<Value, Error> {
        match expr {
            Expr::Integer(value) => Ok(Value::Integer(*value)),
            Expr::String(value) => Ok(Value::String(value.clone())),
            Expr::Boolean(value) => Ok(Value::Boolean(*value)),
            Expr::Variable(name) => self.environment.get(name, location),
            Expr::Array { element, items } => {
                let mut values = Vec::new();
                for item in items {
                    let value = self.evaluate(item, location)?;
                    require_type(element, &value, location)?;
                    values.push(value);
                }
                Ok(Value::Array {
                    element: element.clone(),
                    items: values,
                })
            }
            Expr::Index(value, index) => {
                let value = self.evaluate(value, location)?;
                let index = self.evaluate(index, location)?.integer(location)?;
                value.index(index, location)
            }
            Expr::Length(value) => self.evaluate(value, location)?.length(location),
            Expr::ExceptionField(field, expression) => {
                let Value::Exception(error) = self.evaluate(expression, location)? else {
                    return Err(runtime(location, "exception accessor requires EXCEPTION"));
                };
                Ok(Value::String(match field {
                    ExceptionField::Message => error.message,
                    ExceptionField::Phase => error.phase.to_string().to_ascii_uppercase(),
                    ExceptionField::Diagnostic => error.to_string(),
                }))
            }
            Expr::Call { name, arguments } => self.call(name, arguments, location),
            Expr::Null(kind) => Ok(Value::Pointer(Pointer::null(kind.clone()))),
            Expr::AddressOf(place) => Ok(Value::Pointer(
                self.resolve_place(place, location)?.address(),
            )),
            Expr::Dereference(_) => Ok(self.resolve_place(expr, location)?.read()),
            Expr::Negate(expr) => self
                .evaluate(expr, location)?
                .integer(location)?
                .checked_neg()
                .map(Value::Integer)
                .ok_or_else(|| runtime(location, "integer overflow")),
            Expr::Binary(left, operator, right) => {
                let left = self.evaluate(left, location)?;
                let right = self.evaluate(right, location)?;
                binary(left, *operator, right, location)
            }
        }
    }
}

/// Patterns are pure tests (plus bindings): first-match semantics remain
/// deterministic and subjects are never evaluated more than once.
fn matches_pattern(pattern: &Pattern, value: &Value, bindings: &mut Vec<(String, Value)>) -> bool {
    match (pattern, value) {
        (Pattern::Wildcard, _) => true,
        (Pattern::Bind(name), value) => {
            bindings.push((name.clone(), value.clone()));
            true
        }
        (Pattern::Integer(expected), Value::Integer(actual)) => expected == actual,
        (Pattern::String(expected), Value::String(actual)) => expected == actual,
        (Pattern::Boolean(expected), Value::Boolean(actual)) => expected == actual,
        (Pattern::Array(patterns), Value::Array { items, .. }) => {
            patterns.len() == items.len()
                && patterns
                    .iter()
                    .zip(items)
                    .all(|(pattern, item)| matches_pattern(pattern, item, bindings))
        }
        _ => false,
    }
}

fn boolean(value: bool) -> Value {
    Value::Boolean(if value { Truth::Yes } else { Truth::No })
}

/// Centralize operator semantics so every expression uses the same checked
/// arithmetic and type rules, rather than depending on Rust's build mode.
fn binary(
    left: Value,
    operator: Operator,
    right: Value,
    location: Location,
) -> Result<Value, Error> {
    match operator {
        Operator::Concat => Ok(Value::String(format!("{left}{right}"))),
        Operator::Equal | Operator::NotEqual => {
            if left.kind() != right.kind() {
                return Err(runtime(location, "equality requires matching types"));
            }
            Ok(boolean(if operator == Operator::Equal {
                left == right
            } else {
                left != right
            }))
        }
        operator => {
            let left = left.integer(location)?;
            let right = right.integer(location)?;
            let result = match operator {
                Operator::Add => left.checked_add(right),
                Operator::Subtract => left.checked_sub(right),
                Operator::Multiply => left.checked_mul(right),
                Operator::Divide if right == 0 => {
                    return Err(runtime(location, "division by zero"))
                }
                Operator::Divide => left.checked_div(right),
                Operator::Modulo if right == 0 => {
                    return Err(runtime(location, "remainder by zero"))
                }
                Operator::Modulo => left.checked_rem(right),
                Operator::Less => return Ok(boolean(left < right)),
                Operator::LessEqual => return Ok(boolean(left <= right)),
                Operator::Greater => return Ok(boolean(left > right)),
                Operator::GreaterEqual => return Ok(boolean(left >= right)),
                _ => unreachable!("non-integer operators handled above"),
            };
            result
                .map(Value::Integer)
                .ok_or_else(|| runtime(location, "integer overflow"))
        }
    }
}
