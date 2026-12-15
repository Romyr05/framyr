## Revisions
1. Stack -> a parent chain, so a closure's variables stay alive after its function returns.
    ```
    function makeCounter() {
      let count = 0
      return function() {
        count = count + 1
        return count
      }
    }
    let c = makeCounter()
    print(c())   # 1  (count survived makeCounter returning)
    print(c())   # 2
    ```
2. A call's scope sits on the function's definition scope, not the caller's (lexical scope).
    ```
    let greeting = "Hello"
    function greet() { print(greeting) }
    function rude() {
      let greeting = "Go away"
      greet()
    }
    rude()   # Hello, not Go away
    ```
3. Closures capture variables, not copies.
    ```
    let x = 1
    function show() { print(x) }
    x = 2
    show()   # 2
    ```
4. Added `function name(a, b) { }` declarations and `function(a, b) { }` expressions.
5. Added calls `f(x)`, with checks for non-functions, argument count, and depth (max 1000).
6. Added `return`; no `return` gives `null`. It is an error at top level and inside element bodies.
7. `print` is now a native. Added natives `to_string`, `length`, `type_of`.
8. A call that returns `null` is not echoed and adds nothing to the HTML.
    ```
    > print(5)
    5            # before: 5, then null
    ```
9. Source text is kept alive for the whole run, so REPL functions work across lines.
10. Interpreter runs on a 256 MB stack, so deep recursion gives `Stack overflow.` instead of a crash.
11. String append fast path is skipped when the right side has a call.
12. Updated six Lab 4 tests for `print` being a native.
13. Added 33 function tests, `examples/functions.fmyr`, and README updates.

