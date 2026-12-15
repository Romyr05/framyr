<div align="center">
  <h3>Framyr</h3>
  <img src="extensions/icon.png" alt="Framyr logo" width="80">
</div>

## Creators

- Renz Fredrick Banas (d3nzus)
- John Romyr Lopez (romyr05)

## Overview

Framyr is an imperative GUI DSL engine for building web pages, written in Rust. It's built for developers who'd otherwise split one page across separate HTML, CSS, and JavaScript files. Structure, style, and behavior live in one `.fmyr` file, and `render` compiles it into a single self-contained HTML page. Components such as `div`, `text`, and `button` are ordinary values: they can be stored in variables, passed to functions, and built in loops, so a card written once becomes ten cards built from your data. Statements run top to bottom, and `let` creates mutable bindings. Writing Framyr should feel like programming a page, not assembling one template.

## Host language and build

- Host language: Rust, edition 2024, stable toolchain in `rust-toolchain.toml`
- Prerequisites: Rust/Cargo and Bash; Python 3 for the course test harness
- Build: `./build.sh`, which produces `target/release/rust`. Run it again after source changes; `./run` executes the built binary

## Running it

| Command                   | What it does                                                                                       |
| ------------------------- | -------------------------------------------------------------------------------------------------- |
| `./run <file>`            | Runs a program. Only `print()` and top-level elements produce output; bare expression values are discarded. |
| `./run --tokenize <file>` | Prints the token stream.                                                                           |
| `./run --parse <file>`    | Prints the parsed tree.                                                                            |
| `./run --eval <file>`     | Runs a program like `./run <file>`, but also prints each bare expression's value.                  |
| `./run`                   | Starts the REPL; bare expression values are printed.                                               |

