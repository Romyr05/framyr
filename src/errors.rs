use std::fmt;
use std::io;

use crate::token_types::{Token, TokenType};

// Errors reported while scanning source text.
pub enum ScanError {
    UnterminatedString { line: usize },
    UnexpectedChar { line: usize, ch: char },
    UnterminatedComment { line: usize },
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScanError::UnterminatedString { line } => {
                write!(f, "[line {}] Error: Unterminated string.", line)
            }
            ScanError::UnexpectedChar { line, ch } => {
                write!(f, "[line {}] Error: Unexpected character: {}", line, ch)
            }
            ScanError::UnterminatedComment { line } => {
                write!(f, "[line {}] Error: Unterminated comment", line)
            }
        }
    }
}

#[derive(Debug)]
pub struct ParseError<'a> {
    pub token: Token<'a>,
    pub message: String,
}

impl fmt::Display for ParseError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let line = self.token.line;
        match self.token.token_type {
            TokenType::Eof => write!(f, "[line {}] Error at end: {}", line, self.message),
            TokenType::Newline => {
                write!(f, "[line {}] Error at end of line: {}", line, self.message)
            }
            _ => write!(
                f,
                "[line {}] Error at '{}': {}",
                line, self.token.lexeme, self.message
            ),
        }
    }
}

impl std::error::Error for ParseError<'_> {}

// Runtime errors carry the source line and what went wrong (#107).
#[derive(Debug)]
pub struct RuntimeError {
    pub line: usize,
    pub kind: RuntimeErrorKind,
}

impl RuntimeError {
    // Every runtime failure has the same shape, so construction lives in one
    // place instead of spelling out the struct at every error site.
    pub fn new(line: usize, kind: RuntimeErrorKind) -> Self {
        RuntimeError { line, kind }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[line {}] Runtime error: {}", self.line, self.kind)
    }
}

