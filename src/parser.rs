use crate::ast::{
    Attribute, Element, Expr, FunctionDef, NamedArgument, Param, RenderOption, RenderOptionKind,
    Value, can_be_component,
};
use crate::components::{BodyPolicy, body_policy, resolve_attribute};
use crate::errors::ParseError;
use crate::keyword_list::{
    attribute_name, element_name, is_attribute_keyword, is_element_keyword, is_event_name,
    is_raw_text_element,
};
use crate::scanner::{StringPiece, decode_quotes_only, split_string};
use crate::token_types::{Token, TokenType};
use std::rc::Rc;

// Body diagnostics: script, style, and function bodies reject nested elements,
// and so do the if/while bodies inside them. The message names the body that
// was actually used.
const SCRIPT_BODY_ELEMENTS_ERROR: &str = "Elements are not allowed inside a script body";
const STYLE_BODY_ELEMENTS_ERROR: &str = "Elements are not allowed inside a style body";
const STYLESHEET_BODY_ELEMENTS_ERROR: &str = "Elements are not allowed inside a stylesheet body";
const FUNCTION_BODY_ELEMENTS_ERROR: &str = "Elements are not allowed inside a function body";

// How deep the syntax tree may nest (#53). The evaluator, the code generator,
// and Rust freeing the tree all walk it recursively, one stack frame per level,
// and running out of stack aborts the process with no catchable error. Past
// this limit, parsing stops with a normal syntax error (exit 65) instead.
// Same number as the call depth limit, so there is one limit to remember.
const MAX_NESTING: usize = 1000;
const NESTING_ERROR: &str = "Too deeply nested (the limit is 1000 levels)";

// Recursive Descent Parser
//
// Grammar:
//   expression -> term
//   term       -> factor ( ( "-" | "+" ) factor )*
//   factor     -> primary ( ( "*" | "/" ) primary )*
//   primary    -> NUMBER
//
// test: when receiving 2 + 3 * 4, it should output the tree as (2 + (3 * 4))

pub struct Parser<'a> {
    tokens: Vec<Token<'a>>,
    current: usize,
    // every syntax error found so far, in source order (top level and element bodies)
    errors: Vec<ParseError<'a>>,
    // render() is a one-shot entry point; a second one is a syntax error
    seen_render: bool,
    // where `return` is allowed: inside a function body (including its if and
    // while bodies), but not in an element body, even one inside a function
    in_function: bool,
    in_element: bool,
    // inside a script or style body: strings there are JavaScript or CSS and
    // keep their backslashes (see decode_quotes_only)
    raw_strings: bool,
    // how many nesting levels the parser is inside right now (see MAX_NESTING)
    nesting: usize,
    // whether an if/while body here may hold elements (#98): None means yes
    // (top level, or an element body, where they add to that element's HTML);
    // Some(message) means no, inside a script, style, or function body.
    control_elements_error: Option<&'static str>,
}

