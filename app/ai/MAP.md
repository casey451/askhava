# `laftly-ai` file map

One line per source file: the first sentence of its header. If a file is missing here, `src/` is the truth.

- `src/api.rs`: The public face of `laftly-ai`: everything other crates may call.
- `src/budget.rs`: Keeps AI calls inside their budgets, and is the way the app asks for a reading.
- `src/budget_purge.rs`: Deletes, once a day, the AI call budgets that no call has used for a week.
- `src/checklist.rs`: Records the AI provider's contract terms and each version of the privacy policy.
- `src/health_figures.rs`: Counts AI calls and failed AI calls for the owner's health page.
- `src/lib.rs`: Everything that uses the AI (`laftly-ai`, layer 3).
- `src/models.rs`: The types, settings, instructions and call records of the AI crate.
- `src/output_checks.rs`: Checks every question, job card and project file the AI writes before anyone sees it.
- `src/schemas.rs`: The shape of what we send the AI, and the checks on what it answers.
- `src/service.rs`: Makes one AI call, from building the request to recording how it ended.
- `src/switch.rs`: Decides whether the app may call the AI at all, and counts the week's AI use.
- `src/writer.rs`: Uses an AI-written text only when it passes every check, and fixed wording otherwise.
- `src/writing.rs`: Not connected yet: the four AI writing calls (see `docs/status.md`).
- `src/tests/`: unit tests (10 files).
- `data/`: 2 files.
