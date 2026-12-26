# `laftly-licensing` file map

One line per source file: the first sentence of its header. If a file is missing here, `src/` is the truth.

- `src/api.rs`: The public face of `laftly-licensing`: everything other crates may call.
- `src/card_facts.rs`: Reads the license facts that one quote card shows for a business.
- `src/city_list.rs`: Finds a few businesses' own names in the city's long license list.
- `src/class_changes.rs`: Finds the licenses whose classes changed between two daily state lists.
- `src/class_map.rs`: Which state license classes cover which job types, read from the reviewed license map.
- `src/daily_lists.rs`: Fetches the state and city license lists every day and checks every active business.
- `src/garage_door.rs`: Finds garage door work in the homeowner's own words, because a handyman may never get it.
- `src/handlers.rs`: Looks a license up live, and says what happens when a lookup or a daily list fails.
- `src/handyman.rs`: The limits on what a handyman may quote or be sent.
- `src/holder.rs`: Reads a business's licenses as the rules need them, and stores those given at sign-up.
- `src/imports.rs`: Reads the text of the daily state and city license lists into rows. No database.
- `src/lib.rs`: Which business may receive a card on its licenses (`laftly-licensing`, layer 3).
- `src/lines.rs`: Writes the license lines on a quote card.
- `src/models.rs`: The types the licensing rules read and return.
- `src/own_record.rs`: Reads a business's own public record once, at sign-up.
- `src/pest_report.rs`: Not connected yet: pauses a business's pest jobs when a homeowner reports its license as wrong.
- `src/rules.rs`: Decides who may receive a card on licenses alone.
- `src/service.rs`: Stores the daily license lists and runs each business's daily check.
- `src/tests/`: unit tests (11 files).
- `templates/`: 1 file.
