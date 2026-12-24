# `laftly-licensing` file map

Generated on 2026-12-15 from each file's first `//!` sentence at `main` 77b0d43. Files added since may be missing: `ls src/` is the truth.

- `src/api.rs`: The public face of `laftly-licensing`: everything other crates may call.
- `src/card_facts.rs`: The license facts one quote card shows for one business and one job category.
- `src/class_changes.rs`: The class changes between recorded ROC lists, for the daily license-map re-apply.
- `src/class_map.rs`: The license class map.
- `src/daily_lists.rs`: The daily ROC and city license lists, run by the worker.
- `src/garage_door.rs`: The garage door half of the handyman block.
- `src/handlers.rs`: The one throttled live lookup and what happens when a lookup or a list fails.
- `src/handyman.rs`: The handyman limits.
- `src/holder.rs`: One business's licenses as the rules read them, and the sign-up writers for its other-agency licenses.
- `src/imports.rs`: Reading the daily ROC and city license lists.
- `src/lib.rs`: Licensing (`laftly-licensing`, layer 3): which business may receive a card on its licenses, for agency-licensed, no-license and boundary job types.
- `src/lines.rs`: The license lines on a quote card.
- `src/models.rs`: The records `licensing`'s rules read and return.
- `src/own_record.rs`: The sign-up read of a business's own public record: its names for BIZ-016's name check and its contacts for the identity code.
- `src/pest_report.rs`: A homeowner's wrong-license report pauses a pest business's pest jobs until it sends a license number the homeowner or Casey can find on the Department's search.
- `src/rules.rs`: Who may receive a card on licenses alone.
- `src/service.rs`: Storing the daily lists and running each business's daily check.
- `src/tests/`: in-crate tests (11 files).
- `templates/`: 1 file.
