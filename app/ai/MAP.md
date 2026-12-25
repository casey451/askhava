# `laftly-ai` file map

Generated on 2026-12-15 from each file's first `//!` sentence at `main` 77b0d43. Files added since may be missing: `ls src/` is the truth.

- `src/api.rs`: The public face of `laftly-ai`: everything other crates may call.
- `src/budget.rs`: AI-028's per-step call budgets below the AI-021 daily cap, and the pool-taking reading entry the app calls.
- `src/budget_purge.rs`: The daily delete of AI call budgets no call has used for a week.
- `src/checklist.rs`: The account checklist's AI records.
- `src/health_figures.rs`: The AI figures of the owner health page.
- `src/lib.rs`: AI (`laftly-ai`, layer 3).
- `src/models.rs`: The `ai` crate's types, settings and `ai.call_stat` queries.
- `src/output_checks.rs`: The AI-019 code checks every AI-written question, job card and project file passes.
- `src/schemas.rs`: What `ai` sends and what it accepts back.
- `src/service.rs`: One AI call from request to record.
- `src/switch.rs`: The AI-008 gate: when the app may call the AI at all, the owner's "AI on scrubbed text" switch, and the AI-014 weekly counts.
- `src/writer.rs`: The AI-019 writer's last step.
- `src/writing.rs`: The four AI writing calls: the reworded next bank question, the one follow-up the set's brief allows, the job card and the project file.
- `src/tests/`: in-crate tests (9 files).
- `data/`: 2 files.
