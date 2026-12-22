# Making a change

This is the short path for a person, or an agent working outside the build runner. [CLAUDE.md](CLAUDE.md) holds the rules and wins if the two disagree. [AGENTS.md](AGENTS.md) is the map.

1. **Find the rule.** Look it up in `docs/spec/` and note its ID, such as `FEE-001`.
2. **Find the code.** Run `rg -n 'FEE-001' app tests`. The module's `MAP.md` lists its files, and its `CLAUDE.md` lists what must never break.
3. **Look for a recipe.** Run `grep -n '(change)' app/<module>/NOTES.md`.
4. **Branch from the latest `main`** as `claude/<short-name>`. The checks run on that prefix. `claude/task/` is only for the build runner.
5. **Change the code and its test together.** Use fake data only. Never weaken a test to make it pass.
6. **Check it.** Run `make test MODULE=payments` as you go, then `make check` before you push.
7. **Open a small pull request** that says what changed, why, and what you ran.

## What needs more care

- **Changing a rule, or any locked file:** follow `docs/ai-operating-manual.md` section 7. `kit/plan.lock` lists the locked files.
- **Protected folders** (`.github/`, `.claude/`, `runner/`, `stand_ins/`, `sources/`): these change only in a harness task or a plan change.
- **Moving a file:** first run `rg -l --hidden --no-ignore '<old path>'`. Tests, coverage floors and queued tasks name files by path.
- **Decisions:** `docs/decisions.md` only grows at the end. Reserve the number first, as section 7 explains.

## Commands

| Command | What it does |
|---|---|
| `make run` | Runs Laftly locally with fake vendors and a new database |
| `make test MODULE=payments` | Tests one module's own code |
| `make check` | Runs most of what GitHub checks; needs PostgreSQL 16 installed |
