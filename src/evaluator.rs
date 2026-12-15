// Tree-walking evaluator: walks an Expr and produces a runtime Value.
// Post-order traversal: each node evaluates its children before itself.
use crate::ast::{Array, Expr, Object, Value};
use crate::environment::{Environment, NamedValue};
use crate::errors::{RuntimeError, RuntimeErrorKind};
use crate::token_types::{Token, TokenType};

// Expression evaluation is an extension of the environment: it reads bindings
// through Environment::lookup but does not own scope or statement execution.
impl Environment {
    // the one entry point: ask what node this is and do the matching thing.
    // &mut because an element expression runs a body: it can declare bindings,
    // assign, and push/pop scopes.
    pub fn evaluate(&mut self, expr: &Expr<'static>) -> Result<Value, RuntimeError> {
        match expr {
            // literal: value was built during parsing, just hand it back
            Expr::Literal { value } => Ok(value.clone()),
            // grouping: parentheses carry no runtime meaning, evaluate the inside
            Expr::Grouping { expression } => self.evaluate(expression),
            // each part to text the way print shows it, joined in order
            Expr::Interpolated { parts, .. } => {
                let mut text = String::new();
                for part in parts {
                    text.push_str(&stringify(&self.evaluate(part)?));
                }
                Ok(Value::Str(text))
            }
            Expr::Unary { operator, right } => self.eval_unary(operator, right),
            Expr::Binary {
                left,
                operator,
                right,
            } => self.eval_binary(operator, left, right),
            // look the name up, innermost scope first; missing everywhere -> undefined
            Expr::Variable { name, line } => match self.lookup(name) {
                Some(Some(value)) => Ok(value),
                // declared with `let x` but never given a value
                Some(None) => Err(RuntimeError::new(
                    *line,
                    RuntimeErrorKind::UsedBeforeAssignment(name.clone()),
                )),
                None => Err(RuntimeError::new(
                    *line,
                    RuntimeErrorKind::UndefinedVariable(name.clone()),
                )),
            },
            // Element literals are values. A script stores its raw JavaScript
            // body so it can later be used as an event handler; every other
            // component stores its rendered HTML fragment.
            Expr::Element { element } => {
                if element.kind == TokenType::Script {
                    let script = crate::code_generator::generate_script_body(element, self)?;
                    Ok(Value::Script(script))
                } else {
                    let markup = crate::code_generator::generate_fragment(element, self)?;
                    Ok(Value::Component(std::rc::Rc::new(markup)))
                }
            }
            // a function expression closes over the scope it is evaluated in
            Expr::Function { def } => Ok(self.make_function(def)),
            // callee first, then arguments left to right, all in the caller's
            // scope; call() does the checks and runs it
            Expr::Call {
                callee,
                arguments,
                named,
                line,
            } => {
                let callee = self.evaluate(callee)?;
                let mut args = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    args.push(self.evaluate(argument)?);
                }
                // named arguments follow the positional ones in the source,
                // so this keeps left-to-right order
                let mut named_values = Vec::with_capacity(named.len());
                for argument in named {
                    named_values.push(NamedValue {
                        name: argument.name.clone(),
                        value: self.evaluate(&argument.value)?,
                        line: argument.line,
                    });
                }
                self.call(callee, args, named_values, *line)
            }
            // items left to right, then one new array holding them
            Expr::Array { elements, .. } => {
                let mut items = Vec::with_capacity(elements.len());
                for element in elements {
                    items.push(self.evaluate(element)?);
                }
                Ok(Value::Array(std::rc::Rc::new(Array { items })))
            }
            // fields left to right, then one new object holding them
            Expr::Object { fields, .. } => {
                let mut values = Vec::with_capacity(fields.len());
                for (name, value) in fields {
                    values.push((name.clone(), self.evaluate(value)?));
                }
                Ok(Value::Object(std::rc::Rc::new(Object { fields: values })))
            }
            // a missing field is an error rather than null, like a bad index
            Expr::Field { object, name, line } => {
                let Value::Object(object) = self.evaluate(object)? else {
                    return Err(RuntimeError::new(*line, RuntimeErrorKind::NotAnObject));
                };
                match object.fields.iter().find(|(field, _)| field == name) {
                    Some((_, value)) => Ok(value.clone()),
                    None => Err(RuntimeError::new(
                        *line,
                        RuntimeErrorKind::NoSuchField(name.clone()),
                    )),
                }
            }
            // the array, then the index; both are checked before reading
            Expr::Index {
                object,
                index,
                line,
            } => {
                let object = self.evaluate(object)?;
                let index = self.evaluate(index)?;
                let Value::Array(array) = object else {
                    return Err(RuntimeError::new(*line, RuntimeErrorKind::NotIndexable));
                };
                let position = array_index(&index, array.items.len(), *line)?;
                Ok(array.items[position].clone())
            }
        }
    }

    fn eval_unary(
        &mut self,
        operator: &Token,
        right: &Expr<'static>,
    ) -> Result<Value, RuntimeError> {
        let right = self.evaluate(right)?; // operand first
        match operator.token_type {
            // arithmetic negation: operand must be a number
            TokenType::Minus => match right {
                Value::Number(n) => Ok(Value::Number(-n)),
                _ => Err(RuntimeError::new(
                    operator.line,
                    RuntimeErrorKind::OperandMustBeNumber,
                )),
            },
            // logical not -> any value has a truthiness, so this never errors
            TokenType::Not => Ok(Value::Bool(!is_truthy(&right))),
            _ => Err(RuntimeError::new(
                operator.line,
                RuntimeErrorKind::UnknownUnaryOperator,
            )),
        }
    }

    // this is short circuit same as module
    // and/or: evaluate left first; only evaluate right if left doesn't already decide the answer
    fn eval_logical(
        &mut self,
        operator: &Token,
        left: &Expr<'static>,
        right: &Expr<'static>,
    ) -> Result<Value, RuntimeError> {
        let left = is_truthy(&self.evaluate(left)?);
        match operator.token_type {
            // short-circuit: right never runs
            TokenType::LogicAnd if !left => Ok(Value::Bool(false)),
            TokenType::LogicOr if left => Ok(Value::Bool(true)),
            // left didn't decide it, so right's truthiness is the answer
            _ => Ok(Value::Bool(is_truthy(&self.evaluate(right)?))),
        }
    }

    fn eval_binary(
        &mut self,
        operator: &Token,
        left: &Expr<'static>,
        right: &Expr<'static>,
    ) -> Result<Value, RuntimeError> {
        // checked before the operands are evaluated so and/or can skip the right side
        if matches!(
            operator.token_type,
            TokenType::LogicAnd | TokenType::LogicOr
        ) {
            return self.eval_logical(operator, left, right);
        }

        let left = self.evaluate(left)?; // left, then right
        let right = self.evaluate(right)?;

        // each operator checks the types it needs
        match operator.token_type {
            // + adds two numbers or joins two strings, mixing two types -> error
            TokenType::Plus => match (&left, &right) {
                (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a + b)),

                // Foir the concatenation of both string
                (Value::Str(a), Value::Str(b)) => Ok(Value::Str(format!("{}{}", a, b))),
                _ => Err(RuntimeError::new(
                    operator.line,
                    RuntimeErrorKind::OperandsMustBeNumbersOrStrings,
                )),
            },

            TokenType::Minus => {
                let (a, b) = number_operands(operator, &left, &right)?;
                Ok(Value::Number(a - b))
            }
            TokenType::Star => {
                let (a, b) = number_operands(operator, &left, &right)?;
                Ok(Value::Number(a * b))
            }
            TokenType::Slash => {
                let (a, b) = number_operands(operator, &left, &right)?;
                Ok(Value::Number(a / b)) // a / 0 yields inf (IEEE 754)
            }
            // remainder with the sign of the left side, as in JavaScript:
            // -7 % 3 is -1; x % 0 is NaN
            TokenType::Percent => {
                let (a, b) = number_operands(operator, &left, &right)?;
                Ok(Value::Number(a % b))
            }
            TokenType::Caret => {
                let (a, b) = number_operands(operator, &left, &right)?;
                Ok(Value::Number(a.powf(b)))
            }

            // Comparison operators
            TokenType::Less => {
                let (a, b) = number_operands(operator, &left, &right)?;
                Ok(Value::Bool(a < b))
            }

            TokenType::LessEqual => {
                let (a, b) = number_operands(operator, &left, &right)?;
                Ok(Value::Bool(a <= b))
            }
            TokenType::Greater => {
                let (a, b) = number_operands(operator, &left, &right)?;
                Ok(Value::Bool(a > b))
            }
            TokenType::GreaterEqual => {
                let (a, b) = number_operands(operator, &left, &right)?;
                Ok(Value::Bool(a >= b))
            }

            //Equality
            // any pair of types is allowed but different types are never equal
            TokenType::Equality => Ok(Value::Bool(left == right)),
            TokenType::NotEqual => Ok(Value::Bool(left != right)),

            _ => Err(RuntimeError::new(
                operator.line,
                RuntimeErrorKind::UnsupportedOperator,
            )),
        }
    }
}

