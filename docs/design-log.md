# Design log

Decisions about where Framyr is going, newest first. Each entry says what was
decided, why, where it is tracked, and what is still open, so anyone on the team
can pick up the work without having been in the discussion.

This is not the language changelog: shipped language changes go in the
README's Changelog and in `docs/revisions.md`. Entries here can be decided but
not built.

---

## 2026-12-11: Objects (Phase 0)

**Decided by:** Romyr asked for the recommended options to be built (branch
`feat/objects`, stacked on `feat/arrays-for`); not yet reviewed item by item.
**Team status:** proposed until d3nzus agrees.

| Question | Decision | Why |
|---|---|---|
| Literal syntax | `{ name: value }`, `:` between name and value | The form #141 already uses; same as JavaScript. No clash with bodies: element, `if`/`while`/`for`, and function bodies consume their own `{`, so no expression could start with `{` before |
| Field names | Words only, keywords included; no string or number keys | `{ text: "milk" }` needs keyword names. String keys would need escape and `${ }` rules nothing asks for yet |
| Access | `o.name`, postfix next to calls and indexing | `todos[1].text` works with no extra rule |
| Missing field | Runtime error, not `null` | Same reasoning as a bad array index |
| Equality, sharing, mutation | Identity `==`, shared through `Rc`, no `o.a = x` yet | Same as arrays (see the 0a entry); mutation is designed with deep reactivity |
| Printing | `{text: "milk", done: false}`, names bare, in source order | Close to how JavaScript shows objects |
| Object as a statement | Syntax error inside any `{ }` body; still allowed at top level, where the REPL prints it | A `{` there is almost always a misplaced body. Decided by Romyr after d3nzus's review of #147 |
| Components in `if`/`while`/`for` bodies | A bare expression that gives a component is added to the enclosing element; other values are discarded as before | `for (p in items) { card(p) }` is the natural way to build a page from data. Decided by Romyr after d3nzus's review of #147 |

Stacked on #143 because printing shares the explicit stack that prints
nested arrays (arrays inside objects and the other way round).

### Rejected, and why

| Option | Why not |
|---|---|
| `{ name = value }` (like attributes and named arguments) | #141 and JavaScript use `:`; the island compiler emits objects as JS |
| Indexing objects by string, `o["name"]` | Not needed yet; would make the index rules depend on the value's type |
| `yield`/`emit` to add a component from a loop | A new keyword for what a direct child of an element already does without one |

### Still open

