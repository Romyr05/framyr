use crate::environment::Function;
use crate::natives::Native;
use crate::parser::TopLevel;
use crate::token_types::{Token, TokenType};

use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)] // Bool/Nil are part of the value model
pub enum Value {
    Number(f64),
    Str(String), // owned, so Value needs no lifetime
    Bool(bool),
    Nil,
    // A component literal rendered to markup. It is trusted: when used as a
    // child its parts are inserted raw instead of being HTML-escaped. Shared
    // through Rc, so reading or reusing a component copies a pointer, not its
    // HTML.
    Component(Rc<Markup>),
    // A script component's raw JavaScript body. It renders as <script>...</script>
    // when used as a child, and can later be used directly as an event handler.
    Script(String),
    // A user function: its definition plus the scope it was created in (its
    // closure). Shared through Rc, so passing a function around copies a pointer.
    Function(Rc<Function>),
    // A built-in function written in Rust, such as print.
    Native(Native),
    // An array literal's items (#132). Shared through Rc, so passing an array
    // around copies a pointer, not its items.
    Array(Rc<Array>),
    // An object literal's fields, in source order (#132). Shared through Rc
    // like an array.
    Object(Rc<Object>),
}

// The fields of an object value, in the order they were written. == compares
// identity, as for arrays.
#[derive(Debug)]
pub struct Object {
    pub fields: Vec<(String, Value)>,
}

impl PartialEq for Object {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

// The items of an array value. A struct of its own only so == can compare
// identity: two arrays are equal only if they are the same array, as in
// JavaScript, which islands compile to. [1] == [1] is false.
#[derive(Debug)]
pub struct Array {
    pub items: Vec<Value>,
}

impl PartialEq for Array {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Value {
    // Markup values are already generated HTML/JS and bypass text escaping.
    pub fn is_markup(&self) -> bool {
        matches!(self, Value::Component(_) | Value::Script(_))
    }

    // The markup this value contributes when inserted into a page, or the
    // value itself back when it is not markup. Takes the value by ownership so
    // a component's Rc is moved, never its HTML copied. A script value is
    // JavaScript, so it goes to the end of <body> like every script.
    pub fn into_markup(self) -> Result<Rc<Markup>, Value> {
        match self {
            Value::Component(markup) => Ok(markup),
            Value::Script(javascript) => {
                let mut markup = Markup::default();
                markup.end.push_str(&script_tag(&javascript));
                Ok(Rc::new(markup))
            }
            other => Err(other),
        }
    }
}

// Which of a fragment's three parts a shared child contributes to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Section {
    Head,
    Body,
    End,
}

// One run of output: text generated here, or a pointer to a component built
// earlier. A shared child is not copied; its text is written once, when the
// whole document is flattened.
#[derive(Debug, Clone)]
enum Piece {
    Text(String),
    Shared(Rc<Markup>, Section),
}

// One part of a fragment (head, body, or end) as a list of pieces.
// Consecutive text is merged into one Text piece, so a part built without
// components is a single string.
#[derive(Debug, Clone, Default)]
pub struct Part {
    pieces: Vec<Piece>,
}

impl Part {
    pub fn push_str(&mut self, text: &str) {
        match self.pieces.last_mut() {
            Some(Piece::Text(last)) => last.push_str(text),
            _ => self.pieces.push(Piece::Text(text.to_string())),
        }
    }

    pub fn push(&mut self, c: char) {
        match self.pieces.last_mut() {
            Some(Piece::Text(last)) => last.push(c),
            _ => self.pieces.push(Piece::Text(c.to_string())),
        }
    }

    // Move another part's pieces onto the end of this one.
    fn append(&mut self, other: Part) {
        for piece in other.pieces {
            match piece {
                Piece::Text(text) => self.push_str(&text),
                shared => self.pieces.push(shared),
            }
        }
    }

    // Write this part's full text into `out`, following shared children.
    fn write_to(&self, out: &mut String) {
        for piece in &self.pieces {
            match piece {
                Piece::Text(text) => out.push_str(text),
                Piece::Shared(markup, section) => markup.section(*section).write_to(out),
            }
        }
    }
}

// Generated output split by where it belongs in the document. CSS is collected
// into <head>, JavaScript into the end of <body>, and everything else stays in
// source order in `body`. A component keeps all three, so a style or script
// inside a bound component still lands in the right place when it is reused.
//
// A component inside another component is stored as a pointer (Piece::Shared),
// so nesting components never copies the inner one's HTML. The text is copied
// exactly once, by write_head/write_body/write_end or to_html.
#[derive(Debug, Clone, Default)]
pub struct Markup {
    pub head: Part,
    pub body: Part,
    pub end: Part,
}

impl Markup {
    fn section(&self, section: Section) -> &Part {
        match section {
            Section::Head => &self.head,
            Section::Body => &self.body,
            Section::End => &self.end,
        }
    }

