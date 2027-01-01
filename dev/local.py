"""Run Laftly, or test one module, on your own computer with a throwaway database.

    python3 dev/local.py run                 (or: make run)
    python3 dev/local.py test payments       (or: make test MODULE=payments)

`run` starts PostgreSQL 16, the fake vendors (`stand_ins/`), the worker and the web app, then prints
the address to open and a new login for the owner's pages. Press Ctrl+C to stop everything. Every
start is a clean slate: the database is new, and the keys and the login are random and made for that
run. Nothing here can reach a real vendor, send a real message or charge a real card.

`test` runs one module's own tests. It has a container, port and database of its own, so it is safe
beside a running `run`.

Database: a PostgreSQL 16 container by default, removed when you stop. To use a server you already
run, set LAFTLY_DEV_ADMIN_URL to a superuser URL on it; only its `laftly_dev` (`run`) and
`laftly_test` (`test`) databases are replaced.

The settings mirror the browser tests' (`tests/e2e/webserver.ts`); change both together.
"""

from __future__ import annotations

import argparse
import os
import secrets
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
from base64 import b64encode
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from pathlib import Path
from urllib.parse import urlsplit, urlunsplit

ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
RUN_DATABASE = "laftly_dev"
TEST_DATABASE = "laftly_test"
# Each command's database, also the name of its container, and the port that container listens on.
DB_PORTS = {RUN_DATABASE: 55432, TEST_DATABASE: 55433}
STAND_IN_PORT = 4010
START_SECONDS = 60
LOCAL_HOSTS = {"localhost", "127.0.0.1", "::1"}
# What `serve` calls once the app answers, with the app's settings and the owner's login.
OnceUp = Callable[[dict[str, str], str], None]


def web_port() -> int:
    """The web app's port: PORT, else 3000."""
    return int(os.environ.get("PORT", "3000"))


def need(tool: str, why: str) -> None:
    """Stops with a plain message when a program this needs is missing."""
    if shutil.which(tool) is None:
        sys.exit(f"{tool} is not installed. It is needed to {why}.")


def answers(port: int) -> bool:
    """Whether something on this computer listens on `port`."""
    with socket.socket() as probe:
        probe.settimeout(0.5)
        return probe.connect_ex(("127.0.0.1", port)) == 0


def database_url(name: str, admin_url: str) -> str:
    """The URL of database `name` on the admin URL's server; refuses a server that is not on this computer."""
    parts = urlsplit(admin_url)
    if parts.hostname not in LOCAL_HOSTS or "host" in parts.query:
        sys.exit("LAFTLY_DEV_ADMIN_URL must point at this computer (localhost).")
    return urlunsplit(parts._replace(path=f"/{name}"))


def psql(name: str, url: str, *args: str, feed: str | None = None) -> str:
    """Runs psql on `url` and returns what it printed: inside the container `name` when we started it, else the local psql."""
    if os.environ.get("LAFTLY_DEV_ADMIN_URL"):
        command = ["psql", url]
    else:
        command = ["docker", "exec", "-i", name, "psql", "-U", "postgres", "-d", urlsplit(url).path[1:]]
    done = subprocess.run([*command, "-qtA", "-v", "ON_ERROR_STOP=1", *args], input=feed, text=True, check=True,
                          stdout=subprocess.PIPE)
    return done.stdout.strip()


def start_container(name: str) -> None:
    """Starts the throwaway PostgreSQL 16 container `name`, reachable from this computer only."""
    need("docker", "run the database (or set LAFTLY_DEV_ADMIN_URL to a PostgreSQL 16 server)")
    port = DB_PORTS[name]
    if answers(port):
        sys.exit(f"Port {port} is already in use. If this command runs in another window, stop it there first. "
                 f"If an old database was left behind, run: docker stop {name}")
    subprocess.run(["docker", "run", "--detach", "--rm", "--name", name, "--publish",
                    f"127.0.0.1:{port}:5432", "--env", "POSTGRES_HOST_AUTH_METHOD=trust", "postgres:16"],
                   check=True, stdout=subprocess.DEVNULL)


def wait_for_container(name: str) -> None:
    """Returns once the container's PostgreSQL answers."""
    ready = ["docker", "exec", name, "pg_isready", "--host", "127.0.0.1", "--quiet"]
    deadline = time.monotonic() + START_SECONDS
    while subprocess.run(ready, check=False).returncode != 0:
        if time.monotonic() > deadline:
            sys.exit("The database did not start.")
        time.sleep(0.5)


def new_database(name: str, admin_url: str) -> str:
    """Replaces database `name` with an empty one and makes the roles the migrations expect."""
    url = database_url(name, admin_url)
    psql(name, admin_url, "-c", f"DROP DATABASE IF EXISTS {name} WITH (FORCE)", "-c", f"CREATE DATABASE {name}")
    psql(name, url, feed=(ROOT / "scripts" / "bootstrap_roles.sql").read_text(encoding="utf-8"))
    return url


def vault_key() -> str:
    """A fresh random key in the vault's `version:base64` form."""
    return f"1:{b64encode(secrets.token_bytes(32)).decode()}"