- [ ] d3nzus agrees on the choices above
- [ ] `"${t.text}"`: interpolation takes only a variable name (#102 rule); allow field paths?
- [ ] String keys, computed keys, iterating over fields
- [ ] Mutation (`o.a = x`) with deep reactivity (1b)

---

## 2026-12-11: Named arguments with defaults (Phase 0)

**Decided by:** Romyr asked for the recommended options to be built (branch
`feat/named-arguments`); not yet reviewed item by item. **Team status:**
proposed until d3nzus agrees.

| Question | Decision | Why |
|---|---|---|
| Default syntax | `function f(a, b = 1)` | Same `name = value` shape as attributes and named arguments |
| When a default runs | At each call that leaves the parameter out, in the call's scope, so it sees earlier parameters | Same as JavaScript. A default evaluated once at definition would be shared between calls |
| Default order | After one default, every later parameter needs one | A positional call then fills parameters left to right with no gaps |
| Named arguments | `f(1, b = 2)`: positional first, then named | Like element attributes; no ambiguity about which positional goes where |
| Errors | Unknown name, given twice, missing: runtime. Repeated name in one call, positional after named, required after default: syntax | Only the runtime knows which function is called; the rest is visible in the source |
| Natives | No named arguments | Natives have no parameter names |

### Rejected, and why

| Option | Why not |
|---|---|
| Defaults evaluated once, at definition (Python) | A default array or object would be shared between calls |
| Required parameters after defaults (JavaScript allows it) | Callers would have to pass `null` to reach a later required one |

### Still open

- [ ] d3nzus agrees on the choices above
- [ ] Attribute keywords (`color`, `width`, `id`, ...) can't be parameter names, so a component function can't offer `color = ...` the way elements do. Allow them as contextual names?
- [ ] How named arguments compile into JS handlers later (an options object, or positional after resolving)

---

## 2026-12-11: `fragment` (Phase 0)

**Decided by:** Romyr asked for the recommended options to be built (branch
`feat/fragment`); not yet reviewed item by item. **Team status:** proposed
until d3nzus agrees.

| Question | Decision | Why |
|---|---|---|
| Syntax | `fragment() { ... }`, not `fragment { ... }` as written in #132 | Every element is written with `()` today. Whether `()` becomes optional for all elements is #117, still open; if it does, `fragment { }` follows for free |
| Attributes | None (`id`, `class`, styles, events are syntax errors) | Attributes need a tag to land on, and a fragment has none |
| Output | Children inserted in place, text escaped, CSS to `<head>`, JS to the end of `<body>` | Same rules as every element body; the generator's existing tag-less path already does this |
| Body | Required; it is a scope | Same as `div` |

### Rejected, and why

| Option | Why not |
|---|---|
| `fragment { ... }` with no parentheses | Would be the only element without `()`; the general question is #117 |
| Returning an array of components instead | Arrays as children print as text today (#143); a fragment works without arrays |

### Still open

- [ ] d3nzus agrees on the choices above
- [ ] Optional `()` for all elements (#117)

---

## 2026-12-11: `%` and compound assignment (Phase 0)

**Decided by:** Romyr asked for the recommended options to be built (branch
`feat/remainder-compound-assign`); not yet reviewed item by item. **Team
status:** proposed until d3nzus agrees.

| Question | Decision | Why |
|---|---|---|
| `%` meaning | Remainder with the sign of the left side; `x % 0` is `NaN` | Same as JavaScript (`f64 %` in Rust gives the same result), so compiled islands agree |
| `%` precedence | Same level as `*` and `/`, left-associative | Same as JavaScript and most languages |
| Compound forms | `+=`, `-=`, `*=`, `/=` (the list in #132); no `%=` | Only what the issue asks for |
| How `x += e` works | The parser stores it as `x = x + e` | Const check, undefined-name error, type errors, and the fast string append are reused with no new runtime code |
| Statement or expression | Statement, like `=` | Assignment is already a statement by decision (Lab 4) |

### Rejected, and why

| Option | Why not |
|---|---|
| A separate `CompoundAssign` statement node | Would repeat the const check and the append fast path |
| `%` as floored modulo (Python: `-7 % 3` is `2`) | Would disagree with the compiled JS |

### Still open

- [ ] d3nzus agrees on the choices above
- [ ] `%=`, and `a[i] += 1` once arrays can be changed

---

## 2026-12-11: Arrays and `for` (Phase 0, milestone 0a)

**Decided by:** Romyr asked for the recommended options below to be built
(branch `feat/arrays-for`); not yet reviewed item by item. **Team status:**
proposed until d3nzus agrees.

**Scope:** milestone 0a from #141 only: array literals, indexing, `for`. The
other #132 tasks (objects, `%`, compound assignment, modules, stdlib,
`fragment`, named arguments) are later pull requests.

| Question | Decision | Why |
|---|---|---|
| Literal syntax | `[a, b]`, `[]`; newlines inside `[ ]` ignored; no trailing comma | Same newline rule as `( )`; same list rule as call arguments |
| Indexing | `a[i]`, a postfix operator next to calls | `a[0][1]` and `f()[0]` work with no extra rule |
| Bad index | Runtime error (non-array, non-whole, out of range) | A typo stops the build instead of printing nothing. The JS back end will need a helper that checks the same way |
| Loop syntax | `for (x in items) { }`; `for` and `in` are keywords | Matches the required parentheses of `if`/`while` |
| Loop scope | Fresh scope per item holding `x`; the body is a block inside it | A closure made in the body keeps its own item, like JS `for (let x of ...)` |
| Equality | Identity: `[1] == [1]` is `false` | Same answer as the compiled JS, so the conformance suite (#140) can agree; same rule as functions |
| Shared or copied | Shared through `Rc`; no way to change an array yet | #141 section 3 already needs shared containers ("pass the container"), so 0a does not decide anything new. Mutation comes with deep reactivity (1b) |
| Printing | `[1, "a", [2]]`, strings quoted and escaped | `["a, b"]` and `["a", "b"]` must print differently |

### Rejected, and why

| Option | Why not |
|---|---|
| `null` for a missing index (JS behavior) | Hides typos in a build-time language; checked access is easy to emit in JS too |
| Structural `==` for arrays | Would disagree with the compiled JS |
| `a[i] = x` and `push` in 0a | Not needed for static pages; they are the mutation paths deep reactivity must hook, so they are designed with 1b |
| `each` as a second loop keyword (#132 says "`for` / `each`") | One loop keyword is enough; read "for/each" as one task |

### Still open

- [ ] d3nzus agrees on the choices above
- [ ] Array mutation syntax and semantics (`a[i] = x`, `push`) with deep reactivity (1b)
- [ ] An array of components used directly as a child prints as escaped text; render each item instead (like React)?
- [ ] Element names such as `item` and `text` are keywords, so they can't be loop variables


---

## 2026-12-11: Hybrid live-state plan and WASM compute

**Decided by:** Romyr. **Team status:** proposed on top of d3nzus's roadmap
(#140); needs d3nzus's agreement where the two differ (state syntax).

**Changed on GitHub (nothing in the code):**

| Issue | Change |
|---|---|
| #141 | New: the final design for live state and islands |
| #132, #133, #134, #139, #140 | A "Hybrid plan (Romyr)" section added at the end. d3nzus's text is unchanged |
| #139 | Also a "WASM compute" subsection and the fractal demo |
| #135–#138 | Not changed; the hybrid does not affect them |

### 1. Goal and niche

- Framyr is treated as a real project, not only the course labs.
- Niche: **interactive pages as one self-contained `.html` file, with no
  toolchain**. Written in Framyr, built by one Rust binary (or the browser
  playground), works offline, even from `file://`.
- Realistic purpose: a strong portfolio project (resume, LinkedIn). Finishing
  a small working demo matters more than the full roadmap.

### 2. Kept from d3nzus's roadmap (#140)

- Islands: the page is static HTML; only marked components run JS.
- One self-contained `.html` file.
- Island code compiles to JS. No WASM interpreter in output pages: it is
  207 KB raw / 91 KB gzipped (measured from `pkg/framyr_bg.wasm`) and
  breaks the single-file goal.
- Signals at runtime, hydration, the conformance suite (same program in
  interpreter and JS), and the phase order 0 → 7.

### 3. Added: `state` keyword compiled to signals (the "hybrid")

Users write plain variables; the compiler rewrites them into the signal
runtime from #133. This is the Svelte 5 model.

| Framyr source | Generated JS |
|---|---|
| `state count = 0` | `const count = signal(0)` |
| `count = count + 1` | `count.set(count.get() + 1)` |
| `"Clicks: ${count}"` | `"Clicks: " + count.get()` |

Why not `let count = state(0)` with `.get()`/`.set()` (the #140 MVP):

- Reads like normal Framyr; no way to forget `.get()` and print the signal box.
- Does not need objects and methods first.
- Still uses runtime tracking, so state read inside helper functions or other
  files still updates. A pure compile-time design (Svelte 3/4) misses those.
- The compiler only rewrites names declared `state`: a lookup, not analysis.
- At build time the interpreter treats `state` like `let`.

### 4. Added: rules for the final design (details in #141)

- **Where `state` can be declared:** inside an island component (one per
  call), at the top level of a file (a shared store, replaces a separate
  global-store feature), inside a plain function that returns it (reusable
  logic). **Errors:** inside a handler, inside a `while`/`for` body.
- **Deep reactivity:** arrays and objects in `state` update the page on
  `push`, indexing, and field assignment. This is how state is shared and
  passed. A bare number passed to a function is its value.
- **Islands are marked explicitly**, not "has state = island", because every
  island adds JS to the file (the author controls size), lazy loading needs a
  place to write load timing, and nesting gets a clear rule (a component
  inside an island is part of it).
- **Build-time check:** the interpreter runs every component at build time, so
  a non-island component that reads state is a compile error instead of a page
  that silently never updates.
- **Handlers grow by feature:** the JS back end walks the same AST as the
  interpreter and rejects what it does not support yet with a clear error.
  Order: (1) state assignment, arithmetic, strings, comparisons, `if`;
  (2) calls to user functions; (3) creating/removing elements.

### 5. Added: smaller first milestones (a reorder, nothing cut)

1. **0a**: arrays, literals, indexing, `for`. Static pages from data.
2. **1a**: `state` + handler step 1 + text/attribute updates. Counter works.
3. **1b**: keyed list updates + deep-reactive arrays. Todo list works.
4. **Playground page** with HTML download (site repo, `src/playground`).
5. The rest of Phase 0 and Phase 1 as written in #132/#133.

### 6. Added: WASM compute, after the steps above (details in #139)

- `compute function`: a subset (numbers, arrays of numbers, loops, `if`,
  arithmetic, calls to other compute functions) compiled to WebAssembly.
  Strings, closures, components, and state are compile errors. Without them,
  WASM needs no memory manager.
- Embedded as base64 in the same single file. Callable from islands; arrays are
  copied into WASM memory at the call.
- A `canvas` element draws compute results once per frame, avoiding a
  JS crossing per DOM update (the reason WASM is slow for normal UI).
- New back end `src/wasm_codegen.rs` next to `src/js_codegen.rs`, sharing the
  scanner, parser, and AST. Compute functions are tested three ways:
  interpreter, JS, WASM.
- Only needs arrays (0a), not islands, so it can be built in parallel later.

**Demo (decided): Mandelbrot explorer.** Island `state` for center and zoom,
click to zoom, a JS / WASM toggle with a render-time counter, zoom capped
where `f64` precision runs out, shipped as one offline `.html` file. Report
line count and file size only after measuring.

### Rejected, and why

| Option | Why not |
|---|---|
| Ship the WASM interpreter in every page (Blazor WebAssembly style) | 91 KB gzipped per page, breaks single file, still needs JS for every DOM update |
| Compile all of Framyr to WASM | Months of work (values, strings, closures, memory) before a button works; slower than JS for UI |
| Pure compile-time dependency tracking (Svelte 3/4 style) | Misses state read through functions and imports |
| `let x = state(0)` + `.get()`/`.set()` in user code | Verbose, easy to misuse, needs objects first |
| Automatic islands ("has state = island") | Size not controlled by the author, no place for load timing, needs extra nesting rules |

### Still open

- [ ] d3nzus agrees on the state syntax (`state count = 0` vs `state(0)`)
- [ ] Island marker form: `island function` vs `island = true` vs `@island`
- [ ] Load-timing syntax where an island is used (#139)
- [ ] Top-level `state` with `import`: one instance shared by every importer?
- [ ] Array syntax and whether arrays are shared or copied (decide at 0a)
- [ ] WASM encoder: hand-written or a crate such as `wasm-encoder` (new dependency)
- [ ] Who builds what (e.g. one on islands, one on 0a then WASM)
