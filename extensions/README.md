# Framyr for VS Code

Syntax highlighting and bracket support for [Framyr](https://github.com/Romyr05/framyr),
a language for building GUIs from components that compiles to HTML.

## Features

- Highlighting for keywords, elements (`div`, `input`, `grid`, ...), attributes,
  component options, strings, numbers, comments, and built-in functions
- Bracket matching and auto-closing for `()`, `{}`, and `""`
- Comment toggling (`#` line comments, `#* ... *#` block comments)

```
# a card component
let card = div(color = "steelblue") {
  text() { "Hello" }
}
render(card, title = "Demo")
```

This extension only colours code. To run `.fmyr` files, build the interpreter from the repository.

## Keeping keywords in sync

`extensions/check_keywords.py` compares the grammar's keyword, element, and
attribute lists with `src/keyword_list.rs` and `src/components.rs`. CI runs it,
so a keyword, event, or component option added to the interpreter without a
grammar update (or the reverse) fails the build.

```bash
python3 extensions/check_keywords.py
```

After editing `syntaxes/framyr.tmLanguage.json`, repackage the extension so the
committed `.vsix` matches the source (`npx @vscode/vsce package`).
