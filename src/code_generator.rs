use crate::ast::{Attribute, Element, Markup, Value, script_tag, style_tag};
use crate::components;
use crate::environment::Environment;
use crate::errors::{RuntimeError, RuntimeErrorKind};
use crate::evaluator::{is_silent_call, stringify};
use crate::keyword_list::{element_name, event_html_name, is_css_element, is_event_name};
use crate::parser::TopLevel;
use crate::token_types::TokenType;
use std::path::Path;

// Values for the document wrapper around a rendered element. `Default` keeps
// the original boilerplate, so top-level elements and old tests are unchanged.
#[derive(Debug, Clone)]
pub struct DocumentOptions {
    pub lang: String,
    pub title: Option<String>,
}

impl Default for DocumentOptions {
    fn default() -> Self {
        DocumentOptions {
            lang: "en".to_string(),
            title: None,
        }
    }
}

fn append_children(
    element: &Element<'static>,
    out: &mut Markup,
    escape_text: bool,
    env: &mut Environment,
) -> Result<(), RuntimeError> {
    // the body is its own scope: created before the children run, and the outer
    // scope is restored afterward, even if a child fails
    // closure
    env.in_new_scope(|env| {
        for child in &element.children {
            match child {
                TopLevel::Expr(expr) => {
                    let value = env.evaluate(expr)?;
                    // print(x) and other calls that give null add no text
                    if is_silent_call(expr, &value) {
                        continue;
                    }
                    // Component values are generated markup, not user text:
                    // insert them raw, by pointer, so a bound button/div keeps
                    // its tags, its styles/scripts still reach head and end,
                    // and its HTML is not copied.
                    match value.into_markup() {
                        Ok(markup) => out.append_shared(&markup),
                        Err(value) => {
                            let text = stringify(&value);
                            if escape_text {
                                out.body.push_str(&escape_html(&text));
                            } else {
                                out.body.push_str(&text);
                            }
                        }
                    }
                }
                TopLevel::Element(element) => append_element(element, out, env)?,
                // every other child is a statement (print, let, assignment, if,
                // while), run by the shared executor in this body's scope. print goes
                // straight to the terminal, never into body (the HTML), so its line
                // appears before the element's HTML is printed.
                // Elements inside an if/while here are collected in a buffer of
                // their own and added at this point, so they keep source order (#98).
                // The buffer is removed even if the statement fails.
                // render() is top-level only, so a body statement never stops execution
                statement => {
                    env.outputs.push(Markup::default());
                    let result = env.execute(statement, false);
                    let written = env.outputs.pop().unwrap_or_default();
                    result?;
                    out.append(written);
                }
            }
        }
        Ok(())
    })
}

// Script and style bodies are raw text: expression values go straight into
// <script>/<style>, with a newline between consecutive chunks so separate DSL
// strings do not silently merge into one line.
fn append_raw_children(
    element: &Element<'static>,
    body: &mut String,
    env: &mut Environment,
) -> Result<(), RuntimeError> {
    let name = element_name(element.kind);
    // Hide the outer element bodies: a component in an if/while here must not
    // be added to the HTML around the script. Put back even after an error.
    let outputs = std::mem::take(&mut env.outputs);
    let result = env.in_new_scope(|env| {
        let mut wrote_expression = false;
        for child in &element.children {
            match child {
                TopLevel::Expr(expr) => {
                    let value = env.evaluate(expr)?;
                    if is_silent_call(expr, &value) {
                        continue;
                    }
                    // A script/style body is source code, not an HTML parent:
                    // inserting a component here would emit tags into JS/CSS.
                    if value.is_markup() {
                        return Err(RuntimeError::new(
                            expr.line().unwrap_or(element.line),
                            RuntimeErrorKind::ComponentInRawBody(name),
                        ));
                    }
                    if wrote_expression {
                        body.push('\n');
                    }
                    body.push_str(&stringify(&value));
                    wrote_expression = true;
                }
                // The parser rejects nested elements inside script/style bodies.
                // This arm only protects the generator if that invariant breaks.
                TopLevel::Element(element) => {
                    return Err(RuntimeError::new(
                        element.line,
                        RuntimeErrorKind::ElementInRawBody(name),
                    ));
                }
                statement => {
                    env.execute(statement, false)?;
                }
            }
        }
        Ok(())
    });
    env.outputs = outputs;
    result
}