    // Insert a component after this fragment's content, part by part, by
    // pointer: its CSS joins head, its HTML joins body here, its JS joins end.
    pub fn append_shared(&mut self, other: &Rc<Markup>) {
        self.head
            .pieces
            .push(Piece::Shared(Rc::clone(other), Section::Head));
        self.body
            .pieces
            .push(Piece::Shared(Rc::clone(other), Section::Body));
        self.end
            .pieces
            .push(Piece::Shared(Rc::clone(other), Section::End));
    }

    // Move another fragment onto the end of this one, part by part: its CSS
    // after this head, its HTML after this body, its JS after this end.
    pub fn append(&mut self, other: Markup) {
        self.head.append(other.head);
        self.body.append(other.body);
        self.end.append(other.end);
    }

    pub fn write_head(&self, out: &mut String) {
        self.head.write_to(out);
    }

    pub fn write_body(&self, out: &mut String) {
        self.body.write_to(out);
    }

    pub fn write_end(&self, out: &mut String) {
        self.end.write_to(out);
    }

    // All parts as one string, in document order (print/--eval output).
    pub fn to_html(&self) -> String {
        let mut out = String::new();
        self.write_head(&mut out);
        self.write_body(&mut out);
        self.write_end(&mut out);
        out
    }
}

// Two components are equal when they produce the same output, however their
// pieces happen to be split or shared.
impl PartialEq for Markup {
    fn eq(&self, other: &Self) -> bool {
        [Section::Head, Section::Body, Section::End]
            .iter()
            .all(|&section| {
                let (mut a, mut b) = (String::new(), String::new());
                self.section(section).write_to(&mut a);
                other.section(section).write_to(&mut b);
                a == b
            })
    }
}

// The HTML parser ends a script at the first `</script` (any letter case), even
// inside a JavaScript string. Writing `<\/script` instead keeps the block open,
// and JavaScript reads `\/` as `/`. Only that sequence is changed: other `</`,
// such as `x</re/`, are real code where a backslash would be a syntax error.
pub fn script_tag(javascript: &str) -> String {
    // ASCII lowercasing keeps byte positions, so indices match `javascript`.
    let lower = javascript.to_ascii_lowercase();
    let mut escaped = String::with_capacity(javascript.len());
    let mut copied = 0;
    for (start, _) in lower.match_indices("</script") {
        escaped.push_str(&javascript[copied..start]);
        escaped.push_str("<\\/");
        copied = start + 2;
    }
    escaped.push_str(&javascript[copied..]);
    // `<!--` followed by `<script` switches the parser to a mode where the real
    // `</script>` no longer closes the block. Without `<!--` that mode can't start.
    let escaped = escaped.replace("<!--", "<\\!--");
    format!("<script>{}</script>", escaped)
}

pub fn style_tag(css: &str) -> String {
    format!("<style>{}</style>", css)
}

#[derive(Debug, Clone)]
pub struct Element<'a> {
    pub kind: TokenType,
    pub attributes: Vec<Attribute<'a>>,
    pub children: Vec<TopLevel<'a>>,
    // line of the element keyword, used for diagnostics about the element itself
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct Attribute<'a> {
    // Canonical name from the component spec. Contextual option names such as
    // `type` are resolved to their static spelling during parsing, so runtime
    // diagnostics can still carry &'static str.
    pub name: &'static str,
    pub value: Expr<'a>,
    // line of the attribute name, used for diagnostics that point at the attribute
    pub line: usize,
}

// Named document options on render(...): title = "..." and lang = "...".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderOptionKind {
    Title,
    Lang,
}

impl RenderOptionKind {
    pub fn name(self) -> &'static str {
        match self {
            RenderOptionKind::Title => "title",
            RenderOptionKind::Lang => "lang",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RenderOption<'a> {
    pub kind: RenderOptionKind,
    pub value: Expr<'a>,
}

// What the parser knows about a function: its name (None for a function
// expression), parameters, and body. Kept behind Rc in the AST so that
// creating a function value at run time copies a pointer, not the body.
#[derive(Debug)]
pub struct FunctionDef<'a> {
    pub name: Option<String>,
    pub params: Vec<Param<'a>>,
    pub body: Vec<TopLevel<'a>>,
    pub line: usize,
}

