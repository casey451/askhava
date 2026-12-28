"""Exercise late journey database ownership with fake psql and Playwright commands."""

import os
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/e2e_late.sh"


@pytest.fixture
def commands(tmp_path):
    programs = {
        "psql": """
echo "$*" >> "$LOG"
if [[ "$*" == *"CREATE DATABASE"* && "$RUN" == collision ]]; then exit 1; fi
""",
        "npx": """
echo "visit $DATABASE_URL" >> "$LOG"
touch "$WORK/$RUN.ready"
for i in {1..200}; do
    if [[ -f "$WORK/a.ready" && -f "$WORK/b.ready" ]]; then
        echo '{"stats":{"expected":1}}' > "$PLAYWRIGHT_JSON_OUTPUT_FILE"
        exit 0
    fi
    sleep 0.025
done
exit 1
""",
    }
    for name, body in programs.items():
        path = tmp_path / name
        path.write_text("#!/bin/bash\nset -eu\n" + body)
        path.chmod(0o700)

    def run(label):
        log = tmp_path / label
        env = dict(PATH=f"{tmp_path}:{os.environ['PATH']}", DATABASE_URL="postgres://example.invalid/demo",
                   WORK=str(tmp_path), RUN=label, LOG=str(log))
        result = subprocess.run(["bash", str(SCRIPT), "sample.spec.ts"], env=env, timeout=15)
        return result.returncode, log.read_text().splitlines()

    return run


def test_concurrent_runs_clean_up_only_their_own_database(commands):
    with ThreadPoolExecutor(max_workers=2) as pool:
        results = list(pool.map(commands, ("a", "b")))
    names = set()
    for code, lines in results:
        assert code == 0
        create, visit, drop = lines
        assert "DROP DATABASE" not in create
        name = create.split("CREATE DATABASE ")[1]
        assert name.startswith("demo_late_")
        assert visit == f"visit postgres://example.invalid/{name}"
        assert drop.endswith(f"DROP DATABASE IF EXISTS {name} WITH (FORCE)")
        names.add(name)
    assert len(names) == 2


def test_failed_create_never_visits_or_drops_existing_database(commands):
    code, lines = commands("collision")
    assert code != 0
    assert len(lines) == 1
    assert "CREATE DATABASE" in lines[0]
    assert "DROP DATABASE" not in lines[0]
