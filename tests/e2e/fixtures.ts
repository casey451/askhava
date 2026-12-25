// Playwright fixtures for the e2e and accessibility journeys (SEC-035; docs/test-design.md e2e layer, D-453).
//
// `control` drives the test-control router that a `test-control` build of the web binary serves
// (app/core/src/test_control.rs): read and advance the clock, and read the texts the Twilio
// stand-in received, from its own sent log, never from the app's tables (D-491). Every call sends
// the per-run bearer secret; without it the router answers 404 like an absent route. The secret is
// the `controlSecret` option, which T227's playwright.config.ts sets from the value it gave the
// web binary as LAFTLY_TEST_CONTROL_SECRET; requests go to the config's `baseURL`. Specs import
// `test` and `expect` from here instead of from @playwright/test. `sentEmails` alone goes to the
// Python stand-in's own origin (STAND_IN_ORIGIN, its /_stand_in/resend/emails route) and sends no
// bearer secret; so do `setFaults` and `clearFaults` (its /_stand_in/faults route, D-3940), and the
// fixture clears every fault when each test ends, so each test starts and ends with none. Each spec file
// that uses these fixtures starts with its own hour of code sends (`freshCodeHour`, D-7640). Fake data only.
import { test as base, expect, type APIRequestContext } from "@playwright/test";
import { psql } from "./keyed";

/** One text the Twilio stand-in accepted, as its Messages list returns it. */
export interface SentText {
  sid: string;
  to: string;
  from: string;
  body: string;
  status: string;
  direction: string;
}

/** One email the Resend stand-in accepted (TXT-034); `to` lists every recipient address. */
export interface SentEmail {
  id: string;
  from: string;
  to: string[];
  subject: string;
  text: string;
  html: string;
}

/** The Python stand-in's origin: the port tests/e2e/webserver.ts starts it on (STAND_IN_PORT). */
const STAND_IN_ORIGIN = "http://127.0.0.1:4010";

/** Filters for the sent log: the recipient and the app's derived message key (OPS-017). */
export interface SentFilter {
  to?: string;
  key?: string;
}

/** Sticky stand-in vendor faults (D-3844, D-3940); `null` clears one, an absent vendor is unchanged. */
export interface Faults {
  /** `fail`: every text send answers Twilio's 500; `suspended`: refused with error 21606. */
  twilio?: "fail" | "suspended" | null;
  /** `unavailable`: every Stripe request answers a 503; `drop`: the connection closes unanswered. */
  stripe?: "unavailable" | "drop" | null;
  /** `529`: every Claude API message request answers overloaded. */
  ai?: "529" | null;
}

/** The test-control router, reached with the per-run bearer secret (SEC-035). */
export interface Control {
  /** The app's current time, ISO 8601 in UTC. */
  now(): Promise<string>;
  /** Moves the app's clock forward (web and worker share it); returns the new time. */
  advanceClock(seconds: number): Promise<string>;
  /** The texts the stand-in carrier received, oldest first. */
  sentTexts(filter?: SentFilter): Promise<SentText[]>;
  /** The emails the stand-in Resend accepted, oldest first; `to` keeps one address's emails. */
  sentEmails(filter?: { to?: string }): Promise<SentEmail[]>;
  /** Sets sticky stand-in vendor faults; returns the faults now set. */
  setFaults(faults: Faults): Promise<Faults>;
  /** Clears every stand-in vendor fault. */
  clearFaults(): Promise<void>;
}

interface FaultState {
  faults: Faults;
}

interface Now {
  now: string;
}

interface SentLog {
  messages: SentText[];
}

interface EmailLog {
  emails: SentEmail[];
}

/** Fixtures each test gets. */
export interface ControlFixtures {
  control: Control;
}

/** Options the Playwright config sets once per run. */
export interface ControlOptions {
  controlSecret: string;
}

async function readJson<T>(reply: Awaited<ReturnType<APIRequestContext["get"]>>, what: string): Promise<T> {
  if (!reply.ok()) {
    throw new Error(`test-control ${what} answered ${String(reply.status())}; is the web binary built with --features laftly-core/test-control and given the same secret?`);
  }
  return (await reply.json()) as T;
}

