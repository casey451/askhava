// T533, J1/J2, TD-TXT-15; CON-025, PICK-029, TXT-021, TXT-034, WEB-009.
// D-3889/3892/4258/5551/5664/5836/5848/5918/5997. Fake data only.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import type { Browser, Page } from "@playwright/test";
import { expect, test } from "./fixtures";
import { blindIndex, keyedUrl, psql } from "./keyed";
import { ownerCode, signInOwner } from "./owner_session";
import * as j1 from "./j1_full";
import * as j2 from "./j2_full";
import { mail, openBusiness, fillQuote, pathFrom, jobOf, type Journey, type Driver } from "./j1_full";
import { AxeBuilder } from "@axe-core/playwright";
import { callsTo, closing, standInCharges, RECORD_PHONE, STAND_IN } from "./j2";

const BASE = keyedUrl();
const FORBIDDEN = ["What time", "call window", "Who will let", "lockbox"];
const mode = (): string => psql("SELECT texting_on || '|' || launch_channel FROM messaging.mode_state WHERE audience='homeowner' ORDER BY seq DESC LIMIT 1");

/** Scan the exact D-4258 list, case-insensitively, against main and the transcript it contains. */
function violations(words: string): string[] {
  return FORBIDDEN.filter((phrase) => words.toLowerCase().includes(phrase.toLowerCase()));
}

/** Scan rendered pages and form results, including core steps via the same Driver. */
async function scanPage(page: Page): Promise<void> {
  const main = page.locator("main");
  await expect(main).toBeVisible();
  expect(violations(await main.innerText()), "D-4258 rendered main wording").toEqual([]);
}
async function scanDocuments(page: Page): Promise<() => Promise<void>> {
  const seen: string[][] = [];
  let navigations = 0;
  await page.exposeBinding("recordRenderedMain", (source, value: string) => { if (source.frame === page.mainFrame() && source.frame.url().startsWith(BASE)) seen.push(violations(value)); });
  await page.addInitScript(() => {
    document.addEventListener("DOMContentLoaded", () => {
      const main = document.querySelector<HTMLElement>("main");
      if (main) {
        const report = (window as unknown as { recordRenderedMain: (value: string) => Promise<void> }).recordRenderedMain;
        void report(main.innerText);
      }
    });
  });
  page.on("response", (r) => {
    if (r.url().startsWith(BASE) && r.request().isNavigationRequest() && r.request().frame() === page.mainFrame() && r.status() === 200 && (r.headers()["content-type"] ?? "").includes("text/html")) navigations += 1;
  });
  return async () => {
    expect(navigations).toBeGreaterThan(0);
    await expect.poll(() => seen.length).toBe(navigations);
    for (const hits of seen) expect(hits).toEqual([]);
    await scanPage(page);
  };
}
const axeStates = new WeakMap<Page, Set<string>>();
async function axePage(page: Page): Promise<void> {
  await scanPage(page);
  const state = `${new URL(page.url()).pathname}:${await page.locator("main").innerText()}`;
  const seen = axeStates.get(page) ?? new Set<string>();
  if (seen.has(state)) return;
  const viewport = page.viewportSize();
  for (const width of [320, 768, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    const result = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]).analyze();
    expect(result.violations.map((v) => v.id)).toEqual([]);
    expect(result.incomplete.map((v) => v.id)).toEqual([]);
  }
  if (viewport) await page.setViewportSize(viewport);
  seen.add(state); axeStates.set(page, seen);
}
const DRIVE: Driver = {
  async press(target) {
    const p = target.page();
    await axePage(p);
    if ((await target.textContent())?.trim() === "Next: get your code") await p.context().setExtraHTTPHeaders({ "x-real-ip": "192.0.2.235" });
    await j1.MOUSE.press(target);
    await axePage(p);
  },
  async choose(target) { await axePage(target.page()); await j1.MOUSE.choose(target); },
  async type(target, value) { await axePage(target.page()); await j1.MOUSE.type(target, value); },
};

