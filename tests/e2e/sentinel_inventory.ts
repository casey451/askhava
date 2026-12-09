/// <reference types="node" />
// T970; TD-PRIV-02, PRIV-005/006/016/017/019/020/028; D-6829, D-6831, D-6948.
// Fake data only. The strict per-checkpoint inventory `sentinel_helpers.ts` requires before closure:
// pending jobs at the no-release boundary, vault readback of each fake contact, expected outbox
// records per recipient the journey's own steps message, releases from `picks.release`, and the
// persisted owner-disclosure reader. Every query is a fixed read-only SELECT with validated IDs
// (`dbRows`); no canary, secret or query output is ever printed.
import { createDecipheriv } from "node:crypto";
import { blindIndex } from "./keyed";
import { keyedSecrets } from "./webserver";
import { dbRows, requireThat, sameInventory, type Canary, type Checkpoint, type CheckpointVerifier, type Field, type JourneyOptions, type Phase, type RecordSeen, type RecordWanted, type Role, type Surface } from "./sentinel_helpers";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
type Release = Checkpoint["releases"][number];
type Contact = Checkpoint["contacts"][number];
type Disclosure = NonNullable<RecordWanted["disclosure"]>[number];
/** A validated UUID query argument. */
function id(value: string): string {
  requireThat(UUID.test(value), "invalid sentinel ID");
  return value;
}
/** Opens one sealed vault value (`table|column|row|v1`, PRIV-002) with the run's fake key. */
function unseal(table: string, column: string, row: string, hex: string): string {
  const bytes = Buffer.from(hex, "hex"), key = Buffer.from(keyedSecrets().vaultKey.split(":")[1] ?? "", "base64");
  requireThat(bytes.length > 30 && bytes.readUInt16BE(0) === 1 && key.length === 32, "sealed value malformed");
  const decipher = createDecipheriv("aes-256-gcm", key, bytes.subarray(2, 14));
  decipher.setAAD(Buffer.from(`${table}|${column}|${row}|v1`));
  decipher.setAuthTag(bytes.subarray(-16));
  return Buffer.concat([decipher.update(bytes.subarray(14, -16)), decipher.final()]).toString("utf8");
}
const CONTACT_SQL = {
  name: "SELECT coalesce(encode(name, 'hex'), '') FROM privacy.contact WHERE id=:'contact'::uuid;",
  phone: "SELECT coalesce(encode(phone, 'hex'), '') FROM privacy.contact WHERE id=:'contact'::uuid;",
  address: "SELECT coalesce(encode(address, 'hex'), '') FROM privacy.contact WHERE id=:'contact'::uuid;",
  email: "SELECT coalesce(encode(email, 'hex'), '') FROM privacy.contact WHERE id=:'contact'::uuid;",
} as const;
/** One `privacy.contact` column of `contact`, or `undefined` when the vault holds none. */
export function openVault(contact: string, column: keyof typeof CONTACT_SQL): string | undefined {
  requireThat(dbRows("SELECT count(*) FROM privacy.contact WHERE id=:'contact'::uuid;", [["contact", id(contact)]]) === "1", "vault contact missing");
  const hex = dbRows(CONTACT_SQL[column], [["contact", contact]]);
  return hex === "" ? undefined : unseal("privacy.contact", column, contact, hex);
}
/** Authorized readback of every fake field the vault holds for `contact`; the rest are absent. */
export function readback(contact: string): { authorizedReadback: Partial<Canary>; absent: Field[] } {
  const [name, phone, address, email] = (["name", "phone", "address", "email"] as const).map((c) => openVault(contact, c));
  const space = name?.indexOf(" ") ?? -1;
  const read: Partial<Canary> = {
    ...(name === undefined || space < 1 ? {} : { first: name.slice(0, space), last: name.slice(space + 1) }),
    ...(phone === undefined ? {} : { phone }), ...(address === undefined ? {} : { address }), ...(email === undefined ? {} : { email }),
  };
  return { authorizedReadback: read, absent: (["first", "last", "phone", "email", "address"] as const).filter((f) => read[f] === undefined) };
}
/** The homeowner contact the vault indexes for a fake phone (the `homeowner-phone` blind index), or "" when none. */
export function contactByPhone(phone: string): string {
  const digest = blindIndex("homeowner-phone", phone).toString("hex");
  const contact = dbRows("SELECT contact_id FROM privacy.contact_index WHERE purpose='homeowner-phone' AND digest=decode(:'digest', 'hex');", [["digest", digest]]);
  return contact === "" ? "" : id(contact);
}
/** The homeowner contact of a seeded or texted job's conversation. */
export function contactOfJob(job: string): string {
  return id(dbRows("SELECT h.contact_id FROM intake.conversation c JOIN intake.homeowner h ON h.id=c.homeowner_id WHERE c.job_id=:'job'::uuid;", [["job", id(job)]]));
}
/** Releases of `jobs` read from the real `picks.release` row and its pick, never synthesized. */
export function releasesOf(jobs: readonly string[]): Release[] {
  return jobs.flatMap((job) => dbRows(`SELECT r.pick_id || '|' || r.business_id || '|' || r.basis || '|' || r.mail_chosen || '|' || p.status
    FROM picks.release r JOIN picks.pick p ON p.id=r.pick_id WHERE r.job_id=:'job'::uuid ORDER BY r.pick_id;`, [["job", id(job)]])
    .split("\n").filter(Boolean).map((row): Release => {
      const [pick = "", business = "", basis = "", mail = "", status = ""] = row.split("|");
      requireThat(basis === "paid" || basis === "no_fee", "unknown release basis");
      return { pick, job, business, basis, confirmed: status === (basis === "paid" ? "paid" : "free"), sharedEmail: mail === "true" };
    }));
}
/** The release row binds pick, job, business, contact, basis, ledger entry and the email choice. */
function releaseProven(r: Release, contact: string): boolean {
  const result = dbRows(`SELECT count(*) FROM picks.release r JOIN picks.pick p ON p.id=r.pick_id
    WHERE r.pick_id=:'pick'::uuid AND r.job_id=:'job'::uuid AND p.job_id=r.job_id AND r.business_id=:'business'::uuid
    AND p.business_id=r.business_id AND r.basis=:'basis' AND r.contact_id=:'contact'::uuid AND r.mail_chosen=:'share'::boolean
    AND p.status=CASE WHEN r.basis='paid' THEN 'paid' ELSE 'free' END
    AND EXISTS (SELECT 1 FROM payments.ledger_entry l WHERE l.job_id=r.job_id AND l.business_id=r.business_id
      AND ((r.basis='paid' AND l.kind='charge' AND l.amount_cents>0) OR (r.basis='no_fee' AND l.amount_cents=0)))
    AND (EXISTS (SELECT 1 FROM picks.contact_choice c WHERE c.pick_id=r.pick_id AND c.choice='email'))=:'share'::boolean;`,
  [["pick", id(r.pick)], ["job", id(r.job)], ["business", id(r.business)], ["basis", r.basis], ["share", String(r.sharedEmail)], ["contact", id(contact)]]);
  return r.confirmed && result === "1";
}
const OWNER_SQL = {
  "help-request": "SELECT count(*) FROM ops.help_request WHERE asker='homeowner' AND asker_id=:'contact'::uuid AND :'job'::uuid IS NOT NULL;",
  "callback-alert": `SELECT count(*) FROM ops.alert a WHERE a.kind IN ('messaging.call_back_due', 'intake.call_back', 'intake.call_back_urgent')
    AND (a.subject_id=:'job'::uuid OR a.subject_id IN (SELECT o.id FROM messaging.outbox o WHERE o.recipient_id=:'contact'::uuid));`,
  "released-pick": "SELECT count(*) FROM picks.release WHERE job_id=:'job'::uuid AND contact_id=:'contact'::uuid;",
} as const;
/**
 * PRIV-019/020: the persisted record that lets the owner see a homeowner's contact: her help
 * request, a call-back alert about her job or text, or the job's release. Never a caller label.
 */
