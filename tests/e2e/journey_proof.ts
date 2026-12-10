/// <reference types="node" />
// T955, D-6333 M04; TD-PRIV-02 (partial), J1/J2/J4. Fake data only.
// Pure proof boundary: callers must collect real scoped evidence, not fabricate rows.
// Downstream journeys must supply real vault, DB, notice, provider, ledger and transition observations.
// Sentry envelopes and AI input are expressly deferred to T958.
import { join } from "node:path";
import { closeSync, existsSync, fstatSync, openSync, readSync, statSync } from "node:fs";

export const SURFACES = ["database", "webLog", "workerLog", "jobCard", "businessMessage"] as const;
export type Surface = typeof SURFACES[number];
export type Stage = "preRelease" | "postRelease";
export type Outcome = "paid" | "waived" | "declined" | "expired" | "notReached";
export interface Sentinel { name: string; phone: string; address: string; email?: string }
export interface Capture {
  surface: Surface; stage: Stage; run: string; start: number; end: number;
  complete: boolean; text: string; observedActivity: boolean; authorizedRelease: boolean; recipient?: string;
}
export interface Notice { kind: string; recipient: string }
export interface Money { kind: "charge" | "refund"; cents: number; reference: string }
export interface Audit { action: string; subject: string; transition: string }
export interface Expected {
  outcome: Outcome; notices: readonly Notice[]; provider: readonly Money[];
  ledger: readonly Money[]; releases: readonly string[]; audits: readonly Audit[];
}
export interface Observed extends Expected { run: string; vault: Sentinel; captures: readonly Capture[] }

/** Throw a metadata-only failure, never a captured value or contact detail. */
function requireProof(condition: boolean, reason: string): void {
  if (!condition) throw new Error(`journey proof: ${reason}`);
}

/** Read exactly the announced byte range from a bounded scratch capture. */
export function readCapture(path: string, start: number, end: number, limit: number): string {
  requireProof(Number.isSafeInteger(start) && Number.isSafeInteger(end) && Number.isSafeInteger(limit)
    && start >= 0 && end >= start && limit > 0 && end - start <= limit, "invalid capture range");
  let fd: number;
  try { fd = openSync(path, "r"); } catch { throw new Error("journey proof: missing capture"); }
  try {
    requireProof(fstatSync(fd).size >= end, "truncated capture");
    const bytes = Buffer.alloc(end - start);
    let offset = 0;
    while (offset < bytes.length) {
      const count = readSync(fd, bytes, offset, bytes.length - offset, start + offset);
      requireProof(count > 0, "truncated capture");
      offset += count;
    }
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } finally {
    closeSync(fd);
  }
}

/** Minimum folded length of a name part or street line scanned on its own. */
const PART_MIN = 4;

/**
 * PRIV-020: split a fake-only sentinel into fields never shared (surname, full name, phone, email)
 * and fields a paid release may carry to the picked business (given name, address, street line).
 * Each name part and the street line is its own sentinel, so partial leaks are caught.
 */
function sentinelFields(fake: Sentinel): { never: string[]; releasable: string[] } {
  const parts = fake.name.split(/[\s,]+/).filter((part) => part.length > 0);
  const [given = "", ...family] = parts;
  const street = (fake.address.split(",")[0] ?? "").trim();
  requireProof(/^\+192855501\d{2}$/.test(fake.phone) && parts.length >= 2
    && parts.every((part) => compact(part).length >= PART_MIN) && new Set(parts.map(compact)).size === parts.length
    && compact(street).length >= PART_MIN && (fake.email === undefined || fake.email.endsWith("@example.invalid"))
    && family.every((part) => !compact(given).includes(compact(part)) && !compact(fake.address).includes(compact(part))),
  "invalid fake fixture");
  const never = [fake.name, ...family, fake.phone];
  if (fake.email !== undefined) never.push(fake.email);
  return { never, releasable: [given, fake.address, street] };
}