/** Owner controls only, with the shared owner authentication helper. */
async function channel(browser: Browser, web: boolean): Promise<void> {
  const context = await browser.newContext();
  try {
    const p = await context.newPage();
    await signInOwner(p, BASE);
    await p.getByLabel("Code", { exact: true }).fill(await ownerCode());
    await p.getByRole("button", { name: "Check code" }).click();
    await expect(p.locator("#step-up-done")).toBeVisible();
    await p.goto(BASE + "/owner/home");
    await p.getByLabel(web ? "Web and email only" : "By text").check();
    await p.getByRole("button", { name: "Save launch channel" }).click();
    await expect(p.locator("#homeowner-texting")).toContainText("Texting to homeowners is off.");
    expect(mode()).toBe(web ? "false|web_and_email" : "false|sms");
    if (!web) {
      await p.getByRole("button", { name: "Turn homeowner texting on" }).click();
      await expect(p.locator("#homeowner-texting")).toContainText("Texting to homeowners is on.");
      expect(mode()).toBe("true|sms");
    }
  } finally { await context.close(); }
}

/** Read the actual Verify stand-in code, not a manufactured one. */
async function verifyCode(to: string): Promise<string> {
  const r = await fetch(`${STAND_IN}/_stand_in/twilio/code?to=${encodeURIComponent(to)}`);
  expect(r.status, "PLAN GAP: Verify stand-in must retain codes for the requested destination").toBe(200);
  const code = (await r.json() as { code: string }).code;
  expect(code).toMatch(/^\d{6}$/);
  return code;
}

/** A homeowner turn via the served form; assert the transcript, not just an HTTP status. */
async function turn(j: Journey, words: string, shown?: RegExp): Promise<void> {
  await DRIVE.type(j.page.locator("main textarea[name=words]"), words);
  await DRIVE.press(j.page.getByRole("button", { name: "Send", exact: true }));
  await expect(j.page.locator(".said-hers").last()).toContainText(words);
  if (shown !== undefined) await expect(j.page.locator(".said-ours").last()).toContainText(shown);
  expect(violations(await j.page.locator("main").innerText())).toEqual([]);
}

/** CON-025: Verify phone ownership is not SMS consent; bind the real request by blind index. */
async function webStart(j: Journey, words: string): Promise<void> {
  await j.page.context().clearCookies();
  await j.page.goto(BASE + "/request");
  await turn(j, words);
  await expect(j.page.locator('[data-fixed="WEB-014"]')).toBeVisible();
  const before = await attempts(j.from);
  await DRIVE.type(j.page.getByLabel("Your mobile number"), j.from);
  await DRIVE.press(j.page.getByRole("button", { name: "Text me a code" }));
  expect((await attempts(j.from)).slice(before.length).filter((a) => a.operation === "start").map((a) => a.channel)).toEqual(["sms"]);
  const code = await verifyCode(j.from);
  await DRIVE.type(j.page.getByLabel("The code we texted you"), code === "000000" ? "111111" : "000000");
  await DRIVE.press(j.page.getByRole("button", { name: "Check the code" }));
  await expect(j.page.locator("#chat-notice")).toContainText("That code doesn't match.");
  await DRIVE.type(j.page.getByLabel("The code we texted you"), code);
  await DRIVE.press(j.page.getByRole("button", { name: "Check the code" }));
  j.contact = psql(`SELECT contact_id FROM privacy.contact_index WHERE purpose='homeowner-phone' AND digest=decode('${blindIndex("homeowner-phone", j.from).toString("hex")}', 'hex')`);
  expect(j.contact).toMatch(/^[0-9a-f-]{36}$/);
  j.conversation = psql(`SELECT r.conversation_id FROM intake.consent_record r JOIN intake.homeowner h ON h.id=r.homeowner_id WHERE h.contact_id='${j.contact}' ORDER BY r.consented_at DESC LIMIT 1`);
  expect(j.conversation).toMatch(/^[a-f0-9-]{36}$/);
  expect(psql(`SELECT channel FROM intake.consent_record WHERE conversation_id='${j.conversation}'`)).toBe("web_chat");
  await expect(j.page.locator("main ol")).toContainText(/ZIP/i);
}

