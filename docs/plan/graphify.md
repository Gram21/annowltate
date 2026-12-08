# graphify

graphify builds a code knowledge graph for coding agents and for people who explore the code.
This file defines how annowltate uses it. Facts below were checked against graphify 0.9.105 and the SaiLoR setup on 2026-11-28.

## Setup

| Step | Command | Committed |
|---|---|---|
| Install the pinned CLI | `uv tool install graphifyy==0.9.105` | Version pin in `Makefile` |
| Install git hooks | `graphify hook install` | No. Hooks live in `.git/hooks/`. |
| First build | `graphify update .` | No |
| Agent integration | `graphify claude install` | Yes: the `CLAUDE.md` section. No project-level hook config file is committed. |

`make setup` runs `graphify hook install` if `graphify` is on `PATH`. Otherwise it prints the install command. It does not run the other steps in the table.

## Hook behavior (verified in SaiLoR `.git/hooks/post-commit`)

| Behavior | Detail |
|---|---|
| Hooks | `post-commit`, `post-checkout`, `post-merge`, `post-rewrite` |
| Rebuild | Code files only, no LLM call, in the background with a log file |
| Skips | During rebase or merge, in secondary worktrees, and when `GRAPHIFY_SKIP_HOOK=1` |
| Missing graphify | The hook prints a message to stderr and exits 0. Commits never fail. |
| Determinism | The hook sets `PYTHONHASHSEED=0` |

UNVERIFIED: which settings file `graphify claude install` writes (`.claude/settings.json` in the project or the user file). Check in M0. Commit only a project-level file.

## Output policy

Decision: ignore `graphify-out/` completely. `.gitignore` lists `graphify-out/`.

| Option | Verdict | Reason |
|---|---|---|
| Ignore `graphify-out/` | **Chosen** | Derived data. A code-only rebuild takes seconds. No merge conflicts. |
| Commit `graph.json` and reports (SaiLoR) | Rejected | In SaiLoR, `graphify-out/` is 7.8 MB and appears in 13 of 1,113 commits. Some feature commits changed graph files by accident. SaiLoR needs a `merge=graphify` driver in `.gitattributes`. |

Consequence: a fresh clone has no graph until `make setup` or `make graph` runs.

## Committed files

| File | Content |
|---|---|
| `.graphifyignore` | `fixtures/`, `target/`, `node_modules/`, `dist/`, `vendor/`, `src-tauri/gen/`, `docs/benchmarks/` |
| `Makefile` | `setup` and `graph` targets |
| `CLAUDE.md` | Section written by `graphify claude install` |

## Rules

1. Hooks never block a commit. A failing rebuild only logs.
2. CI does not run graphify. The graph is a local aid, not a check.
3. Bump the pinned version in one commit with a note in the commit message.