- `render(element, title = ..., lang = ...)` writes a sibling `.html` file named after the source file, then stops. See [render](#render).
- File execution, `--eval`, and `--parse` check the whole source for scan/parse errors before running anything. `--tokenize` prints tokens and reports scanner errors without executing the program.
- The REPL validates each submitted form before running it and keeps earlier session bindings after errors.
- Program output goes to stdout; diagnostics go to stderr. Exit codes are listed under [Errors and diagnostics](#errors-and-diagnostics).

## File extension

`.fmyr`, matching the `ext` field in each `tests/lab*/manifest.json`.

Editor support: [VS Code extension](extensions) with syntax highlighting, bracket matching, and comment toggling. Install it from the repository root:

```bash
code --install-extension extensions/framyr-0.1.0.vsix
```

## Lexical structure

### Keywords

| Keyword                       | Purpose                                                   |
| ----------------------------- | --------------------------------------------------------- |
| `let`                         | Declares a mutable binding                                |
| `const`                       | Declares a binding that can't be reassigned               |
| `function` / `return`         | Declares a function, returns from it                      |
| `if` / `else`                 | Conditional                                               |
| `while`                       | Loop while a condition holds                              |
| `for` / `in`                  | Loop over the items of an array                           |
| `render`                      | Writes a component to an `.html` file                     |
| `and` / `or` / `not`          | Boolean operators                                         |
| `true` / `false`              | Boolean literals                                          |
| `null`                        | The absence of a value                                    |
| element and attribute names   | See the tables below                                      |

`print`, `to_string`, `length`, and `type_of` are native functions, not keywords (see [Native functions](#native-functions)).

#### Elements

| Element                | Renders as                                                                   |
| ---------------------- | ---------------------------------------------------------------------------- |
| `div`                  | `<div>`, a container that wraps other components                             |
| `text`                 | `<h1>` heading                                                               |
| `par`                  | `<p>` paragraph                                                              |
| `button`               | `<button>`                                                                   |
| `box`                  | `<div>` with a default `border:1px solid;`, which a `border` attribute overrides |
| `image`                | `<img>`; void; `src` and `alt` become HTML attributes                       |
| `form`                 | `<form>`; the only element that accepts `on_submit`                         |
| `input`                | `<input>`, `type="text"` by default; void                                    |
| `checkbox`             | `<input type="checkbox">`; void                                              |
| `radio`                | `<input type="radio">`; void                                                 |
| `slider`               | `<input type="range">`; void                                                 |
| `dropdown`             | `<select>`, normally holding `option` elements                               |
| `option`               | `<option>`                                                                   |
| `icon`                 | `<span class="icon icon-<name>">`; body optional                             |
| `list`                 | `<ul>` with a default `overflow-y:auto;`, normally holding `item` elements   |
| `item`                 | `<li>`                                                                       |
| `grid`                 | `<div>` with a default `display:grid;`                                       |
| `row`                  | `<div>` with a default `display:flex;flex-direction:row;`                    |
| `column`               | `<div>` with a default `display:flex;flex-direction:column;`                 |
| `fragment`             | No tag: its children go straight into the parent, so a function can return several siblings. Takes no attributes |
| `script`               | JavaScript, written in the body or linked with `src`, placed at the end of `<body>` |
| `style` / `stylesheet` | CSS, written in the body or linked with `src`, placed in `<head>`; two names for the same element |

Void elements (`input`, `checkbox`, `radio`, `slider`, `image`) take no `{ ... }` body, `icon`'s body is optional, and every other element requires one.

#### Attributes

| Attribute                    | Effect                                                                              |
| ---------------------------- | ----------------------------------------------------------------------------------- |
| `id`, `class`                | HTML attribute; requires a string                                                   |
| `color`                      | CSS `color`; requires a string such as `"blue"` or `"#336699"`                      |
| `align`                      | CSS `text-align`: `start`, `center`, or `end`                                       |
| `padding`, `height`, `width` | a number becomes pixels (`10` is `10px`); a string is raw CSS (`"1rem 2rem"`, `"50%"`) |
| `margin`                     | like `padding`, but a negative number is allowed                                    |
| `border`                     | a number `n` becomes `npx solid`; a string is raw CSS (`"1px dashed red"`)          |
| `on_click`                   | inline JavaScript click handler (see [on_click](#on_click))                         |
| `on_hover`, `on_focus`, `on_blur` | inline JavaScript handlers, emitted as `onmouseenter`, `onfocus`, and `onblur`; focus/blur only on buttons and form controls |
| `on_change`                  | inline JavaScript change handler on form controls (see [on_change](#on_change))     |
| `on_submit`                  | inline JavaScript submit handler on `form` (see [on_submit](#on_submit))            |
| `src`                        | on `image`, an HTML `src` attribute; on `script`, `style`, and `stylesheet`, a file inlined as the element's content |

- Applies to: every element with a tag of its own, including `box`, `image`, and the native components. `script`, `style`, and `stylesheet` accept only `src`
- Evaluated in the enclosing scope before the body runs, at most once per element (`Duplicate attribute 'id'.`, exit 65)
- Invalid values are runtime errors (exit 70): wrong types, empty strings, `NaN`/`inf`, and negative lengths where CSS doesn't allow them. String values are written as-is, not validated as CSS

#### Component options

Options are contextual: they're recognized only in attribute position on an element that accepts them, and are ordinary variable names everywhere else (`let name = "user"` then `input(name = name)` works). An option on the wrong element is a syntax error (exit 65), e.g. `checked is not supported on input.`

| Option               | Used on                                                      | Value                                                                 |
| -------------------- | ------------------------------------------------------------ | --------------------------------------------------------------------- |
| `type`               | `input`                                                      | string; defaults to `"text"`                                          |
| `value`              | `input`, `checkbox`, `radio`, `slider`, `option`             | any value, written with the value printing rules                      |
| `placeholder`        | `input`                                                      | string                                                                |
| `name`               | `input`, `checkbox`, `radio`, `slider`, `dropdown`           | string                                                                |
| `checked`            | `checkbox`, `radio`                                          | boolean; `true` emits a bare `checked`                                |
| `disabled`           | `input`, `checkbox`, `radio`, `slider`, `dropdown`, `option` | boolean                                                               |
| `required`           | `input`, `dropdown`                                          | boolean                                                               |
| `readonly`           | `input`                                                      | boolean                                                               |
| `multiple`           | `dropdown`                                                   | boolean                                                               |
| `selected`           | `option`                                                     | boolean                                                               |
| `min`, `max`, `step` | `slider`                                                     | text or number                                                        |
| `columns`, `rows`    | `grid`                                                       | whole number, at least 1; emits `repeat(n, 1fr)`                      |
| `gap`                | `grid`, `row`, `column`                                      | a number becomes pixels, or a raw CSS string                          |
| `name`               | `icon`                                                       | string, required                                                      |
| `label`              | `icon`                                                       | string; emits `role="img"` and `aria-label` instead of `aria-hidden`  |

Boolean options require `true` or `false`; a wrong value is a runtime error (exit 70).

### Operators

| Operator            | Category   | Operands | Associativity | Precedence   | Meaning                              |
| ------------------- | ---------- | -------- | ------------- | ------------ | ------------------------------------ |
| `or`                | logical    | binary   | left          | 1 (loosest)  |                                      |
| `and`               | logical    | binary   | left          | 2            |                                      |
| `not`               | logical    | unary    | right         | 3            |                                      |
| `== != < <= > >=`   | comparison | binary   | left          | 4            |                                      |
| `+` `-`             | arithmetic | binary   | left          | 5            | `+` also concatenates two strings    |
| `*` `/` `%`         | arithmetic | binary   | left          | 6            | `%` is the remainder                 |
| `-` (unary)         | arithmetic | unary    | right         | 7            | numeric negation                     |
| `^`                 | arithmetic | binary   | right         | 8 (tightest) | exponent                             |

- `=` belongs to declarations, attributes, and assignment statements. It is not an expression operator.
- `+=`, `-=`, `*=`, `/=` are assignment statements too: `x += e` means `x = x + e`. There is no `%=`.

### Literals

| Kind    | Syntax                                                                       | Produces |
| ------- | ---------------------------------------------------------------------------- | -------- |
| Number  | `42`, `3.14`                                                                 | number   |
| String  | `"hello"`; escapes `\"` `\\` `\n` `\t` `\$`; `${name}` inserts a variable     | string   |
| Boolean | `true`, `false`                                                              | bool     |
| Null    | `null`                                                                       | null     |
| Array   | `[1, "a", true]`, `[]`; items are any expressions                            | array    |
| Object  | `{ text: "milk", done: false }`, `{}`; field names are words, values any expressions | object |

- Strings may contain literal newlines.
- Any escape other than the five above is a syntax error (exit 65).
- Inside a `script`/`style` body, strings stay raw and have no `${ }` (see [script](#script)).
- An array literal may span lines: a newline inside `[ ]` is ignored, as inside `( )`. A trailing comma is a syntax error.

### String interpolation

`${name}` inside a string inserts the value of the variable `name`, as the same text `print` would show:

```text
let score = 3
print("Score: ${score}")    # Score: 3
```

- Only a variable name is allowed inside `${ }` (spaces around it are fine). `${1 + 2}` is `Expected a variable name inside '${ }'`, and a `${` with no `}` is `Expected '}' to close '${' in string`, both syntax errors
- An unknown name is the usual runtime error, `Undefined variable 'x'.`
- The result is always a string, even for `"${x}"` alone
- Only `${` starts an interpolation: a lone `$` and plain `{ }` stay text, so CSS such as `"p { color: red; }"` is unchanged. `\${x}` writes the text `${x}`
- Strings written inside a `script`/`style` body are raw, so `${ }` there is left as is (JavaScript template literals use it). Bind the text outside first to interpolate: `let js = "go(${n})"` then `script() { js }`
- `--parse` shows the parts, e.g. `(interpolate Score:  score)`. It doesn't call `to_string`, so shadowing `to_string` doesn't affect it

### Identifiers

- Start characters: ASCII letters, `_`
- Continue characters: ASCII letters, ASCII digits, `_`
- Case-sensitive: yes
- No length limit
- Keywords, including attribute names such as `color`, can't be binding names

### Comments

- Line comments: `#` through the end of the line
- Block comments: `#*` through the first `*#`; nesting is not supported
- Harness annotations use the manifest's `comment_prefix`, `#`

## Whitespace and termination

- Whitespace significant: only newlines. Spaces and indentation are ignored
- Statement terminator: newline, at top level and inside bodies. Inside a body, statements may also share a line (`div() { text() { "a" } text() { "b" } }`)
- Block delimiters: braces `{ }` for element, `if`/`while`, and function bodies. A newline inside braces still ends a statement
- Grouping delimiters: parentheses `( )` and array brackets `[ ]`. A newline inside either is ignored, so an expression, attribute list, or array can span lines
- A line ending in a binary operator (or the `=` of an assignment) continues on the next line
- Blank lines produce no `NEWLINE` token

## Token output format

For `print("Hello, world!")`, `--tokenize` includes:

```text
Token { token_type: Identifier, lexeme: "print", line: 1 }
```

- Fields: enum kind, lexeme, one-based source line
- A string's lexeme is its contents without the surrounding quotes
- `Newline` tokens are hidden; an `Eof` token is printed last

## Grammar

```
program     -> ( statement ( NEWLINE | EOF ) )* EOF
statement   -> element
             | ifStmt
             | whileStmt
             | forStmt
             | letDecl
             | constDecl
             | funDecl
             | returnStmt
             | renderStmt
             | assignment
             | exprStmt

ifStmt      -> "if" "(" expression ")" block
               ( "else" ( ifStmt | block ) )?
whileStmt   -> "while" "(" expression ")" block
forStmt     -> "for" "(" IDENTIFIER "in" expression ")" block
block       -> "{" ( blockStmt | NEWLINE )* "}"
blockStmt   -> element | ifStmt | whileStmt | forStmt | letDecl | constDecl
             | funDecl | returnStmt | assignment | exprStmt
                                         # element: not in a function, script,
                                         # style, or stylesheet body, or an
                                         # if/while/for inside one

letDecl     -> "let" IDENTIFIER ( "=" expression )?
constDecl   -> "const" IDENTIFIER "=" expression
funDecl     -> "function" IDENTIFIER function
function    -> "(" params? ")" block
params      -> param ( "," param )*
param       -> IDENTIFIER ( "=" expression )?
                                         # after a param with a default,
                                         # every later param needs one
returnStmt  -> "return" expression?
renderStmt  -> "render" "(" expression ( "," renderOption )* ")"
renderOption -> ("title" | "lang") "=" expression
assignment  -> IDENTIFIER ( "=" | "+=" | "-=" | "*=" | "/=" ) expression
exprStmt    -> expression

element     -> ELEMENT "(" attributes? ")" ( "{" body "}" )?
             | ( "script" | "style" | "stylesheet" ) "(" attributes ")"
                                         # only when attributes include src
                                         # body: required except the void
                                         # controls input, checkbox, radio,
                                         # and slider (forbidden) and icon
                                         # (optional)
ELEMENT     -> "button" | "box" | "text" | "image" | "div" | "par" | "input"
             | "checkbox" | "radio" | "slider" | "dropdown" | "option" | "icon"
             | "list" | "item" | "fragment" | "grid" | "row" | "column" | "script"
             | "style"
             | "stylesheet"
attributes  -> attribute ( "," attribute )*
attribute   -> ( ATTRIBUTE | IDENTIFIER ) "=" expression
ATTRIBUTE   -> "id" | "class" | "align" | "padding" | "margin"
             | "height" | "width" | "color" | "border" | "on_click" | "src"
                                         # IDENTIFIER options are accepted only
                                         # on a component that declares them
body        -> ( child | NEWLINE )*
child       -> element | ifStmt | whileStmt | forStmt | letDecl | constDecl
             | funDecl | assignment | exprStmt

expression  -> logic_or
logic_or    -> logic_and ( "or" logic_and )*
logic_and   -> logic_not ( "and" logic_not )*
logic_not   -> "not" logic_not | comparison
comparison  -> term ( ( "==" | "!=" | "<" | "<=" | ">" | ">=" ) term )*
term        -> factor ( ( "+" | "-" ) factor )*
factor      -> unary ( ( "*" | "/" | "%" ) unary )*
unary       -> "-" unary | exponent
exponent    -> call ( "^" unary )?
call        -> primary ( "(" arguments? ")" | "[" expression "]" | "." WORD )*
arguments   -> expression ( "," expression )* ( "," named )*
             | named ( "," named )*
named       -> IDENTIFIER "=" expression
primary     -> NUMBER | FLOAT | STRING | "true" | "false" | "null"
             | IDENTIFIER | element | "function" function
             | "(" expression ")" | "[" arguments? "]"
             | "{" ( WORD ":" expression ( "," WORD ":" expression )* )? "}"
WORD        -> IDENTIFIER or any keyword  # field names
```

## Parse output format

```text
(group (+ 2.0 3.0))
```

- Operators use prefix notation; parentheses print as `(group <expr>)`
- Numbers include a fractional part: `2.0`
- Declarations print as `(let name <expr>)`, `(let name)` when uninitialized, and `(const name <expr>)`
- Assignments print as `(= name <expr>)`. `x += e` prints as `(= x (+ x <e>))`, the same tree as `x = x + e`
- Calls print as `(call <callee> <args>...)`, so `print(x)` is `(call print x)`. A named argument prints as `(= name <expr>)` after the positional ones
- A function declaration prints as `(fun name (a b) (body ...))`, a function expression as `(fun (a b) (body ...))`. A parameter with a default prints as `(= b <default>)`
- `return` prints as `(return <expr>)` or `(return)`
- `render` prints as `(render <element> (title <expr>) (lang <expr>))`, with only the options present in the source
- An interpolated string prints as `(interpolate <parts>...)`
- An array literal prints as `(array <items>...)`, indexing as `(index <array> <index>)`, and a loop as `(for name <array> (body ...))`
- An object literal prints as `(object (name <expr>)...)`, field access as `(field <object> name)`

## Parser quirks

- `assignment` is chosen when a line starts with `IDENTIFIER "="`. Since `=` isn't an expression operator, `a = b = 3` and `let y = (x = 5)` are syntax errors (exit 65). The same holds for `+=`, `-=`, `*=`, `/=`
- A target that isn't a plain name, e.g. `(1 + 2) = 3`, is `Invalid assignment target.`, a syntax error (exit 65)
- `else` must follow the closing `}` on the same line (`} else {`), because the newline after `}` ends the `if`
- A call is a postfix operator, so `f(1)`, `make()()`, and `(g)(1)` all parse. A newline between the callee and `(` ends the statement instead
- Indexing is postfix too, so `a[0][1]` and `f()[0]` parse. `a[0] = 1` is `Invalid assignment target.` (arrays can't be changed yet)
- Element names are keywords, so they can't be loop variables either: `for (item in list)` is `Expected loop variable name after '('`
- `^` is right-associative and binds tighter than unary `-`: `2^3^2` is `2^(3^2)` and `-2^2` is `-(2^2)`
- Comparisons are left-associative, so `1 < 2 < 3` parses as `(1 < 2) < 3` and then fails at runtime: `Operands must be numbers.` (exit 70)
- `print x` is a syntax error (a name followed by a stray value); `print()` parses and fails with a runtime arity error
- `function NAME (` starts a declaration; `function (` starts a function expression
- `return` outside a function is `Can't return from top-level code.`, and inside an element body (even one inside a function) is `Can't return from inside an element body.`, both syntax errors
- Elements are not allowed in a function, script, style, or stylesheet body, or in an `if`/`while` inside one: e.g. `Elements are not allowed inside a function body` (exit 65)
- `render` is allowed only at top level and at most once per file; anything else is a syntax error (exit 65)
- After a syntax error, parsing synchronizes at a newline or an enclosing closing brace, reports every error, and runs nothing
- Source nested more than 1000 levels is `Too deeply nested (the limit is 1000 levels)`, a syntax error (exit 65). See [Control flow and functions](#control-flow-and-functions) for what counts as a level

## Semantics

### Values and types

| Type       | Host representation      | Notes                                                    |
| ---------- | ------------------------ | -------------------------------------------------------- |
| number     | `Value::Number(f64)`     | one numeric type, floating point even for `42`           |
| string     | `Value::Str(String)`     |                                                          |
| bool       | `Value::Bool(bool)`      |                                                          |
| null       | `Value::Nil`             | prints as `null`                                         |
| component  | `Value::Component(Rc<Markup>)` | generated CSS for `<head>`, HTML for the body, JS for the end of `<body>` |
| script     | `Value::Script(String)`  | a script element's raw JavaScript body                   |
| function   | `Value::Function(Rc<Function>)` | definition plus closure scope                     |
| native     | `Value::Native(Native)`  | a built-in function such as `print`                      |
| array      | `Value::Array(Rc<Array>)` | an ordered list of any values; can't be changed after it is made |
| object     | `Value::Object(Rc<Object>)` | named fields in source order; can't be changed after it is made |

- Typing: dynamic. A binding has no fixed type
- Values are a Rust `enum` in `src/ast.rs`; see [Host implementation notes](#host-implementation-notes) for why
- `Component` and `Script` are markup values: inserted into an element body, each part is appended raw to the matching part of the page, unlike strings, which are HTML-escaped
- Two components are equal (`==`) when they produce the same CSS, HTML, and JavaScript

### Value printing

| Type      | Prints as                                     | Example                          |
| --------- | --------------------------------------------- | -------------------------------- |
| number    | trimmed when whole                            | `5.0` prints `5`, `2.5` prints `2.5` |
|           | non-finite values by name                     | `inf`, `-inf`, `NaN`             |
| string    | without quotes                                | `"hi"` prints `hi`               |
| bool      | its keyword                                   | `true`, `false`                  |
| null      | its keyword                                   | `null`                           |
| component | its CSS, HTML, and JavaScript parts, in that order, with no document wrapper | `<h1>Hi</h1>` |
| script    | the raw JavaScript in a script tag            | `<script>alert(1)</script>`      |
| function  | its name, or a placeholder when anonymous     | `<fn f>`, `<fn>`                 |
| native    | its name                                      | `<native fn print>`              |
| array     | its items in brackets; strings inside keep their quotes and escapes | `[1, "a", [2]]`  |
| object    | its fields in braces, in source order, strings quoted as in arrays | `{text: "milk", done: false}` |

### Truthiness

| Type                          | Falsey  | Truthy                               |
| ----------------------------- | ------- | ------------------------------------ |
| bool                          | `false` | `true`                               |
| null                          | `null`  | never                                |
| number                        | `0`, `-0` | every other number, including `NaN` |
| string                        | `""`    | every non-empty string               |
| component, script, function, array, object | never | always (`[]` and `{}` too) |

`not` returns the inverse truthiness as a bool.

### Operator semantics

Operands are evaluated left to right, and both are evaluated before the operator applies, except for `and` and `or`, which short-circuit. A wrong operand type is a runtime error (exit 70).

#### Arithmetic: `+ - * / % ^`, unary `-`

- Operands: numbers only (`+` also takes two strings, below)
- Division by zero follows IEEE 754 and never errors: `1 / 0` is `inf`, `-1 / 0` is `-inf`, `0 / 0` is `NaN`
- `a % b` is the remainder of `a / b`, with the sign of `a`, as in JavaScript: `7 % 3` is `1`, `-7 % 3` is `-1`, `7.5 % 2` is `1.5`, and `5 % 0` is `NaN`

#### Compound assignment: `+= -= *= /=`

- `x += e` is stored as `x = x + e` (likewise for the others), so it follows every assignment rule: `x` must already exist, a `const` can't be changed, and the types are checked by the operator
- The whole right side is one operand: `x *= 1 + 2` is `x = x * (1 + 2)`
- String `+=` uses the same in-place append as `x = x + e`

#### Concatenation: `+`

- Two strings concatenate. Mixing a string and a number is a runtime error
- `x = x + expr`, where `x` holds a string, appends in place; results and errors are the same as plain assignment

#### Comparison: `< <= > >=`

- Operands: numbers only
- Strict at `<` and `>`, inclusive at `<=` and `>=`: `2 < 2` is `false`, `2 <= 2` is `true`

#### Equality: `== !=`

- Operands: any types, never an error
- Values of different types are unequal
- Functions are equal only to the same function value, so two counters from one factory are unequal
- Arrays are equal only to the same array, as in JavaScript: `[1] == [1]` is `false`, while `let b = a` then `a == b` is `true`. Objects follow the same rule

#### Logical: `and or not`

- Operands: any types, tested with the truthiness rule
- Returns a bool
- Short-circuit: `and` skips its right side when the left is falsey, `or` when the left is truthy

### Arrays

```text
let links = ["Home", "About"]
div() {
  for (name in links) {
    par() { name }
  }
}
print(links[0])        # Home
print(length(links))   # 2
```

- `[a, b, c]` evaluates its items left to right into a new array. `[]` is empty
- `a[i]`: `a` must be an array (`Can only index arrays.`) and `i` a whole number (`Array index must be a whole number.`) from `0` to `length(a) - 1` (`Index 2 is out of range for an array of length 2.`). All are runtime errors (exit 70); there is no `null` for a missing item
- Arrays can't be changed after they are made: no `a[i] = x` and no `push` yet. Build a new array instead
- An array used directly as page text is printed and escaped like any value, so `div() { cards }` shows `[<h1>A</h1>]` as text. Use `for` to put each component on the page

### Objects

```text
let todos = [
  { text: "milk", done: false },
  { text: "eggs", done: true }
]
for (t in todos) {
  print(t.text)   # milk, then eggs
}
```

- `{ name: value, ... }` evaluates its values left to right into a new object. `{}` is empty. Newlines may separate fields
- Field names are words, including keywords (`{ text: "hi" }`, `o.text`). A repeated name is `Duplicate field 'a'.` and a number is `Expected field name in object`, both syntax errors
- `o.name`: `o` must be an object (`Can only read fields of objects.`) and have the field (`Object has no field 'name'.`). Both are runtime errors (exit 70); there is no `null` for a missing field
- A statement inside any `{ }` body can't start with an object: `div() { { a: 1 } }` is `An object can't be a statement in a body.` (syntax error). Use objects as values: `let o = { a: 1 }`, `card({ a: 1 })`
- Objects can't be changed after they are made: `o.a = 1` is `Invalid assignment target.`
- `for` loops over arrays only; looping over an object is `for can only loop over arrays.`
- `${ }` in a string takes only a variable name, so write `print(t.text)` or bind it first, not `"${t.text}"`

### fragment

```text
function header(title) {
  return fragment() {
    text() { title }
    par() { "subtitle" }
  }
}
div() { header("Hi") }   # <div><h1>Hi</h1><p>subtitle</p></div>
```

- Renders its body with no wrapper tag, in place. Text is escaped and styles/scripts still go to `<head>` and the end of `<body>`, as in any element
- Written `fragment() { ... }`, with `()` like every element, and the body is required. Any attribute is a syntax error, e.g. `id is not supported on fragment.`
- Its body is a scope like any element body
- `type_of` gives `component`

### Components as values

Element literals are expressions. Any component can be bound to a variable and reused:

```
let card = div() {
  text() { "Hello" }
  button() { "Open" }
}

div() {
  card
  card
}
```

- Evaluation: `let card = div() { ... }` runs the body once, immediately, and stores the generated markup. Its declarations belong to the body's own scope, and any `print` runs at that time
- Reuse: using `card` as a child inserts its markup raw, the same fragment each time
- Snapshots: changing a variable used inside the component after the binding doesn't update it. To build a fresh one, call a function that returns the element (see [Sample code](#functions-and-components))
- Rebinding: `let` and assignment share the same rule, so `card = text() { "New" }` replaces it
- Script components keep their raw JavaScript. Used as a child, one emits a `<script>` element; it can also be an `on_click` handler:

  ```
  let helper = script() { "console.log('hi')" }
  div() { helper }
  ```

- A bare component expression at top level follows the normal expression rule: plain file execution computes and discards it, while `--eval` and the REPL print it. To put it on a page, use it inside an element body or pass it to `render`

### Element rendering

- Each element emits the tag listed under [Elements](#elements)
- Text content is HTML-escaped
- Attribute expressions run in the enclosing scope before the body runs, so they can't see the body's declarations
- `id` and `class` become HTML attributes; the styling attributes are collected into one `style` attribute (`style="color:blue;padding:10px;"`). Values are HTML-escaped, and CSS interprets them
- A failing top-level element emits no partial HTML, though any `print` already executed inside it stays visible

### image

```
image(src = "assets/logo.png", alt = "Framyr", width = 120)
```

- Renders `<img>`; it takes no body and is written with no closing tag
- `src` and `alt` become HTML attributes, escaped like other attribute values. The source is written as given: it is not read, inlined, or checked, so it resolves relative to the page in the browser
- `width`, `height`, `class`, `id`, and the other common attributes work as usual (`width` and `height` become CSS)
- An image without `src` emits a bare `<img>`, which shows nothing

### print

- Syntax: `print(expression)`, a call to the native `print`. It takes exactly one argument and returns `null`
- Output: the value goes to stdout by the value printing rules, never into the generated HTML
- A call that returns `null` adds nothing to an element body and isn't echoed by the REPL or `--eval`, so `print(5)` shows `5` once. Other `null` values (a literal `null`, a variable holding `null`) still show
- Ordering: inside an element, `print` runs while the element is being built, but the element's HTML is printed when the top-level element finishes. So this prints `7`, then the `<div>` HTML:

  ```
  let x = 7
  div() {
    text() { "page" }
    print(x)
  }
  ```

### render

```
render(box() { text() { "Hello" } }, title = "Greeting", lang = "en")
```

- First argument: an expression that evaluates to a component value, an element literal or a variable holding one. A script component renders as `<script>...</script>` at the end of the body
- `render()` and expressions that can never be a component, e.g. `render(5)` or `render(1 + 2)`, are syntax errors (exit 65): `render() expects an element or a component value.` A variable is checked at runtime, so `let x = 5` then `render(x)` is the same message as a runtime error (exit 70)
- `title`: evaluated in the enclosing scope, converted with the value printing rules, HTML-escaped, and written as `<title>...</title>`
- `lang`: same conversion, used for `<html lang="...">`. The default is `"en"`
- `title` and `lang` must be plain text: a component is `title expects text, not a component.` (exit 70; `lang` reports the same way)
- Options may appear in any order. Unknown, duplicate, or malformed options are syntax errors (exit 65)
- Option expressions run before the component expression, so they can't read bindings declared inside an inline element body
- Document layout: `<head>` holds the title, then every collected `<style>` in source order. `<body>` holds the HTML, then every collected `<script>` in source order. With no options and no styles, the wrapper is `<html lang="en"><head></head>`
- Placement: top level only, at most one per file
- Output path: the source file with `.html` in place of its extension, e.g. `examples/demo.fmyr` writes `examples/demo.html`. An existing file is overwritten
- After a successful write, interpretation stops. Top-level elements before `render` still print their own documents to stdout
- `render` prints `Rendered <path>` to stderr, nothing to stdout
- In the REPL there is no source file, so it reports `render() requires running a .fmyr file.` and the session continues
- `--tokenize` and `--parse` never write files

### script

- Syntax: `script() { ... }`, anywhere an element is allowed, including as the render root
- Output: `<script>`, the body's expression values joined by newlines (so separate strings don't merge into one statement), then `</script>`. Values are inserted raw, without HTML escaping
- Placement: every script is moved to the end of `<body>`, after all HTML, in source order, because scripts usually look up page elements that exist only after the browser reads them
- A top-level script prints a complete default document to stdout. To attach JavaScript to a rendered page, nest the script inside the element passed to `render`
- A literal `</script` (any letter case) is written as `<\/script`, because the HTML parser ends a script at the first `</script` even inside a JavaScript string. `<!--` is written as `<\!--` for a similar reason. JavaScript reads both the same. This applies to inline bodies and `src` files alike
- Strings written in the body are raw JavaScript: backslashes reach the browser unchanged (`"console.log('a\nb')"`, `"let re = /\d+/"`) and no escape is rejected. Only `\"` becomes `"`. A string bound outside (`let js = "a\nb"`) was decoded where it was written
- Body contents: `let`, assignment, `print`, `if`, and `while` are allowed; nested elements are a syntax error (exit 65). A component value used as a direct expression is a runtime error, since it would insert HTML into JavaScript
- Only direct expression children contribute output; bare expressions inside `if`/`while` are discarded. To build conditional JavaScript, accumulate it in a string and expose that variable as the final expression
- `src` links a file instead of a body (see [src](#src)). `src` is the only attribute allowed here

### style and stylesheet

- Syntax: `style() { ... }` or `stylesheet() { ... }`, two names for the same element, anywhere an element is allowed. The body follows the same rules as a `script` body: raw strings (CSS escapes such as `\201C` are kept), values inserted unescaped and joined by newlines, nested elements rejected (`Elements are not allowed inside a style body`, or `stylesheet body`), component values a runtime error
- Placement: every style is collected into `<head>`, so the browser applies it before drawing the page
- A body containing `</style` (any letter case) is `Style body contains '</style>', which would end the style early.`, a runtime error (exit 70). CSS has no escape that works everywhere, so it's rejected rather than escaped
- A style is a component value: `let theme = stylesheet() { "..." }` then using `theme` inside an element adds its CSS to `<head>`. Using it twice adds it twice
- Only `src` is allowed as an attribute; event attributes are rejected

### src

- Syntax: `script(src = expression)`, `style(src = expression)`, or `stylesheet(src = expression)`. With `src`, the `{ }` may be left out or left empty. Without `src`, `{ }` is required (`Expected '{' to start style body`)
- `src` with a non-empty body is a syntax error: `script with src must have an empty body.`
- The expression must be a string path: `src must be a string.` (exit 70)
- Paths are relative to the running `.fmyr` file's folder (the REPL uses the current folder). Absolute paths are used as given
- The file is read and inlined when the element runs, so the page stays one self-contained file
- An unreadable file is `Cannot read file 'assets/missing.css'.` (exit 70)
- A linked script is escaped like an inline one. A linked style containing `</style` is `File 'x.css' contains '</style>', which cannot be inlined.` (exit 70)
- `src` is allowed only on `script`, `style`, `stylesheet`, and `image` (`src is only allowed on script, style, stylesheet, or image, not div.`), once per element (`Duplicate attribute 'src'.`), both syntax errors. On `image` it is an ordinary HTML attribute; elsewhere it inlines a file
- A script component with `src` stores the file's JavaScript, so it can be an `on_click` handler: `let h = script(src = "handler.js")`
- `tests/lab5/render/linked_assets.fmyr` writes:

  ```html
  <!DOCTYPE html><html lang="en"><head><title>Assets</title><style>h1 { color: blue; }</style></head><body><div><h1>Linked</h1></div><script>console.log('linked')</script></body></html>
  ```

### on_click

- Allowed on: every element with a tag of its own, including `box`, `image`, and the native components. `script`, `style`, and `stylesheet` reject it, since they have no visible tag to attach it to
- Value: a string, used as JavaScript source, or a script component, whose raw body is used. Anything else, including a Framyr function, is `on_click handler must be a string or a script component.` (exit 70)
- Evaluated in the enclosing scope before the body, like `color`
- A script component used as a handler is not also emitted as `<script>`; use it as a child too if you want both
- Output: a double-quoted `onclick` attribute with HTML-special characters escaped (single quotes are kept)
- A duplicate `on_click` on one element is a syntax error
- Handlers run later in the browser's global scope; `this` is the element and `event` is available. Framyr values are baked in at build time, so use JavaScript variables for state that changes while the page is open

```
button(on_click = "alert('Hello!')") { "Say hello" }

let hello = script() { "alert('Hello!')" }
button(on_click = hello) { "Say hello" }

let helpers = script() { "function greet() { alert('Hello!') }" }
render(div() {
  button(on_click = "greet()") { "Say hello" }
  helpers
})
```

In the last one `helpers` is emitted as a `<script>` and the button calls `greet()`. Passing `helpers` itself as `on_click` would make the function declaration the handler, which does nothing useful.

### on_change

- Allowed on: `input`, `checkbox`, `radio`, `slider`, and `dropdown`. Other elements report `on_change is not supported on div.` (exit 65)
- Value and output: the same rules as `on_click`, emitted as a double-quoted `onchange` attribute
- A duplicate `on_change` on one element is a syntax error

```
input(name = "user", on_change = "saveUser(event.target.value)")
dropdown(on_change = "applyFilter()") {
  option(value = "all") { "All" }
}
```

### on_hover, on_focus, and on_blur

- `on_hover`: allowed on every element with a tag of its own, like `on_click`
- `on_focus` and `on_blur`: allowed on `button` and the form controls (`input`, `checkbox`, `radio`, `slider`, `dropdown`)
- Value and output: the same rules as `on_click`, emitted as double-quoted `onmouseenter`, `onfocus`, and `onblur` attributes
- `onmouseenter` fires once when the pointer enters the element, while focus and blur require an element the browser can focus

```
div(on_hover = "highlight(this)") { "Hover me" }
input(name = "user", on_focus = "selectAll(this)", on_blur = "saveUser(event.target.value)")
button(on_focus = "ready()") { "Submit" }
```

### on_submit

- Allowed on: `form` only. Other elements report `on_submit is not supported on div.` (exit 65)
- Value and output: the same rules as `on_click`, emitted as a double-quoted `onsubmit` attribute
- The browser fires `submit` on the `<form>` element and bubbles it outward, so a handler on a control inside the form would never run
- A form commonly holds an `input(type = "submit")` to trigger submission

```
form(on_submit = "applyFilter()") {
  input(type = "submit", value = "Apply")
}
```

### Errors during evaluation

- Scan or parse errors exit 65 with no evaluated output
- A runtime error exits 70 and stops later statements. Earlier output and assignments stay in effect
- In the REPL an error returns to the prompt without ending the session or erasing global bindings

### Scope and bindings

- Declaration: `let name = expression`, or `let name` with no value yet. It creates the binding in the current scope. The initializer runs first; a failed initializer creates nothing. An inner `let x = x` reads the enclosing `x` before shadowing it
- Constants: `const name = expression`. The value is required (`const x` alone is `Expected '=' after constant name`, exit 65), and assigning to it from anywhere is `Cannot assign to constant 'x'.` (exit 70). An inner `let x` may still shadow it
- Scopes: the file (or REPL session) is the global scope. Every element, `if`, `while`, and function body is a new scope nested inside the one around it
- Scope rule: lexical. Each scope links to the scope around it in the source, not to the caller. Search starts in the innermost scope and the first match wins. `tests/lab5/functions/lexical_vs_dynamic.fmyr` shows the difference
- Closures capture variables, not copies: a function sees later assignments to captured bindings, and can update them
- Visibility: a binding is visible after its `let` runs, for the rest of that scope and nested bodies. No hoisting
- Types: dynamic. `let x = 5` then `x = "hi"` is allowed
- Assignment: `name = expression` on its own line, a statement that prints nothing. It updates the nearest scope that already has `name`, so an assignment in a body can update an outer binding. It never creates a binding
- Shadowing: allowed across scopes. An inner `let x` hides the outer `x` until the body ends, then the outer one is visible again with its old value
- Redeclaration in the same scope: `Variable 'x' already declared.` (exit 70)
- Uninitialized variable holds: nothing. Reading it before its first assignment is `Variable 'x' used before assignment.` (exit 70). This differs from explicitly storing `null`
- Undefined name: `[line N] Runtime error: Undefined variable 'name'.` (exit 70), checked when the read or assignment runs. There is no separate resolver pass
- Errors in a body: each body restores its enclosing scope while the error propagates, so the REPL returns to global scope. Earlier assignments to outer bindings stay in effect
- Component bindings: a component's body is its own scope; its locals disappear when the body ends, while the generated markup is stored

### Binding time and storage lifetime

Scope describes where a binding is visible; lifetime describes how long its storage exists.

| Event | Binding and storage behavior |
|---|---|
| File/REPL starts | A global environment is created once for that run or session. |
| `let` executes successfully | A named slot is inserted into the current scope after evaluating the initializer. Its value and runtime type are set now. A component initializer is rendered now. |
| `let name` executes | Storage exists, but no value or type is assigned yet. |
| Assignment executes | The nearest existing slot gets the new value and type; storage is reused. |
| Element or control-flow body starts | A new scope is created, linked to the current one. Each loop iteration has a fresh scope. |
| Function call starts | A new scope is created, linked to the function's closure scope, and holds the parameters. Each call has a fresh scope. |
| Body or call ends, normally or with an error | The previous scope becomes current. The body's storage is released unless a function created inside it still refers to it. Outer bindings survive. |
| File/REPL ends | The global environment and its bindings are released. |

Global bindings last for the run or session. Body-local storage usually lasts for that body, but a closure can keep it longer: in `makeCounter`, `count` outlives its call because the returned function still refers to its scope (`tests/lab5/functions/counter_outlives_call.fmyr`).

| Rule | Evidence |
|---|---|
| Create/read initialized bindings | `tests/lab4/bindings/declare_and_read.fmyr` |
| Bind a component once, reuse its HTML | `tests/lab5/components/bind_button.fmyr`, `tests/lab5/components/reuse.fmyr` |
| Component snapshot ignores later assignments | `tests/lab5/components/snapshot.fmyr` |
| No read before declaration | `tests/lab4/bindings/read_before_declaration.fmyr` |
| Explicit null is initialized | `tests/lab4/bindings/null_is_initialized.fmyr` |
| Uninitialized read versus assignment | `tests/lab4/bindings/uninitialized_read.fmyr`, `tests/lab4/assignment/assign_uninitialized.fmyr` |
| Dynamic type changes; illegal redeclaration | `tests/lab4/assignment/change_type.fmyr`, `tests/lab4/bindings/redeclare.fmyr` |
| Inner shadowing preserves outer value | `tests/lab4/scopes/shadowing.fmyr` |
| Initializer reads before installing inner binding | `tests/lab4/scopes/initializer_reads_outer.fmyr` |
| Lookup and assignment across two bodies | `tests/lab4/scopes/two_levels.fmyr`, `tests/lab4/scopes/assign_two_levels.fmyr` |
| Assignment chooses nearest binding | `tests/lab4/scopes/assign_nearest_shadow.fmyr` |
| Inner binding disappears after body ends | `tests/lab4/scopes/inner_gone_after_body.fmyr` |
| Header reads enclosing scope | `tests/lab4/rendering/scoped_colors.fmyr`, `tests/lab4/rendering/header_before_body.fmyr` |
| Session persistence and cleanup after success/error | Manual REPL inputs and expected results in `tests/lab4/manual/` and `tests/lab4/README.md` |

### Control flow and functions

- `if (condition) { ... } else { ... }`: parentheses and braces are required. Only the chosen branch runs. `else` is optional; `else if (...) { ... }` chains another condition
- Conditions: tested with the truthiness rule
- Dangling else binds to: the nearest `if`. With required braces this only arises through `else if`
- `while (condition) { ... }`: tests before every iteration, so a falsey first test runs the body zero times. Assignment in the body updates the outer binding, which is how a loop ends
- `for (name in array) { ... }`: runs the body once per item, in order. The array is evaluated once, before the first item; anything else is `for can only loop over arrays.` (exit 70). Each item gets a fresh scope holding `name`, so a closure made in the body keeps its own item, and `name` is gone after the loop
- Bodies: each branch and iteration is a fresh scope, so a `let` inside a loop is new every time and gone after the loop
- Elements in branches and loops: inside an element body, an element in an `if`/`while`/`for` adds its HTML at that position, once per iteration for a loop. At top level it prints its page like any top-level element
- Components in branches and loops: inside an element body, a bare expression that gives a component, such as `card(item)`, is added the same way. Any other value (such as `"text"`) is evaluated but adds nothing to the HTML; wrap text in an element. A bare component inside a function body is discarded; only the returned value can reach the page

  ```text
  div() {
    if (logged_in) {
      text() { "welcome" }
    } else {
      button() { "log in" }
    }
  }
  ```

- Declaration: `function name(a, b) { ... }` binds `name` in the current scope, like `let`. Declaring it twice in one scope is `Variable 'name' already declared.`; duplicate parameter names are a syntax error
- Expression: `function(a, b) { ... }` is a value, e.g. `let f = function(x) { return x * 2 }`
- Calls: `f(args)`. The callee, then the arguments left to right, are evaluated in the caller's scope. Each call gets a fresh scope holding the parameters, linked to the function's closure
- Arity: the argument count must equal the parameter count, for user functions and natives alike: `Expected 2 arguments but got 1.` (exit 70). With defaults, the message gives the range: `Expected 1 to 2 arguments but got 3.`
- Defaults: `function card(title, tint = "blue") { ... }`. A call may leave out parameters that have a default. The default is evaluated at each call that needs it, in the call's scope, so it can use earlier parameters (`b = a * 2`). Once a parameter has a default, every later one needs one too (a syntax error otherwise)
- Named arguments: `card("A", tint = "green")` or `card(tint = "x", title = "C")`. Positional arguments come first (a syntax error otherwise); each parameter gets its positional argument, else its named one, else its default. `Unknown argument 'z'.`, `Argument 'a' given twice.`, and `Missing argument 'a'.` are runtime errors (exit 70); a name repeated in one call is a syntax error. Natives take no named arguments: `print() does not take named arguments.`
- Parameter and argument names follow the identifier rule, so keywords such as `color` or `width` can't be used
- Calling a non-function: `Can only call functions.` (exit 70)
- `return expression` ends the call from any depth of `if`/`while`/`for`. A bare `return`, or no `return`, gives `null`
- Bare expressions inside a function body are evaluated but not echoed, even under `--eval`
- Recursion and mutual recursion need no special case: a body looks names up when it runs
- Call depth: more than 1000 nested calls is `Stack overflow.` (exit 70). The REPL keeps working afterwards
- Nesting depth: more than 1000 levels of source nesting is a syntax error. A level is a parenthesis, a unary `-` or `not`, a `^`, a call, an array literal, an index, an attribute list, a `{ }` body, an `else if`, or one more operator in a chain (`1 + 1 + ...` with 1001 operators is too deep). Levels add up along the tree, so 600 parentheses under 600 `+` operators is 1200 levels. The count can run slightly above the tree's real depth, never below
- Function values print as `<fn name>`, also when used as page text

### Host implementation notes

- **Tagged union for values.** `Value` is a Rust `enum`, not a `Box<dyn Any>` with downcasts. Matching on it gives runtime type checks for free, and the compiler forces every variant to be handled
- **Shared components.** A component is behind an `Rc` (reference-counted pointer), so reusing it or nesting it copies a pointer, not its HTML. The text is assembled once, when the page is written or printed. Nesting forty levels that each add 1 MB takes about 130 MB instead of about 1 GB
- **In-place string append.** `x = x + expr` on a string appends to `x` directly, so building text in a loop is linear: 200,000 appends take well under a second instead of minutes
- **Parent-chain scopes.** Each `Scope` is an `Rc<RefCell<Scope>>` holding its bindings and a pointer to its parent, freed when nothing (running code, a child scope, or a function) points to it. A stack couldn't do this, because it frees scopes strictly in reverse order, which would break closures that outlive their call
- **Breaking self-cycles.** A function stored in the scope it captured forms a reference cycle `Rc` alone never frees. When a block or call ends, the interpreter checks whether the only references left to its scope come from its own unreferenced functions; if so, it clears the scope. Longer cycles stay until the process exits (see Known limitations)
- **Stack size.** The interpreter runs on a thread with a 256 MB stack, so the 1000-call and 1000-level limits are reached before the Rust stack runs out, in debug builds too
- **Arrays and objects.** Each is behind an `Rc`, so passing one around copies a pointer. Printing walks nested arrays and objects with its own stack instead of recursing, so one nested a million levels deep (built by a loop) prints instead of crashing
- **Interpolation.** The parser stores an interpolated string as its parts, so `x = x + "${y}"` keeps the in-place append

## Native functions

Natives are written in Rust and bound one scope outside the global scope before user code runs, so a program may reuse their names at top level (`let length = 3`). They use the same call path and arity check as user functions.

| Name           | Arity | Returns | Notes                                                                          |
| -------------- | ----- | ------- | ------------------------------------------------------------------------------ |
| `print(x)`     | 1     | `null`  | Writes `x` to stdout using the value printing rules                            |
| `to_string(x)` | 1     | string  | The text `print` would show                                                    |
| `length(x)`    | 1     | number  | Characters in a string or items in an array; anything else is `length() expects a string or an array.` |
| `type_of(x)`   | 1     | string  | `number`, `string`, `bool`, `null`, `component`, `script`, `function`, `array`, or `object` |

## Errors and diagnostics

```text
[line 1] Error at '=': Expected variable name after 'let'
[line 1] Error: Unexpected character: %
[line 1] Runtime error: Undefined variable 'missing'.
```

- Scanner, parser, and runtime diagnostics include a one-based source line
- The REPL prints errors to stderr and returns to the prompt; its global bindings survive. A form may span lines while a `{`, `(`, `[`, string, or block comment is still open, with `..` as the continuation prompt. A blank continuation line abandons an unterminated form and reports its error, so a typo cannot trap the session

| Failure                                                       | Exit code |
| ------------------------------------------------------------- | --------- |
| Success, or a REPL session ending at EOF                      | 0         |
| Invalid CLI usage                                             | 64        |
| Lexical or syntax error, before execution                     | 65        |
| Runtime error (undefined/uninitialized names, redeclaration, type errors, …) | 70 |
| I/O failure, such as a missing input file                     | 74        |
| Interpreter bug (panic)                                        | 101       |

## Testing conventions

| Folder     | Activity                                                              | Mode    | Flag         |
| ---------- | --------------------------------------------------------------------- | ------- | ------------ |
| tests/lab0 | Execution smoke test                                                  | sidecar | none         |
| tests/lab1 | Scanner                                                               | sidecar | `--tokenize` |
| tests/lab2 | Parser                                                                | sidecar | `--parse`    |
| tests/lab3 | Evaluator                                                             | inline  | `--eval`     |
| tests/lab4 | Context                                                               | inline  | none         |
| tests/lab5 | Functions, control flow, render, script/style/stylesheet, linked files, attributes, components, native components, events, interpolation | inline | none |

- Parser recovery cases are in `tests/lab4/recovery/`. They contain several syntax errors each, to check synchronization and that earlier valid statements don't run
- REPL persistence and recovery are demonstrated manually with the `.repl` inputs in `tests/lab4/manual/`; [Lab 4 demonstrations](tests/lab4/README.md) lists the expected results. They aren't asserted by CI:

  ```bash
  ./run < tests/lab4/manual/nested_error.repl
  ```

Run locally with:

```bash
curl -sSL https://raw.githubusercontent.com/WhiteLicorice/cmsc-124-harness/v1.1/run_tests.py -o run_tests.py
./build.sh
for lab in tests/lab{0..5}; do
  python3 run_tests.py "$lab" || exit 1
done
```

## Sample code

Full programs are in [examples/](examples): `scoped-button.fmyr`, `interactive.fmyr`, `components.fmyr`, `functions.fmyr`, `native-components.fmyr`, and `styles.fmyr`.

### Elements and attributes

[examples/scoped-button.fmyr](examples/scoped-button.fmyr):

```text
let shade = "blue"
div(color = shade) {
  "Choose an action: "
  let shade = "red"
  button(color = shade) { "Submit" }
}
print(shade)
```

```html
<!DOCTYPE html><html lang="en"><head></head><body><div style="color:blue;">Choose an action: <button style="color:red;">Submit</button></div></body></html>
blue
```

The div's `color` reads the global `shade` before its body runs; the inner `let` gives the button red, and after the body ends `print(shade)` reads blue again.

### Variables and scope

```text
let count = 0
const site = "Framyr"
count = count + 1
let label
label = "visits: ${count}"
print(label)              # visits: 1
print(type_of(site))      # string
```

### Control flow

```text
let i = 0
div() {
  while (i < 3) {
    par() { "item ${i}" }
    i = i + 1
  }
  if (i == 3) {
    text() { "done" }
  } else {
    text() { "unreachable" }
  }
}
```

### Functions and components

```text
function card(title) {
  return div() {
    text() { title }
  }
}

function makeCounter() {
  let n = 0
  return function() {
    n = n + 1
    return n
  }
}

let next = makeCounter()
div() {
  card("first")
  card("second")
}
print(next())             # 1
print(next())             # 2
```

[examples/functions.fmyr](examples/functions.fmyr) builds a page from function calls, numbers cards with a closure, and builds a countdown recursively. It prints `cards made: 3`, then writes `examples/functions.html`.

### render, script, and on_click

[examples/interactive.fmyr](examples/interactive.fmyr):

```text
let heading = "Interactive Demo"

let hello = script() {
  "alert('Hello!')"
}

render(div() {
  text() { heading }
  button(on_click = hello) { "Say hello" }
}, title = heading, lang = "en")
```

This writes `examples/interactive.html` with `<html lang="en">`, a `<title>`, and a button carrying `onclick="alert('Hello!')"`.

[examples/components.fmyr](examples/components.fmyr) binds components to variables and passes one to `render`, writing:

```html
<!DOCTYPE html><html lang="en"><head><title>Component values</title></head><body><div><h1>Components as values</h1><p>The card is bound once and passed to render.</p></div></body></html>
```

[examples/native-components.fmyr](examples/native-components.fmyr) puts the form controls and layout components together in one rendered page.

[examples/styles.fmyr](examples/styles.fmyr) combines `id`, `class`, CSS attributes, `box`, `row`, and a `stylesheet()` in one rendered page.

## Design rationale

**Statements run in order.** Framyr is imperative: a program reads top to bottom in the order it runs, and a `let` initializer is evaluated when the `let` runs.

**Declaring is separate from assigning.** `let` creates a binding in the current scope, while assignment only searches for an existing one, so a misspelled name is an error instead of a silent new variable.

**Assignment is a statement.** It can't become a value inside a larger expression, so `if (x = 5)` style mistakes can't happen.

**Uninitialized is its own state.** `let x` with no value is different from `null`, so reading a variable before assigning it is caught.

**Element bodies are scopes.** Nesting components nests bindings, so a value can be scoped to the part of the page that uses it.

**Elements are expressions, rendered eagerly.** A component value is its finished markup. This keeps values owned (no borrowed syntax trees), makes reuse a plain insertion, and matches the rule that a `let` runs when it is reached.

**Components with parameters are just functions.** A function that returns an element is a reusable, parameterized component, so no separate template system is needed.

**One executor everywhere.** Files, element bodies, control flow, functions, and the REPL share one environment and executor; the entry point only chooses whether bare values are shown.

**One self-contained page.** `src` inlines linked CSS and JavaScript, styles go to `<head>` so they apply before drawing, and scripts go to the end of `<body>` so the elements they use already exist.

## Known limitations

- **REPL editing is minimal.** Input is not editable or recallable, and a blank line abandons a form still waiting for its closing `}` or `)`.
- **Image sources are not fetched or checked.** `src` is written as given, so a missing or remote file is the browser's problem, not a build error.
- **Event handlers are inline only.** A handler must be a JavaScript string or script component, not a Framyr function, and inline handlers may be blocked by a strict Content Security Policy.
- **`dropdown` and `list` don't check their children.** `option` and `item` give the intended HTML, but other children are written as-is.
- **Layout options are minimal.** `row`, `column`, and `grid` expose `gap` and grid sizing but no flex alignment; use `class` with a stylesheet for the rest.
- **Components are snapshots.** Reusing one doesn't re-run its body or see later changes to outer bindings; call a function that returns the element to get a fresh one.
- **`render` is limited.** Top level only, once per file, not in the REPL, overwrites an existing `.html`, and supports only `title` and `lang`.
- **Elements can't appear in function, script, style, or stylesheet bodies.** Return an element from a function instead.
- **`src` only inlines on raw-text elements.** On `script`, `style`, and `stylesheet` it reads the file instead of emitting `src` (or `<link>`), so remote URLs aren't supported there. On `image` it is a plain HTML attribute.
- **Some function cycles are never freed.** A function made in an inner block and assigned to an outer variable keeps its scope until the process exits. Harmless for a single page build, but a long REPL session can grow.
- **One numeric type.** All numbers are `f64`, so whole numbers are floating point too.
- **Arrays and objects can't be changed.** No `a[i] = x`, `o.a = x`, `push`, or other methods yet; they come with deep reactivity (#132, #141).

## Changelog

| Activity          | What changed in the language |
|-------------------|------------------------------|
| Lab 1             | Token stream, keywords, literals, operators, and comments. |
| Lab 2             | Recursive-descent parser: expression precedence and associativity, exponents, unary and logical operators, elements and attributes, and error recovery that reports every syntax error before anything runs. |
| Lab 3             | Tree-walking evaluator: numbers, strings, booleans, and null; arithmetic, comparison, equality, and logic; string escaping and concatenation; grouping and variables; elements evaluate to HTML. |
| Progress report 1 | defined valid tokens and operators (ie. Grammars) |
| Progress report 2 | expanded on keywords and allowed tokenizer to detect them |
| Lab 4             | Mutable bindings, lexical body scopes, explicit printing, file execution, and scoped button colors. |
| Lab 5             | `render(element, title = ..., lang = ...)` customizes the document wrapper and ends interpretation; `script() {}` embeds raw JavaScript; `style() {}` embeds CSS into `<head>`; `src` inlines linked `.js`/`.css` files; all scripts move to the end of `<body>`. |
| Components        | Element literals are expressions; `let`/assignment can bind any component; component values are inserted raw as children; `render` accepts an element or component variable; script components retain raw JavaScript. |
| Events            | `on_click` and `on_hover` emit inline handlers on ordinary tag components; `on_focus` and `on_blur` emit on buttons and form controls; `on_change` does the same for form controls; the new `form` element accepts `on_submit`. |
| Functions         | `function` declarations and expressions, calls with arity checks, `return`, lexical scope with closures that capture variables, a 1000-call depth limit, and natives `print`, `to_string`, `length`, `type_of` (`print` is now a native call, not a statement). |
| Robustness        | String escapes `\" \\ \n \t \$` (raw inside `script`/`style`), a 1000-level nesting limit, `${name}` string interpolation, elements inside `if`/`while`, `const` declarations. |
| Styling           | `id` and `class` emit HTML attributes; `align`, `padding`, `margin`, `height`, `width`, `border`, and `color` emit CSS; numbers become pixels for lengths. Added `stylesheet()` as an alias for `style()`. |
| Native components | Added `input`, `checkbox`, `radio`, `slider`, `dropdown`, `option`, `icon`, `list`, `item`, `grid`, `row`, and `column`. `box` is now a `div` with a default border; `image` renders `<img>` with `src` and `alt`. Component options are contextual names rather than reserved keywords. |
| Arrays            | Array literals `[1, 2]`, indexing `a[i]`, `for (x in items) { }` loops (also inside element bodies), `length` and `type_of` for arrays. Arrays can't be changed yet. |
| Objects           | Object literals `{ text: "milk" }`, field access `o.text` (any word as a field name), `type_of` gives `object`. Objects can't be changed yet. |
| Operators         | `%` remainder (same precedence as `*` and `/`) and compound assignment statements `+=`, `-=`, `*=`, `/=`. |
| Fragment          | `fragment() { ... }` renders its children with no wrapper tag, so a function can return several sibling elements. |
| Named arguments   | Parameter defaults `function f(a, b = 1)` and named arguments `f(1, b = 2)`, with errors for unknown, repeated, and missing arguments. |
