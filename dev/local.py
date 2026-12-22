"""Run Laftly, or test one module, on your own computer with a throwaway database.

    python3 dev/local.py run                 (or: make run)
    python3 dev/local.py test payments       (or: make test MODULE=payments)

`test` runs the module's own tests against a new database. `run` starts PostgreSQL 16, the fake vendors (`stand_ins/`), the worker and the web app, then prints the
address to open. Press Ctrl+C to stop everything. Every start is a clean slate: the database is new
and the keys are random, made for that run and kept only in memory. Nothing here can reach a real
vendor, send a real message or charge a real card.

Database: a PostgreSQL 16 container by default, removed when you stop. To use a server you already
run, set LAFTLY_DEV_ADMIN_URL to a superuser URL on it; only its `laftly_dev` database is replaced.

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
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path
from urllib.parse import urlsplit, urlunsplit

ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
CONTAINER = "laftly-dev-db"
DATABASE = "laftly_dev"
DB_PORT = 55432
STAND_IN_PORT = 4010
START_SECONDS = 60
LOCAL_HOSTS = {"localhost", "127.0.0.1", "::1"}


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


def database_url(admin_url: str) -> str:
    """The `laftly_dev` URL on the admin URL's server; refuses a server that is not on this computer."""
    parts = urlsplit(admin_url)
    if parts.hostname not in LOCAL_HOSTS:
        sys.exit("LAFTLY_DEV_ADMIN_URL must point at this computer (localhost).")
    return urlunsplit(parts._replace(path=f"/{DATABASE}"))


def psql(admin_url: str, *args: str, feed: str | None = None) -> None:
    """Runs psql on the server: inside the container when we started it, else the local psql."""
    if os.environ.get("LAFTLY_DEV_ADMIN_URL"):
        command = ["psql", admin_url]
    else:
        command = ["docker", "exec", "-i", CONTAINER, "psql", "-U", "postgres", "-d", urlsplit(admin_url).path[1:]]
    subprocess.run([*command, "-qtA", "-v", "ON_ERROR_STOP=1", *args], input=feed, text=True, check=True,
                   stdout=subprocess.DEVNULL)


def start_container() -> str:
    """Starts the throwaway PostgreSQL 16 container, reachable from this computer only."""
    need("docker", "run the database (or set LAFTLY_DEV_ADMIN_URL to a PostgreSQL 16 server)")
    subprocess.run(["docker", "run", "--detach", "--rm", "--name", CONTAINER, "--publish",
                    f"127.0.0.1:{DB_PORT}:5432", "--env", "POSTGRES_HOST_AUTH_METHOD=trust", "postgres:16"],
                   check=True, stdout=subprocess.DEVNULL)
    ready = ["docker", "exec", CONTAINER, "pg_isready", "--host", "127.0.0.1", "--quiet"]
    deadline = time.monotonic() + START_SECONDS
    while subprocess.run(ready, check=False).returncode != 0:
        if time.monotonic() > deadline:
            sys.exit("The database did not start.")
        time.sleep(0.5)
    return f"postgres://postgres@127.0.0.1:{DB_PORT}/postgres"


def new_database(admin_url: str) -> str:
    """Replaces `laftly_dev` with an empty database and makes the roles the migrations expect."""
    url = database_url(admin_url)
    psql(admin_url, "-c", f"DROP DATABASE IF EXISTS {DATABASE} WITH (FORCE)", "-c", f"CREATE DATABASE {DATABASE}")
    psql(url, feed=(ROOT / "scripts" / "bootstrap_roles.sql").read_text(encoding="utf-8"))
    return url


def vault_key() -> str:
    """A fresh random key in the vault's `version:base64` form."""
    return f"1:{b64encode(secrets.token_bytes(32)).decode()}"