// A call that gives null, such as print(x), shows nothing: the REPL and
// --eval do not echo it, and an element body adds no text for it (#93).
// Parentheses don't change that: (print(x)) is silent too.
pub(crate) fn is_silent_call(expr: &Expr<'_>, value: &Value) -> bool {
    match expr {
        Expr::Grouping { expression } => is_silent_call(expression, value),
        Expr::Call { .. } => *value == Value::Nil,
        _ => false,
    }
}

// false, null, numeric zero (including -0), and the empty string are falsey.
// Every other value, including NaN, is truthy. One rule is shared by not,
// and/or, if, and while so they cannot disagree.
pub(crate) fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Bool(b) => *b,
        Value::Nil => false,
        Value::Number(n) => *n != 0.0,
        Value::Str(s) => !s.is_empty(),
        _ => true,
    }
}

// Where `index` points in an array of `length` items: a whole number from 0
// to length - 1. Anything else is an error rather than null, so a typo in an
// index stops the build instead of silently printing nothing.
fn array_index(index: &Value, length: usize, line: usize) -> Result<usize, RuntimeError> {
    let Value::Number(n) = *index else {
        return Err(RuntimeError::new(
            line,
            RuntimeErrorKind::IndexNotWholeNumber,
        ));
    };
    if !n.is_finite() || n.fract() != 0.0 {
        return Err(RuntimeError::new(
            line,
            RuntimeErrorKind::IndexNotWholeNumber,
        ));
    }
    if n < 0.0 || n >= length as f64 {
        return Err(RuntimeError::new(
            line,
            RuntimeErrorKind::IndexOutOfRange { index: n, length },
        ));
    }
    Ok(n as usize)
}