// The JavaScript or CSS text of a script/style element: the linked file when
// it has src, otherwise its body.
fn raw_source(element: &Element<'static>, env: &mut Environment) -> Result<String, RuntimeError> {
    match element
        .attributes
        .iter()
        .find(|attribute| attribute.name == "src")
    {
        Some(src) => read_linked(element, src, env),
        None => {
            let mut text = String::new();
            append_raw_children(element, &mut text, env)?;
            // Same rule as a linked file: an inline </style would end the block
            // early and let the rest (even a <script>) into the page.
            if is_css_element(element.kind) && text.to_ascii_lowercase().contains("</style") {
                return Err(RuntimeError::new(
                    element.line,
                    RuntimeErrorKind::StyleBodyClosesStyle,
                ));
            }
            Ok(text)
        }
    }
}

// Read a src file so its text can be inlined. The path is relative to the
// running .fmyr file (the folder render() writes into); the REPL has no source
// file, so there it is relative to the current folder.
fn read_linked(
    element: &Element<'static>,
    src: &Attribute<'static>,
    env: &mut Environment,
) -> Result<String, RuntimeError> {
    let Value::Str(path) = env.evaluate(&src.value)? else {
        return Err(RuntimeError::new(
            src.line,
            RuntimeErrorKind::SrcMustBeString,
        ));
    };
    let base = env
        .source_path()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let text = std::fs::read_to_string(base.join(&path))
        .map_err(|_| RuntimeError::new(src.line, RuntimeErrorKind::CannotReadFile(path.clone())))?;

    // Inlined CSS that contains </style would end the block early and spill the
    // rest of the file into the page. Scripts need no check: script_tag escapes
    // </script in all JavaScript, linked or inline.
    let is_css = is_css_element(element.kind);
    let tag = if is_css { "style" } else { "script" };
    let closing = format!("</{}", tag);
    if is_css && text.to_ascii_lowercase().contains(&closing) {
        return Err(RuntimeError::new(
            src.line,
            RuntimeErrorKind::LinkedFileClosesTag { path, tag },
        ));
    }
    Ok(text)
}

