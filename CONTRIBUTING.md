# Making a change

This is the short path for a person, or an agent working outside the build runner. [CLAUDE.md](CLAUDE.md) holds the rules and wins if the two disagree. [AGENTS.md](AGENTS.md) is the map. You need nothing else to start: skip `BUILD_BRIEF.md`, `docs/governance.md`, `docs/handoff/`, `docs/reviews/`, `docs/archive/`, `kit/` and the old entries of `docs/decisions.md` unless a step below sends you there.

1. **Find the rule.** Look it up in `docs/spec/` and note its ID, such as `FEE-001`. If no rule covers the change, don't write one: say so in the decision entry.
2. **Find the code.** Run `rg -n 'FEE-001' app tests`. Searching by ID beats searching by a number or a common word, which finds years of history. The module's `MAP.md` lists its files, and its `CLAUDE.md` lists what must never break.
3. **Look for a recipe.** Run `grep -n '(change)' app/<module>/NOTES.md`.
4. **Branch from the latest `main`** as `claude/<short-name>`. The checks run on that prefix. `claude/task/` is only for the build runner.
5. **Change the code and its test together.** Use fake data only. Never weaken a test to make it pass. Change what a test expects only when the rule itself changes, and log that. (The rule about tests you don't own is for numbered build tasks.)
6. **Check it.** Run `make test MODULE=payments` as you go, then stop `make run` (the checks use its ports) and run `make check` before you push. If you can't run `make check` (the [README](README.md) says what it needs), run `bash scripts/prehandin.sh --quick --base origin/main` and `python3 -m pytest tests/docs -q`, and say in the pull request what did not run.
7. **Open a small pull request** that says what changed, why, and what you ran.

## What needs more care

- **Changing a rule, or any locked file:** only Casey can ask for this. Follow `docs/ai-operating-manual.md` section 7. `kit/plan.lock` lists the locked files.
- **Protected folders** (`.github/`, `.claude/`, `runner/`, `stand_ins/`, `sources/`): these change only in a harness task or a plan change.
- **Moving a file:** first run `rg -l --hidden --no-ignore '<old path>'`. Tests, coverage floors and queued tasks name files by path.
- **Decisions:** a changed rule, limit, wording or default needs one entry at the end of `docs/decisions.md`; a bug fix that only makes the code do what the rule says does not. A new library needs one, and so does any change to a locked file, even one moved citation in `kit/tasks.json`. Reserve the number with `python3 -m runner --reserve-decision --reason "<what changes>"`, the only runner command you may use. If that is refused, use the fallback in section 7 step 4 of `docs/ai-operating-manual.md`; if you can't reach GitHub at all, take the highest number in the file plus 11. Either way, say in the entry and the pull request that it was not reserved. If you made a choice Casey didn't, add a plain-language line to `docs/for-casey-review.md`.
- **A changed rule in `docs/spec/`:** the task prompts repeat it, so run `python3 scripts/gen_prompts.py`, then `python3 scripts/check_plan_lock.py --write`. Hundreds of changed files under `kit/prompts/` are normal. The same goes for a cited line you moved in `kit/tasks.json`. End the newest commit's message, and the pull request's text, with `Plan-Change: D-####`, the new decision's number, or `Ci` fails.

## Commands

| Command | What it does |
|---|---|
| `make run` | Runs Laftly locally with fake vendors, a new database and a new owner login |
| `make test MODULE=payments` | Tests one module's own code; safe while `make run` is running |
| `make check` | Runs most of what GitHub checks; the [README](README.md) says what it needs and how long it takes |