export function ownerAuthorization(proof: Disclosure["proof"], contact: string, job: string): boolean {
  if (proof !== "help-request" && proof !== "callback-alert" && proof !== "released-pick") return false;
  return Number(dbRows(OWNER_SQL[proof], [["contact", id(contact)], ["job", id(job)]])) > 0;
}
/** A recipient the journey's own steps message, with the templates those steps assert were queued; a business's rows may name it, a member, a mailbox or a texting line. */
export interface Recipient { kind: "homeowner" | "business"; id: string; job: string; required: readonly string[] }
const ROWS_SQL = {
  sms: `SELECT o.template_id || '|' || o.status || '|' || coalesce(o.provider_sid, '') || '|' || o.idempotency_key || '|' || array_to_string(o.subject_ids, ',')
    FROM messaging.outbox o WHERE o.recipient_kind=:'kind' AND o.recipient_id IN (SELECT :'owner'::uuid UNION SELECT id FROM businesses.team_member WHERE business_id=:'owner'::uuid
    UNION SELECT mailbox_id FROM businesses.team_member WHERE business_id=:'owner'::uuid UNION SELECT id FROM businesses.staff_phone WHERE business_id=:'owner'::uuid) ORDER BY o.created_at, o.id;`,
  email: `SELECT o.template_id || '|' || o.status || '|' || coalesce(o.provider_id, '') || '|' || o.idempotency_key || '|' || array_to_string(o.subject_ids, ',')
    FROM messaging.email_outbox o WHERE o.recipient_kind=:'kind' AND o.recipient_id IN (SELECT :'owner'::uuid UNION SELECT id FROM businesses.team_member WHERE business_id=:'owner'::uuid
    UNION SELECT mailbox_id FROM businesses.team_member WHERE business_id=:'owner'::uuid UNION SELECT id FROM businesses.staff_phone WHERE business_id=:'owner'::uuid) ORDER BY o.queued_at, o.id;`,
} as const;
interface Row { template: string; status: string; provider: string; key: string; subjects: string[] }
function rows(surface: "sms" | "email", r: Recipient): Row[] {
  return dbRows(ROWS_SQL[surface], [["kind", r.kind], ["owner", id(r.id)]]).split("\n").filter(Boolean).map((line) => {
    const [template = "", status = "", provider = "", key = "", subjects = ""] = line.split("|");
    return { template, status, provider, key, subjects: subjects.split(",").filter(Boolean) };
  });
}
/** The one delivery address of a recipient, read from the vault (homeowner) or the business's own sealed rows. */
function address(surface: "sms" | "email", r: Recipient): string {
  if (r.kind === "homeowner") {
    const value = openVault(r.id, surface === "sms" ? "phone" : "email");
    requireThat(value !== undefined, "homeowner delivery address missing");
    return value;
  }
  const sealed = surface === "sms"
    ? dbRows("SELECT p.line_id || '|' || encode(p.number, 'hex') FROM privacy.staff_phone p JOIN businesses.staff_phone s ON s.id=p.line_id WHERE s.business_id=:'business'::uuid;", [["business", id(r.id)]])
    : dbRows("SELECT DISTINCT v.id || '|' || encode(v.address, 'hex') FROM privacy.business_mailbox v JOIN businesses.team_member m ON m.mailbox_id=v.id WHERE m.business_id=:'business'::uuid;", [["business", id(r.id)]]);
  const found = sealed.split("\n").filter(Boolean);
  requireThat(found.length === 1, "business delivery address missing or ambiguous");
  const [row = "", hex = ""] = (found[0] ?? "").split("|");
  return surface === "sms" ? unseal("privacy.staff_phone", "number", row, hex) : unseal("privacy.business_mailbox", "address", row, hex);
}
/**
 * The expected carrier records of the declared recipients: every sent outbox row becomes one
 * wanted record, bound to its provider ID, key, template and subjects; a template a step asserts
 * must have a row. A message to an undeclared recipient, or with no sent row, fails closure.
 */