// shared type check so the "must be numbers" message is written once
fn number_operands(
    operator: &Token,
    left: &Value,
    right: &Value,
) -> Result<(f64, f64), RuntimeError> {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => Ok((*a, *b)),
        _ => Err(RuntimeError::new(
            operator.line,
            RuntimeErrorKind::OperandsMustBeNumbers,
        )),
    }
}

// how a value prints: numbers trimmed, strings unquoted, nil as "null",
// functions as <fn name>, arrays as [1, 2, "a"], objects as {a: 1, b: "x"}.
// Markup values print as the HTML they represent.
pub fn stringify(value: &Value) -> String {
    match value {
        Value::Number(n) => format!("{}", n), // f64 Display prints 5, not 5.0
        Value::Str(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Nil => "null".to_string(),
        Value::Component(markup) => markup.to_html(),
        Value::Script(js) => crate::ast::script_tag(js),
        Value::Function(function) => format!("{:?}", function),
        Value::Native(native) => format!("<native fn {}>", native.name()),
        Value::Array(_) | Value::Object(_) => stringify_container(value),
    }
}

// [1, [2, 3], "a"] and {a: 1, b: [2]}. Arrays and objects can nest far
// deeper than the parser's 1000 levels (a loop running `a = [a]`), so this
// walks them with a stack of its own instead of recursing: a million levels
// would overflow Rust's stack and abort the process. Each stack entry is an
// array or object being printed and the position of its next item.
fn stringify_container(value: &Value) -> String {
    let mut out = String::new();
    let mut stack: Vec<(&Value, usize)> = Vec::new();
    open_container(value, &mut out, &mut stack);
    while let Some(top) = stack.last_mut() {
        let (current, index) = *top;
        let (len, close) = match current {
            Value::Array(array) => (array.items.len(), ']'),
            Value::Object(object) => (object.fields.len(), '}'),
            _ => unreachable!("only containers are pushed"),
        };
        if index == len {
            out.push(close);
            stack.pop();
            continue;
        }
        top.1 += 1;
        if index > 0 {
            out.push_str(", ");
        }
        let item = match current {
            Value::Array(array) => &array.items[index],
            Value::Object(object) => {
                let (name, value) = &object.fields[index];
                out.push_str(name);
                out.push_str(": ");
                value
            }
            _ => unreachable!("only containers are pushed"),
        };
        match item {
            Value::Array(_) | Value::Object(_) => open_container(item, &mut out, &mut stack),
            item => out.push_str(&stringify_item(item)),
        }
    }
    out
}

// Write a container's opening bracket and push it to be printed.
fn open_container<'v>(value: &'v Value, out: &mut String, stack: &mut Vec<(&'v Value, usize)>) {
    out.push(if matches!(value, Value::Object(_)) {
        '{'
    } else {
        '['
    });
    stack.push((value, 0));
}

// An item that is not an array or object prints like any value, except a string
// keeps its quotes, so ["a, b"] and ["a", "b"] print differently. A quote,
// backslash, newline, or tab inside it is shown as its escape (\", \\, \n, \t).
fn stringify_item(value: &Value) -> String {
    match value {
        Value::Str(text) => {
            let mut out = String::with_capacity(text.len() + 2);
            out.push('"');
            for c in text.chars() {
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\t' => out.push_str("\\t"),
                    c => out.push(c),
                }
            }
            out.push('"');
            out
        }
        other => stringify(other),
    }
}
