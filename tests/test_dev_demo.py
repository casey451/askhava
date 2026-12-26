"""The demo script (dev/demo.py) fills only the throwaway database that dev/local.py makes on this computer."""

import os
import subprocess
import sys
from pathlib import Path

import pytest

DEV = Path(__file__).resolve().parents[1] / "dev"
sys.path.insert(0, str(DEV))

import demo  # noqa: E402
import local  # noqa: E402

HERE = f"postgres://postgres@127.0.0.1:55432/{local.RUN_DATABASE}"


def test_the_app_settings_of_dev_local_are_accepted(tmp_path: Path) -> None:
    demo.refuse_unless_local(local.app_environment(HERE, tmp_path))


@pytest.mark.parametrize(
    "change",
    [
        {"LAFTLY_DATABASE_URL": f"postgres://app@db.example.com/{local.RUN_DATABASE}"},
        {"LAFTLY_MIGRATION_DATABASE_URL": f"postgres://app@db.example.com/{local.RUN_DATABASE}"},
        {"LAFTLY_DATABASE_URL": f"{HERE}?host=db.example.com"},
        {"LAFTLY_DATABASE_URL": "postgres://postgres@localhost/somebody_elses"},
        {"LAFTLY_DATABASE_URL": ""},
        {"LAFTLY_APP_ENV": "production"},
        {"LAFTLY_STRIPE_BASE_URL": "https://stripe.example.com"},
    ],
)
def test_any_other_settings_are_refused(tmp_path: Path, change: dict[str, str]) -> None:
    with pytest.raises(SystemExit):
        demo.refuse_unless_local(local.app_environment(HERE, tmp_path) | change)


@pytest.mark.parametrize("url", ["postgres://app@db.example.com/x", "postgres://app@localhost/x?host=db.example.com"])
def test_the_command_refuses_another_computers_database_before_it_builds(url: str) -> None:
    done = subprocess.run([sys.executable, str(DEV / "demo.py")], env=os.environ | {"LAFTLY_DEV_ADMIN_URL": url},
                          capture_output=True, text=True, check=False, timeout=60)
    assert done.returncode == 1
    assert done.stderr.strip() == "LAFTLY_DEV_ADMIN_URL must point at this computer (localhost)."
    assert done.stdout == ""