// One parameter: its name, and the default used when a call leaves it out
// (`color = "blue"`). The default is evaluated at each call that needs it.
#[derive(Debug)]
pub struct Param<'a> {
    pub name: String,
    pub default: Option<Expr<'a>>,
}

impl FunctionDef<'_> {
    // How many parameters have no default: the fewest arguments a call needs.
    // Defaults only come after every parameter without one.
    pub fn required_params(&self) -> usize {
        self.params
            .iter()
            .take_while(|param| param.default.is_none())
            .count()
    }
}

// `name = value` in a call, after the positional arguments; line points at
// the name for error messages.
#[derive(Debug, Clone)]
pub struct NamedArgument<'a> {
    pub name: String,
    pub value: Expr<'a>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub enum Expr<'a> {
    Literal {
        value: Value,
    },
    Unary {
        operator: Token<'a>,
        right: Box<Expr<'a>>,
    },
    Binary {
        left: Box<Expr<'a>>,
        operator: Token<'a>,
        right: Box<Expr<'a>>,
    },
    Grouping {
        expression: Box<Expr<'a>>,
    },
    // a name like x; keeps its line so errors can point at it
    Variable {
        name: String,
        line: usize,
    },
    // an element literal used as a value: let b = button() { "Hi" }
    Element {
        element: Box<Element<'a>>,
    },
    // function(a, b) { ... } used as a value
    Function {
        def: Rc<FunctionDef<'a>>,
    },
    // callee(arguments, named = value); line is the '(' so errors point at
    // the call. Positional arguments always come before named ones.
    Call {
        callee: Box<Expr<'a>>,
        arguments: Vec<Expr<'a>>,
        named: Vec<NamedArgument<'a>>,
        line: usize,
    },
    // [a, b, c]; line is the '[' so errors point at the literal
    Array {
        elements: Vec<Expr<'a>>,
        line: usize,
    },
    // { name: value, ... }; line is the '{'
    Object {
        fields: Vec<(String, Expr<'a>)>,
        line: usize,
    },
    // object.name; line is the '.' so errors point at the access
    Field {
        object: Box<Expr<'a>>,
        name: String,
        line: usize,
    },
    // object[index]; line is the '[' so errors point at the indexing
    Index {
        object: Box<Expr<'a>>,
        index: Box<Expr<'a>>,
        line: usize,
    },
    // a string with ${name} in it (#102): "Score: ${s}" is the parts
    // ["Score: ", s]. Each part is a string literal or a variable; the
    // evaluator turns each into text and joins them.
    Interpolated {
        parts: Vec<Expr<'a>>,
        line: usize,
    },
}

impl<'a> Expr<'a> {
    // Source line the expression starts on, when it has one. Literals are built
    // without a token, so callers choose their own fallback for those.
    pub fn line(&self) -> Option<usize> {
        match self {
            Expr::Literal { .. } => None,
            Expr::Unary { operator, .. } => Some(operator.line),
            Expr::Binary { operator, .. } => Some(operator.line),
            Expr::Grouping { expression } => expression.line(),
            Expr::Variable { line, .. } => Some(*line),
            Expr::Element { element } => Some(element.line),
            Expr::Function { def } => Some(def.line),
            Expr::Call { line, .. } => Some(*line),
            Expr::Interpolated { line, .. } => Some(*line),
            Expr::Array { line, .. } => Some(*line),
            Expr::Index { line, .. } => Some(*line),
            Expr::Object { line, .. } => Some(*line),
            Expr::Field { line, .. } => Some(*line),
        }
    }
}

// Whether the expression could ever produce markup. Only element literals,
// variables, calls (a function can return a component), indexing, and field
// access (arrays and objects can hold components) can: a literal, a unary, a
// binary, an array or object literal, or a function expression is always a
// plain value. render() uses this to reject impossible roots while parsing and keeps
// the runtime check for variables, whose value is unknown until they run.
pub fn can_be_component(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Element { .. }
        | Expr::Variable { .. }
        | Expr::Call { .. }
        | Expr::Index { .. }
        | Expr::Field { .. } => true,
        Expr::Grouping { expression } => can_be_component(expression),
        // an interpolated string is always a string
        Expr::Literal { .. }
        | Expr::Unary { .. }
        | Expr::Binary { .. }
        | Expr::Function { .. }
        | Expr::Interpolated { .. }
        | Expr::Array { .. }
        | Expr::Object { .. } => false,
    }
}