async function standInJson<T>(reply: Awaited<ReturnType<APIRequestContext["get"]>>, what: string): Promise<T> {
  if (!reply.ok()) {
    throw new Error(`stand-in /_stand_in/${what} answered ${String(reply.status())}; is the Python stand-in (stand_ins/server.py) running on ${STAND_IN_ORIGIN}?`);
  }
  return (await reply.json()) as T;
}

function makeControl(request: APIRequestContext, secret: string): Control {
  const headers = { authorization: `Bearer ${secret}` };
  return {
    async now() {
      const reply = await request.get("/__test/clock", { headers });
      return (await readJson<Now>(reply, "clock")).now;
    },
    async advanceClock(seconds: number) {
      if (!Number.isInteger(seconds) || seconds < 0) {
        throw new Error("advanceClock takes a whole, non-negative number of seconds");
      }
      // The advance waits for running handlers, at most their two-minute timeout, then answers 503.
      const reply = await request.post("/__test/clock/advance", { headers, data: { seconds }, timeout: 130_000 });
      return (await readJson<Now>(reply, "clock advance")).now;
    },
    async sentTexts(filter: SentFilter = {}) {
      const params: Record<string, string> = {};
      if (filter.to !== undefined) params.to = filter.to;
      if (filter.key !== undefined) params.key = filter.key;
      const reply = await request.get("/__test/messages", { headers, params });
      return (await readJson<SentLog>(reply, "messages")).messages;
    },
    async sentEmails(filter: { to?: string } = {}) {
      const params: Record<string, string> = {};
      if (filter.to !== undefined) params.to = filter.to;
      const reply = await request.get(`${STAND_IN_ORIGIN}/_stand_in/resend/emails`, { params });
      if (!reply.ok()) {
        throw new Error(`stand-in /_stand_in/resend/emails answered ${String(reply.status())}; is the Python stand-in (stand_ins/server.py) running on ${STAND_IN_ORIGIN}?`);
      }
      return ((await reply.json()) as EmailLog).emails;
    },
    async setFaults(faults: Faults) {
      const reply = await request.post(`${STAND_IN_ORIGIN}/_stand_in/faults`, { data: faults });
      return (await standInJson<FaultState>(reply, "faults")).faults;
    },
    async clearFaults() {
      const reply = await request.delete(`${STAND_IN_ORIGIN}/_stand_in/faults`);
      await standInJson<FaultState>(reply, "faults");
    },
  };
}

/** The spec file whose hour of code sends this Playwright worker last started. */
let countedFor = "";
/**
 * SEC-014, D-7640: starts `file`'s own hour of code sends. Every spec comes from one loopback address, which may ask for 10
 * codes an hour (`CODE_SENDS_PER_IP`), and the whole `main` project asks for more, so without this the later files in the
 * order are refused. Clears that one counter once a file, as D-5998 did for one test: a file that asks for more than 10 is
 * still refused, and every other limit still counts for the whole run. D-7665: the final Picks' own counter
 * (`PICK_CHOICES_PER_IP`, 20 an hour) is cleared with it, for the same reason.
 */
function freshCodeHour(file: string): void {
  if (file === countedFor) return;
  psql("DELETE FROM core.rate_limit WHERE bucket IN ('portals.code_sends_per_ip:ip:127.0.0.1', 'portals.pick_choices_per_ip:ip:127.0.0.1')");
  countedFor = file;
}

/** Playwright's `test` with the `control` fixture, the `controlSecret` option and each file's own hour of code sends. */
export const test = base.extend<ControlFixtures & { codeHour: undefined }, ControlOptions>({
  codeHour: [async ({}, use, info) => {
    freshCodeHour(info.file);
    await use(undefined);
  }, { auto: true }],
  controlSecret: ["", { option: true, scope: "worker" }],
  control: async ({ request, controlSecret }, use) => {
    if (controlSecret.length < 32) {
      throw new Error("set controlSecret in the Playwright config to the run's LAFTLY_TEST_CONTROL_SECRET");
    }
    const control = makeControl(request, controlSecret);
    await control.clearFaults();
    try {
      await use(control);
    } finally {
      await control.clearFaults();
    }
  },
});

export { expect };