export function expectedDeliveries(recipients: readonly Recipient[]): RecordWanted[] {
  return recipients.flatMap((r) => {
    const all = (["sms", "email"] as const).flatMap((surface) => rows(surface, r).map((row) => ({ surface, row })));
    requireThat(r.required.every((t) => all.some(({ row }) => row.template === t)), "a template the journey's step asserts has no outbox row");
    return all.filter(({ row }) => row.status === "sent").map(({ surface, row }): RecordWanted => {
      requireThat(row.provider.length > 0 && /^[0-9a-f]{64}$/.test(row.key), "sent outbox row without provider binding");
      // A sent row keeps no subject or body (`email_outbox_cleared_check`), so the marker is the quoted provider ID.
      return { id: row.provider, surface, job: r.job, actor: r.kind, actorId: r.id, recipients: [address(surface, r)], contentMarker: JSON.stringify(row.provider),
        outbox: { key: row.key, template: row.template, recipientId: r.id, subjectIds: row.subjects } };
    });
  });
}
/** The sent row behind a carrier record: same provider ID, key and template, to one of the recipient's own IDs. */
function checkOutbox(seen: RecordSeen, want: RecordWanted): void {
  const row = want.outbox;
  requireThat(row !== undefined, "direct provider delivery has no outbox binding");
  const r: Recipient = { kind: want.actor === "homeowner" ? "homeowner" : "business", id: row.recipientId, job: want.job, required: [] };
  const found = rows(seen.surface === "sms" ? "sms" : "email", r).filter((x) => x.provider === seen.id && x.key === row.key && x.template === row.template && x.status === "sent");
  requireThat(found.length === 1 && sameInventory(found[0]?.subjects ?? [], row.subjectIds), "expected sent outbox record missing or changed");
}
/** The business messages that carry a released pick's details (PICK-024: first name, address, email if shared; never her phone). */
const RELEASE_TEMPLATES = ["release_notice", "release_text"];
/** One exact authorized field: the vault holds it, and its persisted proof fits actor, surface and job (never a pending one). */
function authorized(want: RecordWanted, item: Disclosure, cp: Checkpoint, fixture: Canary): boolean {
  const c = cp.contacts.find((x) => x.fixture === item.fixture && x.job === want.job);
  if (c?.authorizedReadback[item.field] !== item.literal || item.literal !== fixture[item.field]) return false;
  // Her own details in a delivery to her own vault phone or email are hers, not a leak.
  if (want.actor === "homeowner") return (item.proof === "own-record" && want.surface === "homeowner-view")
    || (item.proof === "homeowner-delivery" && want.surface === "sms" && sameInventory(want.recipients, [fixture.phone]))
    || (item.proof === "homeowner-delivery" && want.surface === "email" && sameInventory(want.recipients, [fixture.email]));
  if (want.actor === "owner") return want.surface === "owner-view" && ownerAuthorization(item.proof, c.contact, c.job);
  const view = want.surface === "released-view" || RELEASE_TEMPLATES.includes(want.outbox?.template ?? "");
  if (want.actor !== "business" || !view || item.proof !== "released-pick" || cp.pendingJobs.includes(want.job)) return false;
  return cp.releases.some((r) => r.job === want.job && r.business === want.actorId
    && (item.field === "first" || item.field === "address" || (item.field === "email" && r.sharedEmail)) && releaseProven(r, c.contact));
}
/** Contacts are linked to their real job, read back now from the vault, and releases match the real rows. */
function checkContacts(cp: Checkpoint): void {
  for (const c of cp.contacts) {
    requireThat(contactOfJob(c.job) === c.contact, "fixture not linked to its real journey job");
    const read = readback(c.contact);
    requireThat(sameInventory(read.absent, c.absent ?? []) && read.absent.every((f) => c.authorizedReadback[f] === undefined)
      && (["first", "last", "phone", "email", "address"] as const).every((f) => c.authorizedReadback[f] === read.authorizedReadback[f]), "authorized readback differs from the vault");
  }
  if (cp.phase === "pre-release") for (const job of cp.pendingJobs) {
    requireThat(dbRows("SELECT count(*) FROM picks.release WHERE job_id=:'job'::uuid;", [["job", id(job)]]) === "0", "release exists at the pre-release checkpoint");
  }
  const real = releasesOf(cp.contacts.map((c) => c.job));
  requireThat(sameInventory(real.map((r) => JSON.stringify(r)), cp.releases.map((r) => JSON.stringify(r))), "release inventory differs from picks.release");
}
/** TD-PRIV-02 strict verifier: persisted state, outbox bindings and every disclosure's persisted authorization. */
export const verifyCheckpoint: CheckpointVerifier = (cp, actual, fixtures) => {
  requireThat(cp.contacts.length > 0 && cp.expected.length > 0 && cp.pages.length > 0, "missing fixture, page or expected activity");
  checkContacts(cp);
  const records = [...cp.pages, ...actual];
  requireThat(sameInventory(records.map((r) => r.id), cp.expected.map((r) => r.id)), "a missing or extra record");
  for (const record of records) {
    const want = cp.expected.find((r) => r.id === record.id);
    requireThat(want?.surface === record.surface && sameInventory(record.recipients, want.recipients), "unexpected record, surface or recipient");
    if (record.surface === "sms" || record.surface === "email") checkOutbox(record, want);
    for (const item of want.disclosure ?? []) {
      const fixture = fixtures[item.fixture];
      requireThat(fixture !== undefined && authorized(want, item, cp, fixture), "disclosure without persisted authorization");
    }
  }
};
/** The verifier must reject this planted variant of a real checkpoint. */
async function mustFail(cp: Checkpoint, actual: readonly RecordSeen[], fixtures: readonly Canary[], what: string): Promise<void> {
  let failed = false;
  try { await verifyCheckpoint(cp, actual, fixtures); } catch { failed = true; }
  requireThat(failed, `planted ${what} passed the verifier`);
}
/**
 * Negative controls on each real checkpoint: with the expected deliveries as the carrier the verifier
 * passes, and a planted missing or extra record, a wrong recipient or a release-view disclosure with
 * no persisted release each fails it, so no assertion here is unable to fail.
 */
