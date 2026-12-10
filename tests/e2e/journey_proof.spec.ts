/// <reference types="node" />
// T955 D-6333 M04, TD-PRIV-02 partial. Fake data only. Planted controls exercise the shared
// proof API; these are not claims that a live journey has already captured its evidence.
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { APIRequestContext } from "@playwright/test";
import { expect, test } from "./fixtures";
import { allProviderRows, captureLog, logBoundary, proveJourney, readCapture, SURFACES } from "./journey_proof";
import type { Capture, Expected, Observed, Outcome, Sentinel, Surface } from "./journey_proof";

const fake: Sentinel = { name: "Zelda Canary22", phone: "+19285550199", address: "12 Test St", email: "zelda22@example.invalid" };
const run = "fake-run-22";

/** A capture with explicit byte boundaries and positive activity. */
function capture(surface: Surface, text = "fake activity"): Capture {
  return { surface, stage: "preRelease", run, start: 0, end: Buffer.byteLength(text), complete: true,
    text, observedActivity: true, authorizedRelease: false };
}

/** Expected evidence for each outcome; no synthetic rows enter an actual provider or DB. */
function expected(outcome: Outcome = "paid"): Expected {
  const paid = outcome === "paid";
  const money = paid ? [{ kind: "charge" as const, cents: 7500, reference: "fake-pi-22" }] : [];
  return { outcome, notices: [{ kind: "fake-notice", recipient: "fake-recipient" }], provider: money,
    ledger: money, releases: paid || outcome === "waived" ? ["fake-release"] : [],
    audits: [{ action: "fake-transition", subject: "fake-pick", transition: outcome }] };
}

/** A fresh positive control; each negative test changes exactly one property. */
function observed(want: Expected = expected()): Observed {
  return { ...structuredClone(want), run, vault: { ...fake }, captures: SURFACES.map((surface) => capture(surface)) };
}

/** Drive the real shared helper without printing captured data. */
function proof(got: Observed, want: Expected = expected()): void { proveJourney(fake, run, want, got); }

/** Replace one captured surface with a planted test record. */
function plant(surface: Surface, text: string): Observed {
  const got = observed();
  return { ...got, captures: got.captures.map((row) => row.surface === surface ? capture(surface, text) : row) };
}

test("M04 positive evidence for each exact outcome", () => {
  const outcomes: Outcome[] = ["paid", "waived", "declined", "expired", "notReached"];
  for (const outcome of outcomes) {
    const want = expected(outcome);
    expect(() => { proof(observed(want), want); }).not.toThrow();
  }
});

for (const surface of SURFACES) {
  test(`TD-PRIV-02 planted sentinel rejected on ${surface}`, () => {
    expect(() => { proof(observed()); }).not.toThrow();
    for (const value of [fake.name, fake.phone, fake.address, "zelda22@example.invalid", "(928) 555-0199", "+1 928 555 0199", "9285550199"]) {
      expect(() => { proof(plant(surface, `fake activity ${value}`)); }).toThrow(`sentinel leak on ${surface}`);
    }
  });
}

test("TD-PRIV-02 Unicode, split and encoded sentinels on every surface", () => {
  for (const surface of SURFACES) {
    for (const value of ["٩٢٨-٥٥٥-٠١٩٩", "９２８-５５５-０１９９", "९२८-५५५-०१९९",
      "928\u200b555\u200b0199", "928/555_0199", "Zelda | Canary22", "12%20Test%20St", "928\\u200b555\\u200b0199",
      Buffer.from(fake.name).toString("base64"), Buffer.from(fake.address.toLowerCase()).toString("hex"), Buffer.from(fake.name).toString("hex")]) {
      expect(() => { proof(plant(surface, value)); }).toThrow("sentinel leak");
    }
  }
  expect(() => { proof(plant("jobCard", "kitchen sink leaks")); }).not.toThrow();
});

test("M04 internally inconsistent expected money and empty identities cannot certify a journey", () => {
  const want = expected();
  const bad: Expected = { ...want, ledger: [{ kind: "charge", cents: 7499, reference: "fake-ledger" }] };
  expect(() => { proof(observed(bad), bad); }).toThrow("provider/ledger amount");
  const empty: Expected = { ...want, notices: [{ kind: "", recipient: "" }] };
  expect(() => { proof(observed(empty), empty); }).toThrow("invalid outcome evidence");
});

test("M04 positive vault and activity required before privacy checks", () => {
  expect(() => { proof({ ...observed(), vault: { ...fake, name: "" } }); }).toThrow("positive vault");
  const got = observed();
  expect(() => { proof({ ...got, captures: got.captures.map((row) => ({ ...row, observedActivity: false })) }); }).toThrow("capture");
});

