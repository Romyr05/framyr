# Agent instructions

Framyr is a Rust interpreter for a GUI DSL that outputs self-contained HTML.
Two people build it, each often working with an AI agent. These rules keep
everyone, human or agent, working from the same decisions.

## Read first

- `docs/design-log.md`: where the project is going and why (decided, rejected,
  still open). Read it before planning a feature or proposing a design.
- `CONTRIBUTING.md`: build, test, branch, and commit rules. Follow them.
- The GitHub issue a task belongs to. Roadmap: #140 (epic), #141 (final design).

## Write to the design log

Add an entry to `docs/design-log.md` whenever a design decision is made or
changed, including decisions that are not built yet. Examples: new syntax, a
semantic rule, an architecture or dependency choice, a roadmap change, an
option rejected.

- Newest entry first, under `## YYYY-MM-DD: short title`.
- Say who decided (a person, not the agent) and the team status: `decided`, or
  `proposed` until the other teammate agrees.
- Say why, what was rejected and why, and what is still open (a checklist).
- Link the issues instead of copying them; note any issue edits made.
- Never rewrite or delete an older entry. If a decision changes, add a new
  entry that says what it replaces.
- Only record facts you checked (run the code, read the file, open the issue).
  Mark guesses as guesses.

Where other records go:

| What | Where |
|---|---|
| Shipped language changes | README `Changelog` table |
| Language revisions per pull request | `docs/revisions.md` |
| Plans and decisions, built or not | `docs/design-log.md` |

## Working rules

- Do not commit to `main`; open a pull request per piece of work.
- Do not edit another person's issue text; add a section or a comment instead.
- Ask the person you work with before pushing, opening or merging pull
  requests, or editing issues.
- Do not add AI attribution (`Co-Authored-By`, "Generated with") to commits or
  pull requests.