def app_environment(database: str, scratch: Path) -> dict[str, str]:
    """The app's settings: development mode, every vendor a stand-in, fresh random keys."""
    vendors = f"http://127.0.0.1:{STAND_IN_PORT}"
    inherited = {k: v for k, v in os.environ.items() if not k.startswith(("LAFTLY_", "VAULT_"))}
    return inherited | {
        "PORT": str(web_port()),
        "SQLX_OFFLINE": "true",
        "LAFTLY_APP_ENV": "dev",
        "LAFTLY_DATABASE_URL": database,
        "LAFTLY_MIGRATION_DATABASE_URL": database,
        "LAFTLY_PUBLIC_BASE_URL": f"http://localhost:{web_port()}",
        "LAFTLY_STORAGE_BASE_URL": f"file://{scratch / 'storage'}",
        "LAFTLY_LICENSE_BASE_URL": f"file://{ROOT / 'tests' / 'fixtures' / 'license_source'}",
        "LAFTLY_LAUNCH_DATE": "2026-01-15T07:00:00Z",
        "LAFTLY_POSTAL_ADDRESS": "PO Box 1234, Faketown, AZ 00000",
        "LAFTLY_ID_SECRET": secrets.token_hex(24),
        "VAULT_KEY": vault_key(),
        "VAULT_INDEX_KEY": vault_key(),
        "LAFTLY_ADAPTER_MODE_TWILIO": "stand_in",
        "LAFTLY_TWILIO_BASE_URL": f"{vendors}/twilio",
        "LAFTLY_TWILIO_VERIFY_BASE_URL": f"{vendors}/twilio",
        "LAFTLY_TWILIO_ACCOUNT_SID": f"AC{'0' * 32}",
        "LAFTLY_TWILIO_AUTH_TOKEN": secrets.token_hex(20),
        "LAFTLY_TWILIO_VERIFY_SERVICE_SID": f"VA{'e' * 32}",
        "LAFTLY_MASKED_POOL_SIZE": "1",
        "LAFTLY_MASKED_NUMBERS": "+15005550100",
        "LAFTLY_BUSINESS_NUMBER": "+12025550199",
        "LAFTLY_ADAPTER_MODE_STRIPE": "stand_in",
        "LAFTLY_STRIPE_BASE_URL": f"{vendors}/stripe",
        "LAFTLY_STRIPE_ACCOUNT_ID": "acct_devfake",
        "LAFTLY_STRIPE_SECRET_KEY": f"sk_test_{secrets.token_hex(12)}",
        "LAFTLY_STRIPE_PUBLISHABLE_KEY": f"pk_test_{secrets.token_hex(12)}",
        "LAFTLY_STRIPE_WEBHOOK_SECRET": f"whsec_{secrets.token_hex(24)}",
        "LAFTLY_ADAPTER_MODE_RESEND": "stand_in",
        "LAFTLY_RESEND_BASE_URL": f"{vendors}/resend",
        "LAFTLY_RESEND_API_KEY": f"re_stand_in_{secrets.token_hex(12)}",
        "LAFTLY_RESEND_DOMAIN": "notify.devfake.example.com",
        "LAFTLY_OWNER_INBOX_EMAIL": "owner@devfake.example.com",
        # The app's own defaults; set here so the log does not say on every start that they are missing.
        "LAFTLY_EMAIL_DAILY_LIMIT": "100",
        "LAFTLY_EMAIL_MONTHLY_LIMIT": "3000",
        "LAFTLY_EMAIL_BULK_HOLD_PERCENT": "90",
    }


def build(env: dict[str, str]) -> None:
    """Compiles the browser scripts and both programs."""
    if not (ROOT / "node_modules").is_dir():
        subprocess.run(["npm", "ci", "--ignore-scripts", "--no-audit", "--no-fund"], cwd=ROOT, check=True)
    subprocess.run(["npm", "run", "build"], cwd=ROOT, check=True)
    subprocess.run(["cargo", "build", "--package", "laftly-server", "--bins", "--locked"], cwd=ROOT, env=env, check=True)


def wait_until_up(children: dict[str, subprocess.Popen[bytes]]) -> None:
    """Returns once the web app answers; stops if any program exits first."""
    deadline = time.monotonic() + START_SECONDS
    while not (answers(web_port()) and answers(STAND_IN_PORT)):
        for name, child in children.items():
            if child.poll() is not None:
                sys.exit(f"{name} stopped while starting (exit code {child.returncode}); its message is above.")
        if time.monotonic() > deadline:
            sys.exit("Laftly did not start in time.")
        time.sleep(0.2)


def load_license_lists(database: str) -> None:
    """Queues the fake license lists for now; the worker, finding them queued, does not wait for the next hour."""
    psql(RUN_DATABASE, database, "-c", """
        INSERT INTO core.task (kind, payload, run_at, dedupe_key)
        SELECT 'licensing.daily_lists', jsonb_build_object('list', list), now(),
               'licensing.daily_lists.' || list || '.start'
        FROM unnest(ARRAY['roc', 'city']) AS list""")