test("M04 missing, truncated, foreign range fails closed", () => {
  const got = observed();
  expect(() => { proof({ ...got, captures: got.captures.slice(1) }); }).toThrow("missing database");
  expect(() => { proof({ ...got, captures: got.captures.map((row) => ({ ...row, complete: false })) }); }).toThrow("capture");
  expect(() => { proof({ ...got, captures: got.captures.map((row) => ({ ...row, end: row.end + 1 })) }); }).toThrow("capture");
  expect(() => { proof({ ...got, captures: got.captures.map((row) => ({ ...row, run: "other-run" })) }); }).toThrow("capture");
  expect(() => { proof({ ...got, run: "other-run" }); }).toThrow("foreign run");
});

test("D-6923 only an explicit webLog narrowing waives that positive capture; scans stay", () => {
  const got = observed();
  const noWeb = { ...got, captures: got.captures.filter((row) => row.surface !== "webLog") };
  expect(() => { proof(noWeb); }).toThrow("missing webLog capture");
  expect(() => { proveJourney(fake, run, expected(), noWeb, { narrowed: ["webLog"] }); }).not.toThrow();
  const noWorker = { ...got, captures: got.captures.filter((row) => row.surface !== "workerLog") };
  expect(() => { proveJourney(fake, run, expected(), noWorker, { narrowed: ["webLog"] }); }).toThrow("missing workerLog capture");
  const wider = { narrowed: ["workerLog"] } as unknown as Parameters<typeof proveJourney>[4];
  expect(() => { proveJourney(fake, run, expected(), noWeb, wider); }).toThrow("invalid narrowed surface");
  expect(() => { proveJourney(fake, run, expected(), plant("webLog", `fake activity ${fake.phone}`), { narrowed: ["webLog"] }); })
    .toThrow("sentinel leak on webLog");
});

/** PRIV-020: an authorized post-release business message carrying `text`. */
function releasedMessage(text: string): Capture {
  return { ...capture("businessMessage", text), stage: "postRelease", authorizedRelease: true, recipient: "fake-release" };
}

test("M04 only authorized post-release business message may include contact", () => {
  const got = observed();
  const released = releasedMessage("Zelda, 12 Test St");
  expect(() => { proof({ ...got, captures: [...got.captures, released] }); }).not.toThrow();
  for (const invalid of [{ ...released, stage: "preRelease" as const }, { ...released, authorizedRelease: false },
    { ...released, surface: "webLog" as const }, { ...released, recipient: "wrong-recipient" }]) {
    expect(() => { proof({ ...got, captures: [...got.captures, invalid] }); }).toThrow("sentinel leak");
  }
  const want = expected("declined");
  const zero = observed(want);
  expect(() => { proof({ ...zero, captures: [...zero.captures, released] }, want); }).toThrow("sentinel leak");
});

test("PRIV-020 released business message still refuses phone, email, surname and full name", () => {
  const got = observed();
  for (const value of [fake.phone, "(928) 555-0199", "928.555.0199", "9285550199", "zelda22@example.invalid",
    "Canary22", "CANARY 22", fake.name, "Canary22, Zelda", Buffer.from("Canary22").toString("base64"),
    Buffer.from(fake.phone).toString("hex")]) {
    const leak = releasedMessage(`Zelda, 12 Test St ${value}`);
    expect(() => { proof({ ...got, captures: [...got.captures, leak] }); }).toThrow("sentinel leak on businessMessage");
  }
});

test("PRIV-020 7-digit local phone forms fail on every pre-release surface and a released message", () => {
  const got = observed();
  for (const value of ["555-0199", "5550199", "555 0199", "555.0199", "Call 555-0199 today"]) {
    for (const surface of SURFACES) {
      expect(() => { proof(plant(surface, `fake activity ${value}`)); }).toThrow(`sentinel leak on ${surface}`);
    }
    const leak = releasedMessage(`Zelda, 12 Test St ${value}`);
    expect(() => { proof({ ...got, captures: [...got.captures, leak] }); }).toThrow("sentinel leak on businessMessage");
  }
  expect(() => { proof(plant("jobCard", "fake activity 555-0198")); }).not.toThrow();
});

test("PRIV-020 partial name forms fail on every pre-release surface", () => {
  for (const surface of SURFACES) {
    for (const value of ["Zelda", "zelda", "Canary22", "Canary22, Zelda", "Hi ZELDA!"]) {
      expect(() => { proof(plant(surface, `fake activity ${value}`)); }).toThrow(`sentinel leak on ${surface}`);
    }
  }
  expect(() => { proof(plant("jobCard", "fake activity Zeld")); }).not.toThrow();
});

