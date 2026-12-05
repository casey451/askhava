---
id: T860-plan-gap
title: T860: plan gap reported, blocked for a plan fix
kind: blocked
---
T860's worker reported that only a plan change can unblock it; the task is BLOCKED and is not retried on its unchanged prompt.

PLAN GAP: outside ownership: app/messaging/src/update_emails.rs
T860 must add ("cards_out_web", Shape::Capped) to UPDATE_TEXTS (app/quotes/src/update_texts.rs, TD-TXT-25). tests/integration/tests/update_email_sends.rs:339 (td_txt_39_the_update_lists_split_update_texts) requires UPDATE_TEXTS ids == UPDATE_TEMPLATES + TEXT_ONLY_UPDATES (app/messaging/src/update_emails.rs:43, :49, owned by T876 per D-5995, not shared with T860). Adding the entry fails that test (the previous attempt's smoke red). Fix: T860 owns/shares update_emails.rs to add cards_out_web (and cards_out_web_page_email if kept) to TEXT_ONLY_UPDATES, or move the entry into T876. Reviewer confirmed.

Check the cited file, owner or contradiction. If the plan is wrong, change it (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T860 --plan-fix D-### --reason "..."`. If the report is mistaken, `python3 -m runner --requeue T860 --reason "..."` brings it back with the attempts it has left (D-2859).
