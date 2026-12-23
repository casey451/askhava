"""No code file grows without limit (D-7613).

Counts lines in every tracked product or tooling code file: `app/*/src/**/*.rs`, `app/*/static/**/*.ts`
and the Python in `runner/`, `scripts/`, `stand_ins/`, `twin/`, `perf/` and `dev/`. A file may hold LIMIT lines.
The files already over it are listed in CEILINGS with the most lines each may reach: its length when
listed, rounded up to the next 50 with at least 20 to spare, so a line of wiring or a small fix still
fits and a new feature goes into a new module. Test files are left out: a long list of cases reads
top to bottom and has no parts to find.

A file split below LIMIT leaves the list; the check fails until its entry goes, so it cannot grow back.
This script is locked (kit/plan.lock), so raising a ceiling takes a plan change and a decision.
Usage: python3 scripts/check_file_size.py [--root .] [--print-ceilings]
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

LIMIT = 800
STEP, SPARE = 50, 20
CHECKED = re.compile(r"^(?:app/[^/]+/src/.+\.rs|app/[^/]+/static/.+\.ts|(?:runner|scripts|stand_ins|twin|dev|perf)/.+\.py)$")
TESTS = re.compile(r"/tests/|/tests\.rs$|(?:^|/)test_[^/]+\.py$")
CEILINGS: dict[str, int] = {
    "app/adapters/src/payments.rs": 1550,
    "app/adapters/src/sms.rs": 900,
    "app/businesses/src/capability.rs": 900,
    "app/businesses/src/notice_emails.rs": 900,
    "app/businesses/src/signup.rs": 1050,
    "app/calls/src/voice.rs": 900,
    "app/core/src/tasks.rs": 850,
    "app/intake/src/conversation.rs": 1050,
    "app/intake/src/handlers.rs": 1150,
    "app/intake/src/job_texts.rs": 1150,
    "app/intake/src/matching.rs": 900,
    "app/intake/src/models.rs": 1200,
    "app/intake/src/order.rs": 850,
    "app/intake/src/replies.rs": 900,
    "app/intake/src/routing.rs": 850,
    "app/intake/src/rules.rs": 1050,
    "app/intake/src/service.rs": 2050,
    "app/intake/src/trade_rules.rs": 1850,
    "app/intake/src/web_chat.rs": 2200,
    "app/intake/src/web_dispatch.rs": 1450,
    "app/messaging/src/business_notices.rs": 1000,
    "app/messaging/src/models.rs": 1550,
    "app/messaging/src/optout.rs": 1000,
    "app/messaging/src/outbox_sender.rs": 850,
    "app/payments/src/charge.rs": 900,
    "app/payments/src/models.rs": 1000,
    "app/payments/src/reconcile.rs": 1150,
    "app/payments/src/refunds.rs": 900,
    "app/payments/src/routes.rs": 1050,
    "app/picks/src/service.rs": 1550,
    "app/portals/src/business_actions.rs": 1450,
    "app/portals/src/business_auth.rs": 1550,
    "app/portals/src/business_portal.rs": 1250,
    "app/portals/src/business_signup.rs": 1900,
    "app/portals/src/confirm_pay.rs": 2950,
    "app/portals/src/data_download.rs": 1400,
    "app/portals/src/help.rs": 850,
    "app/portals/src/owner_auth.rs": 1050,
    "app/portals/src/owner_portal.rs": 2000,
    "app/portals/src/pick_flow.rs": 2150,
    "app/privacy/src/business_contacts.rs": 900,
    "app/recovery/src/backup.rs": 900,
    "app/server/src/action_links.rs": 1750,
    "app/server/src/business_portal.rs": 1600,
    "app/server/src/business_signup.rs": 2550,
    "app/server/src/chat_codes.rs": 1050,
    "app/server/src/homeowner_portal.rs": 1600,
    "app/server/src/inbound_text.rs": 1550,
    "app/server/src/owner_portal.rs": 950,
    "app/site/src/chat.rs": 1950,
    "app/site/src/pages.rs": 1500,
    "runner/__main__.py": 1550,
    "runner/cycle.py": 3550,
    "runner/github_env.py": 3500,
    "scripts/check_catalog.py": 1150,
    "scripts/gen_prompts.py": 850,
    "scripts/validate_tasks.py": 1300,
    "twin/app.py": 2000,
    "twin/twin.py": 1300,
}


def overflow_folders(owns: list[str]) -> dict[str, str]:
    """Each owned folder that is only room for an owned file at its ceiling: `x/` beside `x.rs` in CEILINGS (D-7627).
    A task puts there, in new modules, what the file has no lines left for; it may leave the folder empty."""
    return {o: f"{o[:-1]}.rs" for o in owns if o.endswith("/") and f"{o[:-1]}.rs" in CEILINGS and f"{o[:-1]}.rs" in owns}


def checked_files(root: Path) -> list[str]:
    done = subprocess.run(["git", "-C", str(root), "ls-files", "-z"], capture_output=True, text=True, check=True)
    names = [n for n in done.stdout.split("\0") if CHECKED.match(n) and not TESTS.search(n)]
    return sorted(n for n in names if (root / n).is_file())


def lengths(root: Path) -> dict[str, int]:
    return {name: len((root / name).read_text(encoding="utf-8").splitlines()) for name in checked_files(root)}


def ceiling_for(lines: int) -> int:
    return -(-(lines + SPARE) // STEP) * STEP


def problems(sizes: dict[str, int], ceilings: dict[str, int]) -> list[str]:
    out = []
    for name, lines in sizes.items():
        top = ceilings.get(name, LIMIT)
        if lines > top:
            out.append(f"{name}: {lines} lines, over its limit of {top}; move a part into a new module")
    for name in sorted(ceilings):
        lines = sizes.get(name, 0)
        if lines <= LIMIT:
            why = f"now {lines} lines" if name in sizes else "gone"
            out.append(f"{name}: {why}, so remove its entry from CEILINGS in scripts/check_file_size.py")
    return out


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", default=".")
    parser.add_argument("--print-ceilings", action="store_true", help="print the list as it would be written today")
    args = parser.parse_args(argv)
    sizes = lengths(Path(args.root))
    if args.print_ceilings:
        for name, lines in sizes.items():
            if lines > LIMIT:
                print(f'    "{name}": {ceiling_for(lines)},')
        return 0
    found = problems(sizes, CEILINGS)
    for line in found:
        print(f"ERROR {line}")
    print(f"file size: {len(sizes)} files checked, {len(CEILINGS)} over {LIMIT} lines, {len(found)} errors")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