test("PRIV-020 street line alone fails on pre-release surfaces, allowed only once released", () => {
  const vault: Sentinel = { ...fake, address: "12 Test St, Fakeville, AZ 86400" };
  const got: Observed = { ...observed(), vault, captures: plant("jobCard", "fake activity 12 Test St").captures };
  expect(() => { proveJourney(vault, run, expected(), got); }).toThrow("sentinel leak on jobCard");
  const clean: Observed = { ...observed(), vault };
  expect(() => { proveJourney(vault, run, expected(), clean); }).not.toThrow();
  const released = releasedMessage("Zelda, 12 Test St, Fakeville, AZ 86400");
  expect(() => { proveJourney(vault, run, expected(), { ...clean, captures: [...clean.captures, released] }); }).not.toThrow();
});

test("PRIV-020 fixture needs a distinct given name and surname of minimum length", () => {
  for (const name of ["Zelda", "Zel Canary22", "Zelda Zelda", "Zelda Test"]) {
    const vault: Sentinel = { ...fake, name };
    expect(() => { proveJourney(vault, run, expected(), { ...observed(), vault }); }).toThrow("invalid fake fixture");
  }
});

test("M04 exact notice recipient and transition audit are required", () => {
  const got = observed();
  expect(() => { proof({ ...got, notices: [] }); }).toThrow("notice mismatch");
  expect(() => { proof({ ...got, notices: [{ kind: "fake-notice", recipient: "wrong-recipient" }] }); }).toThrow("notice mismatch");
  expect(() => { proof({ ...got, audits: [] }); }).toThrow("audit mismatch");
  expect(() => { proof({ ...got, audits: [{ action: "fake-transition", subject: "fake-pick", transition: "declined" }] }); }).toThrow("audit mismatch");
  expect(() => { proof({ ...got, releases: [] }); }).toThrow("release mismatch");
});

test("M04 exact provider and ledger charge, refund, duplicate and zero controls", () => {
  const got = observed();
  expect(() => { proof({ ...got, provider: [] }); }).toThrow("provider mismatch");
  expect(() => { proof({ ...got, ledger: [] }); }).toThrow("ledger mismatch");
  const extra = { kind: "refund" as const, cents: 7500, reference: "fake-refund" };
  expect(() => { proof({ ...got, provider: [...got.provider, extra] }); }).toThrow("provider mismatch");
  expect(() => { proof({ ...got, ledger: [...got.ledger, ...got.ledger] }); }).toThrow("ledger mismatch");
  expect(() => { proof({ ...got, provider: [{ kind: "charge", cents: 7499, reference: "fake-pi-22" }] }); }).toThrow("provider mismatch");
  for (const outcome of ["waived", "declined", "notReached"] as const) {
    const want = expected(outcome);
    const zero = observed(want);
    expect(() => { proof({ ...zero, provider: got.provider }, want); }).toThrow("provider mismatch");
    expect(() => { proof({ ...zero, audits: [] }, want); }).toThrow("audit mismatch");
  }
});

