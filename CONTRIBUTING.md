# Contributing to Framyr

Framyr is a small Rust interpreter and GUI DSL, built by two people. Keep changes
focused, test them, and merge often.

## Setup

Prerequisites:

- Rust with Cargo; `rust-toolchain.toml` pins the stable channel
- Bash
- Python 3 for the course test harness

```bash
git clone https://github.com/Romyr05/framyr
cd framyr
./build.sh
```

## Build, run, and test

```bash
./build.sh                   # cargo build --release, produces target/release/rust
./run examples/functions.fmyr
./run                        # REPL
```

Run the checks CI runs before pushing:

```bash
cargo fmt -- --check
cargo clippy --all-targets --all-features -- -D warnings
python3 extensions/check_keywords.py
for lab in tests/lab{0..5}; do
  python3 run_tests.py "$lab" || exit 1
done
```

`run_tests.py` is the shared course harness. Tests are `.fmyr` files with inline
`# expect:` annotations, grouped by lab; add a test next to the behavior it
covers rather than starting a new layout. `tests/lab5` is the home for current
language features.

## Branches

Name a branch `<type>/<short-name>`, using the same types as commits:

```text
feat/multi-line-repl
fix/escape-attribute-values
docs/contributing
```

Keep branches short, rebase or merge `main` often, and open one pull request per
piece of work. Do not commit directly to `main`.

## Commits

Commits follow [Conventional Commits](https://www.conventionalcommits.org/), as
configured in `commitlint.toml`:

```text
<type>(<optional scope>): <subject>
```

- Types: `feat`, `fix`, `docs`, `refactor`, `ux`, `test`, `meta`
- The type is lower-case; the subject is lower-case or sentence case
- The header is at most 100 characters; leave a blank line before the body
- Reference the issue in the body, e.g. `Closes #74`

Examples:

```text
feat(repl): accept multi-line forms
fix(errors): prefix parse errors with their source line
docs: add Lab 2 and Lab 3 changelog rows
```

## Changing the language

A new keyword or element usually touches several places:

1. `src/token_types.rs` and `src/keyword_list.rs`: the token and its spelling
2. `src/parser.rs`: grammar and error recovery
3. `src/code_generator.rs` (and `src/components.rs` for components): output
4. `tests/lab5/`: inline tests for the new behavior, including errors
5. `README.md`: the keyword/element tables, grammar, and a changelog row
6. `extensions/syntaxes/framyr.tmLanguage.json`: highlighting, then
   `python3 extensions/check_keywords.py` to confirm it matches

Changelog rows go in the README table under [Changelog](README.md#changelog):
one row per lab activity, in the order the work landed.

## Pull requests

- Keep the description short: what changed, why, and which issue it closes
- Include the tests that cover the change and note the commands you ran
- Say what you deliberately did not do, if anything is left for later
- Update `docs/keywords.md` or `docs/revisions.md` when a design decision
  changes, not just when behavior does