async function plantedControls(cp: Checkpoint, fixtures: readonly Canary[]): Promise<void> {
  const actual = cp.expected.filter((w) => w.surface === "sms" || w.surface === "email")
    .map((w): RecordSeen => ({ id: w.id, surface: w.surface, recipients: w.recipients, text: w.contentMarker }));
  await verifyCheckpoint(cp, actual, fixtures);
  const [first, ...rest] = cp.pages, c = cp.contacts[0], fixture = fixtures[c?.fixture ?? -1];
  requireThat(first !== undefined && c !== undefined && fixture !== undefined, "no page or contact for the planted controls");
  await mustFail({ ...cp, pages: rest }, actual, fixtures, "missing record");
  await mustFail(cp, [...actual, { id: `SM${"0".repeat(32)}`, surface: "sms", recipients: [fixture.phone], text: "planted" }], fixtures, "extra record");
  await mustFail({ ...cp, pages: [{ ...first, recipients: [fixture.email] }, ...rest] }, actual, fixtures, "wrong recipient");
  const text = `Released: ${fixture.first}`, page: RecordSeen = { id: "planted-release", surface: "released-view", recipients: [], text, job: c.job, actorId: "00000000-0000-4000-8000-000000000000" };
  const want: RecordWanted = { id: page.id, surface: page.surface, job: c.job, actor: "business", actorId: page.actorId ?? "", recipients: [], contentMarker: text,
    disclosure: [{ fixture: c.fixture, field: "first", literal: fixture.first, proof: "released-pick", exactText: text }] };
  await mustFail({ ...cp, phase: "closing", pages: [...cp.pages, page], expected: [...cp.expected, want] }, actual, fixtures, "release without persisted proof");
}
interface Page { seen: RecordSeen; want: RecordWanted }
interface Linked { fixture: number; contact: string; job: string }
/** One exact item per occurrence of each fixture field in a record's exact text. */
function occurrences(text: string, fixture: number, value: Canary, fields: readonly Field[], proof: Disclosure["proof"]): Disclosure[] {
  return fields.flatMap((field) => Array.from({ length: text.split(value[field]).length - 1 }, (): Disclosure => ({ fixture, field, literal: value[field], proof, exactText: text })));
}
/**
 * The disclosures a delivery may carry, each later checked against persisted proof: her own details
 * to her own number or email, or a released pick's first name, address and email to its business.
 * The exact text binds each item to that one carrier record; it authorizes nothing by itself.
 */