test("M04 bounded scratch range reads exact bytes, rejects missing and truncation", () => {
  const dir = mkdtempSync(join(tmpdir(), "fake-proof-"));
  try {
    const path = join(dir, "capture.log");
    writeFileSync(path, "old|fake activity|new");
    expect(readCapture(path, 4, 17, 13)).toBe("fake activity");
    expect(() => readCapture(path, 4, 18, 13)).toThrow("invalid capture range");
    expect(() => readCapture(path, 4, 100, 100)).toThrow("truncated capture");
    expect(() => readCapture(join(dir, "absent"), 0, 1, 1)).toThrow();
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

/** Make the suite's plain web binary log one real line: a wrong-CSRF post is a logged security event. */
async function webActivity(request: APIRequestContext, baseURL: string): Promise<Capture> {
  const before = logBoundary("web");
  const sent = await request.post("/b/signup/inbox", { form: { csrf: "fake-csrf" }, headers: { origin: baseURL } });
  expect(sent.status()).toBe(403);
  await expect.poll(() => logBoundary("web").end).toBeGreaterThan(before.end);
  return captureLog("web", before, "preRelease", "csrf_rejected");
}

test("M04 real per-run scratch captures each binary's own output", async ({ request, baseURL }) => {
  const runId = process.env.E2E_PROOF_RUN ?? "";
  expect(runId).toMatch(/^[0-9a-f]{32}$/);
  const startup = (["keyed-web", "worker"] as const).map((source) => {
    const now = logBoundary(source);
    const got = captureLog(source, { ...now, end: 0 }, "preRelease", "email limit setting unset");
    expect(got.end).toBe(now.end);
    return got;
  });
  for (const got of [await webActivity(request, baseURL ?? ""), ...startup]) {
    expect(got.run).toBe(runId);
    expect(got.end).toBeGreaterThan(got.start);
    const real = { ...observed(), run: runId, captures: [...observed().captures.map((row) => ({ ...row, run: runId })), got] };
    expect(() => { proveJourney(fake, runId, expected(), real); }).not.toThrow();
    const leak = { ...got, text: `${got.text}${fake.phone}`, end: got.end + fake.phone.length };
    expect(() => { proveJourney(fake, runId, expected(), { ...real, captures: [...real.captures, leak] }); }).toThrow("sentinel leak");
  }
});

test("M04 expired late charge and refund are exact, never netted", () => {
  const money = [{ kind: "charge" as const, cents: 7500, reference: "fake-late-pi" },
    { kind: "refund" as const, cents: 7500, reference: "fake-late-refund" }];
  const want: Expected = { ...expected("expired"), provider: money, ledger: money };
  const got = observed(want);
  expect(() => { proof(got, want); }).not.toThrow();
  expect(() => { proof({ ...got, provider: [] }, want); }).toThrow("provider mismatch");
  expect(() => { proof({ ...got, ledger: money.slice(0, 1) }, want); }).toThrow("ledger mismatch");
});


test("M04 provider enumeration rejects a missing continuation and duplicate cursor", async () => {
  const rows = await allProviderRows((after) => Promise.resolve(after === undefined
    ? { data: [{ id: "fake-a" }], has_more: true } : { data: [{ id: "fake-b" }], has_more: false }));
  expect(rows.map((row) => row.id)).toEqual(["fake-a", "fake-b"]);
  await expect(allProviderRows(() => Promise.resolve({ data: [], has_more: true }))).rejects.toThrow("incomplete provider");
  await expect(allProviderRows(() => Promise.resolve({ data: [{ id: "fake-a" }], has_more: true }))).rejects.toThrow("cursor");
});

test("M04 log boundary rejects missing or overflowed scratch", () => {
  const dir = mkdtempSync(join(tmpdir(), "fake-proof-boundary-"));
  const oldDir = process.env.E2E_PROOF_DIR, oldRun = process.env.E2E_PROOF_RUN;
  try {
    process.env.E2E_PROOF_DIR = dir; process.env.E2E_PROOF_RUN = run;
    expect(() => { logBoundary("worker"); }).toThrow("missing capture");
    writeFileSync(join(dir, "worker.log"), "fake activity");
    expect(logBoundary("worker").end).toBe(13);
    const first = logBoundary("worker");
    writeFileSync(join(dir, "worker.log"), "fake activity|fake job done");
    expect(captureLog("worker", first, "preRelease", "fake job done").text).toBe("|fake job done");
    expect(() => { captureLog("worker", first, "preRelease", "missing marker"); }).toThrow("expected log activity");
    writeFileSync(join(dir, "worker.log.incomplete"), "");
    expect(() => { logBoundary("worker"); }).toThrow("truncated capture");
  } finally {
    if (oldDir === undefined) delete process.env.E2E_PROOF_DIR; else process.env.E2E_PROOF_DIR = oldDir;
    if (oldRun === undefined) delete process.env.E2E_PROOF_RUN; else process.env.E2E_PROOF_RUN = oldRun;
    rmSync(dir, { recursive: true, force: true });
  }
});

test("D-6873 chance: a request-log timestamp's nanoseconds holding the 7 digits is not a leak", () => {
  // ops.offdb_stream request rows in core.task.payload carry a 9-digit nanosecond fraction (app/ops/src/api.rs:112).
  const row = `COPY core.task (id, kind, payload) FROM stdin;\n762\tops.offdb_stream\t{"at": "2026-12-10T10:39:30.555019931Z", "route": "unmatched", "status": 200, "stream": "request"}\n\\.\n`;
  expect(() => { proof(plant("database", `fake activity\n${row}`)); }).not.toThrow();
  const hex = Buffer.from("5550199").toString("hex");
  for (const value of ["5550199", "555-0199", "\t5550199\t", "x5550199y", hex, "85550199", "285550199"]) {
    expect(() => { proof(plant("database", `fake activity\n${row}${value}`)); }).toThrow("sentinel leak on database");
  }
});
