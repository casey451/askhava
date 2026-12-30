"""Share the command line's script modules with direct callers of runner helpers."""

from pathlib import Path
import sys

# Use the same top-level names as the scripts use for one another. Importing
# scripts.check_code_docs as well would create two copies of its crate limits.
SCRIPTS = str(Path(__file__).resolve().parents[1] / "scripts")
if SCRIPTS not in sys.path:
    sys.path.insert(0, SCRIPTS)

import check_code_docs
import check_plan_lock
import pii_scan
import plan_health

__all__ = ["check_code_docs", "check_plan_lock", "pii_scan", "plan_health"]