function deliveryDisclosures(want: RecordWanted, text: string | undefined, linked: readonly Linked[], fixtures: readonly Canary[]): RecordWanted {
  const subjects = want.outbox?.subjectIds ?? [];
  const own = want.actor === "homeowner" ? linked.find((c) => c.contact === want.actorId) : undefined;
  const released = want.actor === "business" && RELEASE_TEMPLATES.includes(want.outbox?.template ?? "")
    ? linked.find((c) => subjects.includes(c.job) || releasesOf([c.job]).some((r) => subjects.includes(r.pick))) : undefined;
  const c = own ?? released, value = fixtures[c?.fixture ?? -1];
  if (text === undefined || c === undefined || value === undefined) return want;
  const fields: readonly Field[] = own === undefined ? ["first", "address", "email"] : ["first", "last", "phone", "email", "address"];
  return { ...want, job: c.job, disclosure: occurrences(text, c.fixture, value, fields, own === undefined ? "released-pick" : "homeowner-delivery") };
}
/** Collects one journey's contacts, recipients and served pages, and hands each checkpoint to the helper. */
export class Inventory {
  private readonly linked: Linked[] = [];
  private readonly recipients: Recipient[] = [];
  private pages: Page[] = [];
  private pageCount = 0;
  constructor(readonly options: JourneyOptions) {}
  /** Fixture `fixture` is the homeowner of `job`; `required` are the templates her steps assert. */
  homeowner(fixture: number, contact: string, job: string, required: readonly string[] = []): void {
    if (!this.has(job)) this.linked.push({ fixture, contact: id(contact), job: id(job) });
    this.recipient({ kind: "homeowner", id: contact, job, required });
  }
  /** A homeowner the journey messages who is no sentinel fixture (J3's STOP number, J4's web-chat numbers); "" has no contact, so no row. */
  bystander(contact: string): void {
    if (contact !== "") this.recipient({ kind: "homeowner", id: contact, job: contact, required: [] });
  }
  /** Whether a checkpoint already holds `job`'s fixture. */
  has(job: string): boolean {
    return this.linked.some((c) => c.job === job);
  }
  /** A business the journey's steps message about `job`. */
  business(business: string, job: string, required: readonly string[] = []): void {
    this.recipient({ kind: "business", id: business, job, required });
  }
  private recipient(r: Recipient): void {
    const prior = this.recipients.findIndex((x) => x.kind === r.kind && x.id === id(r.id));
    if (prior < 0) this.recipients.push(r);
    else this.recipients[prior] = { ...r, required: [...new Set([...(this.recipients[prior]?.required ?? []), ...r.required])] };
  }
  /** A served page: `released` names the fixture whose released first name and address it may show. */
  page(surface: Surface, actor: Role, actorId: string, job: string, text: string, released?: number): void {
    const seen: RecordSeen = { id: `page-${String(this.pageCount++)}`, surface, recipients: [], text, job, actorId };
    const fixture = this.options.fixtures[released ?? -1];
    const disclosure = released === undefined || fixture === undefined ? [] : occurrences(text, released, fixture, ["first", "address"], "released-pick");
    requireThat(text.length > 0, "empty served page");
    this.pages.push({ seen, want: { id: seen.id, surface, job, actor, actorId, recipients: [], contentMarker: text.slice(0, 64), disclosure } });
  }
  /** The exact carrier text of each provider record, as `runSentinel` serializes it. */
  private async carrierText(): Promise<Map<string, string>> {
    const [texts, emails] = await Promise.all([this.options.control.sentTexts(), this.options.control.sentEmails()]);
    return new Map([...texts.map((m): [string, string] => [m.sid, JSON.stringify(m)]), ...emails.map((m): [string, string] => [m.id, JSON.stringify(m)])]);
  }
  /** Builds and runs one checkpoint over every fixture so far: pre-release names its pending jobs. */
  async checkpoint(phase: Phase, pendingJobs: readonly string[] = []): Promise<void> {
    const contacts: Contact[] = this.linked.map((c) => {
      const read = readback(c.contact);
      return { ...c, authorizedReadback: read.authorizedReadback, absent: read.absent };
    });
    const pages = this.pages;
    this.pages = [];
    const carrier = await this.carrierText(), fixtures = this.options.fixtures;
    const deliveries = expectedDeliveries(this.recipients).map((w) => deliveryDisclosures(w, carrier.get(w.id), this.linked, fixtures));
    const cp: Checkpoint = { phase, activeWeb: "keyed-web", pendingJobs, contacts, pages: pages.map((p) => p.seen),
      expected: [...pages.map((p) => p.want), ...deliveries], releases: releasesOf(contacts.map((c) => c.job)) };
    await plantedControls(cp, this.options.fixtures);
    await this.options.checkpoint(cp);
  }
}
