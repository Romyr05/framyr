use crate::ast::{Expr, FunctionDef, Markup, Value};
use crate::code_generator::{generate, generate_fragment};
use crate::errors::{RuntimeError, RuntimeErrorKind};
use crate::evaluator::{is_silent_call, is_truthy, stringify};
use crate::natives::Native;
use crate::parser::TopLevel;
use crate::render;
use crate::token_types::TokenType;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

// Calls deeper than this stop with a "Stack overflow." runtime error instead of
// crashing the interpreter (#94). main.rs runs the interpreter on a thread with
// a large stack so this limit is reached before the real stack runs out.
const MAX_CALL_DEPTH: usize = 1000;

// A scope shared by everyone who can still reach it: the code running in it,
// its child scopes, and every function created inside it.
type ScopeRef = Rc<RefCell<Scope>>;

// One scope: the bindings declared in this block, plus the scope around it.
// None as a value means the name was declared with `let x` but has not been
// assigned yet. parent is None only for the outermost (natives) scope.
#[derive(Default)]
pub struct Scope {
    values: HashMap<String, Option<Value>>,
    // names in `values` declared with const (#32); assign refuses them.
    // Bindings are never removed from a scope, so the two never disagree.
    consts: HashSet<String>,
    parent: Option<ScopeRef>,
}

impl Scope {
    fn child_of(parent: &ScopeRef) -> ScopeRef {
        Rc::new(RefCell::new(Scope {
            values: HashMap::new(),
            consts: HashSet::new(),
            parent: Some(Rc::clone(parent)),
        }))
    }
}

// A function value: its definition plus `closure`, the scope it was created
// in. A call's scope uses `closure` as its parent, so the body sees the
// bindings around its definition (lexical scope), not its caller's. Holding
// the Rc also keeps that scope alive after its own block has ended.
pub struct Function {
    pub def: Rc<FunctionDef<'static>>,
    closure: ScopeRef,
}

// Printed by hand: the derived version would print the closure, whose scope
// usually holds this same function, and recurse forever.
impl fmt::Debug for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.def.name {
            Some(name) => write!(f, "<fn {}>", name),
            None => write!(f, "<fn>"),
        }
    }
}

// Two function values are equal only if they are the same function, not two
// functions with the same code: two counters from one factory are different.
impl PartialEq for Function {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

// A named argument after evaluation: `name = value` in a call; line points
// at the name for error messages.
pub struct NamedValue {
    pub name: String,
    pub value: Value,
    pub line: usize,
}

// Whether execution should keep going, stop the program (render), or leave
// the current function with a value (return).
#[derive(Debug, Clone, PartialEq)]
pub enum Flow {
    Continue,
    Stop,
    Return(Value),
}

// The interpreter's state. Scopes form a parent chain: each scope points to
// the one around it, ending at the natives scope. `current` is the scope code
// is running in right now. A scope is freed when nothing points to it any more
// (no running code, no child scope, no function), which is what lets a closure
// keep its defining scope after that block has ended.
pub struct Environment {
    current: ScopeRef,
    // number of function calls running right now, for the depth limit
    depth: usize,
    // Source file being run. render() uses it to choose the sibling .html
    // output path; the REPL has no source file, so this stays None there.
    source_path: Option<PathBuf>,
    // HTML buffers of the element bodies running right now, innermost last
    // (#98). An element inside an if/while in a body is added to the last one.
    // Empty at top level, where an element prints its HTML as before.
    pub(crate) outputs: Vec<Markup>,
    // Playground mode (lib.rs): print output and the rendered page are kept
    // here instead of going to the terminal and a file. None in the CLI.
    capture: Option<Capture>,
}

// What a captured run produced: every printed line, and the page render()
// built, if it ran.
#[derive(Default)]
pub struct Capture {
    pub output: String,
    pub html: Option<String>,
}

impl Default for Environment {
    fn default() -> Self {
        Environment {
            current: global_scope(),
            depth: 0,
            source_path: None,
            outputs: Vec::new(),
            capture: None,
        }
    }
}

// The global scope, whose parent holds the natives. Natives live one level
// out so a program may shadow one at top level (`let length = 3`) instead of
// getting "already declared".
fn global_scope() -> ScopeRef {
    let mut natives = Scope::default();
    for native in Native::ALL {
        natives
            .values
            .insert(native.name().to_string(), Some(Value::Native(native)));
    }
    Scope::child_of(&Rc::new(RefCell::new(natives)))
}

impl Environment {
    // File mode keeps the source path so generated output can be written next to
    // the program. Errors still do not depend on it.
    pub fn for_source(path: impl Into<PathBuf>) -> Self {
        Environment {
            source_path: Some(path.into()),
            ..Environment::default()
        }
    }

