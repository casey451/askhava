/// <reference types="node" />
// T967; TD-PRIV-02, PRIV-005/006/016/017/019/020/028; D-3891, D-3892, D-6334.
// Fake data only. Test-only capture and scan contracts. Never print a capture, destination or token.
import { spawnSync } from "node:child_process";
import { appendFileSync, existsSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, statSync, truncateSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import type { Browser, Page } from "@playwright/test";
import type { Control, SentEmail, SentText } from "./fixtures";
import { captureLog, logBoundary, LOG_LIMIT, LOG_SOURCES, type LogSource } from "./journey_proof";
import type { SeedContact } from "./keyed";
const MAX_DUMP = 128 * 1024 * 1024;
export type Field = "first" | "last" | "phone" | "email" | "address";
export interface Canary { first: string; last: string; phone: string; email: string; address: string }
export type Phase = "pre-release" | "closing";
export type JourneyName = "J1" | "J2" | "J3" | "J4";
export type Role = "homeowner" | "business" | "owner" | "none";
export type Surface = "card" | "dashboard" | "sms" | "email" | "homeowner-view" | "owner-view" | "released-view";
export const FIELDS: readonly Field[] = ["first", "last", "phone", "email", "address"];
/** Generic, non-value-bearing assertion: Playwright must not print a secret or a canary. */
export function requireThat(value: unknown, reason: string): asserts value {
  if (!value) throw new Error(`TD-PRIV-02: ${reason}`);
}
/** Use distinct fictional contacts for each journey and each seeded homeowner. */
export function canaries(journey: JourneyName): readonly Canary[] {
  // Invented names and streets, at least 7 letters with a rare "q"/"x" pair, so no run of English words or 8 random base64 chars forms one (D-6906).
  const data: Record<JourneyName, readonly [string, string, number, string][]> = {
    J1: [["Zuleiqa", "Brixvold", 148, "12 Sentinel Quixvale Lane"]],
    J2: [["Zinqara", "Quorvex", 149, "23 Sentinel Brixmoor Way"], ["Zorqvina", "Jaxtrevo", 150, "24 Sentinel Brixmoor Way"]],
    J3: [["Zelqira", "Vexbrund", 153, "31 Sentinel Qorvane Court"], ["Zavqenna", "Quixmoor", 154, "32 Sentinel Qorvane Court"], ["Zeliqve", "Draxquin", 155, "33 Sentinel Qorvane Court"], ["Zamqira", "Snoqvell", 156, "34 Sentinel Qorvane Court"], ["Zorqana", "Strixvane", 158, "35 Sentinel Qorvane Court"]],
    // Retained IMPL-BM assignments; T970 must reconcile the reservation of the final three.
    J4: [["Zarqina", "Hexquorn", 159, "41 Sentinel Vexmira Road"], ["Zolqena", "Plovqart", 160, "42 Sentinel Vexmira Road"], ["Zamqora", "Kesvrix", 161, "43 Sentinel Vexmira Road"], ["Zanqeta", "Orixqel", 162, "44 Sentinel Vexmira Road"]],
  };
  return data[journey].map(([first, last, digits, address]) => ({ first, last, phone: `+19285550${String(digits)}`, email: `${first.toLowerCase()}.${last.toLowerCase()}@example.invalid`, address }));
}
/** Normalize punctuation and split JSON/HTML/SQL fields without folding into a different alphabet. */
function compact(text: string): string {
  return text.toLowerCase().replace(/[^a-z0-9]/g, "");
}
/** Decode common escaped forms without an unbounded recursive expansion. */
function decoded(text: string): string {
  return text.replace(/%([0-9a-f]{2})/gi, (_, hex: string) => String.fromCharCode(Number.parseInt(hex, 16)))
    .replace(/\\u([0-9a-f]{4})/gi, (_, hex: string) => String.fromCharCode(Number.parseInt(hex, 16)))
    .replace(/&#(?:x([0-9a-f]{1,6})|([0-9]{1,7}));/gi, (whole: string, hex: string | undefined, dec: string | undefined) => {
      const code = hex === undefined ? Number(dec) : Number.parseInt(hex, 16);
      return code <= 0x10ffff ? String.fromCodePoint(code) : whole;
    });
}
/** The invented street word ("Quixvale"); it is in every partial, abbreviated or field-split spelling of the street (D-6907). */
function streetWord(address: string): string {
  const word = address.split(" ").find((part) => /[qx]/i.test(part) && part.length >= 7);
  requireThat(word !== undefined, "canary address has no distinctive street word");
  return word;
}
/** Needle variants matched on the stripped text too: the full value, a phone's 10-digit form, an address's street word. */
function variants(c: Canary, field: Field): string[] {
  const value = c[field];
  if (field === "phone") return [value, value.slice(-10)];
  if (field === "address") return [value, streetWord(value)];
  return [value];
}
/** Partial scrub leftovers of an address: abbreviated suffix, no house number, number after the street, structured fields. */
function addressProbes(address: string): string[] {
  const [number, ...rest] = address.split(" ");
  const suffix = rest.pop();
  requireThat(number !== undefined && suffix !== undefined, "canary address needs a number and a street");
  const street = [...rest, suffix].join(" ");
  const short = [number, ...rest].join(" ");
  return [`${short} ${suffix.charAt(0)}${suffix.charAt(suffix.length - 1)}`, short, street,
    `the house on ${streetWord(address)} ${suffix}, ${number}`, JSON.stringify({ number, city: "Lake Havasu City", street })];
}
/** 7-digit local phone form, only on the decoded text with digit boundaries and at most 3 spaces, no-break spaces, dots, hyphens, dashes or a ")" between (never tab/newline), so joined timestamps or columns never match. */
function localPhone(phone: string): RegExp {
  const local = phone.slice(-7);
  return new RegExp(`(?<!\\d)${local.slice(0, 3)}[ \\u00a0.)\\-\\u2010-\\u2015]{0,3}${local.slice(3)}(?!\\d)`);
}
/** Base64 and base64url spellings of a value at byte offsets 0, 1 and 2, minus the characters shared with neighbouring bytes. */
function base64Forms(value: string): string[] {
  const bytes = Buffer.from(value);
  // 7 bytes keep every form at least 8 characters, so random base64 matches by chance about once in 64^8.
  requireThat(bytes.length >= 7, "canary field too short for a base64 search");
  const forms = [0, 1, 2].map((offset) => {
    const encoded = Buffer.concat([Buffer.alloc(offset), bytes]).toString("base64");
    return encoded.slice(Math.ceil((8 * offset) / 6), Math.floor((8 * (offset + bytes.length)) / 6));
  });
  return [...new Set(forms.flatMap((form) => [form, form.replace(/\+/g, "-").replace(/\//g, "_")]))];
}
/** Prepare each bounded capture once; controls scan a representative slice, not a second full dump. */
function spellings(raw: string): { text: string; lower: string; normalized: string } {
  const text = decoded(decoded(raw));
  // Separators and markup between field fragments must not hide a leak.
  const joined = text.replace(/<[^>\n]{0,512}>/g, "").replace(/"[a-zA-Z0-9_]{1,64}"\s*:/g, "");
  return { text, lower: text.toLowerCase(), normalized: compact(joined) };
}
/** Detect a single field in an original or commonly encoded/split representation. */
function containsField(capture: ReturnType<typeof spellings>, plain: string): boolean {
  return [plain, plain.toLowerCase(), plain.toUpperCase()].some((value) => {
    const hex = Buffer.from(value).toString("hex");
    return capture.lower.includes(value.toLowerCase()) || capture.normalized.includes(compact(value))
      || capture.lower.includes(hex) || capture.normalized.includes(hex) || base64Forms(value).some((form) => capture.text.includes(form));
  });
}
/** PRIV-005/016: one canary field in any spelling, including the phone's local form. */
function leaks(capture: ReturnType<typeof spellings>, c: Canary, field: Field): boolean {
  return variants(c, field).some((needle) => containsField(capture, needle)) || (field === "phone" && localPhone(c.phone).test(capture.text));
}
/** Fail on any contact field in a forbidden surface, with no values in the error. */
export function clean(text: string, fixtures: readonly Canary[]): boolean {
  requireThat(text.trim().length > 0 && Buffer.byteLength(text) <= MAX_DUMP, "empty or oversized scan");
  requireThat(fixtures.length > 0, "no sentinel fixtures");
  const capture = spellings(text);
  return fixtures.every((c) => FIELDS.every((field) => !leaks(capture, c, field)));
}
/** Real page copy, including the phrases that joined into earlier short surnames (D-6906). */
const HARMLESS_COPY = ["kitchen faucet leaks", "Paused over 2 weeks?", "whether one", "wrench", "dovetail", "Clark street"];
const APP_DIR = join(import.meta.dirname, "..", "..", "app");
let copyCorpus: ReturnType<typeof spellings> | undefined;
const copyChecked = new Set<string>();
/** Harmless contrast: every served template and message file is clean for these canaries; checked once per fixture set. */
function pageCopyControl(fixtures: readonly Canary[], surface: string): void {
  const key = fixtures.map((c) => c.email).join(",");
  if (copyChecked.has(key)) return;
  if (copyCorpus === undefined) {
    const dirs = readdirSync(APP_DIR).map((crate) => join(APP_DIR, crate, "templates")).filter((dir) => existsSync(dir));
    const files = dirs.flatMap((dir) => readdirSync(dir, { recursive: true, encoding: "utf8" }).map((name) => join(dir, name)));
    const copy = files.filter((file) => /\.(html|json|txt)$/.test(file)).map((file) => readFileSync(file, "utf8")).join("\n");
    requireThat(copy.length > 100_000, "page copy control found no templates");
    copyCorpus = spellings(copy);
  }
  const corpus = copyCorpus;
  for (const c of fixtures) for (const field of FIELDS) requireThat(!leaks(corpus, c, field), `${surface}: harmless page copy ${field} contrast`);
  copyChecked.add(key);
}
/** A literal, encoded, split and harmless control for every field in every actual scan. */
export function scan(text: string, fixtures: readonly Canary[], surface: string): void {
  requireThat(text.trim().length > 0 && Buffer.byteLength(text) <= MAX_DUMP && fixtures.length > 0, `${surface}: missing or oversized capture`);
  pageCopyControl(fixtures, surface);
  const captured = spellings(text);
  for (const c of fixtures) for (const field of FIELDS) {
    requireThat(!leaks(captured, c, field), `${surface}: forbidden ${field}`);
  }
  // Use an actual capture slice as the context; this avoids hundreds of full dump copies.
  const sample = text.slice(0, 4096);
  for (const c of fixtures) for (const field of FIELDS) {
    const plain = c[field];
    const middle = Math.ceil(plain.length / 2);
    const probes = [plain, plain.toUpperCase(), encodeURIComponent(plain), Array.from(plain, (char) => `&#${String(char.charCodeAt(0))};`).join(""), Buffer.from(plain).toString("hex"), Buffer.from(plain).toString("base64"), Buffer.from(JSON.stringify({ to: plain })).toString("base64"), Buffer.from(`??${plain}`).toString("base64url"), Array.from(plain).join(" | "), JSON.stringify({ a: plain.slice(0, middle), b: plain.slice(middle) })];
    // The JSON probe puts the value at base64 offset 1 (7-byte prefix), the "??" probe at offset 2 in base64url.
    if (field === "address") probes.push(...addressProbes(plain));
    if (field === "phone") probes.push(`${plain.slice(-7, -4)}-${plain.slice(-4)}`, `(${plain.slice(-7, -4)}) ${plain.slice(-4)}`, `${plain.slice(-7, -4)} \u2013 ${plain.slice(-4)}`, `${plain.slice(-7, -4)}\u00a0${plain.slice(-4)}`);
    for (const probe of probes) requireThat(leaks(spellings(`${sample}\n${probe}`), c, field), `${surface}: planted ${field} leak missed`);
    const local = c.phone.slice(-7);
    // Timestamps whose digits join into the local phone form once punctuation is stripped.
    for (const harmless of [...HARMLESS_COPY, `1${local.slice(0, 1)}:${local.slice(1, 3)}:${local.slice(3, 5)}.${local.slice(5)}123+00`, `1${local.slice(0, 1)}:${local.slice(1, 3)}\t${local.slice(3, 5)}.${local.slice(5)}`]) {
      requireThat(!leaks(spellings(`${sample}\n${harmless}`), c, field), `${surface}: harmless ${field} contrast`);
    }
  }
}
/** Full data-only dump, including encrypted vault columns; no table/recipient exclusion. */
export function databaseDump(): string {
  const url = process.env.DATABASE_URL;
  requireThat(url !== undefined && url.length > 0, "database URL absent");
  const result = spawnSync("pg_dump", [url, "--data-only", "--no-owner", "--no-privileges"], {
    encoding: "utf8", maxBuffer: MAX_DUMP, timeout: 60_000,
  });
  requireThat(result.status === 0 && result.error === undefined && result.signal === null, "database dump failed or truncated");
  requireThat(result.stdout.includes("COPY ") && result.stdout.includes("\n\\.\n"), "database dump contains no data sections");
  return result.stdout;
}
interface ProcessMark {
  role: LogSource; pid: number; inode: number; boundary: ReturnType<typeof logBoundary>;
}
/** Identity is written by the existing T955 tee of the actual app child. */
function processMark(role: LogSource): ProcessMark {
  const boundary = logBoundary(role);
  let raw: unknown;
  try { raw = JSON.parse(readFileSync(`${boundary.path}.identity`, "utf8")) as unknown; }
  catch { throw new Error("TD-PRIV-02: unreadable process identity"); }
  requireThat(raw !== null && typeof raw === "object", "invalid process identity");
  const identity = raw as { role?: unknown; pid?: unknown; run?: unknown };
  requireThat(identity.role === role && identity.run === boundary.run && typeof identity.pid === "number" && Number.isSafeInteger(identity.pid) && identity.pid > 0, "wrong process identity");
  try { process.kill(identity.pid, 0); } catch { throw new Error("TD-PRIV-02: captured process not alive"); }
  const stat = statSync(boundary.path);
  requireThat(stat.isFile() && stat.size >= boundary.end, "invalid log file");
  return { role, pid: identity.pid, inode: stat.ino, boundary };
}
export function processMarks(): ProcessMark[] {
  const marks = LOG_SOURCES.map(processMark);
  requireThat(new Set(marks.map((m) => m.pid)).size === marks.length, "duplicate process identity");
  return marks;
}
/**
 * Scan every process's bytes since its mark (TD-PRIV-02). After the identity check, a process with no
 * new bytes is skipped and not observed, whichever role (D-6982: keyed-web writes nothing inside web
 * request spans, the worker only when a task runs); grown bytes are captured, checked and observed.
 */
function scanProcesses(marks: readonly ProcessMark[], fixtures: readonly Canary[], phase: Phase): LogSource[] {
  const observed: LogSource[] = [];
  for (const mark of marks) {
    const current = processMark(mark.role);
    requireThat(current.pid === mark.pid && current.inode === mark.inode && current.boundary.run === mark.boundary.run && current.boundary.end >= mark.boundary.end, "capture replaced or truncated");
    if (current.boundary.end === mark.boundary.end) continue;
    // JSON log shape is only a transport activity marker; journey-specific activity remains required by the core proofs.
    const captured = captureLog(mark.role, mark.boundary, phase === "closing" ? "postRelease" : "preRelease", '"level"');
    const after = processMark(mark.role);
    requireThat(after.pid === mark.pid && after.inode === mark.inode && after.boundary.run === mark.boundary.run && after.boundary.end >= captured.end, "capture changed during read");
    requireThat(captured.text.endsWith("\n"), "partial log line");
    scan(captured.text, fixtures, mark.role);
    // Do not move beyond bytes actually checked.
    mark.boundary = { ...mark.boundary, end: captured.end };
    observed.push(mark.role);
  }
  return observed;
}
/** Journey floor (D-6982): the worker log was captured at some checkpoint; none for web or keyed-web (D-6923, T958). */
function requireWorkerObserved(observed: ReadonlySet<LogSource>): void {
  requireThat(observed.has("worker"), "worker log never captured in journey");
}
/** Convert the distinct fake fixture into the existing sealed precondition shape. */
export function seedContact(c: Canary, withEmail = true): SeedContact {
  return { name: `${c.first} ${c.last}`, phone: c.phone, address: c.address, ...(withEmail ? { email: c.email } : {}) };
}
export function fixtureAt(fixtures: readonly Canary[], i: number): Canary {
  const c = fixtures[i];
  requireThat(c !== undefined, "missing distinct sentinel fixture");
  return c;
}
/** A surface observation, captured from the actual served page or provider record. */
export interface RecordSeen { id: string; surface: Surface; recipients: readonly string[]; text: string; job?: string; actorId?: string }
/** Expected independently from journey steps/templates, not generated by mapping captured output. */
export interface RecordWanted {
  id: string; surface: Surface; job: string; actor: Role; actorId: string;
  recipients: readonly string[]; contentMarker: string;
  /** Actual outbox identity, resolved from a known expected message key after delivery. */
  outbox?: { key: string; template: string; recipientId: string; subjectIds: readonly string[] };
  disclosure?: { fixture: number; field: Field; literal: string; proof: "own-record" | "callback-alert" | "help-request" | "released-pick" | "homeowner-delivery"; exactText: string }[];
}
export interface Checkpoint {
  phase: Phase;
  /** The serving web binary, kept for T958's positive per-checkpoint capture; no scan reads it (D-6982). */
  activeWeb: "web" | "keyed-web";
  /** Jobs at the actual no-release boundary; closing has none. */
  pendingJobs: readonly string[];
  /** Stable actual job IDs with authorized readback of each fake field. */
  contacts: readonly { fixture: number; contact: string; job: string; authorizedReadback: Partial<Canary>; absent?: readonly Field[] }[];
  /** Captured pages including pre-release card, dashboard and authorized views as applicable. */
  pages: readonly RecordSeen[];
  expected: readonly RecordWanted[];
  /** Positive release proofs read from the actual DB, not synthesized by this helper. */
  releases: readonly { pick: string; job: string; business: string; basis: "paid" | "no_fee"; confirmed: boolean; sharedEmail: boolean }[];
}
/** Exact inventory comparison without echoing IDs or recipient values. */
export function sameInventory(actual: readonly string[], expected: readonly string[]): boolean {
  const sorted = [...expected].sort();
  return actual.length === expected.length && [...actual].sort().every((id, i) => id === sorted[i]);
}
/** Read-only fixed query with validated UUID/opaque ID inputs; never print SQL or result. */
export function dbRows(sql: string, variables: readonly [string, string][]): string {
  const url = process.env.DATABASE_URL;
  requireThat(url !== undefined && url.length > 0, "database URL absent");
  for (const [name, value] of variables) requireThat(/^[a-z_]+$/.test(name) && /^[A-Za-z0-9_.,:-]{1,2048}$/.test(value), "invalid evidence query argument");
  const statement = sql.trim().replace(/;$/, "");
  requireThat(/^SELECT\b/i.test(statement) && !/[;\\]/.test(statement), "expected single fixed SELECT");
  requireThat(new Set(variables.map(([name]) => name)).size === variables.length, "duplicate query variable");
  const args = variables.flatMap(([name, value]) => ["-v", `${name}=${value}`]);
  // psql substitutes :'var' safely when SQL is provided over stdin rather than -c.
  const result = spawnSync("psql", [url, "-X", "-qAt", "-v", "ON_ERROR_STOP=1", ...args], {
    input: `BEGIN READ ONLY;\n${statement};\nCOMMIT;`, encoding: "utf8", timeout: 30_000, maxBuffer: 1024 * 1024,
  });
  requireThat(result.status === 0 && result.error === undefined && result.signal === null, "read-only evidence query failed");
  return result.stdout.trim();
}

/** Canonical provider record includes every destination and all text/HTML, not just a body. */
function smsRecord(message: SentText): RecordSeen {
  return { id: message.sid, surface: "sms", recipients: [message.to], text: JSON.stringify(message) };
}
/** Canonical provider record includes all recipients and both MIME alternatives. */
function emailRecord(message: SentEmail): RecordSeen {
  return { id: message.id, surface: "email", recipients: message.to, text: JSON.stringify(message) };
}
/** Include every new provider record; never exclude a destination wholesale or rely on array order. */
function delta<T extends { id: string }>(baseline: readonly T[], current: readonly T[]): T[] {
  requireThat(new Set(current.map((m) => m.id)).size === current.length, "duplicate provider ID");
  requireThat(baseline.every((m) => current.some((n) => n.id === m.id && JSON.stringify(n) === JSON.stringify(m))), "provider history lost or changed");
  const old = new Set(baseline.map((m) => m.id));
  return current.filter((m) => !old.has(m.id));
}
/** Full carrier inventory from the actual stand-ins, with stable provider IDs. */
async function carrier(control: Control): Promise<RecordSeen[]> {
  const [sms, email] = await Promise.all([control.sentTexts(), control.sentEmails()]);
  const records = [...sms.map(smsRecord), ...email.map(emailRecord)];
  requireThat(new Set(records.map((r) => r.id)).size === records.length && records.every((r) => r.id.length > 0), "invalid provider inventory");
  return records;
}

export interface JourneyOptions {
  page: Page; browser: Browser; control: Control; fixtures: readonly Canary[];
  checkpoint: (value: Checkpoint) => Promise<void>;
  /** Extra fail-fast scans of known forbidden surfaces; never count as a complete checkpoint. */
  observe: (phase: Phase, forbidden: readonly { surface: string; text: string }[]) => Promise<void>;
}
export type SharedJourney = (options: JourneyOptions) => Promise<void>;
/** T970 supplies the real independent inventory/persisted authorization verifier, not a per-record exception callback. */
export type CheckpointVerifier = (checkpoint: Checkpoint, actual: readonly RecordSeen[], fixtures: readonly Canary[]) => void | Promise<void>;
/** Generic inventory shape and unconditional scans. The T970 verifier owns all disclosure policy. */
function checkShape(cp: Checkpoint, actual: readonly RecordSeen[], fixtures: readonly Canary[]): void {
  requireThat(cp.contacts.length > 0 && cp.pages.length > 0 && cp.expected.length > 0, "missing checkpoint evidence");
  const records = [...cp.pages, ...actual];
  const ids = records.map((r) => r.id);
  const expected = cp.expected.map((r) => r.id);
  requireThat(ids.every((id) => id.length > 0) && new Set(ids).size === ids.length && new Set(expected).size === expected.length && sameInventory(ids, expected), "checkpoint inventory mismatch");
  for (const record of records) {
    const want = cp.expected.find((r) => r.id === record.id);
    requireThat(want?.surface === record.surface && sameInventory(record.recipients, want.recipients), "checkpoint surface or recipient mismatch");
    requireThat(want.contentMarker.length > 0 && record.text.includes(want.contentMarker), "expected content marker missing");
    if (record.surface !== "sms" && record.surface !== "email") requireThat(record.job === want.job && record.actorId === want.actorId, "checkpoint page actor or job mismatch");
    // Mechanical masking is not authorization. The required T970 verifier must prove every exception.
    let remainder = record.text;
    for (const item of want.disclosure ?? []) {
      const fixture = fixtures[item.fixture];
      requireThat(fixture?.[item.field] === item.literal && item.exactText === record.text && remainder.includes(item.literal), "invalid exact disclosure evidence");
      remainder = remainder.replace(item.literal, "[authorized field]");
    }
    scan(remainder, fixtures, record.surface);
  }
  for (const c of cp.contacts) {
    const fixture = fixtures[c.fixture];
    requireThat(fixture !== undefined && c.job.length > 0 && c.contact.length > 0, "missing fixture linkage");
    requireThat(FIELDS.every((f) => (c.absent ?? []).includes(f) ? c.authorizedReadback[f] === undefined : c.authorizedReadback[f] === fixture[f]), "fixture readback mismatch");
  }
}
/** Capture real evidence around a shared journey. Absence of T970 integration can never pass. */
export async function runSentinel(name: JourneyName, page: Page, browser: Browser, control: Control, journey: SharedJourney, verify?: CheckpointVerifier): Promise<void> {
  const fixtures = canaries(name);
  const initial = await carrier(control);
  const marks = processMarks(), preliminaryMarks = processMarks();
  const pre = new Map<string, { contact: string; fixture: number }>();
  const observedRoles = new Set<LogSource>();
  let closed = false, busy = false as boolean, failed = false as boolean;
  let closingCarrier: readonly RecordSeen[] = [];
  // Even if a journey catches a rejection, or starts overlapping calls, closure must fail.
  const guarded = async (action: () => Promise<void>): Promise<void> => {
    if (busy || closed || failed) { failed = true; throw new Error("TD-PRIV-02: checkpoint lifecycle invalid"); }
    busy = true;
    try { await action(); } catch (error) { failed = true; throw error; }
    finally { busy = false; }
  };
  await journey({ page, browser, control, fixtures, observe: (phase, forbidden) => guarded(() => {
    for (const entry of forbidden) scan(entry.text, fixtures, entry.surface);
    scan(databaseDump(), fixtures, `database ${phase}`);
    scanProcesses(preliminaryMarks, fixtures, phase);
    return Promise.resolve();
  }), checkpoint: (cp) => guarded(async () => {
    requireThat(verify !== undefined, "strict inventory verifier not installed (T970)");
    const jobs = cp.contacts.map((c) => c.job);
    requireThat(new Set(jobs).size === jobs.length, "duplicate checkpoint job");
    if (cp.phase === "pre-release") {
      requireThat(cp.pendingJobs.length > 0 && new Set(cp.pendingJobs).size === cp.pendingJobs.length, "missing or duplicate pending job");
      for (const job of cp.pendingJobs) {
        const c = cp.contacts.find((row) => row.job === job), prior = pre.get(job);
        requireThat(c !== undefined && (prior === undefined || (prior.contact === c.contact && prior.fixture === c.fixture)), "pending job linkage changed");
      }
    } else {
      requireThat(pre.size > 0 && cp.pendingJobs.length === 0 && sameInventory(jobs, Array.from(pre.keys())), "closing job inventory differs from pre-release");
      requireThat(cp.contacts.every((c) => { const prior = pre.get(c.job); return prior?.contact === c.contact && prior.fixture === c.fixture; }), "closing job linkage changed");
      requireThat(new Set(cp.contacts.map((c) => c.fixture)).size === fixtures.length, "closing fixture inventory incomplete");
    }
    const actual = delta(initial, await carrier(control));
    checkShape(cp, actual, fixtures);
    await verify(cp, actual, fixtures);
    scan(databaseDump(), fixtures, `database ${cp.phase}`);
    for (const role of scanProcesses(marks, fixtures, cp.phase)) observedRoles.add(role);
    if (cp.phase === "closing") requireWorkerObserved(observedRoles);
    if (cp.phase === "closing") { closingCarrier = [...initial, ...actual]; closed = true; }
    else for (const c of cp.contacts) if (cp.pendingJobs.includes(c.job)) pre.set(c.job, { contact: c.contact, fixture: c.fixture });
  }) });
  requireThat(!failed && !busy && pre.size > 0 && closed, "missing or failed pre-release or closing checkpoint");
  requireThat(delta(closingCarrier, await carrier(control)).length === 0, "delivery after closing checkpoint");
  scanProcesses(marks, fixtures, "closing");
  // T958 owns Sentry and AI-input transport capture; no stub here.
}

/** Detector regression vectors run independently of the future served journey seam. */
export function detectorControls(): void {
  for (const name of ["J1", "J2", "J3", "J4"] as const) {
    const fixtures = canaries(name);
    for (const surface of ["database", "web log", "worker log", "card", "dashboard", "sms", "email", "owner view", "released view", "homeowner view"]) scan("kitchen faucet leaks", fixtures, surface);
    rejects(() => clean("", fixtures));
    rejects(() => clean("  ", fixtures));
    for (const noise of randomNoise()) requireThat(clean(noise, fixtures), "harmless random noise contrast");
  }
}
/** Deterministic 400 KB of random base64 and of random letters and digits: chance matches stay out (D-6906). */
function randomNoise(): string[] {
  let state = 0x2f6b9d1;
  const bytes = Buffer.from(Uint8Array.from({ length: 300 * 1024 }, () => {
    state = (Math.imul(state, 1103515245) + 12345) >>> 0;
    return state >>> 24;
  }));
  const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
  return [bytes.toString("base64"), Array.from(bytes, (b) => alphabet[b % alphabet.length]).join("") + Array.from(bytes.subarray(0, 100 * 1024), (b) => alphabet[(b >>> 2) % alphabet.length]).join("")];
}
/** Negative control must throw; do not leak the underlying error or captured values. */
function rejects(action: () => unknown): void {
  let rejected = false;
  try { action(); } catch { rejected = true; }
  requireThat(rejected, "negative capture control unexpectedly passed");
}
/** One control: a fresh log and identity, a mark, `change`, then a checkpoint scan (D-6982). */
function scanAfter(dir: string, role: LogSource, change: (path: string) => void): LogSource[] {
  const path = join(dir, `${role}.log`);
  writeFileSync(path, '{"level":"INFO","message":"start"}\n');
  writeFileSync(`${path}.identity`, JSON.stringify({ role, pid: process.pid, run: "control" }));
  const mark = processMark(role);
  change(path);
  const observed = scanProcesses([mark], canaries("J2"), "pre-release");
  requireThat(mark.boundary.end === statSync(path).size, "scan mark not at checked end");
  return observed;
}
/** D-6982 controls: idle logs pass unobserved; grown bytes are checked; identity and journey floor hold. */
function logScanControls(dir: string): void {
  const grow = (bytes: string) => (path: string): void => { appendFileSync(path, bytes); };
  const leak = fixtureAt(canaries("J2"), 0).phone;
  requireThat(scanAfter(dir, "worker", () => undefined).length === 0 && scanAfter(dir, "keyed-web", () => undefined).length === 0, "idle log control");
  requireThat(scanAfter(dir, "worker", grow('{"level":"INFO","message":"kitchen faucet"}\n')).join() === "worker", "grown log control");
  rejects(() => scanAfter(dir, "keyed-web", grow(`{"level":"INFO","message":"${leak}"}\n`)));
  rejects(() => scanAfter(dir, "worker", grow("kitchen faucet\n")));
  rejects(() => scanAfter(dir, "worker", grow('{"level":"INFO"}')));
  rejects(() => scanAfter(dir, "worker", (path) => { writeFileSync(`${path}.new`, "{\"level\":\"INFO\"}\n".repeat(4)); renameSync(`${path}.new`, path); }));
  rejects(() => scanAfter(dir, "worker", (path) => { truncateSync(path, 1); }));
  rejects(() => scanAfter(dir, "worker", (path) => { writeFileSync(`${path}.identity`, JSON.stringify({ role: "worker", pid: process.ppid, run: "control" })); appendFileSync(path, '{"level":"INFO"}\n'); }));
  requireWorkerObserved(new Set(["worker"]));
  rejects(() => { requireWorkerObserved(new Set(["web", "keyed-web"])); });
}
/** Exercise T955's real boundary and capture API against a disposable file, not a second tee. */
export function captureControls(): void {
  const dir = mkdtempSync(join(tmpdir(), "sentinel-controls-"));
  const previous = { dir: process.env.E2E_PROOF_DIR, run: process.env.E2E_PROOF_RUN };
  const path = join(dir, "worker.log");
  try {
    process.env.E2E_PROOF_DIR = dir; process.env.E2E_PROOF_RUN = "control";
    writeFileSync(path, "");
    writeFileSync(`${path}.identity`, JSON.stringify({ role: "worker", pid: process.pid, run: "control" }));
    const mark = processMark("worker");
    rejects(() => captureLog("worker", mark.boundary, "preRelease", "ready"));
    writeFileSync(path, '{"level":"INFO","message":"ready"}\n');
    scan(captureLog("worker", mark.boundary, "preRelease", "ready").text, canaries("J2"), "unit capture");
    rejects(() => captureLog("worker", { ...mark.boundary, run: "foreign" }, "preRelease", "ready"));
    rejects(() => captureLog("worker", { ...mark.boundary, end: LOG_LIMIT }, "preRelease", "ready"));
    writeFileSync(`${path}.identity`, JSON.stringify({ role: "web", pid: process.pid, run: "control" }));
    rejects(() => processMark("worker"));
    writeFileSync(`${path}.identity`, JSON.stringify({ role: "worker", pid: process.pid, run: "control" }));
    logScanControls(dir);
    truncateSync(path, LOG_LIMIT + 1);
    rejects(() => logBoundary("worker"));
    truncateSync(path, 0);
    writeFileSync(`${path}.incomplete`, "");
    requireThat(existsSync(`${path}.incomplete`), "missing overflow marker control");
    rejects(() => logBoundary("worker"));
  } finally {
    if (previous.dir === undefined) delete process.env.E2E_PROOF_DIR; else process.env.E2E_PROOF_DIR = previous.dir;
    if (previous.run === undefined) delete process.env.E2E_PROOF_RUN; else process.env.E2E_PROOF_RUN = previous.run;
    rmSync(dir, { recursive: true, force: true });
  }
}