### Error kinds
1. Runtime errors are an enum (`RuntimeErrorKind`) instead of free text. Each message is written once; every message is unchanged. Parse errors are not changed. (#107)

### Elements in if/while
1. Elements are allowed inside `if`/`while` bodies. Inside an element body they join that element's HTML, in source order. (#98)
    ```
    div() {
      if (logged_in) { text() { "welcome" } } else { button() { "log in" } }
    }
    ```
2. At top level, an element in an `if`/`while` prints its page like a top-level element.
3. Function, script, and style bodies still reject elements, also inside their `if`/`while`.

4. Bare text in an `if`/`while` body (`if (c) { "hi" }`) still adds nothing; wrap it in an element: `text() { "hi" }`.
5. README grammar: `blockStmt` now lists `element`, with the function/script/style exception.

### Constants
1. `const name = value` makes a binding that can't be reassigned: `Cannot assign to constant 'x'.` (exit 70). The value is required. An inner `let` may still shadow it. (#32)
2. README grammar: `constDecl` is listed in `statement`, `blockStmt`, and element-body `child`.

### Bug fixes
1. The big string-append test now checks the final length; the old check (`js == js + ""`) was always true. (#112)
2. The fast string append now fails loudly (`unreachable!`) instead of silently skipping, if its "x is still a string" assumption ever breaks. (#112)
3. Nesting deeper than 1000 levels is a syntax error (exit 65) instead of a crash (exit 134). Counted: parentheses, unary `-`/`not`, `^`, calls, element attribute lists, `{ }` bodies, `else if`, and each operator in a chain like `1 + 1 + ...`. (#53)
    ```
    ((((...1001 times...1))))   # Error: Too deeply nested (the limit is 1000 levels)
    ```
    Levels add up: a chain, `^`, or call counts from the depth of its left side, so `((...600...)) + 1 + ...600` is 1200 levels and is rejected.
4. String escapes `\"` `\\` `\n` `\t` are decoded; any other escape is a syntax error (exit 65). `--tokenize` still shows the raw text. (#59)
    ```
    print("say \"hi\"")   # say "hi"   (before: the \" ended the string)
    ```

5. Strings written inside `script()`/`style()` stay raw, so JavaScript and CSS are written as usual (`'a\nb'`, `/\d+/`). Only `\"` becomes `"`.
    ```
    script() { "console.log('a\nb')" }   # the browser gets console.log('a\nb')
    ```
6. Because of that, bad escapes are checked by the parser instead of the scanner; the error shows its line once #75 lands.

### Styling attributes and stylesheet
1. `id` and `class` are emitted as escaped HTML attributes, so CSS selectors can target elements. (#99)
    ```fmyr
    div(id = "card", class = "panel") { text() { "Hello" } }
    ```
2. `align`, `padding`, `margin`, `height`, `width`, `border`, and `color` are emitted as CSS. A number becomes pixels for the length attributes; a string is written as CSS as-is. `align` accepts `start`, `center`, or `end`. A number for `border` means `<n>px solid`.
3. Invalid attribute values are runtime errors (exit 70), and every attribute may appear at most once per element (`Duplicate attribute 'id'.`, exit 65).
4. `image` renders `<img>`, with `src` and `alt` emitted as escaped HTML attributes (#124); `box` accepts common attributes and renders a `div` with a default border. `script`, `style`, and `stylesheet` accept only `src`.
5. `stylesheet() { ... }` is an alias for `style() { ... }`: both collect CSS into `<head>` and support `src`.
6. Text inside `box` is HTML-escaped like other element text; `image` takes no body, and its `src` and `alt` values are escaped as attributes. (#87, #124)

### Truthiness
1. `0`, `-0`, and `""` are falsey, along with `false` and `null`; everything else, including `NaN`, is truthy. (#58)
    ```fmyr
    not 0        # true   (before: false)
    not ""       # true   (before: false)
    0 and true   # false  (before: true)
    "" and true  # false  (before: true)
    ```
2. `not`, `and`, `or`, `if`, and `while` all use the same `is_truthy` rule.
3. `and`/`or` still short-circuit and still return booleans: `0 and ("a" - 1)` is `false` without evaluating the failing right side.

### String interpolation
1. `${name}` inside a string inserts a variable's value. Only a variable name is allowed inside. (#102)
    ```
    let score = 3
    print("Score: ${score}")   # Score: 3
    ```
2. `${`, not `{`, starts it, so CSS like `"p { color: red; }"` is unchanged. `\${` writes a literal `${`.
3. Stored as its own node (`Expr::Interpolated`), not rewritten to `+ to_string(...)`: shadowing `to_string` can't break it, and appending in a loop stays fast.
4. Not inside `script()`/`style()` strings: there `${ }` stays for JavaScript template literals.
5. In a string that spans several lines, an error in `${name}` points at that name's own line, not the line where the string closes.

### Native components
1. Added `input`, `checkbox`, `radio`, `slider`, `dropdown`, `option`, `icon`, `list`, `item`, `grid`, `row`, and `column`.
    ```fmyr
    input(name = "user", placeholder = "Name")
    checkbox(name = "news", checked = true)
    dropdown(name = "team") { option(value = "dev") { "Developer" } }
    grid(columns = 2, gap = 8) { par() { "A" } par() { "B" } }
    ```
2. `box` is now a `div` with default `border:1px solid;`, so it accepts common attributes and `on_click`. A later `border` attribute overrides the default.
3. `input`, `checkbox`, `radio`, and `slider` are void components: `input()` takes no body. `icon` takes an optional body.
4. Component options are contextual names, not reserved keywords. `let name`, `let value`, `let step`, and `let label` still work, and `input(name = name)` reads the option only in attribute position.
5. Boolean options emit a bare attribute when true and nothing when false:
    ```fmyr
    checkbox(checked = true)   # <input type="checkbox" checked>
    ```
6. `on_change` emits `onchange` and accepts a string or script component on form controls.
7. Removed "yet" from unsupported-feature error messages, e.g. `on_click is not supported on script.` and `Operator not supported.`
8. `form` renders `<form>` and is the only element that accepts `on_submit`. `on_click` and `on_hover` work on every tagged component; `on_focus` and `on_blur` are limited to buttons and form controls, which are the elements a browser can focus.

### Arrays and for (Phase 0, milestone 0a)
1. Added array literals `[1, "a", true]` and `[]`. A newline inside `[ ]` is ignored, like inside `( )`. (#132)
2. Added indexing `a[i]`, postfix like a call, so `a[0][1]` and `f()[0]` work. A non-array, a non-whole index, or an index out of range is a runtime error, not `null`.
3. Added `for (name in array) { ... }`. Each item gets a fresh scope, so a closure made in the body keeps its own item. Works inside element bodies like `while`.
    ```
    div() {
      for (name in ["Home", "About"]) {
        par() { name }
      }
    }
    ```
4. `for` and `in` are keywords now, so they can't be variable names.
5. `==` on arrays is identity, as in JavaScript: `[1] == [1]` is `false`.
6. Arrays print as `[1, "a", [2]]`: strings inside keep their quotes.
7. `length` counts array items; its error is now `length() expects a string or an array.` `type_of` returns `array`.
8. Arrays can't be changed yet (no `a[i] = x`, no `push`).

### Objects (Phase 0)
1. Added object literals `{ text: "milk", done: false }` and `{}`. Fields keep source order; newlines may separate them. (#132)
2. Added field access `o.text`, postfix like calls and indexing, so `todos[1].text` works.
3. Field names are words, keywords included (`{ text: "hi" }`), so the #141 todo example works. Repeated names are a syntax error.
4. A non-object or a missing field is a runtime error, not `null`.
5. `==` on objects is identity, like arrays. Objects print as `{text: "milk", done: false}`; `type_of` gives `object`.
6. Objects can't be changed yet (no `o.a = x`).
7. A statement inside a `{ }` body can't start with an object: `An object can't be a statement in a body.`
8. Inside an element body, a bare expression in an `if`/`while`/`for` that gives a component is now added to the page, so `for (p in items) { card(p) }` works. Before, it was discarded. Other values are still discarded, and so is a bare component inside a function body.

### Remainder and compound assignment (Phase 0)
1. Added `%`, the remainder, at the same precedence as `*` and `/`. The sign follows the left side, as in JavaScript: `-7 % 3` is `-1`; `5 % 0` is `NaN`. Before, `%` was an unexpected character. (#132)
2. Added `+=`, `-=`, `*=`, `/=` as assignment statements. The parser stores `x += e` as `x = x + e`, so the const check, the type checks, and the in-place string append all apply unchanged.
    ```
    let total = 0
    total += 5
    ```
3. Like `=`, they are statements, not expressions: `let y = (x += 1)` and `a += b += 1` are syntax errors.
4. `--parse` shows the stored form: `x += 1` prints as `(= x (+ x 1.0))`.

### fragment (Phase 0)
1. Added `fragment() { ... }`: renders its children with no wrapper tag, so a function can return several siblings. (#132)
    ```
    function header(title) {
      return fragment() {
        text() { title }
        par() { "subtitle" }
      }
    }
    ```
2. Written with `()` like every other element, and the body is required. It takes no attributes.
3. `fragment` is a keyword now, so it can't be a variable name.

### Named arguments with defaults (Phase 0)
1. Parameters can have defaults: `function card(title, tint = "blue")`. A default is evaluated at each call that leaves the parameter out, and can use earlier parameters. (#132)
2. After a parameter with a default, every later one needs one too.
3. Calls can name arguments after the positional ones: `card("A", tint = "green")`, `card(tint = "x", title = "C")`.
4. New errors: `Unknown argument 'z'.`, `Argument 'a' given twice.`, `Missing argument 'a'.`, `print() does not take named arguments.` (runtime); `Duplicate argument 'a'.`, `Positional arguments must come before named arguments.`, `Parameter 'b' needs a default value because an earlier one has one.` (syntax).
5. A function with defaults reports a range: `Expected 1 to 2 arguments but got 3.` Without defaults the message is unchanged.