/** Common 11- and 10-digit renderings of a fake E.164 phone (the folded match covers other separators). */
function phoneForms(phone: string): string[] {
  const local = phone.slice(2);
  const area = local.slice(0, 3), prefix = local.slice(3, 6), end = local.slice(6);
  return [local, `1${local}`, `${area}-${prefix}-${end}`, `(${area}) ${prefix}-${end}`, `+1 ${area} ${prefix} ${end}`,
    `${area} ${prefix} ${end}`, `${area}.${prefix}.${end}`, `1-${area}-${prefix}-${end}`];
}
/**
 * The separated 7-digit renderings of a fake E.164 phone (no area code); plain matches keep the literal separator (D-6875).
 * The bare 7 digits are matched only on digit boundaries, per value, by `sevenDigitsAt`: a plain substring match also
 * hit chance digit runs, such as the 9-digit nanoseconds of every request-log row in `core.task` (Ally's shared dump).
 */
function sevenForms(phone: string): string[] {
  const [prefix, end] = [phone.slice(5, 8), phone.slice(8)];
  return [`${prefix}-${end}`, `${prefix} ${end}`, `${prefix}.${end}`];
}

/** A decoded escape; an escaped tab, line feed or return is a space, never a value separator (D-6875). */
function decoded(code: number): string { return [9, 10, 13].includes(code) ? " " : String.fromCharCode(code); }

/** A backslash escape (pg_dump's or JSON's line break, tab or return) folds as a separator, not a letter. */
function unescaped(value: string): string { return value.replace(/\\[ntr]/g, " "); }

/**
 * D-6873: the table (database) or "a line" (other surfaces) where the folded 7-digit phone
 * stands on digit boundaries inside one tab-separated value, else undefined; never the value.
 * Folding per value keeps neighbouring columns' digits from running together by chance; the
 * 3 and 4 digits joined by any non-alphanumeric run are also caught beside other digits (D-6876).
 */