/** Web-only bank and card, using the J1/J2 question vectors rather than the SMS transport helpers. */
async function webIntake(j: Journey, hvac: boolean, email: string): Promise<void> {
  await webStart(j, hvac ? "AC blowing warm air" : "I bought a new kitchen faucet and need someone to put it in");
  await turn(j, "86403", /How soon/i);
  j.job = jobOf(j);
  const answers = hvac ? ["2", "1", "1", "1", "2"] : ["2", "1", "5", "1", "1"];
  for (const a of answers) await turn(j, a);
  await turn(j, "Nothing else", /photo/i);
  await turn(j, "No photo", /name|address/i);
  await turn(j, `${j.name}, ${j.address}`);
  await expect(j.page.locator("main ol")).toContainText(/SEND/);
  // Use the existing web-update choice, not an extra pick-code email prompt (D-5997).
  await expect(j.page.locator(".said-ours").last()).toContainText(/type 1 for email/i);
  await turn(j, "1", /What email should we use/i);
  await turn(j, email, /updates.*email|getting updates by email/i);
  expect(psql(`SELECT channel FROM messaging.update_channel WHERE recipient_id='${j.contact}'`)).toBe("email");
  expect(psql(`SELECT count(*) FROM quotes.job_card WHERE job_id='${j.job}'`)).toBe("0");
  await expect(j.page.locator("main ol")).toContainText(/SEND/);
  await turn(j, "SEND");
  await expect.poll(() => psql(`SELECT count(*) FROM quotes.job_card WHERE job_id='${j.job}'`), { timeout: 30_000 }).toBe(hvac ? "2" : "1");
  expect(psql(`SELECT count(*) FROM messaging.outbox WHERE recipient_id='${j.contact}'`)).toBe("0");
}

