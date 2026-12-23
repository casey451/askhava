# Making a change

This is the short path for a person, or an agent working outside the build runner. [CLAUDE.md](CLAUDE.md) holds the rules and wins if the two disagree. [AGENTS.md](AGENTS.md) is the map. You need nothing else to start: skip `BUILD_BRIEF.md`, `docs/governance.md`, `docs/handoff/`, `docs/reviews/`, `kit/` and the old entries of `docs/decisions.md` unless a step below sends you there.

1. **Find the rule.** Look it up in `docs/spec/` and note its ID, such as `FEE-001`.
2. **Find the code.** Run `rg -n 'FEE-001' app tests`. Searching by ID beats searching by a number or a common word, which finds years of history. The module's `MAP.md` lists its files, and its `CLAUDE.md` lists what must never break.
3. **Look for a recipe.** Run `grep -n '(change)' app/<module>/NOTES.md`.
4. **Branch from the latest `main`** as `claude/<short-name>`. The checks run on that prefix. `claude/task/` is only for the build runner.
5. **Change the code and its test together.** Use fake data only. Never weaken a test to make it pass. (The rule about tests you don't own is for numbered build tasks.)
6. **Check it.** Run `make test MODULE=payments` as you go, then `make check` before you push. With no PostgreSQL or Rust, run `bash scripts/prehandin.sh --quick --base origin/main` and `python3 -m pytest tests/docs -q`, and say in the pull request what did not run.
7. **Open a small pull request** that says what changed, why, and what you ran.

## What needs more care

- **Changing a rule, or any locked file:** follow `docs/ai-operating-manual.md` section 7. `kit/plan.lock` lists the locked files.
- **Protected folders** (`.github/`, `.claude/`, `runner/`, `stand_ins/`, `sources/`): these change only in a harness task or a plan change.
- **Moving a file:** first run `rg -l --hidden --no-ignore '<old path>'`. Tests, coverage floors and queued tasks name files by path.
- **Decisions:** a changed rule, limit, wording or default needs one entry at the end of `docs/decisions.md`; a bug fix that only makes the code do what the rule says does not. Reserve the number with `python3 -m runner --reserve-decision --reason "<what changes>"`, the only runner command you may use. If you can't reach GitHub, take the highest number in the file plus 1, and say in the pull request that it was not reserved.
- **A changed rule in `docs/spec/`:** the task prompts repeat it, so run `python3 scripts/gen_prompts.py`, then `python3 scripts/check_plan_lock.py --write`. Hundreds of changed files under `kit/prompts/` are normal. The same goes for a cited line you moved in `kit/tasks.json`. End the newest commit's message, and the pull request's text, with `Plan-Change: D-####`, the new decision's number, or `Ci` fails.

## Commands

| Command | What it does |
|---|---|
| `make run` | Runs Laftly locally with fake vendors and a new database |
| `make test MODULE=payments` | Tests one module's own code |
| `make check` | Runs most of what GitHub checks; needs PostgreSQL 16 installed |
