/// <reference types="node" />
// Starts the app for every e2e spec and stops it after the run (T227, D-491, SEC-035).
//
// Playwright's `globalSetup` in playwright.config.ts runs the default export once before the first
// spec and calls the function it returns after the last. The setup (1) starts the stand-in server
// (`python3 -m stand_ins.server`, SEC-032), (2) builds the web and worker binaries with
// `--features askhava-core/test-control`, (3) applies the migrations with `server migrate`, (4) starts
// the worker and the web binary against the Postgres in DATABASE_URL (the CI service, role askhava_ci;
// the Ci job creates the database and roles first), and (5) waits until the web binary answers on its
// port. Both binaries get the per-run bearer secret from `controlSecret()` and one shared clock file,
// so an advance made through the web binary also moves the worker's clock. The teardown sends SIGTERM
// to all four and waits for them to exit. Fake data only: the secrets are random per run, kept in
// memory and in this process's environment, and never printed. A start-up failure names the process
// and its exit code, never an environment value.
//
// The keyed binary (T452, D-3674): a second web binary from the same build on `keyedPort()`, no
// worker of its own, with the suite's environment plus the Twilio Verify stand-in, a one-number
// masked pool, the run's ID secret and both vault keys, all fake and made per run. Since T536
// (D-3889, D-3892) it also gets a fake public base URL and the keyed Twilio auth token, so it serves
// the Twilio webhooks, and `twilio_signature.ts` signs a fake inbound text for it. Since T492 (D-3813) it also gets the Stripe stand-in
// settings: stand-in mode and base URL, an `sk_test_` key the stand-in accepts, a webhook secret, an
// account, a `pk_test_` publishable key and a fixed launch date, all fake, so it builds the Stripe
// webhook and serves the Confirm route (SEC-032, D-019). Since T515 (D-3862) its webhook secret is
// one of the keyed values, so `keyed.ts` can sign a delivery the binary accepts. The keyed values go
// into this process's environment under `E2E_KEYED_*` names, which `appEnv` drops, for `keyed.ts`
// and `twilio_signature.ts` in the test workers, as `controlSecret()` does.
//
// T536 (D-3889, D-3892): `keyedEnv` is made once and the worker starts with it too, so it registers
// the outbox senders and the Stripe jobs and its tasks run in the journeys. One per-run ID secret,
// `keyedSecrets().idSecret`, serves the worker and both web binaries, so a key, link or token the
// worker mints for a row either binary wrote agrees with it. The suite's own web binary and the
// stand-ins still get no vault key, Twilio token or Stripe or Resend key.
//
// T955 (D-6333 M04, D-6459): the worker and both web binaries' stdout and stderr are piped, written
// into `<source>.log` (not echoed to test output) in the per-run scratch
// directory (`E2E_PROOF_DIR`, run ID `E2E_PROOF_RUN`, not secret), at most `LOG_LIMIT` bytes each;
// overflow or a stream error writes `<source>.log.incomplete`, which `journey_proof.ts` refuses as
// evidence. The teardown waits for every child to close, then removes the scratch directory.
import { type ChildProcess, spawn, spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { appendFileSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { LOG_LIMIT, type LogSource } from "./journey_proof";
import { connect } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

const SECRET_KEY = "ASKHAVA_TEST_CONTROL_SECRET";
const REPO_ROOT = join(import.meta.dirname, "..", "..");
const STAND_IN_PORT = 4010;
const START_TIMEOUT_MS = 60_000;
const STOP_TIMEOUT_MS = 10_000;

/** The port the web binary listens on: `E2E_PORT`, else 3000. */
export function webPort(): number {
  return Number(process.env.E2E_PORT ?? "3000");
}

/**
 * The run's test-control secret. The first call (in the Playwright main process, while it loads the
 * config) makes a random one and puts it in the environment, which the worker processes inherit, so
 * the config, the fixtures and the web binary all see the same value (SEC-035).
 */
export function controlSecret(): string {
  process.env[SECRET_KEY] ??= randomBytes(24).toString("hex");
  return process.env[SECRET_KEY];
}

/** The keyed binary's port: the suite's web port plus 19 (D-3674). */
export function keyedPort(): number {
  return webPort() + 19;
}

/**
 * The run's fake ID secret (shared by the worker and both web binaries, D-3892), vault keys (`1:`
 * and 32 random bytes in base64), Stripe webhook secret (`whsec_` and 24 random bytes in hex,
 * D-3862), Twilio auth token (20 random bytes in hex) and the keyed binary's fake public base URL
 * (T536), all made per run and never printed or logged.
 */
export interface KeyedSecrets {
  idSecret: string;
  vaultKey: string;
  vaultIndexKey: string;
  stripeWebhookSecret: string;
  twilioAuthToken: string;
  publicBaseUrl: string;
}

/**
 * The run's keyed values, made by the first call (the setup, in the Playwright main process, before
 * the workers start) and read from the environment the workers inherit, as `controlSecret()` is.
 */
export function keyedSecrets(): KeyedSecrets {
  const key = (): string => `1:${randomBytes(32).toString("base64")}`;
  process.env.E2E_KEYED_ID_SECRET ??= randomBytes(24).toString("hex");
  process.env.E2E_KEYED_VAULT_KEY ??= key();
  process.env.E2E_KEYED_VAULT_INDEX_KEY ??= key();
  process.env.E2E_KEYED_STRIPE_WEBHOOK_SECRET ??= `whsec_${randomBytes(24).toString("hex")}`;
  process.env.E2E_KEYED_TWILIO_AUTH_TOKEN ??= randomBytes(20).toString("hex");
  process.env.E2E_KEYED_PUBLIC_BASE_URL ??= "https://keyed.e2e.example.test";
  return {
    idSecret: process.env.E2E_KEYED_ID_SECRET,
    vaultKey: process.env.E2E_KEYED_VAULT_KEY,
    vaultIndexKey: process.env.E2E_KEYED_VAULT_INDEX_KEY,
    stripeWebhookSecret: process.env.E2E_KEYED_STRIPE_WEBHOOK_SECRET,
    twilioAuthToken: process.env.E2E_KEYED_TWILIO_AUTH_TOKEN,
    publicBaseUrl: process.env.E2E_KEYED_PUBLIC_BASE_URL,
  };
}

function requireEnv(name: string): string {
  const value = process.env[name];
  if (value === undefined || value === "") {
    throw new Error(`${name} must be set to the CI Postgres URL (the Ci job's service)`);
  }
  return value;
}

/** The suite's web binary's environment: CI settings, the stand-ins, the run's ID secret, a shared clock file. */
function appEnv(scratch: string): NodeJS.ProcessEnv {
  const database = requireEnv("DATABASE_URL");
  const inherited = Object.fromEntries(
    Object.entries(process.env).filter(([key]) => !key.startsWith("ASKHAVA_") && !key.startsWith("E2E_KEYED_")),
  );
  return {
    ...inherited,
    PORT: String(webPort()),
    ASKHAVA_APP_ENV: "ci",
    ASKHAVA_DATABASE_URL: database,
    ASKHAVA_MIGRATION_DATABASE_URL: database,
    ASKHAVA_ADAPTER_MODE_TWILIO: "stand_in",
    ASKHAVA_TWILIO_BASE_URL: `http://127.0.0.1:${String(STAND_IN_PORT)}/twilio`,
    ASKHAVA_STORAGE_BASE_URL: `file://${join(scratch, "storage")}`,
    ASKHAVA_ID_SECRET: keyedSecrets().idSecret,
    ASKHAVA_TEST_CONTROL_CLOCK_FILE: join(scratch, "clock"),
    // The license lists and the sign-up record reads come from the fake fixture directory (T385, D-2954).
    ASKHAVA_LICENSE_BASE_URL: `file://${join(REPO_ROOT, "tests", "fixtures", "license_source")}`,
    [SECRET_KEY]: controlSecret(),
  };
}

/**
 * The keyed binary's and the worker's environment, made once per run (T536): the suite's `env` plus
 * fake Verify, pool, vault keys, Twilio auth token, public base URL and Stripe stand-in settings
 * (D-3813). The Stripe values are made per run and never printed.
 * T490 (SEC-025, D-3750, D-3882): the fake Resend stand-in too, with a per-run fake key carrying
 * the stand-in's `re_stand_in_` prefix (`stand_ins/server.py`), a fake sending domain and a fake
 * postal line, so the keyed binary's mailers send to the stand-in, whose sent emails T414's control
 * route reads.
 */
function keyedEnv(env: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  const secrets = keyedSecrets();
  return {
    ...env,
    PORT: String(keyedPort()),
    ASKHAVA_TWILIO_ACCOUNT_SID: `AC${"0".repeat(32)}`,
    ASKHAVA_TWILIO_AUTH_TOKEN: secrets.twilioAuthToken,
    ASKHAVA_PUBLIC_BASE_URL: secrets.publicBaseUrl,
    ASKHAVA_TWILIO_VERIFY_SERVICE_SID: `VA${"e".repeat(32)}`,
    ASKHAVA_TWILIO_VERIFY_BASE_URL: `http://127.0.0.1:${String(STAND_IN_PORT)}/twilio`,
    ASKHAVA_MASKED_POOL_SIZE: "1",
    ASKHAVA_MASKED_NUMBERS: "+15005550100",
    ASKHAVA_BUSINESS_NUMBER: "+12025550199", // T920, D-6317: fake; texting off until the owner's switch
    VAULT_KEY: secrets.vaultKey,
    VAULT_INDEX_KEY: secrets.vaultIndexKey,
    ASKHAVA_ADAPTER_MODE_STRIPE: "stand_in",
    ASKHAVA_STRIPE_BASE_URL: `http://127.0.0.1:${String(STAND_IN_PORT)}/stripe`,
    ASKHAVA_STRIPE_SECRET_KEY: `sk_test_${randomBytes(12).toString("hex")}`,
    ASKHAVA_STRIPE_WEBHOOK_SECRET: secrets.stripeWebhookSecret,
    ASKHAVA_STRIPE_ACCOUNT_ID: "acct_e2efake",
    ASKHAVA_STRIPE_PUBLISHABLE_KEY: `pk_test_${randomBytes(12).toString("hex")}`,
    ASKHAVA_LAUNCH_DATE: "2026-01-15T07:00:00Z",
    ASKHAVA_ADAPTER_MODE_RESEND: "stand_in",
    ASKHAVA_RESEND_BASE_URL: `http://127.0.0.1:${String(STAND_IN_PORT)}/resend`,
    ASKHAVA_RESEND_API_KEY: `re_stand_in_${randomBytes(12).toString("hex")}`,
    ASKHAVA_RESEND_DOMAIN: "notify.e2efake.example.com",
    ASKHAVA_POSTAL_ADDRESS: "PO Box 1234, Faketown, AZ 00000",
  };
}

function run(command: string, args: string[], env: NodeJS.ProcessEnv): void {
  const done = spawnSync(command, args, { cwd: REPO_ROOT, env, stdio: "inherit" });
  if (done.status !== 0) {
    throw new Error(`${command} ${args.join(" ")} failed with status ${String(done.status)}`);
  }
}

/** Rejects if `child` exits before it is stopped, so a crash during start-up is not a timeout. */
function exitedEarly(name: string, child: ChildProcess): Promise<never> {
  return new Promise((_, reject) => {
    child.once("error", (error) => {
      reject(new Error(`${name} failed to start: ${error.message}`));
    });
    child.once("exit", (code) => {
      reject(new Error(`${name} exited during start-up with code ${String(code)}`));
    });
  });
}

function canConnect(port: number): Promise<boolean> {
  return new Promise((resolve) => {
    const socket = connect({ port, host: "127.0.0.1" });
    socket.once("connect", () => {
      socket.destroy();
      resolve(true);
    });
    socket.once("error", () => {
      resolve(false);
    });
  });
}

async function waitForPort(port: number, deadline: number): Promise<void> {
  while (Date.now() < deadline) {
    if (await canConnect(port)) return;
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error(`nothing answered on port ${String(port)} within ${String(START_TIMEOUT_MS / 1000)} seconds`);
}

/** Fails at once if something already listens on a port, so a stale server is not mistaken for ours. */
async function requirePortsFree(): Promise<void> {
  for (const port of [STAND_IN_PORT, webPort(), keyedPort()]) {
    if (await canConnect(port)) throw new Error(`port ${String(port)} is already in use`);
  }
}

function stop(child: ChildProcess): Promise<void> {
  return new Promise((resolve) => {
    if (child.pid === undefined || child.exitCode !== null || child.signalCode !== null) {
      resolve();
      return;
    }
    const timer = setTimeout(() => {
      child.kill("SIGKILL");
    }, STOP_TIMEOUT_MS);
    child.once("exit", () => {
      clearTimeout(timer);
      resolve();
    });
    child.kill("SIGTERM");
  });
}

/** T955: capture both fake-process streams in a bounded scratch file without echoing raw values. */
function tee(child: ChildProcess, scratch: string, source: LogSource): void {
  const path = join(scratch, `${source}.log`);
  writeFileSync(path, "", { mode: 0o600, flag: "wx" });
  if (child.pid === undefined) throw new Error("missing log process identity");
  writeFileSync(`${path}.identity`, JSON.stringify({ role: source, pid: child.pid,
    run: process.env.E2E_PROOF_RUN }), { mode: 0o600, flag: "wx" });
  let size = 0;
  let incomplete = false;
  const fail = (): void => {
    if (!incomplete) writeFileSync(`${path}.incomplete`, "", { mode: 0o600 });
    incomplete = true;
  };
  const collect = (chunk: Buffer): void => {
    if (incomplete) return;
    if (size + chunk.length > LOG_LIMIT) { fail(); return; }
    try { appendFileSync(path, chunk); size += chunk.length; } catch { fail(); }
  };
  if (child.stdout === null || child.stderr === null) fail();
  child.stdout?.on("data", (chunk: Buffer) => { collect(chunk); });
  child.stderr?.on("data", (chunk: Buffer) => { collect(chunk); });
  child.stdout?.on("error", fail);
  child.stderr?.on("error", fail);
  child.once("error", fail);
  child.once("exit", fail);
}

/**
 * T119 (D-5716, D-6763): the homeowner line, in the worker's environment only, so the worker builds
 * the homeowner sender and J4's steps 1 and 2 run By text (D-5657), while the keyed web binary has
 * no number and `/request` stays the web chat. The stand-in's only accepted From (`VALID_FROM`,
 * stand_ins/twilio.py); any other is refused with 21606. Fake, the same To J1 already uses.
 */
const HOMEOWNER_NUMBER = "+15005550006";
/** Playwright `globalSetup`: starts everything and returns the teardown. */
export default async function setup(): Promise<() => Promise<void>> {
  const scratch = mkdtempSync(join(tmpdir(), "askhava-e2e-"));
  const children: ChildProcess[] = [];
  const drained: Promise<void>[] = [];
  const teardown = async (): Promise<void> => {
    await Promise.all(children.map(stop));
    await Promise.all(drained);
    rmSync(scratch, { recursive: true, force: true });
    delete process.env.E2E_PROOF_DIR;
    delete process.env.E2E_PROOF_RUN;
  };
  try {
    process.env.E2E_PROOF_DIR = scratch;
    process.env.E2E_PROOF_RUN = randomBytes(16).toString("hex");
    const env = appEnv(scratch);
    const keyed = keyedEnv(env);
    await requirePortsFree();
    const build = { ...env, SQLX_OFFLINE: "true" };
    run("cargo", ["build", "-p", "askhava-server", "--bins", "--features", "askhava-core/test-control"], build);
    run(join(REPO_ROOT, "target", "debug", "server"), ["migrate"], env);
    const start = (name: string, command: string, args: string[], childEnv = env, source?: LogSource): Promise<never> => {
      const child = spawn(command, args, { cwd: REPO_ROOT, env: childEnv,
        stdio: source === undefined ? "inherit" : ["inherit", "pipe", "pipe"] });
      children.push(child);
      drained.push(new Promise((resolve) => {
        child.once("close", () => { resolve(); });
        child.once("error", () => { if (child.pid === undefined) resolve(); });
      }));
      if (source !== undefined) tee(child, scratch, source);
      return exitedEarly(name, child);
    };
    const crashes = [
      start("stand-ins", "python3", ["-m", "stand_ins.server", "--port", String(STAND_IN_PORT)]),
      start("worker", join(REPO_ROOT, "target", "debug", "worker"), [], { ...keyed, ASKHAVA_HOMEOWNER_NUMBER: HOMEOWNER_NUMBER }, "worker"),
      start("web", join(REPO_ROOT, "target", "debug", "server"), [], env, "web"),
      start("keyed web", join(REPO_ROOT, "target", "debug", "server"), [], keyed, "keyed-web"),
    ];
    const deadline = Date.now() + START_TIMEOUT_MS;
    const ports = [STAND_IN_PORT, webPort(), keyedPort()];
    await Promise.race([
      Promise.all(ports.map((port) => waitForPort(port, deadline))),
      ...crashes,
    ]);
  } catch (error) {
    await teardown();
    throw error;
  }
  return teardown;
}