function sevenDigitsAt(text: string, phone: string): string | undefined {
  const [prefix, end] = [phone.slice(5, 8), phone.slice(8)];
  const own = `(?:${phone.slice(3, 5)}|${phone.slice(4, 5)})?`;
  const folded = new RegExp(`(?<![0-9])${own}${prefix}${end}(?![0-9])`);
  const spaced = new RegExp(`(?<![0-9])${own}${prefix}[^0-9a-z]*${end}(?![0-9])`);
  const leaks = (cell: string): boolean => {
    const value = foldDigits(unescaped(cell));
    return folded.test(compact(value)) || spaced.test(value);
  };
  let where = "a line";
  for (const line of text.split("\n")) {
    where = /^copy ([^ (]+)/.exec(line)?.[1] ?? where;
    if (line.split("\t").some(leaks)) return where;
  }
  return undefined;
}

/** Verify fixture identity before examining any negative capture. */
function positiveFixture(fake: Sentinel, vault: Sentinel): void {
  requireProof(fake.name === vault.name && fake.phone === vault.phone && fake.address === vault.address
    && fake.email === vault.email, "positive vault fixture missing");
}

/** Fold compatibility glyphs, case and decimal digit scripts to ASCII; separators stay. */
function foldDigits(value: string): string {
  return value.normalize("NFKC").toLowerCase().replace(/\p{Nd}/gu, (digit) => {
    const code = digit.codePointAt(0) ?? 0;
    if (code >= 48 && code <= 57) return digit;
    let first = code;
    while (first > 0 && /\p{Nd}/u.test(String.fromCodePoint(first - 1))) first--;
    return String((code - first) % 10);
  });
}

/** Fold as `foldDigits` and ignore separators for sentinel matching. */
function compact(value: string): string { return foldDigits(value).replace(/[^a-z0-9]/g, ""); }

/**
 * Scan a positively observed capture (PRIV-020). Every surface is scanned; only an authorized
 * post-release business message to a released recipient may carry the given name and address.
 */
function scan(fake: Sentinel, run: string, capture: Capture, releasedRecipients: readonly string[]): void {
  requireProof(capture.run === run && capture.complete && capture.observedActivity
    && Number.isSafeInteger(capture.start) && Number.isSafeInteger(capture.end)
    && capture.start >= 0 && capture.end > capture.start
    && Buffer.byteLength(capture.text, "utf8") === capture.end - capture.start,
  "missing, truncated or foreign capture");
  requireProof(SURFACES.includes(capture.surface) && ["preRelease", "postRelease"].includes(capture.stage),
    "invalid capture surface or stage");
  const allowed = capture.surface === "businessMessage" && capture.stage === "postRelease"
    && capture.authorizedRelease && capture.recipient !== undefined
    && releasedRecipients.includes(capture.recipient);
  const fields = sentinelFields(fake);
  const raw = allowed ? fields.never : [...fields.never, ...fields.releasable];
  const text = capture.text.replace(/\\u([0-9a-f]{4})|%([0-9a-f]{2})/gi,
    (_match: string, unicode: string | undefined, percent: string | undefined) => decoded(Number.parseInt(unicode ?? percent ?? "0", 16)))
    .normalize("NFKC").toLowerCase();
  const joined = compact(unescaped(text));
  const forms = [...raw, ...phoneForms(fake.phone)].map((value) => value.toLowerCase());
  const sevens = sevenForms(fake.phone);
  const plain = (value: string): boolean => text.includes(value) || text.includes(Buffer.from(value).toString("hex"));
  requireProof(!forms.some((value) => plain(value) || joined.includes(compact(value))) && !sevens.some(plain)
    && !text.includes(Buffer.from(fake.phone.slice(5)).toString("hex")),
    `sentinel leak on ${capture.surface}`);
  const table = sevenDigitsAt(text, fake.phone);
  requireProof(table === undefined, `sentinel leak on ${capture.surface} (7-digit phone form in ${table ?? ""})`);
  for (const field of raw) {
    requireProof(!capture.text.includes(Buffer.from(field).toString("base64"))
      && !text.includes(Buffer.from(field).toString("hex")), `sentinel leak on ${capture.surface}`);
  }
}

/** Compare exact semantic multisets, including duplicates, with order-independent keys. */
function same<T>(actual: readonly T[], expected: readonly T[], key: (row: T) => string, label: string): void {
  const a = actual.map(key).sort();
  const b = expected.map(key).sort();
  requireProof(a.length === b.length && a.every((value, i) => value === b[i]), `${label} mismatch`);
}

/** Canonical notice identity (not a substring or a count). */
function noticeKey(row: Notice): string { return JSON.stringify([row.kind, row.recipient]); }
/** Canonical money identity; charge and refund are not netted. */
function moneyKey(row: Money): string {
  requireProof(["charge", "refund"].includes(row.kind) && Number.isSafeInteger(row.cents) && row.cents > 0 && row.reference.length > 0, "invalid money row");
  return JSON.stringify([row.kind, row.cents, row.reference]);
}
/** Canonical transition identity. */
function auditKey(row: Audit): string { return JSON.stringify([row.action, row.subject, row.transition]); }

/** Exact expected outcome including zero money and positive non-money evidence. */
function verifyOutcome(want: Expected, got: Observed): void {
  requireProof(got.outcome === want.outcome && want.notices.length > 0 && want.audits.length > 0,
    "outcome or positive activity missing");
  requireProof(["paid", "waived", "declined", "expired", "notReached"].includes(want.outcome)
    && want.notices.every((row) => row.kind.trim() && row.recipient.trim())
    && want.audits.every((row) => row.action.trim() && row.subject.trim() && row.transition.trim())
    && want.releases.every((row) => row.trim()), "invalid outcome evidence");
  for (const rows of [want.provider, want.ledger]) rows.forEach(moneyKey);
  // Provider and ledger references may differ, but each monetary operation must agree in kind and cents.
  same(want.provider, want.ledger, (row) => JSON.stringify([row.kind, row.cents]), "provider/ledger amount");
  if (want.outcome === "paid") {
    requireProof(want.provider.some((row) => row.kind === "charge") && want.ledger.some((row) => row.kind === "charge")
      && want.releases.length > 0, "paid evidence missing");
  } else if (want.outcome === "expired") {
    requireProof(want.releases.length === 0, "expired release forbidden");
    for (const rows of [want.provider, want.ledger]) {
      const charge = rows.filter((row) => row.kind === "charge").reduce((sum, row) => sum + BigInt(row.cents), 0n);
      const refund = rows.filter((row) => row.kind === "refund").reduce((sum, row) => sum + BigInt(row.cents), 0n);
      requireProof(charge === refund, "expired money must be refunded");
    }
  } else {
    requireProof(want.provider.length === 0 && want.ledger.length === 0, "zero outcome has money");
    requireProof(want.outcome === "waived" ? want.releases.length > 0 : want.releases.length === 0,
      "incorrect release expectation");
  }
  same(got.notices, want.notices, noticeKey, "notice");
  same(got.provider, want.provider, moneyKey, "provider");
  same(got.ledger, want.ledger, moneyKey, "ledger");
  same(got.releases, want.releases, (row) => row, "release");
  same(got.audits, want.audits, auditKey, "audit");
}

/**
 * D-6923: the only surface a caller may exempt from the positive pre-release capture. The keyed web
 * binary logs no line inside a web route's request span, so web-and-email journeys have no marker
 * there (residual T958); any webLog capture still supplied is scanned like every other.
 */
export const NARROWABLE = ["webLog"] as const;
export interface ProofOptions { narrowed?: readonly typeof NARROWABLE[number][] }

/** Verify positive fixture/activity, exact outcomes and all pre-release surfaces not explicitly narrowed. */
export function proveJourney(fake: Sentinel, run: string, want: Expected, got: Observed, options: ProofOptions = {}): void {
  const narrowed: readonly string[] = options.narrowed ?? [];
  requireProof(narrowed.every((surface) => (NARROWABLE as readonly string[]).includes(surface)), "invalid narrowed surface");
  requireProof(run.length > 0 && got.run === run, "foreign run");
  sentinelFields(fake);
  positiveFixture(fake, got.vault);
  verifyOutcome(want, got);
  for (const surface of SURFACES.filter((row) => !narrowed.includes(row))) {
    requireProof(got.captures.some((row) => row.surface === surface && row.stage === "preRelease"),
      `missing ${surface} capture`);
  }
  for (const capture of got.captures) scan(fake, run, capture, got.releases);
}

/** T955: independent bounded logs for both web binaries and the worker. */
export const LOG_LIMIT = 16 * 1024 * 1024;
export const LOG_SOURCES = ["web", "keyed-web", "worker"] as const;
export type LogSource = typeof LOG_SOURCES[number];

/** Snapshot a run-local file boundary; overflow or missing data is never negative evidence. */
export function logBoundary(source: LogSource): { path: string; end: number; run: string } {
  const dir = process.env.E2E_PROOF_DIR;
  const run = process.env.E2E_PROOF_RUN;
  requireProof(Boolean(dir && run) && LOG_SOURCES.includes(source), "missing run capture");
  const path = join(dir ?? "", `${source}.log`);
  requireProof(!existsSync(`${path}.incomplete`), "truncated capture");
  let end: number;
  try { end = statSync(path).size; } catch { throw new Error("journey proof: missing capture"); }
  requireProof(end <= LOG_LIMIT, "truncated capture");
  return { path, end, run: run ?? "" };
}

/** Read a scoped real log range between snapshots taken by the same journey. */
export function captureLog(source: LogSource, start: ReturnType<typeof logBoundary>, stage: Stage, activity: string): Capture {
  const end = logBoundary(source);
  requireProof(end.path === start.path && end.run === start.run, "foreign run");
  const text = readCapture(end.path, start.end, end.end, LOG_LIMIT);
  requireProof(activity.length > 0 && text.includes(activity), "expected log activity missing");
  requireProof(!existsSync(`${end.path}.incomplete`), "truncated capture");
  return { surface: source === "worker" ? "workerLog" : "webLog", stage, run: end.run,
    start: start.end, end: end.end, text, complete: true, observedActivity: true, authorizedRelease: false };
}

/** Exhaust provider pages; require an advancing cursor and reject malformed or unbounded results. */
export async function allProviderRows<T extends { id: string }>(
  page: (after?: string) => Promise<{ data: T[]; has_more: boolean }>,
): Promise<T[]> {
  const rows: T[] = [];
  const seen = new Set<string>();
  let cursor: string | undefined;
  for (let i = 0; i < 1000; i++) {
    const result = await page(cursor);
    requireProof(Array.isArray(result.data) && typeof result.has_more === "boolean", "invalid provider page");
    for (const row of result.data) {
      requireProof(typeof row.id === "string" && row.id.length > 0 && !seen.has(row.id), "invalid provider cursor");
      seen.add(row.id); rows.push(row);
    }
    if (!result.has_more) return rows;
    requireProof(result.data.length > 0, "incomplete provider page");
    cursor = result.data.at(-1)?.id;
  }
  throw new Error("journey proof: provider pagination limit");
}