    // Render needs the source path to choose its sibling .html file, but file
    // writing itself lives in render.rs.
    pub(crate) fn source_path(&self) -> Option<&Path> {
        self.source_path.as_deref()
    }

    // Playground mode: no source file, and output is captured, not printed.
    pub fn capturing() -> Self {
        Environment {
            capture: Some(Capture::default()),
            ..Environment::default()
        }
    }

    pub(crate) fn is_capturing(&self) -> bool {
        self.capture.is_some()
    }

    // The single place a line of program output goes: the terminal in the
    // CLI, the capture buffer in the playground.
    pub(crate) fn write_line(&mut self, text: &str) {
        match &mut self.capture {
            Some(capture) => {
                capture.output.push_str(text);
                capture.output.push('\n');
            }
            None => println!("{}", text),
        }
    }

    // render() in playground mode keeps the page instead of writing a file.
    pub(crate) fn set_rendered_html(&mut self, html: String) {
        if let Some(capture) = &mut self.capture {
            capture.html = Some(html);
        }
    }

    pub fn take_capture(&mut self) -> Capture {
        self.capture.take().unwrap_or_default()
    }

    // Run `work` with `scope` as the current scope, then switch back to the
    // previous one, whether `work` succeeds or fails.
    fn in_scope<T>(
        &mut self,
        scope: ScopeRef,
        work: impl FnOnce(&mut Environment) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        let outer = std::mem::replace(&mut self.current, scope);
        let result = work(self);
        let finished = std::mem::replace(&mut self.current, outer);
        release_if_unreachable(&finished);
        result
    }

    // Run `work` in a new scope nested in the current one (a block: element
    // body, if branch, while iteration). The outer scope is restored after.
    pub fn in_new_scope<T>(
        &mut self,
        work: impl FnOnce(&mut Environment) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        let scope = Scope::child_of(&self.current);
        self.in_scope(scope, work)
    }

    // The nearest scope, from current outward, that has `name`.
    fn find_scope(&self, name: &str) -> Option<ScopeRef> {
        let mut scope = Rc::clone(&self.current);
        loop {
            if scope.borrow().values.contains_key(name) {
                return Some(scope);
            }
            let parent = scope.borrow().parent.clone();
            scope = parent?;
        }
    }

    // Search from the innermost scope outward. The innermost match wins:
    // outer None = no scope has the name; inner None = declared but no value yet.
    pub(crate) fn lookup(&self, name: &str) -> Option<Option<Value>> {
        let scope = self.find_scope(name)?;
        scope.borrow().values.get(name).cloned()
    }