def app_environment(database: str, scratch: Path) -> dict[str, str]:
    """The app's settings: development mode, every vendor a stand-in, fresh random keys."""
    vendors = f"http://127.0.0.1:{STAND_IN_PORT}"
    inherited = {k: v for k, v in os.environ.items() if not k.startswith(("ASKHAVA_", "VAULT_"))}
    return inherited | {
        "PORT": str(web_port()),
        "SQLX_OFFLINE": "true",
        "ASKHAVA_APP_ENV": "dev",
        "ASKHAVA_DATABASE_URL": database,
        "ASKHAVA_MIGRATION_DATABASE_URL": database,
        "ASKHAVA_PUBLIC_BASE_URL": f"http://localhost:{web_port()}",
        "ASKHAVA_STORAGE_BASE_URL": f"file://{scratch / 'storage'}",
        "ASKHAVA_LICENSE_BASE_URL": f"file://{ROOT / 'tests' / 'fixtures' / 'license_source'}",
        "ASKHAVA_LAUNCH_DATE": "2026-01-15T07:00:00Z",
        "ASKHAVA_POSTAL_ADDRESS": "PO Box 1234, Faketown, AZ 00000",
        "ASKHAVA_ID_SECRET": secrets.token_hex(24),
        "VAULT_KEY": vault_key(),
        "VAULT_INDEX_KEY": vault_key(),
        "ASKHAVA_ADAPTER_MODE_TWILIO": "stand_in",
        "ASKHAVA_TWILIO_BASE_URL": f"{vendors}/twilio",
        "ASKHAVA_TWILIO_VERIFY_BASE_URL": f"{vendors}/twilio",
        "ASKHAVA_TWILIO_ACCOUNT_SID": f"AC{'0' * 32}",
        "ASKHAVA_TWILIO_AUTH_TOKEN": secrets.token_hex(20),
        "ASKHAVA_TWILIO_VERIFY_SERVICE_SID": f"VA{'e' * 32}",
        "ASKHAVA_MASKED_POOL_SIZE": "1",
        "ASKHAVA_MASKED_NUMBERS": "+15005550100",
        "ASKHAVA_BUSINESS_NUMBER": "+12025550199",
        "ASKHAVA_ADAPTER_MODE_STRIPE": "stand_in",
        "ASKHAVA_STRIPE_BASE_URL": f"{vendors}/stripe",
        "ASKHAVA_STRIPE_ACCOUNT_ID": "acct_devfake",
        "ASKHAVA_STRIPE_SECRET_KEY": f"sk_test_{secrets.token_hex(12)}",
        "ASKHAVA_STRIPE_PUBLISHABLE_KEY": f"pk_test_{secrets.token_hex(12)}",
        "ASKHAVA_STRIPE_WEBHOOK_SECRET": f"whsec_{secrets.token_hex(24)}",
        "ASKHAVA_ADAPTER_MODE_RESEND": "stand_in",
        "ASKHAVA_RESEND_BASE_URL": f"{vendors}/resend",
        "ASKHAVA_RESEND_API_KEY": f"re_stand_in_{secrets.token_hex(12)}",
        "ASKHAVA_RESEND_DOMAIN": "notify.devfake.example.com",
    }


def build(env: dict[str, str]) -> None:
    """Compiles the browser scripts and both programs."""
    if not (ROOT / "node_modules").is_dir():
        subprocess.run(["npm", "ci", "--ignore-scripts", "--no-audit", "--no-fund"], cwd=ROOT, check=True)
    subprocess.run(["npm", "run", "build"], cwd=ROOT, check=True)
    subprocess.run(["cargo", "build", "--package", "askhava-server", "--bins", "--locked"], cwd=ROOT, env=env, check=True)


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


def serve(env: dict[str, str]) -> None:
    """Runs the stand-ins, worker and web app until Ctrl+C or until one of them stops."""
    server, worker = TARGET / "debug" / "server", TARGET / "debug" / "worker"
    subprocess.run([server, "migrate"], cwd=ROOT, env=env, check=True)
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
        print(f"\nLaftly is running: http://localhost:{web_port()}\nPress Ctrl+C to stop.\n", flush=True)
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
def throwaway_database() -> Iterator[str]:
    """The URL of a new, empty `laftly_dev` database; a container we started is removed afterwards."""
    own_server = os.environ.get("LAFTLY_DEV_ADMIN_URL")
    if own_server:
        need("psql", "prepare the database")
        yield new_database(own_server)
        return
    try:
        yield new_database(start_container())
    finally:
        subprocess.run(["docker", "stop", CONTAINER], check=False, stdout=subprocess.DEVNULL)


def run_app() -> None:
    """Builds and serves the whole product."""
    need("npm", "build the browser scripts (Node 22)")
    for port in (web_port(), STAND_IN_PORT):
        if answers(port):
            sys.exit(f"Port {port} is already in use. Stop what uses it, or set PORT for the web app.")
    build(os.environ | {"SQLX_OFFLINE": "true"})
    with throwaway_database() as database, tempfile.TemporaryDirectory(prefix="laftly-dev-") as scratch:
        serve(app_environment(database, Path(scratch)))


def test_module(module: str) -> None:
    """Runs one module's own tests; each test makes and drops its own database on the same server."""
    if not (ROOT / "app" / module / "Cargo.toml").is_file():
        names = ", ".join(sorted(path.parent.name for path in ROOT.glob("app/*/Cargo.toml")))
        sys.exit(f"There is no module called {module!r}. Choose one of: {names}.")
    with throwaway_database() as database:
        env = os.environ | {"SQLX_OFFLINE": "true", "DATABASE_URL": database}
        subprocess.run(["cargo", "test", "--package", f"askhava-{module}", "--lib"], cwd=ROOT, env=env, check=True)


def main() -> None:
    """Reads the command, runs it and turns a failure into a plain message."""
    parser = argparse.ArgumentParser(description="Run Laftly, or test one module, with a throwaway database.")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("run", help="run the whole product with fake vendors")
    commands.add_parser("test", help="run one module's own tests").add_argument("module")
    args = parser.parse_args()
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
    need("cargo", "build the app (https://rustup.rs)")
    try:
        if args.command == "run":
            run_app()
        else:
            test_module(args.module)
    except KeyboardInterrupt:
        print("\nStopped.")
    except subprocess.CalledProcessError as error:
        sys.exit(f"This step failed (exit code {error.returncode}): {Path(str(error.cmd[0])).name}; its message is above.")


if __name__ == "__main__":
    main()
