// Built-in functions written in Rust. They are ordinary values bound in the
// outermost scope before user code runs, and they go through the same call
// path as user functions, so the arity check applies to them too.
use crate::ast::Value;
use crate::environment::Environment;
use crate::errors::{RuntimeError, RuntimeErrorKind};
use crate::evaluator::stringify;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Native {
    Print,
    ToString,
    Length,
    TypeOf,
}

impl Native {
    // every native, in the order they are bound
    pub const ALL: [Native; 4] = [
        Native::Print,
        Native::ToString,
        Native::Length,
        Native::TypeOf,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Native::Print => "print",
            Native::ToString => "to_string",
            Native::Length => "length",
            Native::TypeOf => "type_of",
        }
    }

    pub fn arity(self) -> usize {
        match self {
            Native::Print | Native::ToString | Native::Length | Native::TypeOf => 1,
        }
    }

    // Run the native. The caller has already checked the argument count, so
    // `args` holds exactly arity() values. `env` is where print's output goes.
    pub fn call(
        self,
        args: Vec<Value>,
        line: usize,
        env: &mut Environment,
    ) -> Result<Value, RuntimeError> {
        let arg = &args[0];
        match self {
            // print writes to the terminal (or the playground's output), never
            // into HTML, and gives null
            Native::Print => {
                env.write_line(&stringify(arg));
                Ok(Value::Nil)
            }
            // the same text print would show
            Native::ToString => Ok(Value::Str(stringify(arg))),
            // counts characters, not bytes, so "é" has length 1; an array's
            // length is its number of items
            Native::Length => match arg {
                Value::Str(text) => Ok(Value::Number(text.chars().count() as f64)),
                Value::Array(array) => Ok(Value::Number(array.items.len() as f64)),
                _ => Err(RuntimeError::new(
                    line,
                    RuntimeErrorKind::LengthExpectsStringOrArray,
                )),
            },
            Native::TypeOf => Ok(Value::Str(type_name(arg).to_string())),
        }
    }
}

// The name type_of() reports for a value.
pub fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Number(_) => "number",
        Value::Str(_) => "string",
        Value::Bool(_) => "bool",
        Value::Nil => "null",
        Value::Component(_) => "component",
        Value::Script(_) => "script",
        Value::Function(_) | Value::Native(_) => "function",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}