    // run one statement. Shared by the runner (top level), element bodies,
    // control-flow bodies, and function bodies, so each statement's rule is
    // written once.
    // print_values: print a bare expression's value (--eval, REPL) or discard it (plain ./run)
    //
    // Flow::Stop is how render() ends interpretation once it has written its
    // file; Flow::Return carries a return value out to the call. Bodies pass
    // both outward unchanged.
    pub fn execute(
        &mut self,
        stmt: &TopLevel<'static>,
        print_values: bool,
    ) -> Result<Flow, RuntimeError> {
        match stmt {
            // always evaluated (so errors still surface); the value is printed only if asked
            TopLevel::Expr(expr) => {
                let value = self.evaluate(expr)?;

                // In an if/while/for inside an element body, a component is
                // added to that body, like an element written there (#147).
                // Any other value is still discarded.
                if value.is_markup()
                    && let Some(out) = self.outputs.last_mut()
                {
                    if let Ok(markup) = value.into_markup() {
                        out.append_shared(&markup);
                    }
                    return Ok(Flow::Continue);
                }

                // print(5) shows 5, not 5 followed by null
                if print_values && !is_silent_call(expr, &value) {
                    self.write_line(&stringify(&value));
                }
            }
            // An element inside an element body's if/while adds its markup to
            // that body. Otherwise (top level, including a top-level if/while)
            // its HTML is printed once the whole element is built.
            TopLevel::Element(element) => {
                if self.outputs.is_empty() {
                    let html = generate(element, self)?;
                    self.write_line(&html);
                } else {
                    let markup = generate_fragment(element, self)?;
                    if let Some(out) = self.outputs.last_mut() {
                        out.append(markup);
                    }
                }
            }
            // render builds one document, writes it beside the source file, and
            // ends interpretation by returning Flow::Stop.
            TopLevel::Render {
                component,
                options,
                line,
            } => {
                render::render_element(component, options, self, *line)?;
                return Ok(Flow::Stop);
            }
            // a declaration prints nothing; on error the table is left as it was
            TopLevel::Let {
                name,
                initializer,
                line,
                constant,
            } => {
                let value = match initializer {
                    Some(expr) => Some(self.evaluate(expr)?),
                    None => None,
                };
                self.define(name, value, *line)?;
                if *constant {
                    self.current.borrow_mut().consts.insert(name.clone());
                }
            }
            // function name(...) { ... } binds the name like `let`. The function
            // captures the current scope, which is also where its name goes, so
            // the body can call itself: the name is looked up at call time.
            TopLevel::Function(def) => {
                let name = def.name.as_deref().unwrap_or_default();
                let value = self.make_function(def);
                self.define(name, Some(value), def.line)?;
            }
            // return leaves the function; the parser only allows it inside one
            TopLevel::Return { value, .. } => {
                let value = match value {
                    Some(expr) => self.evaluate(expr)?,
                    None => Value::Nil,
                };
                return Ok(Flow::Return(value));
            }
            // an assignment prints nothing, like a declaration
            TopLevel::Assign { name, value, line } => self.assign(name, value, *line)?,
            // only the chosen branch runs; with no else, a falsey condition does nothing
            TopLevel::If {
                condition,
                then_branch,
                else_branch,
            } => {
                if is_truthy(&self.evaluate(condition)?) {
                    return self.execute_block(then_branch, print_values);
                }
                if let Some(branch) = else_branch {
                    return self.execute_block(branch, print_values);
                }
            }
            // check, run the body, check again; a falsey first check runs it zero times.
            // execute_block makes a fresh scope on every iteration
            TopLevel::While { condition, body } => {
                while is_truthy(&self.evaluate(condition)?) {
                    match self.execute_block(body, print_values)? {
                        Flow::Continue => {}
                        // render or return: leave the loop and pass it outward
                        flow => return Ok(flow),
                    }
                }
            }
            // The array is evaluated once, before the first item. Each item
            // gets a fresh scope holding the loop variable, and the body is a
            // block inside it, so a closure made in the body keeps that item.
            TopLevel::For {
                name,
                iterable,
                body,
                line,
            } => {
                let Value::Array(array) = self.evaluate(iterable)? else {
                    return Err(RuntimeError::new(
                        iterable.line().unwrap_or(*line),
                        RuntimeErrorKind::NotIterable,
                    ));
                };
                for item in &array.items {
                    let flow = self.in_new_scope(|env| {
                        env.define(name, Some(item.clone()), *line)?;
                        env.execute_block(body, print_values)
                    })?;
                    if flow != Flow::Continue {
                        // render or return: leave the loop and pass it outward
                        return Ok(flow);
                    }
                }
            }
        }
        Ok(Flow::Continue)
    }