/** Delivered cards and job-bound digest links; no manufactured URL or quote. */
async function quoteByPortal(j: Journey, email: string, hvac: boolean): Promise<void> {
  const eligible = hvac ? j.businesses.slice(0, 2) : j.businesses.slice(0, 1);
  const number = psql(`SELECT number FROM jobs.job_number WHERE job_id='${j.job}'`);
  expect(number).toMatch(/^\d+$/);
  for (const b of eligible) {
    const card = await mail(j, b.email, (m) => /Quote by/i.test(m.subject + m.text) && new RegExp(`job ${number}\\b`, "i").test(m.subject + m.text));
    await openBusiness(j, b, card, DRIVE);
    await axePage(j.page);
  }
  await j1.digestSlot(j.control);
  for (const b of eligible) {
    const pattern = new RegExp(`/b/a/quote/${j.job}/[0-9a-f]+`);
    const digest = await mail(j, b.email, (m) => pattern.test(m.text + m.html));
    await j.page.context().clearCookies();
    await j.page.goto(BASE + pathFrom(digest.text + " " + digest.html, pattern));
    await fillQuote(j, hvac, "Call 928-555-0199", DRIVE);
    await expect(j.page.locator("#notes-error")).toBeVisible();
    expect(psql(`SELECT count(*) FROM quotes.quote WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe("0");
    await fillQuote(j, hvac, "Install the supplied fixture", DRIVE);
    expect(psql(`SELECT count(*) FROM quotes.quote WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe("1");
  }
  expect(psql(`SELECT business_id FROM quotes.quote WHERE job_id='${j.job}' ORDER BY business_id`)).toBe(eligible.map((b) => b.id).sort().join("\n"));
  const update = await mail(j, email, (m) => /\/q\/[0-9a-f]+/.test(m.text + m.html) && new RegExp(`(?:job|request) ${number}\\b`, "i").test(m.subject + m.text));
  expect(update.to).toContain(email);
  j.path = pathFrom(update.text + " " + update.html, /\/q\/[0-9a-f]+/);
}

interface Attempt { operation: string; channel: string }
async function attempts(to: string): Promise<Attempt[]> {
  const response = await fetch(`${STAND_IN}/_stand_in/twilio/verify/attempts?to=${encodeURIComponent(to)}`);
  expect(response.status, "PLAN GAP T956: destination-scoped Verify attempts").toBe(200);
  const result = await response.json() as { attempts: Attempt[] };
  expect(Array.isArray(result.attempts)).toBe(true);
  return result.attempts;
}

/** PICK-029: a new email Verify start, wrong code refused, right code binds the actual pick. */
async function emailPick(j: Journey, email: string, n: number): Promise<void> {
  const p = j.page;
  const phoneBefore = await attempts(j.from), emailBefore = await attempts(email);
  await p.context().clearCookies();
  await p.goto(BASE + j.path);
  const button = p.getByRole("button", { name: `Pick #${String(n)}` });
  await DRIVE.press(button);
  await expect(p.locator("#share")).not.toBeChecked();
  await DRIVE.press(p.locator("#final-pick"));
  expect(psql(`SELECT count(*) FROM picks.pick WHERE job_id='${j.job}'`)).toBe("0");
  await expect(p.locator("#final-pick + #terms-line")).toHaveText(/^By picking, you agree to the Terms/);
  await DRIVE.press(p.getByRole("link", { name: "Go back" }));
  await DRIVE.press(button);
  await DRIVE.choose(p.locator("#share"));
  await DRIVE.press(p.locator("#final-pick"));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText(/^Finish your pick for request \d+$/);
  await expect(p.locator("#code-hint")).toContainText("Enter the code from our email.");
  await expect(p.getByRole("button", { name: "Call me with the code instead" })).toHaveCount(0);
  expect((await attempts(email)).slice(emailBefore.length).filter((a) => a.operation === "start").map((a) => a.channel)).toEqual(["email"]);
  const code = await verifyCode(email);
  await DRIVE.choose(p.getByLabel(/^A phone call/));
  await DRIVE.type(p.getByLabel("6-digit code"), code === "000000" ? "111111" : "000000");
  await DRIVE.press(p.getByRole("button", { name: "Finish my pick" }));
  await expect(p.locator("#code-error")).toBeVisible();
  expect(psql(`SELECT count(*) FROM picks.pick WHERE job_id='${j.job}'`)).toBe("0");
  await DRIVE.choose(p.getByLabel(/^A phone call/));
  await DRIVE.type(p.getByLabel("6-digit code"), code);
  await DRIVE.press(p.getByRole("button", { name: "Finish my pick" }));
  await expect(p.locator("#pick-result")).toBeFocused();
  j.pick = psql(`SELECT id FROM picks.pick WHERE job_id='${j.job}'`);
  expect(j.pick).toMatch(/^[a-f0-9-]{36}$/);
  j.selected = j.businesses[n - 1];
  expect(psql(`SELECT business_id FROM picks.pick WHERE id='${j.pick}'`)).toBe(j.selected?.id);
  expect(psql(`SELECT channel FROM intake.terms_acceptance WHERE conversation_id='${j.conversation}'`)).toBe("quote_page");
  expect(await attempts(j.from)).toEqual(phoneBefore);
  const newAttempts = (await attempts(email)).slice(emailBefore.length);
  expect(newAttempts.map((a) => a.operation)).toEqual(["start", "check", "check"]);
  expect(newAttempts.every((a) => a.channel === "email")).toBe(true);
}

/** TD-PRIV-02 web counterpart: reuse J2's real ledger/provider helpers, never the SMS-only closing check. */
async function closingChecks(j: Journey): Promise<void> {
  const b = j.selected;
  if (!b) throw new Error("missing chosen business");
  expect(psql(`SELECT count(*) FROM messaging.outbox WHERE recipient_id='${j.contact}'`)).toBe("0");
  expect(psql(`SELECT count(*) FROM (SELECT idempotency_key FROM messaging.email_outbox WHERE '${j.job}'=ANY(subject_ids) GROUP BY 1 HAVING count(*)>1) d`)).toBe("0");
  expect(await standInCharges(j.page.request, j.pick)).toEqual([j.fee]);
  const paid = closing(b.id, j.pick, j.job);
  expect(paid.charges).toBe(1);
  expect(paid.releases).toBe(1);
  expect(paid.ledger).toBe(`charge:${String(j.fee)}`);
  const moves = psql(`SELECT from_status || '|' || to_status FROM jobs.status_history WHERE job_id='${j.job}' ORDER BY id`);
  expect(moves).toContain("awaiting_confirm|connected");
  expect(psql(`SELECT from_status || '|' || to_status FROM ops.audit_log WHERE subject_kind='jobs.job' AND subject_id='${j.job}' AND action='status_changed' ORDER BY id`)).toBe(moves);
  const dump = spawnSync("pg_dump", [process.env.DATABASE_URL ?? "", "--data-only", "--exclude-schema=privacy"], { encoding: "utf8", maxBuffer: 1 << 28 });
  expect(dump.status).toBe(0);
  expect(dump.stdout.includes(j.job)).toBe(true);
  for (const sentinel of [j.from, j.address, j.name, ...j.name.split(" ")]) expect(dump.stdout.includes(sentinel), "sentinel outside vault").toBe(false);
  // Full T955 channel-aware closure requires the core proof seam described in NOTES.
}

/** BIZ-038: use emitted action links, never fabricate an authorization token. */
async function action(j: Journey, kind: string, amount?: string): Promise<boolean> {
  const b = j.selected;
  if (!b) throw new Error("missing business");
  const pattern = new RegExp(`/b/a/${kind}/[a-z0-9/-]+`);
  // First observe the original pick notice; a missing optional control must not hide Confirm.
  const number = psql(`SELECT number FROM jobs.job_number WHERE job_id='${j.job}'`);
  expect(number).toMatch(/^\d+$/);
  const pickNotice = await mail(j, b.email, (e) => /Accept by/i.test(e.subject) && new RegExp(`job ${number}\\b`, "i").test(e.subject));
  const notices = kind === "hold" ? [pickNotice] : await j.control.sentEmails({ to: b.email });
  const m = notices.filter((e) => pattern.test(e.text + e.html)).at(-1);
  expect.soft(Boolean(m), `T960 residual if delivered ${kind} control is missing`).toBe(true);
  if (!m) return false;
  const link = pathFrom(m.text + " " + m.html, pattern);
  if (kind === "hold") expect(link.split("/")[4]).toBe(j.pick);
  await j.page.goto(BASE + link);
  await axePage(j.page);
  await expect(j.page.locator("#action-does")).toBeVisible();
  if (amount !== undefined) await DRIVE.type(j.page.locator("main input[type=text]"), amount);
  await DRIVE.press(j.page.locator("main form button[type=submit]"));
  return true;
}

/** HOLD extends a real live pick; Away, Busy and Pause persist account state. */
async function hold(j: Journey): Promise<void> {
  const due = psql(`SELECT confirm_due FROM picks.pick WHERE id='${j.pick}'`);
  expect(due).not.toBe("");
  if (await action(j, "hold")) expect(psql(`SELECT count(*) FROM picks.pick WHERE id='${j.pick}' AND confirm_due>'${due}'`)).toBe("1");
}

/** Business controls run after payment so they cannot invalidate the paid pick. */
async function availability(j: Journey): Promise<void> {
  const b = j.selected;
  if (!b) throw new Error("missing business");
  if (await action(j, "away", "2")) expect(psql(`SELECT count(*) FROM businesses.business WHERE id='${b.id}' AND away_until IS NOT NULL`)).toBe("1");
  if (await action(j, "busy", "1")) expect(psql(`SELECT count(*) FROM businesses.business WHERE id='${b.id}' AND busy_until IS NOT NULL`)).toBe("1");
  if (await action(j, "pause")) expect(psql(`SELECT status FROM businesses.business WHERE id='${b.id}'`)).toBe("paused");
}

/** Carrier count includes only new records; scoped checks cover all participants. */
interface TextBaseline { count: number; queued: string }
const queuedIds = (): string => psql("SELECT coalesce(string_agg(id::text, '|' ORDER BY id), '') FROM messaging.outbox");
async function zeroTexts(j: Journey, before: TextBaseline, callsBefore: string[]): Promise<void> {
  const all = await j.control.sentTexts();
  const phones = [j.from, ...j.businesses.map((b) => b.phone)];
  expect(all.slice(before.count).length).toBe(0);
  expect(all.slice(before.count).filter((m) => phones.includes(m.to)).length).toBe(0);
  expect(queuedIds()).toBe(before.queued);
  expect(psql(`SELECT count(*) FROM messaging.outbox WHERE recipient_id='${j.contact}'`)).toBe("0");
  expect(await callsTo(j.page.request, j.businesses.map((b) => b.phone))).toEqual(callsBefore);
}

/** Start count only after prior in-flight sends settle. */
async function startCount(j: Journey): Promise<TextBaseline> {
  await expect.poll(() => psql("SELECT count(*) FROM messaging.outbox WHERE status::text IN ('queued','pending','sending')"), { timeout: 90_000 }).toBe("0");
  return { count: (await j.control.sentTexts()).length, queued: queuedIds() };
}

test.setTimeout(1_500_000);
let changedMode = false;
test.afterAll(async ({ browser }) => { if (changedMode && mode() !== "true|sms") await channel(browser, false); });

test("D-4258 exact closed scan list", () => {
  const source = readFileSync("tests/a11y/pick_forms.spec.ts", "utf8");
  const list = /for \(const asked of (\[[^\n]+?\])\)/.exec(source)?.[1];
  expect(list).toBeDefined();
  expect(JSON.parse(list ?? "[]")).toEqual(FORBIDDEN);
});
for (const words of ["What time works for a call?", "Your call window", "Who will let the business in?", "Is there a lockbox?", "Call window: 9 a.m. to noon", "They never see your number."]) {
  test(`D-4258 planted wording: ${words}`, async ({ page }) => {
    await page.setContent(`<main>${words}</main>`);
    expect(violations(await page.locator("main").innerText()).length > 0).toBe(words !== "They never see your number.");
  });
}

test("TD-TXT-15 J1 web chat safety, consent, intake, portal quote, email pick and Confirm", async ({ page, browser, control }) => {
  changedMode = true;
  await channel(browser, true);
  const scan = await scanDocuments(page);
  const j = j1.journey(page, control, "+19285550194", "Kestrel Fernwick", "12 Example Lane");
  await page.context().setExtraHTTPHeaders({ "x-real-ip": "192.0.2.236" });
  await j1.daytime(control);
  const before = await startCount(j);
  await page.goto(BASE + "/request");
  await turn(j, "I smell gas in the kitchen", /911/);
  await page.context().clearCookies();
  await j1.seedHvac(j);
  try {
    const callsBefore = await callsTo(page.request, j.businesses.map((b) => b.phone));
    await webIntake(j, true, "j1-web@example.invalid");
    await quoteByPortal(j, "j1-web@example.invalid", true);
    await emailPick(j, "j1-web@example.invalid", 2);
    await j1.pay(j, DRIVE);
    expect(j.fee).toBe(2500);
    await axePage(page);
    await closingChecks(j);
    await zeroTexts(j, before, callsBefore);
    await scan();
  } finally { j1.dropHvac(j); }
});

test("TD-TXT-15 J2 Verify identity, email signup and portal quote, email pick and Confirm", async ({ page, browser, control }) => {
  changedMode = true;
  await channel(browser, true);
  const scan = await scanDocuments(page);
  const j = j2.journey(page, control, "+19285550195", "Clover Morningside", "14 Test Street");
  await page.context().setExtraHTTPHeaders({ "x-real-ip": "192.0.2.235" });
  await j2.daytime(control);
  const before = await startCount(j);
  const callsBefore = await callsTo(page.request, [RECORD_PHONE]);
  const identityBefore = await attempts(RECORD_PHONE);
  await j2.signup(j, DRIVE);
  expect((await attempts(RECORD_PHONE)).slice(identityBefore.length).filter((a) => a.operation === "start").map((a) => a.channel)).toEqual(["sms"]);
  await j2.activate(j, DRIVE);
  await page.context().clearCookies();
  await page.goto(BASE + "/request");
  await turn(j, "I smell gas in the kitchen", /911/);
  await webIntake(j, false, "j2-web@example.invalid");
  await quoteByPortal(j, "j2-web@example.invalid", false);
  await emailPick(j, "j2-web@example.invalid", 1);
  await hold(j);
  await j2.pay(j, DRIVE);
  expect(j.fee).toBe(7500);
  await axePage(page);
  await j2.statement(j, DRIVE);
  await axePage(page);
  await availability(j);
  await closingChecks(j);
  await zeroTexts(j, before, callsBefore);
  await scan();
});