// Every kind of runtime error, listed once. An error site picks a kind and
// fills in its details; the text is written only here, in Display, so the
// same error always reads the same way and tests can match on the kind.
#[derive(Debug, PartialEq)]
pub enum RuntimeErrorKind {
    // ---- variables
    UndefinedVariable(String),
    // declared with `let x` but never given a value
    UsedBeforeAssignment(String),
    AlreadyDeclared(String),
    AssignToConstant(String),
    // ---- operators
    OperandMustBeNumber,
    OperandsMustBeNumbers,
    OperandsMustBeNumbersOrStrings,
    UnknownUnaryOperator,
    UnsupportedOperator,
    // ---- calls
    NotCallable,
    WrongArgumentCount {
        expected: usize,
        got: usize,
    },
    // a function with defaults: how many positional arguments it accepts
    WrongArgumentRange {
        min: usize,
        max: usize,
        got: usize,
    },
    UnknownArgument(String),
    ArgumentGivenTwice(String),
    MissingArgument(String),
    // the str is the native's name, e.g. "print"
    NamedArgumentToNative(&'static str),
    StackOverflow,
    LengthExpectsStringOrArray,
    // ---- arrays
    NotIndexable,
    NotAnObject,
    NoSuchField(String),
    IndexNotWholeNumber,
    IndexOutOfRange {
        index: f64,
        length: usize,
    },
    NotIterable,
    // ---- element attributes
    // the str is the attribute name, e.g. "padding"
    AttributeMustBeString(&'static str),
    AttributeMustBeText(&'static str),
    AttributeMustBeBoolean(&'static str),
    AttributeMustBeNumberOrString(&'static str),
    InvalidAttributeValue {
        attribute: &'static str,
        value: String,
    },
    // ---- element bodies and linked files
    // the str is the body's element name, e.g. "script"
    ComponentInRawBody(&'static str),
    ElementInRawBody(&'static str),
    StyleBodyClosesStyle,
    SrcMustBeString,
    CannotReadFile(String),
    LinkedFileClosesTag {
        path: String,
        tag: &'static str,
    },
    // the str is the event attribute name, e.g. "on_click"
    BadEventHandler(&'static str),
    // ---- render
    RenderNeedsSourceFile,
    RenderExpectsComponent,
    // the str is the option name, e.g. "title"
    RenderOptionNotText(&'static str),
    RenderWriteFailed {
        path: String,
        reason: String,
    },
}

impl fmt::Display for RuntimeErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use RuntimeErrorKind::*;
        match self {
            UndefinedVariable(name) => write!(f, "Undefined variable '{}'.", name),
            UsedBeforeAssignment(name) => {
                write!(f, "Variable '{}' used before assignment.", name)
            }
            AlreadyDeclared(name) => write!(f, "Variable '{}' already declared.", name),
            AssignToConstant(name) => write!(f, "Cannot assign to constant '{}'.", name),
            OperandMustBeNumber => write!(f, "Operand must be a number."),
            OperandsMustBeNumbers => write!(f, "Operands must be numbers."),
            OperandsMustBeNumbersOrStrings => {
                write!(f, "Operands must be two numbers or two strings.")
            }
            UnknownUnaryOperator => write!(f, "Unknown unary operator."),
            UnsupportedOperator => write!(f, "Operator not supported."),
            NotCallable => write!(f, "Can only call functions."),
            WrongArgumentCount { expected, got } => {
                write!(f, "Expected {} arguments but got {}.", expected, got)
            }
            WrongArgumentRange { min, max, got } => {
                write!(f, "Expected {} to {} arguments but got {}.", min, max, got)
            }
            UnknownArgument(name) => write!(f, "Unknown argument '{}'.", name),
            ArgumentGivenTwice(name) => write!(f, "Argument '{}' given twice.", name),
            MissingArgument(name) => write!(f, "Missing argument '{}'.", name),
            NamedArgumentToNative(name) => {
                write!(f, "{}() does not take named arguments.", name)
            }
            StackOverflow => write!(f, "Stack overflow."),
            LengthExpectsStringOrArray => write!(f, "length() expects a string or an array."),
            NotIndexable => write!(f, "Can only index arrays."),
            NotAnObject => write!(f, "Can only read fields of objects."),
            NoSuchField(name) => write!(f, "Object has no field '{}'.", name),
            IndexNotWholeNumber => write!(f, "Array index must be a whole number."),
            IndexOutOfRange { index, length } => write!(
                f,
                "Index {} is out of range for an array of length {}.",
                index, length
            ),
            NotIterable => write!(f, "for can only loop over arrays."),
            AttributeMustBeString(attribute) => write!(f, "{} must be a string.", attribute),
            AttributeMustBeText(attribute) => write!(f, "{} must be text.", attribute),
            AttributeMustBeBoolean(attribute) => {
                write!(f, "{} must be true or false.", attribute)
            }
            AttributeMustBeNumberOrString(attribute) => {
                write!(f, "{} must be a number or a string.", attribute)
            }
            InvalidAttributeValue { attribute, value } => {
                write!(f, "Invalid value '{}' for '{}'.", value, attribute)
            }
            ComponentInRawBody(body) => {
                write!(f, "Components are not allowed inside a {} body.", body)
            }
            ElementInRawBody(body) => write!(f, "Elements are not allowed inside a {} body.", body),
            StyleBodyClosesStyle => write!(
                f,
                "Style body contains '</style>', which would end the style early."
            ),
            SrcMustBeString => write!(f, "src must be a string."),
            CannotReadFile(path) => write!(f, "Cannot read file '{}'.", path),
            LinkedFileClosesTag { path, tag } => write!(
                f,
                "File '{}' contains '</{}>', which cannot be inlined.",
                path, tag
            ),
            BadEventHandler(attribute) => write!(
                f,
                "{} handler must be a string or a script component.",
                attribute
            ),
            RenderNeedsSourceFile => write!(f, "render() requires running a .fmyr file."),
            RenderExpectsComponent => {
                write!(f, "render() expects an element or a component value.")
            }
            RenderOptionNotText(option) => {
                write!(f, "{} expects text, not a component.", option)
            }
            RenderWriteFailed { path, reason } => {
                write!(f, "Failed to write '{}': {}", path, reason)
            }
        }
    }
}

pub enum CliError {
    Io(io::Error),
    Usage(String),
    Compile(String),
    Runtime(String),
}

impl CliError {
    pub fn exit_code(&self) -> u8 {
        match self {
            CliError::Io(_) => 74,
            CliError::Usage(_) => 64,
            CliError::Compile(_) => 65,
            CliError::Runtime(_) => 70,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::Io(error) => write!(f, "I/O error: {}", error),
            CliError::Usage(message) | CliError::Compile(message) | CliError::Runtime(message) => {
                write!(f, "{}", message)
            }
        }
    }
}

impl From<io::Error> for CliError {
    fn from(error: io::Error) -> Self {
        CliError::Io(error)
    }
}