    // run a control-flow body in its own scope (restored even if a statement fails)
    fn execute_block(
        &mut self,
        stmts: &[TopLevel<'static>],
        print_values: bool,
    ) -> Result<Flow, RuntimeError> {
        self.in_new_scope(|env| {
            for stmt in stmts {
                match env.execute(stmt, print_values)? {
                    Flow::Continue => {}
                    flow => return Ok(flow),
                }
            }
            Ok(Flow::Continue)
        })
    }

    // A function value for `def`, closing over the current scope. Shared by
    // declarations and function expressions.
    pub(crate) fn make_function(&self, def: &Rc<FunctionDef<'static>>) -> Value {
        Value::Function(Rc::new(Function {
            def: Rc::clone(def),
            closure: Rc::clone(&self.current),
        }))
    }

    // The one call path for user functions and natives (#89): callable check,
    // arity check, depth check, then run. `args` and `named` were already
    // evaluated, left to right, in the caller's scope. `line` is the call's '('.
    pub(crate) fn call(
        &mut self,
        callee: Value,
        args: Vec<Value>,
        named: Vec<NamedValue>,
        line: usize,
    ) -> Result<Value, RuntimeError> {
        // the fewest and most positional arguments the callee accepts
        let (min, max) = match &callee {
            Value::Function(function) => {
                (function.def.required_params(), function.def.params.len())
            }
            Value::Native(native) => {
                if let Some(first) = named.first() {
                    return Err(RuntimeError::new(
                        first.line,
                        RuntimeErrorKind::NamedArgumentToNative(native.name()),
                    ));
                }
                (native.arity(), native.arity())
            }
            _ => return Err(RuntimeError::new(line, RuntimeErrorKind::NotCallable)),
        };
        // Too few is only known here when nothing is named; with named
        // arguments, call_function reports the parameter that is missing.
        if args.len() > max || (named.is_empty() && args.len() < min) {
            let kind = if min == max {
                RuntimeErrorKind::WrongArgumentCount {
                    expected: max,
                    got: args.len(),
                }
            } else {
                RuntimeErrorKind::WrongArgumentRange {
                    min,
                    max,
                    got: args.len(),
                }
            };
            return Err(RuntimeError::new(line, kind));
        }
        if self.depth >= MAX_CALL_DEPTH {
            return Err(RuntimeError::new(line, RuntimeErrorKind::StackOverflow));
        }

        // counted down again on success and on error, so the REPL can keep
        // making calls after a failed one
        self.depth += 1;
        let result = match callee {
            Value::Function(function) => self.call_function(&function, args, named, line),
            Value::Native(native) => native.call(args, line, self),
            _ => unreachable!("checked above"),
        };
        self.depth -= 1;
        result
    }

    // Run a user function. Its scope's parent is the function's closure, not
    // the caller's scope: this one line is the difference between lexical and
    // dynamic scope. Each call gets a fresh scope, so locals never carry over.
    //
    // Each parameter gets its positional argument, else its named argument,
    // else its default. Parameters are bound left to right in the call's
    // scope, so a default can use the parameters before it.
    fn call_function(
        &mut self,
        function: &Function,
        args: Vec<Value>,
        named: Vec<NamedValue>,
        line: usize,
    ) -> Result<Value, RuntimeError> {
        let params = &function.def.params;
        // call() checked that there are no more positional arguments than params
        let mut slots: Vec<Option<Value>> = args.into_iter().map(Some).collect();
        slots.resize(params.len(), None);
        for argument in named {
            let Some(index) = params.iter().position(|param| param.name == argument.name) else {
                return Err(RuntimeError::new(
                    argument.line,
                    RuntimeErrorKind::UnknownArgument(argument.name),
                ));
            };
            if slots[index].is_some() {
                return Err(RuntimeError::new(
                    argument.line,
                    RuntimeErrorKind::ArgumentGivenTwice(argument.name),
                ));
            }
            slots[index] = Some(argument.value);
        }
        let scope = Scope::child_of(&function.closure);
        // The caller's element bodies are hidden while the function runs: only
        // its returned value can reach the page. Put back even after an error.
        let outputs = std::mem::take(&mut self.outputs);
        let result = self.in_scope(scope, |env| {
            for (param, slot) in params.iter().zip(slots) {
                let value = match (slot, &param.default) {
                    (Some(value), _) => value,
                    (None, Some(default)) => env.evaluate(default)?,
                    (None, None) => {
                        return Err(RuntimeError::new(
                            line,
                            RuntimeErrorKind::MissingArgument(param.name.clone()),
                        ));
                    }
                };
                env.current
                    .borrow_mut()
                    .values
                    .insert(param.name.clone(), Some(value));
            }
            for stmt in &function.def.body {
                match env.execute(stmt, false)? {
                    Flow::Continue => {}
                    Flow::Return(value) => return Ok(value),
                    // render() is top-level only, so a body never stops the program
                    Flow::Stop => break,
                }
            }
            // a body that ends without return gives null
            Ok(Value::Nil)
        });
        self.outputs = outputs;
        result
    }

    // Bind `name` in the current scope only. It doesn't check the outer scopes,
    // so an inner `let x` may shadow an outer x. The value is evaluated by the
    // caller first, so a failed initializer creates nothing.
    fn define(
        &mut self,
        name: &str,
        value: Option<Value>,
        line: usize,
    ) -> Result<(), RuntimeError> {
        let mut scope = self.current.borrow_mut();
        if scope.values.contains_key(name) {
            return Err(RuntimeError::new(
                line,
                RuntimeErrorKind::AlreadyDeclared(name.to_string()),
            ));
        }
        scope.values.insert(name.to_string(), value);
        Ok(())
    }

    // name = value: evaluate first (an error leaves every scope untouched), then
    // update the nearest scope, innermost outward, that already has the name.
    // Never creates a binding; the new value may be a different type.
    pub fn assign(
        &mut self,
        name: &str,
        value: &Expr<'static>,
        line: usize,
    ) -> Result<(), RuntimeError> {
        // checked before anything runs, so the fast append below and the right
        // side's side effects never happen for a constant. The nearest binding
        // decides: an inner `let x` shadowing a const x can be assigned.
        if let Some(scope) = self.find_scope(name)
            && scope.borrow().consts.contains(name)
        {
            return Err(RuntimeError::new(
                line,
                RuntimeErrorKind::AssignToConstant(name.to_string()),
            ));
        }
        if let Some(result) = self.try_append_in_place(name, value) {
            return result;
        }
        // Evaluates right hand side first. No scope is borrowed while it runs,
        // because the right side may call a function that assigns too.
        let value = self.evaluate(value)?;
        match self.find_scope(name) {
            Some(scope) => {
                scope
                    .borrow_mut()
                    .values
                    .insert(name.to_string(), Some(value));
                Ok(())
            }
            // searched every scope: assignment must not create the name
            None => Err(RuntimeError::new(
                line,
                RuntimeErrorKind::UndefinedVariable(name.to_string()),
            )),
        }
    }

    // Fast path for `x = x + expr` when x holds a string: append to x's own
    // String instead of copying x, building a new string, and replacing the old
    // one. Copying makes a loop of appends quadratic; appending in place is
    // linear, because String grows its capacity by doubling.
    //
    // Returns None when the statement is not that shape, x is not a string, or
    // the right side could run a function, so the normal path runs and reports
    // its usual errors. When it does run, results and errors match the normal
    // path: x is read first, the right side is evaluated once, and a non-string
    // right side is the same `+` error.
    fn try_append_in_place(
        &mut self,
        name: &str,
        value: &Expr<'static>,
    ) -> Option<Result<(), RuntimeError>> {
        let Expr::Binary {
            left,
            operator,
            right,
        } = value
        else {
            return None;
        };
        if operator.token_type != TokenType::Plus
            || !matches!(left.as_ref(), Expr::Variable { name: left_name, .. } if left_name == name)
            || may_run_code(right)
        {
            return None;
        }
        let scope = self.find_scope(name)?;
        if !matches!(scope.borrow().values.get(name), Some(Some(Value::Str(_)))) {
            return None;
        }

        let right = match self.evaluate(right) {
            Ok(value) => value,
            Err(error) => return Some(Err(error)),
        };
        let Value::Str(right) = right else {
            return Some(Err(RuntimeError::new(
                operator.line,
                RuntimeErrorKind::OperandsMustBeNumbersOrStrings,
            )));
        };

        // The right side runs no function (checked above), so it cannot have
        // changed x: x still holds the string checked above. If that ever stops
        // being true, it is an interpreter bug, so fail loudly instead of
        // silently skipping the append.
        let mut scope = scope.borrow_mut();
        let Some(Some(Value::Str(text))) = scope.values.get_mut(name) else {
            unreachable!(
                "'{}' stopped being a string during an in-place append",
                name
            );
        };
        text.push_str(&right);
        Some(Ok(()))
    }
}

// Called when a block or call has just ended and `scope` is no longer current.
//
// A function declared in a scope captures that scope and is stored in it, so
// the two point at each other and Rc alone never frees them. Rc counts
// references but can't see that they form a closed loop.
//
// This checks for that loop: every reference to the scope, apart from our own
// handle, comes from a function stored in the scope that nothing else holds.
// Then no running code, child scope, or outside value can reach the scope, so
// clearing its bindings is safe: that drops those functions, which drops their
// references, and the scope is freed. If anything else still holds the scope
// or one of those functions (makeCounter returning inc), nothing changes.
//
// Only this direct loop is broken. A longer one, such as a function made in an
// inner block and assigned to an outer variable, is still kept until exit.
fn release_if_unreachable(scope: &ScopeRef) {
    let self_references = scope
        .borrow()
        .values
        .values()
        .filter(|value| match value {
            Some(Value::Function(function)) => {
                Rc::strong_count(function) == 1 && Rc::ptr_eq(&function.closure, scope)
            }
            _ => false,
        })
        .count();
    if self_references > 0 && Rc::strong_count(scope) == 1 + self_references {
        // take the map out before dropping it, so no borrow is held while the
        // functions (and their references to this scope) are dropped
        let values = std::mem::take(&mut scope.borrow_mut().values);
        drop(values);
    }
}

// Whether evaluating `expr` could run user code that assigns variables: a call
// can, and an element literal runs its body's statements.
fn may_run_code(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Call { .. } | Expr::Element { .. } => true,
        Expr::Unary { right, .. } => may_run_code(right),
        Expr::Binary { left, right, .. } => may_run_code(left) || may_run_code(right),
        Expr::Grouping { expression } => may_run_code(expression),
        // its parts are literals and variables: turning them into text runs no
        // user code, so x = x + "${y}" keeps the fast in-place append
        Expr::Interpolated { parts, .. } => parts.iter().any(may_run_code),
        Expr::Array { elements, .. } => elements.iter().any(may_run_code),
        Expr::Index { object, index, .. } => may_run_code(object) || may_run_code(index),
        Expr::Object { fields, .. } => fields.iter().any(|(_, value)| may_run_code(value)),
        Expr::Field { object, .. } => may_run_code(object),
        Expr::Literal { .. } | Expr::Variable { .. } | Expr::Function { .. } => false,
    }
}
