# Design log

Decisions about where Framyr is going, newest first. Each entry says what was
decided, why, where it is tracked, and what is still open, so anyone on the team
can pick up the work without having been in the discussion.

This is not the language changelog: shipped language changes go in the
README's Changelog and in `docs/revisions.md`. Entries here can be decided but
not built.

---

## 2026-12-11: Trailing body for calls (#101)

**Decided by:** Romyr asked for the non-blocked issues to be built with the
recommended options (branch `feat/trailing-body`, stacked on `feat/fragment`);
not yet reviewed item by item. **Team status:** proposed until d3nzus agrees.

| Question | Decision | Why |
|---|---|---|
| Syntax | `f(args) { body }`, `{` on the same line as `)` | The form #101 asks for. `{` after a call's `)` was always a syntax error, so no existing program changes meaning; `if (f()) {` and `while (f()) {` are untouched because their `)` is not a call's |
| How it reaches the function | One more positional argument, the last one | Like Kotlin/Compose and Swift trailing closures. Needs no reserved parameter name and no named arguments (#146 is a separate PR) |
| What the body is | A `fragment` of the body (element-body rules, own scope, no wrapper tag) | Several children at once with no extra `div`. Reuses #145, which is why this branch is stacked on it |
| Implementation | Parser only: the call gets one more argument, a fragment element | The evaluator, generator, and `--parse` output need no change |

### Rejected, and why

| Option | Why not |
|---|---|
| Bind the body to a parameter named `children` (React, Dioxus) | Reserves a name and only fits once named arguments land; positional works today |
| Pass the body as a function to call (Compose's lambda) | Components are snapshots already; a function adds a call the user must remember |
| A body with no parentheses, `card { }` | That is the optional-`()` question of #117, still undecided |

### Still open

- [ ] d3nzus agrees on the choices above
- [ ] If #146 (named arguments) merges, should the body also be allowed as `children = ...`, or stay positional only?
- [ ] #146 also changes the parser's call loop. A trial merge of `src/parser.rs` gave one conflict (both add a function at the same place: keep both) plus one fix: `let (arguments, named)` must become `let (mut arguments, named)`. Not built or tested merged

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