def make_owner(env: dict[str, str]) -> str:
    """Creates this run's owner with a random password; returns the password and the authenticator secret line."""
    password = secrets.token_urlsafe(18)
    token = {"LAFTLY_OWNER_BOOTSTRAP_TOKEN": secrets.token_hex(24)}
    made = subprocess.run([TARGET / "debug" / "server", "bootstrap-owner"], cwd=ROOT, env=env | token,
                          input=f"{password}\n", text=True, check=True, stdout=subprocess.PIPE)
    return f"Password: {password}\n{made.stdout.splitlines()[0]}"


def show_address(_env: dict[str, str], owner: str) -> None:
    """Prints where to open the running app and the owner's login."""
    site = f"http://localhost:{web_port()}"
    print(f"\nLaftly is running: {site}\n\nOwner's pages, for this run only: {site}/owner/sign-in\n{owner}\n"
          "\nPress Ctrl+C to stop.\n", flush=True)


def serve(env: dict[str, str], once_up: OnceUp = show_address) -> None:
    """Runs the stand-ins, worker and web app, and `once_up` when they answer, until Ctrl+C or until one stops."""
    server, worker = TARGET / "debug" / "server", TARGET / "debug" / "worker"
    subprocess.run([server, "migrate"], cwd=ROOT, env=env, check=True)
    load_license_lists(env["LAFTLY_DATABASE_URL"])
    owner = make_owner(env)
    commands = {
        "The fake vendors": [sys.executable, "-m", "stand_ins.server", "--port", str(STAND_IN_PORT)],
        "The worker": [str(worker)],
        "The web app": [str(server)],
    }
    children: dict[str, subprocess.Popen[bytes]] = {}
    try:
        for name, command in commands.items():
            children[name] = subprocess.Popen(command, cwd=ROOT, env=env)
        wait_until_up(children)
        once_up(env, owner)
        while all(child.poll() is None for child in children.values()):
            time.sleep(0.5)
        stopped = next(name for name, child in children.items() if child.poll() is not None)
        sys.exit(f"{stopped} stopped unexpectedly; its message is above.")
    finally:
        for child in children.values():
            child.terminate()
        for child in children.values():
            try:
                child.wait(timeout=10)
            except subprocess.TimeoutExpired:
                child.kill()


@contextmanager
def throwaway_database(name: str) -> Iterator[str]:
    """The URL of a new, empty database `name`; a container started here is removed afterwards."""
    own_server = os.environ.get("LAFTLY_DEV_ADMIN_URL")
    if own_server:
        need("psql", "prepare the database")
        yield new_database(name, own_server)
        return
    start_container(name)
    try:
        wait_for_container(name)
        yield new_database(name, f"postgres://postgres@127.0.0.1:{DB_PORTS[name]}/postgres")
    finally:
        subprocess.run(["docker", "stop", name], check=False, stdout=subprocess.DEVNULL)


def run_app(prepare: Callable[[dict[str, str], Path], None] | None = None, once_up: OnceUp = show_address) -> None:
    """Builds and serves the whole product; `prepare` may change its settings before it starts."""
    need("npm", "build the browser scripts (Node 26)")
    for port in (web_port(), STAND_IN_PORT):
        if answers(port):
            sys.exit(f"Port {port} is already in use. Stop what uses it, or set PORT for the web app.")
    build(os.environ | {"SQLX_OFFLINE": "true"})
    with throwaway_database(RUN_DATABASE) as database, tempfile.TemporaryDirectory(prefix="laftly-dev-") as scratch:
        env = app_environment(database, Path(scratch))
        if prepare is not None:
            prepare(env, Path(scratch))
        serve(env, once_up)


def test_module(module: str) -> None:
    """Runs one module's own tests; each test makes and drops its own database on the same server."""
    if not (ROOT / "app" / module / "Cargo.toml").is_file():
        names = ", ".join(sorted(path.parent.name for path in ROOT.glob("app/*/Cargo.toml")))
        sys.exit(f"There is no module called {module!r}. Choose one of: {names}.")
    with throwaway_database(TEST_DATABASE) as database:
        env = os.environ | {"SQLX_OFFLINE": "true", "DATABASE_URL": database}
        subprocess.run(["cargo", "test", "--package", f"laftly-{module}", "--lib"], cwd=ROOT, env=env, check=True)


def finish(command: Callable[[], None]) -> None:
    """Runs `command` and turns a failure or Ctrl+C into a plain message."""
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
    need("cargo", "build the app (https://rustup.rs)")
    try:
        command()
    except KeyboardInterrupt:
        print("\nStopped.")
    except subprocess.CalledProcessError as error:
        sys.exit(f"This step failed (exit code {error.returncode}): {Path(str(error.cmd[0])).name}; its message is above.")


def main() -> None:
    """Reads the command and runs it."""
    parser = argparse.ArgumentParser(description="Run Laftly, or test one module, with a throwaway database.")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("run", help="run the whole product with fake vendors")
    commands.add_parser("test", help="run one module's own tests").add_argument("module")
    args = parser.parse_args()
    finish(run_app if args.command == "run" else lambda: test_module(args.module))


if __name__ == "__main__":
    main()