fn append_element(
    element: &Element<'static>,
    out: &mut Markup,
    env: &mut Environment,
) -> Result<(), RuntimeError> {
    // Script and CSS content is source code, not HTML: no escaping and no
    // styling. JavaScript is collected at the end of <body> so it runs after
    // every element exists; CSS is collected into <head> so it applies before
    // the page is drawn.
    match element.kind {
        TokenType::Script => {
            let javascript = raw_source(element, env)?;
            out.end.push_str(&script_tag(&javascript));
            return Ok(());
        }
        TokenType::Style | TokenType::Stylesheet => {
            let css = raw_source(element, env)?;
            out.head.push_str(&style_tag(&css));
            return Ok(());
        }
        // A fragment has no tag of its own: its children go straight into
        // the parent, so a function can return several siblings at once.
        // It takes no attributes (the parser rejects them: it has no spec).
        TokenType::Fragment => return append_children(element, out, true, env),
        _ => {}
    }

    let Some(spec) = components::spec(element.kind) else {
        // Every component has a spec; keep the transparent fallback for a kind
        // that is not one, escaping its contents like ordinary text.
        return append_children(element, out, true, env);
    };
    let tag = spec.tag;

    let mut id = None;
    let mut class = None;
    let mut styles = Vec::new();
    if !spec.default_style.is_empty() {
        styles.push(spec.default_style.to_string());
    }
    let mut events: Vec<(&'static str, String)> = Vec::new();
    let mut extras: Vec<(&'static str, Option<String>)> = Vec::new();
    let mut input_type: Option<String> = None;
    let mut icon_name: Option<String> = None;
    let mut icon_label: Option<String> = None;

    // Headers read the enclosing scope. A declaration in this element's body
    // can affect a child's header, but cannot change this header retroactively.
    for attribute in &element.attributes {
        match attribute.name {
            "id" => id = Some(attribute_string(attribute, env)?),
            "class" => class = Some(attribute_string(attribute, env)?),
            "align" => {
                let value = attribute_string(attribute, env)?;
                let value = value.trim();
                if !matches!(value, "start" | "center" | "end") {
                    return Err(invalid_attribute(attribute, value));
                }
                styles.push(format!("text-align:{};", value));
            }
            // padding, width, height and border cannot be negative in CSS;
            // margin can, so it is the one length that allows a negative number.
            "padding" => styles.push(format!("padding:{};", css_length(attribute, env, false)?)),
            "margin" => styles.push(format!("margin:{};", css_length(attribute, env, true)?)),
            "height" => styles.push(format!("height:{};", css_length(attribute, env, false)?)),
            "width" => styles.push(format!("width:{};", css_length(attribute, env, false)?)),
            "border" => styles.push(format!("border:{};", css_border(attribute, env)?)),
            "color" => {
                let value = attribute_string(attribute, env)?;
                if value.trim().is_empty() {
                    return Err(invalid_attribute(attribute, &value));
                }
                styles.push(format!("color:{};", value));
            }
            "type" => input_type = Some(attribute_string(attribute, env)?),
            "value" => extras.push(("value", Some(attribute_text(attribute, env)?))),
            "placeholder" => extras.push(("placeholder", Some(attribute_string(attribute, env)?))),
            // On image these are plain HTML attributes; raw-text elements
            // handle their own `src` before reaching this match.
            "src" | "alt" => extras.push((attribute.name, Some(attribute_string(attribute, env)?))),
            "name" if element.kind == TokenType::Icon => {
                icon_name = Some(attribute_string(attribute, env)?)
            }
            "name" => extras.push(("name", Some(attribute_string(attribute, env)?))),
            "min" | "max" | "step" => {
                extras.push((attribute.name, Some(attribute_text(attribute, env)?)))
            }
            "checked" | "selected" | "disabled" | "required" | "readonly" | "multiple" => {
                if attribute_bool(attribute, env)? {
                    extras.push((attribute.name, None));
                }
            }
            "columns" => styles.push(format!(
                "grid-template-columns:repeat({},1fr);",
                positive_int(attribute, env)?
            )),
            "rows" => styles.push(format!(
                "grid-template-rows:repeat({},1fr);",
                positive_int(attribute, env)?
            )),
            "gap" => styles.push(format!("gap:{};", css_length(attribute, env, false)?)),
            "label" if element.kind == TokenType::Icon => {
                icon_label = Some(attribute_string(attribute, env)?)
            }
            name if is_event_name(name) => {
                let javascript = match env.evaluate(&attribute.value)? {
                    // A plain string is already JavaScript source.
                    Value::Str(javascript) => javascript,
                    // A script component contributes only its raw body; its
                    // <script> wrapper would be wrong inside an attribute.
                    Value::Script(javascript) => javascript,
                    _ => {
                        return Err(RuntimeError::new(
                            attribute.line,
                            RuntimeErrorKind::BadEventHandler(attribute.name),
                        ));
                    }
                };
                events.push((event_html_name(name), javascript));
            }
            // src is handled by script/style/stylesheet before this point and
            // is rejected on tag elements by the parser.
            _ => {}
        }
    }

    if element.kind == TokenType::Input && input_type.is_none() {
        input_type = Some("text".to_string());
    }
    if element.kind == TokenType::Icon {
        let name = icon_name.unwrap_or_default();
        if name.trim().is_empty() {
            return Err(RuntimeError::new(
                element.line,
                RuntimeErrorKind::InvalidAttributeValue {
                    attribute: "name",
                    value: name,
                },
            ));
        }
        let icon_class = format!("icon icon-{}", name);
        class = Some(match class {
            Some(class) => format!("{} {}", icon_class, class),
            None => icon_class,
        });
    }

    out.body.push('<');
    out.body.push_str(tag);
    for (name, value) in spec.fixed_attributes {
        push_attribute(out, name, value);
    }
    if let Some(input_type) = input_type {
        push_attribute(out, "type", &input_type);
    }
    if let Some(id) = id {
        push_attribute(out, "id", &id);
    }
    if let Some(class) = class {
        push_attribute(out, "class", &class);
    }
    if !styles.is_empty() {
        out.body.push_str(" style=\"");
        out.body.push_str(&escape_html(&styles.join("")));
        out.body.push('"');
    }
    if element.kind == TokenType::Icon {
        match icon_label {
            Some(label) => {
                push_attribute(out, "role", "img");
                push_attribute(out, "aria-label", &label);
            }
            None => push_attribute(out, "aria-hidden", "true"),
        }
    }
    for (name, javascript) in events {
        push_attribute(out, name, &javascript);
    }
    for (name, value) in extras {
        match value {
            Some(value) => push_attribute(out, name, &value),
            None => push_bare_attribute(out, name),
        }
    }
    out.body.push('>');
    if spec.void_tag {
        return Ok(());
    }
    append_children(element, out, true, env)?;
    out.body.push_str("</");
    out.body.push_str(tag);
    out.body.push('>');
    Ok(())
}

fn push_attribute(out: &mut Markup, name: &str, value: &str) {
    out.body.push(' ');
    out.body.push_str(name);
    out.body.push_str("=\"");
    out.body.push_str(&escape_attribute(value));
    out.body.push('"');
}

fn push_bare_attribute(out: &mut Markup, name: &str) {
    out.body.push(' ');
    out.body.push_str(name);
}

// Evaluate an attribute that must produce a string. id, class, align, and
// color are text values; a component or number here would generate an
// attribute the browser could not use.
fn attribute_string(
    attribute: &Attribute<'static>,
    env: &mut Environment,
) -> Result<String, RuntimeError> {
    match env.evaluate(&attribute.value)? {
        Value::Str(value) => Ok(value),
        _ => Err(RuntimeError::new(
            attribute.line,
            RuntimeErrorKind::AttributeMustBeString(attribute.name),
        )),
    }
}

// Component options such as value, min, max, and step accept any printable
// value; a number is written with the same rules as print().
fn attribute_text(
    attribute: &Attribute<'static>,
    env: &mut Environment,
) -> Result<String, RuntimeError> {
    match env.evaluate(&attribute.value)? {
        Value::Str(value) => Ok(value),
        Value::Number(number) => Ok(format!("{}", number)),
        Value::Bool(value) => Ok(value.to_string()),
        _ => Err(RuntimeError::new(
            attribute.line,
            RuntimeErrorKind::AttributeMustBeText(attribute.name),
        )),
    }
}

// Boolean HTML attributes such as checked and disabled are emitted bare when
// true and left out when false.
fn attribute_bool(
    attribute: &Attribute<'static>,
    env: &mut Environment,
) -> Result<bool, RuntimeError> {
    match env.evaluate(&attribute.value)? {
        Value::Bool(value) => Ok(value),
        _ => Err(RuntimeError::new(
            attribute.line,
            RuntimeErrorKind::AttributeMustBeBoolean(attribute.name),
        )),
    }
}

// Grid options such as columns and rows must be whole numbers of at least one.
fn positive_int(
    attribute: &Attribute<'static>,
    env: &mut Environment,
) -> Result<usize, RuntimeError> {
    let value = env.evaluate(&attribute.value)?;
    match value {
        Value::Number(number) if number.is_finite() && number.fract() == 0.0 && number >= 1.0 => {
            Ok(number as usize)
        }
        other => Err(invalid_attribute(attribute, &stringify(&other))),
    }
}

// padding, margin, width, and height take a number (written as px) or a raw
// CSS string such as "50%" or "1em". Numbers that cannot be a CSS length are
// rejected instead of being written as "NaNpx" or "-5px".
fn css_length(
    attribute: &Attribute<'static>,
    env: &mut Environment,
    allow_negative: bool,
) -> Result<String, RuntimeError> {
    match env.evaluate(&attribute.value)? {
        Value::Number(number) if number.is_finite() && (allow_negative || number >= 0.0) => {
            Ok(format!("{}px", number))
        }
        Value::Str(value) if !value.trim().is_empty() => Ok(value),
        Value::Number(number) => Err(invalid_attribute(attribute, &number.to_string())),
        Value::Str(value) => Err(invalid_attribute(attribute, &value)),
        _ => Err(RuntimeError::new(
            attribute.line,
            RuntimeErrorKind::AttributeMustBeNumberOrString(attribute.name),
        )),
    }
}

// border also accepts a number, but a bare width would produce an invisible
// border because CSS defaults border-style to none. "2" therefore means
// "2px solid"; a string is used as written ("1px dashed red").
fn css_border(
    attribute: &Attribute<'static>,
    env: &mut Environment,
) -> Result<String, RuntimeError> {
    match env.evaluate(&attribute.value)? {
        Value::Number(number) if number.is_finite() && number >= 0.0 => {
            Ok(format!("{}px solid", number))
        }
        Value::Str(value) if !value.trim().is_empty() => Ok(value),
        Value::Number(number) => Err(invalid_attribute(attribute, &number.to_string())),
        Value::Str(value) => Err(invalid_attribute(attribute, &value)),
        _ => Err(RuntimeError::new(
            attribute.line,
            RuntimeErrorKind::AttributeMustBeNumberOrString(attribute.name),
        )),
    }
}

fn invalid_attribute(attribute: &Attribute<'static>, value: &str) -> RuntimeError {
    RuntimeError::new(
        attribute.line,
        RuntimeErrorKind::InvalidAttributeValue {
            attribute: attribute.name,
            value: value.to_string(),
        },
    )
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

// Escape a value for a double-quoted HTML attribute. Single quotes stay as-is:
// they are safe inside double quotes and keeping them makes JavaScript handlers
// readable. The browser decodes this once before compiling the handler.
fn escape_attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

// Render only the element's own markup, without the document wrapper.
// Component values use this so they can be inserted into another element or
// render().
pub fn generate_fragment(
    element: &Element<'static>,
    env: &mut Environment,
) -> Result<Markup, RuntimeError> {
    let mut out = Markup::default();
    append_element(element, &mut out, env)?;
    Ok(out)
}

// Render only a script element's JavaScript, without the <script> tags (its
// linked file when it has src). Script components keep this raw JavaScript so
// it can later become an event handler.
pub fn generate_script_body(
    element: &Element<'static>,
    env: &mut Environment,
) -> Result<String, RuntimeError> {
    raw_source(element, env)
}

// Wrap already-generated markup in the document boilerplate: collected CSS
// after the title in <head>, collected JavaScript after the body content.
pub fn wrap_document(markup: &Markup, options: &DocumentOptions) -> String {
    // Defaults produce exactly <head></head>; only an explicit title or
    // collected styles add content.
    let title = match &options.title {
        Some(title) => format!("<title>{}</title>", escape_html(title)),
        None => String::new(),
    };

    // The one place a document's text is assembled: shared components are
    // followed and written here, once.
    let mut html = format!(
        "<!DOCTYPE html><html lang=\"{}\"><head>{}",
        escape_html(&options.lang),
        title
    );
    markup.write_head(&mut html);
    html.push_str("</head><body>");
    markup.write_body(&mut html);
    markup.write_end(&mut html);
    html.push_str("</body></html>");
    html
}

// Generate the HTML document for an element AST with the default boilerplate.
// Top-level elements use this path; render() evaluates its root component and
// reuses wrap_document instead.
pub fn generate(element: &Element<'static>, env: &mut Environment) -> Result<String, RuntimeError> {
    generate_document(element, env, &DocumentOptions::default())
}

// Generate a full document with caller-selected lang/title values.
// env is mutable: element bodies are scopes and may declare their own bindings.
pub fn generate_document(
    element: &Element<'static>,
    env: &mut Environment,
    options: &DocumentOptions,
) -> Result<String, RuntimeError> {
    let markup = generate_fragment(element, env)?;
    Ok(wrap_document(&markup, options))
}
