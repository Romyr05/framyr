use crate::ast::{Attribute, Element, Expr, FunctionDef, Value};
use crate::keyword_list::element_name;
use crate::parser::TopLevel;

pub fn print_expr(expr: &Expr<'_>) -> String {
    match expr {
        Expr::Literal { value } => match value {
            Value::Number(n) => format!("{:?}", n), // "2.0", not "2"
            Value::Str(s) => s.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Nil => "null".to_string(),
            // Literals are built by the parser and never hold these values, but
            // the match must stay exhaustive if that changes later.
            Value::Component(markup) => markup.to_html(),
            Value::Script(js) => crate::ast::script_tag(js),
            Value::Function(_) | Value::Native(_) | Value::Array(_) | Value::Object(_) => {
                crate::evaluator::stringify(value)
            }
        },
        Expr::Unary { operator, right } => parenthesize(operator.lexeme, &[right.as_ref()]),
        Expr::Binary {
            left,
            operator,
            right,
        } => parenthesize(operator.lexeme, &[left.as_ref(), right.as_ref()]),
        Expr::Grouping { expression } => parenthesize("group", &[expression.as_ref()]),
        Expr::Variable { name, .. } => name.clone(),
        Expr::Element { element } => print_element(element),
        Expr::Function { def } => print_function(def),
        // (call callee arg1 arg2 (= name value))
        Expr::Call {
            callee,
            arguments,
            named,
            ..
        } => {
            let mut parts = vec!["call".to_string(), print_expr(callee)];
            parts.extend(arguments.iter().map(print_expr));
            parts.extend(
                named.iter().map(|argument| {
                    format!("(= {} {})", argument.name, print_expr(&argument.value))
                }),
            );
            format!("({})", parts.join(" "))
        }
        // [1, 2] -> (array 1.0 2.0)
        Expr::Array { elements, .. } => {
            let elements: Vec<&Expr<'_>> = elements.iter().collect();
            parenthesize("array", &elements)
        }
        // {a: 1} -> (object (a 1.0))
        Expr::Object { fields, .. } => {
            let mut parts = vec!["object".to_string()];
            for (name, value) in fields {
                parts.push(format!("({} {})", name, print_expr(value)));
            }
            format!("({})", parts.join(" "))
        }
        // o.name -> (field o name)
        Expr::Field { object, name, .. } => format!("(field {} {})", print_expr(object), name),
        // a[0] -> (index a 0.0)
        Expr::Index { object, index, .. } => {
            parenthesize("index", &[object.as_ref(), index.as_ref()])
        }
        // "Score: ${s}" -> (interpolate Score:  s)
        Expr::Interpolated { parts, .. } => {
            let parts: Vec<&Expr<'_>> = parts.iter().collect();
            parenthesize("interpolate", &parts)
        }
    }
}

// (fun name (a b) (body ...)); a function expression has no name: (fun (a b) (body ...)).
// A parameter with a default prints as (= b <default>): (fun f (a (= b 1.0)) (body ...))
fn print_function(def: &FunctionDef<'_>) -> String {
    let mut parts = vec!["fun".to_string()];
    if let Some(name) = &def.name {
        parts.push(name.clone());
    }
    let params: Vec<String> = def
        .params
        .iter()
        .map(|param| match &param.default {
            Some(default) => format!("(= {} {})", param.name, print_expr(default)),
            None => param.name.clone(),
        })
        .collect();
    parts.push(format!("({})", params.join(" ")));
    parts.push(print_block("body", &def.body));
    format!("({})", parts.join(" "))
}

pub fn print_attribute(attr: &Attribute) -> String {
    format!("({} {})", attr.name, print_expr(&attr.value))
}

// let x = 1 + 2  ->  (let x (+ 1.0 2.0)),  let x  ->  (let x),  const x = 1  ->  (const x 1.0)
pub fn print_let(name: &str, initializer: Option<&Expr<'_>>, constant: bool) -> String {
    let keyword = if constant { "const" } else { "let" };
    match initializer {
        Some(expr) => format!("({} {} {})", keyword, name, print_expr(expr)),
        None => format!("({} {})", keyword, name),
    }
}

pub fn print_element(element: &Element) -> String {
    let mut parts = vec![element_name(element.kind).to_string()]; // Easy initialization of rust

    for attr in &element.attributes {
        parts.push(print_attribute(attr));
    }

    for child in &element.children {
        parts.push(print_statement(child));
    }

    format!("({})", parts.join(" "))
}

// one statement in --parse form; shared by top-level lines (main.rs) and bodies
pub fn print_statement(item: &TopLevel<'_>) -> String {
    match item {
        TopLevel::Element(e) => print_element(e),
        TopLevel::Expr(e) => print_expr(e),
        TopLevel::Let {
            name,
            initializer,
            constant,
            ..
        } => print_let(name, initializer.as_ref(), *constant),
        TopLevel::Function(def) => print_function(def),
        TopLevel::Return { value, .. } => match value {
            Some(e) => format!("(return {})", print_expr(e)),
            None => "(return)".to_string(),
        },
        TopLevel::Render {
            component, options, ..
        } => {
            let mut parts = vec!["render".to_string(), print_expr(component)];
            for option in options {
                parts.push(format!(
                    "({} {})",
                    option.kind.name(),
                    print_expr(&option.value)
                ));
            }
            format!("({})", parts.join(" "))
        }
        // same (= x value) form as the Lab 2 tree output
        TopLevel::Assign { name, value, .. } => format!("(= {} {})", name, print_expr(value)),
        // (if cond (then s1 s2) (else s3)); the else part only when present
        TopLevel::If {
            condition,
            then_branch,
            else_branch,
        } => {
            let mut parts = vec![
                "if".to_string(),
                print_expr(condition),
                print_block("then", then_branch),
            ];
            if let Some(branch) = else_branch {
                parts.push(print_block("else", branch));
            }
            format!("({})", parts.join(" "))
        }
        // (while cond (body s1 s2))
        TopLevel::While { condition, body } => {
            format!(
                "(while {} {})",
                print_expr(condition),
                print_block("body", body)
            )
        }
        // (for x items (body s1 s2))
        TopLevel::For {
            name,
            iterable,
            body,
            ..
        } => {
            format!(
                "(for {} {} {})",
                name,
                print_expr(iterable),
                print_block("body", body)
            )
        }
    }
}

// (label s1 s2 ...) for a body of statements
fn print_block(label: &str, stmts: &[TopLevel<'_>]) -> String {
    let mut parts = vec![label.to_string()];
    for stmt in stmts {
        parts.push(print_statement(stmt));
    }
    format!("({})", parts.join(" "))
}

fn parenthesize(name: &str, children: &[&Expr<'_>]) -> String {
    let mut out = String::new();
    out.push('(');
    out.push_str(name);
    for child in children {
        out.push(' ');
        out.push_str(&print_expr(child));
    }
    out.push(')');
    out
}