#[derive(Debug, Clone)]
//This just basically means a statemetn
pub enum TopLevel<'a> {
    Expr(Expr<'a>),
    Element(Element<'a>),
    // let name = initializer; line points at the name for error messages
    // initializer is None for `let x` (declared, no value or type yet)
    Let {
        name: String,
        initializer: Option<Expr<'a>>,
        line: usize,
        // const NAME = value (#32): the binding cannot be reassigned
        constant: bool,
    },
    // function name(params) { body }: binds name in the current scope, like let
    Function(Rc<FunctionDef<'a>>),
    // return expression? : leaves the function; value None means return null
    Return {
        value: Option<Expr<'a>>,
    },
    // render(component, options...): writes one complete HTML document to a
    // sibling .html file and ends interpretation. Only valid at top level.
    // The root is an expression so both element literals and component
    // variables can be rendered.
    Render {
        component: Expr<'a>,
        options: Vec<RenderOption<'a>>,
        line: usize,
    },
    // name = value: updates the nearest existing binding; line points at the name
    Assign {
        name: String,
        value: Expr<'a>,
        line: usize,
    },
    // if (condition) { then_branch } else { else_branch }; else is optional.
    // `else if` is stored as an else_branch holding one If
    If {
        condition: Expr<'a>,
        then_branch: Vec<TopLevel<'a>>,
        else_branch: Option<Vec<TopLevel<'a>>>,
    },
    // while (condition) { body }
    While {
        condition: Expr<'a>,
        body: Vec<TopLevel<'a>>,
    },
    // for (name in iterable) { body }: runs body once per array item, with
    // name bound to the item; line points at the name for error messages
    For {
        name: String,
        iterable: Expr<'a>,
        body: Vec<TopLevel<'a>>,
        line: usize,
    },
}

impl<'a> Parser<'a> {
    pub fn new(mut tokens: Vec<Token<'a>>) -> Self {
        // A trailing newline leaves Eof on the empty line after the last real
        // token. Parse errors should point at that last line, so normalize the
        // Eof line here rather than changing the token stream printed by
        // --tokenize.
        if let Some(eof) = tokens.last().copied()
            && eof.token_type == TokenType::Eof
        {
            let line = tokens[..tokens.len() - 1]
                .last()
                .map_or(eof.line, |token| token.line);
            if let Some(last) = tokens.last_mut() {
                last.line = line;
            }
        }
        Parser {
            tokens,
            current: 0,
            errors: Vec::new(),
            seen_render: false,
            in_function: false,
            in_element: false,
            raw_strings: false,
            nesting: 0,
            control_elements_error: None,
        }
    }

    // ---------- helper functions ----------

    fn peek(&self) -> &Token<'a> {
        &self.tokens[self.current]
    }

    // one token past peek()
    fn peek_next(&self) -> &Token<'a> {
        &self.tokens[(self.current + 1).min(self.tokens.len() - 1)] // .min for boundary checking to not pass its len no.
    }

    fn previous(&self) -> &Token<'a> {
        &self.tokens[self.current - 1]
    }

    fn is_at_end(&self) -> bool {
        self.peek().token_type == TokenType::Eof
    }

    // Advance first, then return the token we just consumed.
    fn advance(&mut self) -> &Token<'a> {
        if !self.is_at_end() {
            self.current += 1;
        }
        self.previous()
    }

    fn is_type(&self, token_type: TokenType) -> bool {
        !self.is_at_end() && self.peek().token_type == token_type
    }

    fn expect(
        &mut self,
        token_type: TokenType,
        message: &str,
    ) -> Result<&Token<'a>, ParseError<'a>> {
        match self.peek().token_type {
            t if t == token_type && !self.is_at_end() => Ok(self.advance()),
            _ => Err(ParseError {
                token: *self.peek(),
                message: message.to_string(),
            }),
        }
    }

    fn consume_on_type(&mut self, types: &[TokenType]) -> bool {
        for &t in types {
            if self.is_type(t) {
                self.advance();
                return true;
            }
        }
        false
    }

    // after a binary operator the line can't be finished, so a newline there is a continuation
    fn skip_newlines(&mut self) {
        while self.is_type(TokenType::Newline) {
            self.advance();
        }
    }

    // One level deeper: a parenthesis, a unary operator, one more operator in
    // a chain like 1 + 1 + 1 (each one adds a level to the tree), a call, a
    // body. Every enter() is paired with a leave(). An error can return before
    // its leave(), so the error recovery points put `nesting` back.
    fn enter(&mut self) -> Result<(), ParseError<'a>> {
        if self.nesting >= MAX_NESTING {
            return Err(ParseError {
                token: *self.peek(),
                message: NESTING_ERROR.to_string(),
            });
        }
        self.nesting += 1;
        Ok(())
    }

    fn leave(&mut self, levels: usize) {
        self.nesting -= levels;
    }

    // Start counting a chain, a ^, or a call from the depth its left side
    // already has. The left side (in `(A) + 1 + 1`, the `(A)`) is parsed before
    // the parser knows it will sit at the bottom of a chain, so the levels it
    // used were already left again; without this, chains stacked on top of
    // each other could build a tree far deeper than MAX_NESTING. Returns how
    // many levels were entered, for the matching leave().
    fn enter_with_left(&mut self, left: &Expr<'static>) -> Result<usize, ParseError<'a>> {
        let levels = expr_depth(left) + 1;
        if self.nesting + levels > MAX_NESTING {
            return Err(ParseError {
                token: *self.peek(),
                message: NESTING_ERROR.to_string(),
            });
        }
        self.nesting += levels;
        Ok(levels)
    }

    // A field name: any word, including keywords, so `item.text` and
    // `{ text: "milk" }` work even though `text` is an element keyword.
    fn field_name(&mut self, message: &str) -> Result<String, ParseError<'a>> {
        let token = *self.peek();
        let is_word = token
            .lexeme
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && token.token_type != TokenType::String;
        if !is_word {
            return Err(ParseError {
                token,
                message: message.to_string(),
            });
        }
        self.advance();
        Ok(token.lexeme.to_string())
    }

    // ---------- grammar rules ----------
    // Every rule returns Expr<'static>: the AST borrows nothing from the
    // source text, because operator tokens are copied with to_static_operator.
    // So a function body can outlive the line it came from (the REPL frees
    // each line after running it). Errors still borrow the source ('a).

    // assignment is a statement; which is our decisin  , so `=` is not part of
    // the expression grammar: `let y = (x = 5)` is a parse error
    fn expression(&mut self) -> Result<Expr<'static>, ParseError<'a>> {
        self.logic_or()
    }

    fn logic_and(&mut self) -> Result<Expr<'static>, ParseError<'a>> {
        let mut node = self.logic_not()?;

        let mut levels = 0;
        while self.consume_on_type(&[TokenType::LogicAnd]) {
            if levels == 0 {
                levels = self.enter_with_left(&node)?;
            } else {
                self.enter()?;
                levels += 1;
            }
            let operator = self.previous().to_static_operator();
            self.skip_newlines();
            let right = self.logic_not()?;
            node = Expr::Binary {
                left: Box::new(node),
                operator,
                right: Box::new(right),
            };
        }
        self.leave(levels);
        Ok(node)
    }

    fn logic_or(&mut self) -> Result<Expr<'static>, ParseError<'a>> {
        let mut node = self.logic_and()?;

        let mut levels = 0;
        while self.consume_on_type(&[TokenType::LogicOr]) {
            if levels == 0 {
                levels = self.enter_with_left(&node)?;
            } else {
                self.enter()?;
                levels += 1;
            }
            let operator = self.previous().to_static_operator();
            self.skip_newlines();
            let right = self.logic_and()?;
            node = Expr::Binary {
                left: Box::new(node),
                operator,
                right: Box::new(right),
            };
        }
        self.leave(levels);
        Ok(node)
    }

    // not (unary prefix): not not a works
    fn logic_not(&mut self) -> Result<Expr<'static>, ParseError<'a>> {
        match self.peek().token_type {
            TokenType::Not => {
                let operator = self.advance().to_static_operator();
                self.enter()?;
                let right = self.logic_not()?;
                self.leave(1);
                Ok(Expr::Unary {
                    operator,
                    right: Box::new(right),
                })
            }
            _ => self.comparisons(),
        }
    }

    fn comparisons(&mut self) -> Result<Expr<'static>, ParseError<'a>> {
        let mut node = self.term()?;
        let mut levels = 0;
        while self.consume_on_type(&[
            TokenType::Equality,
            TokenType::NotEqual,
            TokenType::Less,
            TokenType::LessEqual,
            TokenType::Greater,
            TokenType::GreaterEqual,
        ]) {
            if levels == 0 {
                levels = self.enter_with_left(&node)?;
            } else {
                self.enter()?;
                levels += 1;
            }
            let operator = self.previous().to_static_operator();
            self.skip_newlines();
            let right = self.term()?;
            node = Expr::Binary {
                left: Box::new(node),
                operator,
                right: Box::new(right),
            };
        }
        self.leave(levels);
        Ok(node)
    }

    // - and +
    fn term(&mut self) -> Result<Expr<'static>, ParseError<'a>> {
        let mut node = self.factor()?;

        let mut levels = 0;
        while self.consume_on_type(&[TokenType::Minus, TokenType::Plus]) {
            if levels == 0 {
                levels = self.enter_with_left(&node)?;
            } else {
                self.enter()?;
                levels += 1;
            }
            let operator = self.previous().to_static_operator();
            self.skip_newlines();
            let right = self.factor()?;
            node = Expr::Binary {
                left: Box::new(node),
                operator,
                right: Box::new(right),
            };
        }
        self.leave(levels);
        Ok(node)
    }

    // * / and %
    fn factor(&mut self) -> Result<Expr<'static>, ParseError<'a>> {
        let mut node = self.unary()?;

        let mut levels = 0;
        while self.consume_on_type(&[TokenType::Star, TokenType::Slash, TokenType::Percent]) {
            if levels == 0 {
                levels = self.enter_with_left(&node)?;
            } else {
                self.enter()?;
                levels += 1;
            }
            let operator = self.previous().to_static_operator();
            self.skip_newlines();
            let right = self.unary()?;
            node = Expr::Binary {
                left: Box::new(node),
                operator,
                right: Box::new(right),
            };
        }
        self.leave(levels);
        Ok(node)
    }

    //for those --x works
    fn unary(&mut self) -> Result<Expr<'static>, ParseError<'a>> {
        match self.peek().token_type {
            TokenType::Minus => {
                let operator = self.advance().to_static_operator();
                self.enter()?;
                let right = self.unary()?;
                self.leave(1);
                Ok(Expr::Unary {
                    operator,
                    right: (Box::new(right)),
                })
            }
            _ => self.exponent(),
        }
    }

    // ^ (right-associative: 2^3^2 = 2^(3^2))
    fn exponent(&mut self) -> Result<Expr<'static>, ParseError<'a>> {
        let node = self.call()?;

        match self.peek().token_type {
            TokenType::Caret => {
                let operator = self.advance().to_static_operator();
                self.skip_newlines();
                let levels = self.enter_with_left(&node)?;
                let right = self.unary()?;
                self.leave(levels);
                Ok(Expr::Binary {
                    left: Box::new(node),
                    operator,
                    right: Box::new(right),
                })
            }
            _ => Ok(node),
        }
    }

    // call -> primary ( "(" arguments? ")" | "[" expression "]" | "." WORD )*
    // Calls, indexing, and field access are postfix operators, so f(1),
    // make()(), (g)(1), a[0][1], f()[0], and a[0].name all parse.
    fn call(&mut self) -> Result<Expr<'static>, ParseError<'a>> {
        let mut node = self.primary()?;
        let mut levels = 0;
        while self.is_type(TokenType::LeftParen)
            || self.is_type(TokenType::LeftBracket)
            || self.is_type(TokenType::Dot)
        {
            if levels == 0 {
                levels = self.enter_with_left(&node)?;
            } else {
                self.enter()?;
                levels += 1;
            }
            if self.is_type(TokenType::Dot) {
                let dot = *self.advance();
                let name = self.field_name("Expected field name after '.'")?;
                node = Expr::Field {
                    object: Box::new(node),
                    name,
                    line: dot.line,
                };
                continue;
            }
            if self.is_type(TokenType::LeftBracket) {
                let bracket = *self.advance();
                let index = self.expression()?;
                self.expect(TokenType::RightBracket, "Expected ']' after index")?;
                node = Expr::Index {
                    object: Box::new(node),
                    index: Box::new(index),
                    line: bracket.line,
                };
                continue;
            }
            let paren = *self.advance();
            let (arguments, named) = self.arguments()?;
            self.expect(TokenType::RightParen, "Expected ')' after arguments")?;
            node = Expr::Call {
                callee: Box::new(node),
                arguments,
                named,
                line: paren.line,
            };
        }
        self.leave(levels);
        Ok(node)
    }

    // arguments -> expression ( "," expression )* ( "," named )*  |  named ( "," named )*
    // named     -> IDENTIFIER "=" expression
    // A name followed by '=' is a named argument; once one appears, the rest
    // must be named too, and no name may repeat.
    fn arguments(
        &mut self,
    ) -> Result<(Vec<Expr<'static>>, Vec<NamedArgument<'static>>), ParseError<'a>> {
        let mut arguments = Vec::new();
        let mut named: Vec<NamedArgument<'static>> = Vec::new();
        if self.is_type(TokenType::RightParen) {
            return Ok((arguments, named));
        }
        loop {
            if self.is_at_named_argument() {
                let name = *self.advance();
                self.advance(); // the '='
                if named.iter().any(|existing| existing.name == name.lexeme) {
                    return Err(ParseError {
                        token: name,
                        message: format!("Duplicate argument '{}'.", name.lexeme),
                    });
                }
                let value = self.expression()?;
                named.push(NamedArgument {
                    name: name.lexeme.to_string(),
                    value,
                    line: name.line,
                });
            } else if named.is_empty() {
                arguments.push(self.expression()?);
            } else {
                return Err(ParseError {
                    token: *self.peek(),
                    message: "Positional arguments must come before named arguments.".to_string(),
                });
            }
            if !self.consume_on_type(&[TokenType::Comma]) {
                break;
            }
        }
        Ok((arguments, named))
    }

    fn is_at_named_argument(&self) -> bool {
        self.peek().token_type == TokenType::Identifier
            && self.peek_next().token_type == TokenType::Equal
    }

    // numbers
    fn primary(&mut self) -> Result<Expr<'static>, ParseError<'a>> {
        // TODO: add proper error handling, strings, and parentheses
        match self.peek().token_type {
            TokenType::Number | TokenType::Float => {
                let token = *self.advance();
                let n: f64 = match token.lexeme.parse() {
                    Ok(number) => number,
                    Err(_) => {
                        return Err(ParseError {
                            token,
                            message: "Invalid number literal".to_string(),
                        });
                    }
                };
                Ok(Expr::Literal {
                    value: Value::Number(n),
                })
            }

            // the keyword lookup only makes Boolean for "true"/"false"
            TokenType::Boolean => {
                let b = self.advance().lexeme == "true";
                Ok(Expr::Literal {
                    value: Value::Bool(b),
                })
            }

            TokenType::Null => {
                self.advance();
                Ok(Expr::Literal { value: Value::Nil })
            }

            // the lexeme is the raw text between the quotes. Escapes (\n, \" ...)
            // are decoded and ${name} parts found in one pass. A string with no
            // ${ } stays a plain literal.
            TokenType::String => {
                let token = *self.advance();
                // inside a script or style body the string is JavaScript or
                // CSS: kept raw, and ${ } is not an interpolation there
                if self.raw_strings {
                    return Ok(Expr::Literal {
                        value: Value::Str(decode_quotes_only(token.lexeme)),
                    });
                }
                let pieces =
                    split_string(token.lexeme).map_err(|message| ParseError { token, message })?;
                // a string token carries the line it ends on; count back to its first line
                let first_line = token.line - token.lexeme.matches('\n').count();
                let mut parts: Vec<Expr<'static>> = pieces
                    .into_iter()
                    .map(|piece| match piece {
                        StringPiece::Text(text) => Expr::Literal {
                            value: Value::Str(text),
                        },
                        StringPiece::Name { name, lines_before } => Expr::Variable {
                            name: name.to_string(),
                            line: first_line + lines_before,
                        },
                    })
                    .collect();
                if let [Expr::Literal { .. }] = parts.as_slice() {
                    return Ok(parts.remove(0));
                }
                Ok(Expr::Interpolated {
                    parts,
                    line: token.line,
                })
            }

            // separated it from the string already so its good na
            // just the same but with name and line for error handling purposes
            TokenType::Identifier => {
                let token = *self.advance();
                Ok(Expr::Variable {
                    name: token.lexeme.to_string(),
                    line: token.line,
                })
            }

            // an element literal used as a value, e.g. let b = button() { "Hi" }
            t if is_element_keyword(t) => {
                let element = self.element()?;
                Ok(Expr::Element {
                    element: Box::new(element),
                })
            }

            // function(params) { body } used as a value
            TokenType::Function => {
                let keyword = *self.advance();
                let def = self.function_rest(None, keyword.line)?;
                Ok(Expr::Function { def })
            }

            // [a, b, c]; [] is an empty array. Newlines inside are whitespace
            // (the scanner drops them), so a long array can span lines.
            TokenType::LeftBracket => {
                let bracket = *self.advance();
                self.enter()?;
                let mut elements = Vec::new();
                if !self.is_type(TokenType::RightBracket) {
                    loop {
                        elements.push(self.expression()?);
                        if !self.consume_on_type(&[TokenType::Comma]) {
                            break;
                        }
                    }
                }
                self.leave(1);
                self.expect(TokenType::RightBracket, "Expected ']' after array items")?;
                Ok(Expr::Array {
                    elements,
                    line: bracket.line,
                })
            }

            // { name: value, ... }; {} is an empty object. Newlines may
            // separate the fields, since braces don't hide them like ( ).
            TokenType::LeftBrace => {
                let brace = *self.advance();
                self.enter()?;
                let mut fields: Vec<(String, Expr<'static>)> = Vec::new();
                self.skip_newlines();
                if !self.is_type(TokenType::RightBrace) {
                    loop {
                        let key = *self.peek();
                        let name = self.field_name("Expected field name in object")?;
                        if fields.iter().any(|(existing, _)| *existing == name) {
                            return Err(ParseError {
                                token: key,
                                message: format!("Duplicate field '{}'.", name),
                            });
                        }
                        self.expect(TokenType::Colon, "Expected ':' after field name")?;
                        self.skip_newlines();
                        let value = self.expression()?;
                        fields.push((name, value));
                        self.skip_newlines();
                        if !self.consume_on_type(&[TokenType::Comma]) {
                            break;
                        }
                        self.skip_newlines();
                    }
                }
                self.leave(1);
                self.expect(
                    TokenType::RightBrace,
                    "Expected ',' or '}' after object field",
                )?;
                Ok(Expr::Object {
                    fields,
                    line: brace.line,
                })
            }

            TokenType::LeftParen => {
                self.advance();
                self.enter()?;
                let inner = self.expression()?;
                self.leave(1);
                self.expect(TokenType::RightParen, "Expected ')' after expression")?;
                Ok(Expr::Grouping {
                    expression: Box::new(inner),
                })
            }

            _ => Err(ParseError {
                token: *self.peek(),
                message: "Expected expression".to_string(),
            }),
        }
    }

    // Parse `{ ... }` for an element body, restoring the surrounding body
    // context even when a child fails. Script/style bodies keep raw strings and
    // reject nested elements through control_elements_error.
    fn parse_element_body(
        &mut self,
        kind: TokenType,
        body_name: &'static str,
        control_elements_error: Option<&'static str>,
    ) -> Result<Vec<TopLevel<'static>>, ParseError<'a>> {
        let outer = std::mem::replace(&mut self.in_element, true);
        let outer_raw = std::mem::replace(&mut self.raw_strings, is_raw_text_element(kind));
        let outer_control =
            std::mem::replace(&mut self.control_elements_error, control_elements_error);
        let children = self.control_body(body_name);
        self.in_element = outer;
        self.raw_strings = outer_raw;
        self.control_elements_error = outer_control;
        children
    }

    fn element(&mut self) -> Result<Element<'static>, ParseError<'a>> {
        let kind = *self.peek();
        if !is_element_keyword(kind.token_type) {
            return Err(ParseError {
                token: kind,
                message: "Expected an element keyword (button, box, text, image, form, div, par, \
                          input, checkbox, radio, slider, dropdown, icon, list, grid, row, \
                          column, option, item, fragment, script, style, stylesheet)"
                    .to_string(),
            });
        }
        self.advance();

        // Gets the element
        self.expect(TokenType::LeftParen, "Expected '(' after element keyword")?;
        // An attribute value can itself be an element, so the attributes are a
        // level too: without this, `script(src = script(src = ...))` never
        // enters a body and would recurse without being counted.
        self.enter()?;
        let attributes = self.attribute_list(kind.token_type)?;
        self.leave(1);
        self.expect(TokenType::RightParen, "Expected ')' after attributes")?;

        if kind.token_type == TokenType::Icon
            && !attributes.iter().any(|attribute| attribute.name == "name")
        {
            return Err(ParseError {
                token: kind,
                message: "icon requires a name attribute.".to_string(),
            });
        }

        // src links a file whose text replaces the body, so it only makes sense
        // on the raw-text elements.
        let has_src = attributes.iter().any(|attribute| attribute.name == "src");

        // Script and style bodies are raw JavaScript/CSS source, not HTML:
        // statements and string expressions are allowed, but nested elements
        // are a parse error.
        // An if/while inside the body follows the same rule as the body.
        let control_elements_error = match kind.token_type {
            TokenType::Script => Some(SCRIPT_BODY_ELEMENTS_ERROR),
            TokenType::Style => Some(STYLE_BODY_ELEMENTS_ERROR),
            TokenType::Stylesheet => Some(STYLESHEET_BODY_ELEMENTS_ERROR),
            _ => None,
        };
        let body_name = match kind.token_type {
            TokenType::Script => "script",
            TokenType::Style => "style",
            TokenType::Stylesheet => "stylesheet",
            _ => "element",
        };
        // A linking element needs no body: `script(src = "app.js")` is complete
        // without `{ }`. Without src the body is the content, so it is required.
        let children = if has_src && !self.is_type(TokenType::LeftBrace) {
            Vec::new()
        } else if is_raw_text_element(kind.token_type) {
            self.parse_element_body(kind.token_type, body_name, control_elements_error)?
        } else {
            match body_policy(kind.token_type) {
                BodyPolicy::Forbidden => {
                    if self.is_type(TokenType::LeftBrace) {
                        return Err(ParseError {
                            token: kind,
                            message: format!(
                                "{} does not take a body.",
                                element_name(kind.token_type)
                            ),
                        });
                    }
                    Vec::new()
                }
                BodyPolicy::Optional if !self.is_type(TokenType::LeftBrace) => Vec::new(),
                BodyPolicy::Optional | BodyPolicy::Required => {
                    self.parse_element_body(kind.token_type, body_name, control_elements_error)?
                }
            }
        };

        // With src the file supplies the content, so a body would compete with
        // it. Rejecting the combination avoids deciding which one wins.
        if has_src && !children.is_empty() {
            return Err(ParseError {
                token: kind,
                message: format!(
                    "{} with src must have an empty body.",
                    element_name(kind.token_type)
                ),
            });
        }

        Ok(Element {
            kind: kind.token_type,
            attributes,
            children,
            line: kind.line,
        })
    }

    // { children }: shared by element bodies and if/else bodies.
    // Newlines separate children; blank lines are skipped, and children may also
    // share a line. A bad child is recorded and skipped; the rest keeps parsing.
    // `what` names the body in error messages ("element", "if", "else", "while",
    // "script"); `elements_error` is the message used when an element appears in
    // a body that does not allow one.
    fn body(
        &mut self,
        allow_elements: bool,
        what: &str,
        elements_error: &str,
    ) -> Result<Vec<TopLevel<'static>>, ParseError<'a>> {
        // checked before the '{' is consumed, so error recovery skips this
        // whole body, braces included
        self.enter()?;
        self.expect(
            TokenType::LeftBrace,
            &format!("Expected '{{' to start {} body", what),
        )?;
        let mut children = Vec::new();
        while !self.is_type(TokenType::RightBrace) && !self.is_at_end() {
            if self.consume_on_type(&[TokenType::Newline]) {
                continue;
            }
            let nesting = self.nesting;
            match self.body_child(allow_elements, elements_error) {
                Ok(child) => children.push(child),
                Err(err) => {
                    // the failed child may have skipped its leave() calls
                    self.nesting = nesting;
                    self.errors.push(err);
                    self.synchronize_body();
                }
            }
        }
        self.leave(1);
        self.expect(
            TokenType::RightBrace,
            &format!("Expected '}}' to close {} body", what),
        )?;
        Ok(children)
    }

    // A body whose element rule comes from where it is: elements are allowed
    // unless control_elements_error says otherwise. Used by element bodies,
    // if/else/while bodies, and function bodies.
    fn control_body(&mut self, what: &str) -> Result<Vec<TopLevel<'static>>, ParseError<'a>> {
        let error = self.control_elements_error;
        self.body(error.is_none(), what, error.unwrap_or_default())
    }

    // if ( expression ) { statements } ( else if ... | else { statements } )?
    // (the `if` was already consumed). `else` must be on the same line as the `}`,
    // since the newline after `}` ends the statement. A dangling else binds to the
    // nearest if: the innermost if_statement call is the one that sees it.
    fn if_statement(&mut self) -> Result<TopLevel<'static>, ParseError<'a>> {
        self.expect(TokenType::LeftParen, "Expected '(' after 'if'")?;
        let condition = self.expression()?;
        self.expect(TokenType::RightParen, "Expected ')' after if condition")?;
        let then_branch = self.control_body("if")?;
        let else_branch = if self.consume_on_type(&[TokenType::Else]) {
            if self.consume_on_type(&[TokenType::If]) {
                // else if: an else whose body is another if, one level deeper
                self.enter()?;
                let else_if = self.if_statement()?;
                self.leave(1);
                Some(vec![else_if])
            } else {
                Some(self.control_body("else")?)
            }
        } else {
            None
        };
        Ok(TopLevel::If {
            condition,
            then_branch,
            else_branch,
        })
    }

    // while ( expression ) { statements }   (the `while` was already consumed)
    fn while_statement(&mut self) -> Result<TopLevel<'static>, ParseError<'a>> {
        self.expect(TokenType::LeftParen, "Expected '(' after 'while'")?;
        let condition = self.expression()?;
        self.expect(TokenType::RightParen, "Expected ')' after while condition")?;
        let body = self.control_body("while")?;
        Ok(TopLevel::While { condition, body })
    }

    // for ( IDENTIFIER in expression ) { statements }   (the `for` was already consumed)
    fn for_statement(&mut self) -> Result<TopLevel<'static>, ParseError<'a>> {
        self.expect(TokenType::LeftParen, "Expected '(' after 'for'")?;
        let name = *self.expect(
            TokenType::Identifier,
            "Expected loop variable name after '('",
        )?;
        self.expect(TokenType::In, "Expected 'in' after loop variable")?;
        let iterable = self.expression()?;
        self.expect(TokenType::RightParen, "Expected ')' after for clause")?;
        let body = self.control_body("for")?;
        Ok(TopLevel::For {
            name: name.lexeme.to_string(),
            iterable,
            body,
            line: name.line,
        })
    }

    // one child of an element body: a nested element, a let, a function, a return,
    // an assignment, or an expression
    // (also if/else bodies and script bodies, which pass allow_elements = false:
    // statements only)
    fn body_child(
        &mut self,
        allow_elements: bool,
        elements_error: &str,
    ) -> Result<TopLevel<'static>, ParseError<'a>> {
        if self.is_type(TokenType::Render) {
            return Err(ParseError {
                token: *self.peek(),
                message: "render() is only allowed at top level.".to_string(),
            });
        }
        if is_element_keyword(self.peek().token_type) {
            if !allow_elements {
                return Err(ParseError {
                    token: *self.peek(),
                    message: elements_error.to_string(),
                });
            }
            // Usually a nested element, written as `div() { ... }`. It is an
            // expression instead when it continues as one, e.g.
            // `div() { "a" } == "x"`: the expression parser starts element
            // literals the same way, so a bare element keeps its own node.
            match self.expression()? {
                Expr::Element { element } => Ok(TopLevel::Element(*element)),
                expr => Ok(TopLevel::Expr(expr)),
            }
        } else if self.consume_on_type(&[TokenType::If]) {
            self.if_statement()
        } else if self.consume_on_type(&[TokenType::While]) {
            self.while_statement()
        } else if self.consume_on_type(&[TokenType::For]) {
            self.for_statement()
        } else if self.consume_on_type(&[TokenType::Initialize]) {
            self.let_declaration()
        } else if self.consume_on_type(&[TokenType::Const]) {
            self.const_declaration()
        } else if self.is_at_function_declaration() {
            self.function_declaration()
        } else if self.consume_on_type(&[TokenType::Return]) {
            self.return_statement()
        } else if self.is_at_assignment() {
            self.assignment_statement() // for those identifier followed by =
        } else if self.is_type(TokenType::LeftBrace) {
            // almost always a body whose '{' is in the wrong place (#147)
            Err(ParseError {
                token: *self.peek(),
                message: "An object can't be a statement in a body.".to_string(),
            })
        } else {
            self.expression_statement() // next to identifier is an not = 
        }
    }

    fn attribute_list(
        &mut self,
        element_kind: TokenType,
    ) -> Result<Vec<Attribute<'static>>, ParseError<'a>> {
        let mut attributes = Vec::new();

        // Empty parens, e.g. div() { ... }, is valid: no attributes.
        if self.is_type(TokenType::RightParen) {
            return Ok(attributes);
        }

        loop {
            let attribute = self.attribute(element_kind, &attributes)?;
            attributes.push(attribute);
            if !self.consume_on_type(&[TokenType::Comma]) {
                break;
            }
        }

        Ok(attributes)
    }

    // One `name = expression`. Names are contextual: a reserved attribute
    // keyword or any identifier is accepted here, then the component spec
    // decides whether that name is meaningful for this element. Option names
    // such as `value` therefore remain usable as ordinary variables elsewhere.
    fn attribute(
        &mut self,
        element_kind: TokenType,
        seen: &[Attribute<'static>],
    ) -> Result<Attribute<'static>, ParseError<'a>> {
        let name_token = *self.peek();
        let candidate = if is_attribute_keyword(name_token.token_type) {
            attribute_name(name_token.token_type)
        } else if name_token.token_type == TokenType::Identifier {
            name_token.lexeme
        } else {
            return Err(ParseError {
                token: name_token,
                message: "Expected an attribute name (id, class, align, padding, margin, \
                          height, width, color, border, an event such as on_click, src, \
                          or a component option)"
                    .to_string(),
            });
        };

        // Every attribute may appear at most once per element. Two values for
        // one property would otherwise make the generated HTML depend on which
        // one the browser happens to apply last.
        if seen.iter().any(|existing| existing.name == candidate) {
            return Err(ParseError {
                token: name_token,
                message: format!("Duplicate attribute '{}'.", candidate),
            });
        }

        // src links a file whose text replaces the body, so it only makes sense
        // on the raw-text elements. On an image it is a plain HTML attribute.
        if candidate == "src"
            && !is_raw_text_element(element_kind)
            && element_kind != TokenType::Image
        {
            return Err(ParseError {
                token: name_token,
                message: format!(
                    "src is only allowed on script, style, stylesheet, or image, not {}.",
                    element_name(element_kind)
                ),
            });
        }

        // A script/style body has no visible tag for an event handler.
        if is_event_name(candidate) && is_raw_text_element(element_kind) {
            return Err(ParseError {
                token: name_token,
                message: format!(
                    "{} is not supported on {}.",
                    candidate,
                    element_name(element_kind)
                ),
            });
        }

        let name = resolve_attribute(element_kind, candidate).ok_or_else(|| ParseError {
            token: name_token,
            message: format!(
                "{} is not supported on {}.",
                candidate,
                element_name(element_kind)
            ),
        })?;
        self.advance();

        self.expect(TokenType::Equal, "Expected '=' after attribute name")?;
        let value = self.expression()?; // Chaned to allow calculations for the GUI

        Ok(Attribute {
            name,
            value,
            line: name_token.line,
        })
    }

    fn is_at_element_start(&self) -> bool {
        !self.is_at_end() && is_element_keyword(self.peek().token_type)
    }

    // parse every item in the file; on an error, record it and resume on the next line
    // so all syntax errors are reported at once
    pub fn parse_program(&mut self) -> Result<Vec<TopLevel<'static>>, Vec<ParseError<'a>>> {
        let mut items = Vec::new();
        while !self.is_at_end() {
            match self.parse_top_level() {
                Ok(item) => items.push(item),
                Err(err) => {
                    // a failed statement may have skipped its leave() calls
                    self.nesting = 0;
                    self.errors.push(err);
                    self.synchronize();
                }
            }
        }
        // errors from inside element bodies were already pushed while parsing them
        if self.errors.is_empty() {
            Ok(items)
        } else {
            Err(std::mem::take(&mut self.errors))
        }
    }

    // one element or expression, ended by a newline or the end of the file
    pub fn parse_top_level(&mut self) -> Result<TopLevel<'static>, ParseError<'a>> {
        let result = if self.is_at_element_start() {
            TopLevel::Element(self.element()?)
        } else if self.consume_on_type(&[TokenType::Initialize]) {
            self.let_declaration()?
        } else if self.consume_on_type(&[TokenType::Const]) {
            self.const_declaration()?
        } else if self.is_at_function_declaration() {
            self.function_declaration()?
        } else if self.consume_on_type(&[TokenType::Return]) {
            self.return_statement()?
        } else if self.consume_on_type(&[TokenType::Render]) {
            self.render_statement()?
        } else if self.consume_on_type(&[TokenType::If]) {
            self.if_statement()?
        } else if self.consume_on_type(&[TokenType::While]) {
            self.while_statement()?
        } else if self.consume_on_type(&[TokenType::For]) {
            self.for_statement()?
        } else if self.is_at_assignment() {
            self.assignment_statement()?
        } else {
            self.expression_statement()?
        };

        // the terminator check, shared by both branches; consumes the newline
        if !self.is_at_end() && !self.consume_on_type(&[TokenType::Newline]) {
            return Err(ParseError {
                token: *self.peek(),
                message: "Expected newline after expression".to_string(),
            });
        }
        Ok(result)
    }

    // let NAME ( = expression )?   (the `let` was already consumed)
    fn let_declaration(&mut self) -> Result<TopLevel<'static>, ParseError<'a>> {
        let name = *self.expect(TokenType::Identifier, "Expected variable name after 'let'")?;
        // `= expression` is optional: `let x` declares x with no value yet
        let initializer = if self.consume_on_type(&[TokenType::Equal]) {
            Some(self.expression()?)
        } else {
            None
        };
        Ok(TopLevel::Let {
            name: name.lexeme.to_string(),
            initializer,
            line: name.line,
            constant: false,
        })
    }

    // const NAME = expression   (the `const` was already consumed)
    // Unlike let, the value is required: a constant can never get one later.
    fn const_declaration(&mut self) -> Result<TopLevel<'static>, ParseError<'a>> {
        let name = *self.expect(
            TokenType::Identifier,
            "Expected constant name after 'const'",
        )?;
        self.expect(TokenType::Equal, "Expected '=' after constant name")?;
        let initializer = self.expression()?;
        Ok(TopLevel::Let {
            name: name.lexeme.to_string(),
            initializer: Some(initializer),
            line: name.line,
            constant: true,
        })
    }

    // an assignment starts with a name followed by '=' or a compound '+=' ...
    fn is_at_assignment(&self) -> bool {
        self.peek().token_type == TokenType::Identifier
            && is_assignment_operator(self.peek_next().token_type)
    }

    // NAME = expression   (nothing consumed yet; is_at_assignment checked the first two tokens)
    // NAME += expression is stored as NAME = NAME + expression, so it follows
    // every assignment rule (const check, in-place string append) for free.
    fn assignment_statement(&mut self) -> Result<TopLevel<'static>, ParseError<'a>> {
        let name = *self.advance();
        let operator = *self.advance(); // the '=' or '+=' ...
        self.skip_newlines(); // a line may end right after '=', like after an operator
        let mut value = self.expression()?;
        let binary = match operator.token_type {
            TokenType::PlusEqual => Some(TokenType::Plus),
            TokenType::MinusEqual => Some(TokenType::Minus),
            TokenType::StarEqual => Some(TokenType::Star),
            TokenType::SlashEqual => Some(TokenType::Slash),
            _ => None,
        };
        if let Some(binary) = binary {
            value = Expr::Binary {
                left: Box::new(Expr::Variable {
                    name: name.lexeme.to_string(),
                    line: name.line,
                }),
                operator: Token::new(binary, "", operator.line).to_static_operator(),
                right: Box::new(value),
            };
        }
        if is_assignment_operator(self.peek().token_type) {
            return Err(ParseError {
                token: *self.peek(),
                message: "Assignment is a statement and can't be chained.".to_string(),
            });
        }
        Ok(TopLevel::Assign {
            name: name.lexeme.to_string(),
            value,
            line: name.line,
        })
    }

    // a bare expression on its own; a '=' right after it means the left side
    // wasn't a plain name, e.g. `(1 + 2) = 3`
    fn expression_statement(&mut self) -> Result<TopLevel<'static>, ParseError<'a>> {
        let expr = self.expression()?;
        if is_assignment_operator(self.peek().token_type) {
            return Err(ParseError {
                token: *self.peek(),
                message: "Invalid assignment target.".to_string(),
            });
        }
        Ok(TopLevel::Expr(expr))
    }

    // `function` followed by a name is a declaration; `function (` is a
    // function expression and is parsed as an expression statement instead
    fn is_at_function_declaration(&self) -> bool {
        self.peek().token_type == TokenType::Function
            && self.peek_next().token_type == TokenType::Identifier
    }

    // function NAME ( params? ) block   (nothing consumed yet)
    fn function_declaration(&mut self) -> Result<TopLevel<'static>, ParseError<'a>> {
        self.advance(); // the 'function'
        let name = *self.advance(); // is_at_function_declaration checked it is a name
        let def = self.function_rest(Some(name.lexeme.to_string()), name.line)?;
        Ok(TopLevel::Function(def))
    }

    // ( params? ) block: the part shared by declarations and expressions.
    // params -> param ( "," param )*, no name twice.
    // param  -> IDENTIFIER ( "=" expression )?; after one default, every
    // later parameter needs one too, so positional calls stay unambiguous.
    // The body holds statements only, like an if or while body.
    fn function_rest(
        &mut self,
        name: Option<String>,
        line: usize,
    ) -> Result<Rc<FunctionDef<'static>>, ParseError<'a>> {
        self.expect(TokenType::LeftParen, "Expected '(' before parameters")?;
        let mut params: Vec<Param<'static>> = Vec::new();
        if !self.is_type(TokenType::RightParen) {
            loop {
                let param = *self.expect(TokenType::Identifier, "Expected parameter name")?;
                if params.iter().any(|existing| existing.name == param.lexeme) {
                    return Err(ParseError {
                        token: param,
                        message: format!("Duplicate parameter '{}'.", param.lexeme),
                    });
                }
                let default = if self.consume_on_type(&[TokenType::Equal]) {
                    Some(self.expression()?)
                } else {
                    if params.iter().any(|earlier| earlier.default.is_some()) {
                        return Err(ParseError {
                            token: param,
                            message: format!(
                                "Parameter '{}' needs a default value because an earlier one has one.",
                                param.lexeme
                            ),
                        });
                    }
                    None
                };
                params.push(Param {
                    name: param.lexeme.to_string(),
                    default,
                });
                if !self.consume_on_type(&[TokenType::Comma]) {
                    break;
                }
            }
        }
        self.expect(TokenType::RightParen, "Expected ')' after parameters")?;

        // inside this body `return` is allowed again, even if the function
        // itself is written inside an element body
        let outer_function = std::mem::replace(&mut self.in_function, true);
        let outer_element = std::mem::replace(&mut self.in_element, false);
        // a function body (and every if/while in it) holds statements only: a
        // function makes a component by returning an element expression
        let outer_control = self
            .control_elements_error
            .replace(FUNCTION_BODY_ELEMENTS_ERROR);
        let body = self.control_body("function");
        self.in_function = outer_function;
        self.in_element = outer_element;
        self.control_elements_error = outer_control;

        Ok(Rc::new(FunctionDef {
            name,
            params,
            body: body?,
            line,
        }))
    }

    // return expression?   (the `return` was already consumed)
    // With nothing before the end of the line or the '}', it returns null.
    fn return_statement(&mut self) -> Result<TopLevel<'static>, ParseError<'a>> {
        let keyword = *self.previous();
        if !self.in_function {
            return Err(ParseError {
                token: keyword,
                message: "Can't return from top-level code.".to_string(),
            });
        }
        if self.in_element {
            return Err(ParseError {
                token: keyword,
                message: "Can't return from inside an element body.".to_string(),
            });
        }
        let value = if self.is_at_end()
            || self.is_type(TokenType::Newline)
            || self.is_type(TokenType::RightBrace)
        {
            None
        } else {
            Some(self.expression()?)
        };
        Ok(TopLevel::Return { value })
    }

    // render ( expression ( "," renderOption )* )   (the `render` was already consumed)
    // The root is required. It can be an element literal or a component variable;
    // expressions that can never be markup (literals, a + b, -x) are rejected here,
    // and variables are checked at runtime once their value is known.
    fn render_statement(&mut self) -> Result<TopLevel<'static>, ParseError<'a>> {
        let keyword = *self.previous();
        if self.seen_render {
            return Err(ParseError {
                token: keyword,
                message: "Only one render() is allowed per file.".to_string(),
            });
        }
        self.seen_render = true;

        self.expect(TokenType::LeftParen, "Expected '(' after 'render'")?;
        if self.is_type(TokenType::RightParen) {
            return Err(ParseError {
                token: *self.peek(),
                message: "render() expects an element argument".to_string(),
            });
        }
        let start = *self.peek();
        let component = self.expression()?;
        if !can_be_component(&component) {
            return Err(ParseError {
                token: start,
                message: "render() expects an element or a component value.".to_string(),
            });
        }
        let options = self.render_options()?;
        self.expect(TokenType::RightParen, "Expected ')' after render element")?;
        Ok(TopLevel::Render {
            component,
            options,
            line: keyword.line,
        })
    }

    // ( "," IDENTIFIER "=" expression )* after the render component.
    // title and lang stay ordinary identifiers everywhere outside this list.
    fn render_options(&mut self) -> Result<Vec<RenderOption<'static>>, ParseError<'a>> {
        let mut options: Vec<RenderOption<'static>> = Vec::new();
        while self.consume_on_type(&[TokenType::Comma]) {
            let name = *self.expect(
                TokenType::Identifier,
                "Expected render option name after ','",
            )?;
            let kind = match name.lexeme {
                "title" => RenderOptionKind::Title,
                "lang" => RenderOptionKind::Lang,
                _ => {
                    return Err(ParseError {
                        token: name,
                        message: format!(
                            "Unknown render option '{}'. Expected title or lang.",
                            name.lexeme
                        ),
                    });
                }
            };
            if options.iter().any(|option| option.kind == kind) {
                return Err(ParseError {
                    token: name,
                    message: format!("Duplicate render option '{}'.", name.lexeme),
                });
            }
            self.expect(TokenType::Equal, "Expected '=' after render option name")?;
            let value = self.expression()?;
            options.push(RenderOption { kind, value });
        }
        Ok(options)
    }

    // error recovery: discard tokens up to and including the next newline,
    // so parsing resumes at the start of the next line. A { ... } opened on the
    // bad line is skipped whole (its inner newlines don't count), so a broken
    // `if` or element header doesn't leave a stray '}' to be reported again.
    fn synchronize(&mut self) {
        let mut depth: usize = 0;
        while !self.is_at_end() {
            match self.advance().token_type {
                TokenType::LeftBrace => depth += 1,
                TokenType::RightBrace => depth = depth.saturating_sub(1),
                TokenType::Newline if depth == 0 => return,
                _ => {}
            }
        }
    }

    // error recovery inside an element body: discard the rest of the bad line.
    // Stops after a newline, or before the '}' that closes this body (left for the
    // children loop to close the element). A nested { ... } on the bad line is
    // skipped whole, so its '}' doesn't close this body early.
    fn synchronize_body(&mut self) {
        let mut depth = 0;
        while !self.is_at_end() {
            match self.peek().token_type {
                TokenType::RightBrace if depth == 0 => return,
                TokenType::RightBrace => depth -= 1,
                TokenType::LeftBrace => depth += 1,
                TokenType::Newline if depth == 0 => {
                    self.advance();
                    return;
                }
                _ => {}
            }
            self.advance();
        }
    }
}

// = and the compound forms += -= *= /=
fn is_assignment_operator(token_type: TokenType) -> bool {
    matches!(
        token_type,
        TokenType::Equal
            | TokenType::PlusEqual
            | TokenType::MinusEqual
            | TokenType::StarEqual
            | TokenType::SlashEqual
    )
}

// How many nesting levels (the ones enter() counts) the deepest path inside an
// expression or statement uses. Every part of the tree was already checked
// against MAX_NESTING when it was built, so this recursion is never deeper
// than the limit.
fn expr_depth(expr: &Expr<'_>) -> usize {
    match expr {
        Expr::Literal { .. } | Expr::Variable { .. } => 0,
        Expr::Grouping { expression } => 1 + expr_depth(expression),
        Expr::Unary { right, .. } => 1 + expr_depth(right),
        Expr::Binary { left, right, .. } => 1 + expr_depth(left).max(expr_depth(right)),
        Expr::Element { element } => element_depth(element),
        Expr::Function { def } => function_depth(def),
        Expr::Call {
            callee,
            arguments,
            named,
            ..
        } => {
            let arguments = arguments
                .iter()
                .chain(named.iter().map(|argument| &argument.value))
                .map(expr_depth)
                .max()
                .unwrap_or(0);
            1 + expr_depth(callee).max(arguments)
        }
        // a string opens no level; its parts are literals and variables
        Expr::Interpolated { parts, .. } => parts.iter().map(expr_depth).max().unwrap_or(0),
        Expr::Array { elements, .. } => 1 + elements.iter().map(expr_depth).max().unwrap_or(0),
        Expr::Index { object, index, .. } => 1 + expr_depth(object).max(expr_depth(index)),
        Expr::Object { fields, .. } => {
            1 + fields
                .iter()
                .map(|(_, value)| expr_depth(value))
                .max()
                .unwrap_or(0)
        }
        Expr::Field { object, .. } => 1 + expr_depth(object),
    }
}

// the attribute list and the body are each one level deeper than the element
fn element_depth(element: &Element<'_>) -> usize {
    let attributes = element
        .attributes
        .iter()
        .map(|attribute| expr_depth(&attribute.value))
        .max()
        .unwrap_or(0);
    1 + attributes.max(block_depth(&element.children))
}

// the body is one level deeper; a default is parsed outside the body
fn function_depth(def: &FunctionDef<'_>) -> usize {
    def.params
        .iter()
        .filter_map(|param| param.default.as_ref())
        .map(expr_depth)
        .fold(1 + block_depth(&def.body), usize::max)
}

fn block_depth(statements: &[TopLevel<'_>]) -> usize {
    statements.iter().map(statement_depth).max().unwrap_or(0)
}

fn statement_depth(statement: &TopLevel<'_>) -> usize {
    match statement {
        TopLevel::Expr(expr) => expr_depth(expr),
        TopLevel::Element(element) => element_depth(element),
        TopLevel::Let { initializer, .. } => initializer.as_ref().map_or(0, expr_depth),
        TopLevel::Function(def) => function_depth(def),
        TopLevel::Return { value } => value.as_ref().map_or(0, expr_depth),
        TopLevel::Render {
            component, options, ..
        } => options
            .iter()
            .map(|option| expr_depth(&option.value))
            .fold(expr_depth(component), usize::max),
        TopLevel::Assign { value, .. } => expr_depth(value),
        // an else body, or an else if, is one level deeper like the then body
        TopLevel::If {
            condition,
            then_branch,
            else_branch,
        } => {
            let else_depth = else_branch.as_deref().map_or(0, |b| 1 + block_depth(b));
            expr_depth(condition)
                .max(1 + block_depth(then_branch))
                .max(else_depth)
        }
        TopLevel::While { condition, body } => expr_depth(condition).max(1 + block_depth(body)),
        TopLevel::For { iterable, body, .. } => expr_depth(iterable).max(1 + block_depth(body)),
    }
}
