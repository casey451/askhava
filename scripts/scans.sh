#!/usr/bin/env bash
# scans.sh: every test that reads the source tree and fails on a new shape or an unlisted site. Run from inside a worktree before handing in.
S=/tmp/claude-0/s/255725667517/scratchpad; source $S/db.sh; local_database 2>/dev/null
$S/cargo1.sh test --no-fail-fast -p laftly-integration --test read_errors_not_absence --test task_registry --test architecture --test architecture_migrations --test no_recording --test no_business_calls 2>&1 | grep -E '\.\.\. FAILED|panicked|^test result|^error|found [0-9]+, allowed'
$S/cargo1.sh test --no-fail-fast -p laftly-security --test startup_and_supply --test security_event_cap --test vault_readers --test vault_unaudited_opens --test fee_writer_callers --test business_contact_readers --test idempotency_keys --test status_enums --test no_third_party --test notice_addresses --test no_homeowner_charge --test auth_matrix 2>&1 | grep -E '\.\.\. FAILED|panicked|^test result|^error'
