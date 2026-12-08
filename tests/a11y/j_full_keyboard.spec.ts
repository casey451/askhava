/// <reference types="node" />
// T532 J1/J2, TD-A11Y-01, TD-PRIV-02, TD-BIZ-22/25; A11Y-005/021;
// D-3889/3892/5836/5979/6333/6771/6794/6816. Fake data only.
import type { Locator, Page } from "@playwright/test";
import { REVIEWED_INCOMPLETE, TARGETS, WIDTHS, axeScan } from "./fixtures";
import { expect, test } from "../e2e/fixtures";
import { blindIndex, keyedUrl, psql } from "../e2e/keyed";
import { STAND_IN } from "../e2e/j2";
import type { Driver } from "../e2e/j1_full";
import * as j1 from "../e2e/j1_full";
import * as j2 from "../e2e/j2_full";
import { controlSecret } from "../e2e/webserver";

test.use({ controlSecret: controlSecret() });
test.setTimeout(1_500_000);

interface Focus { index: number; next: number; name: string; problems: string[] }

/** Where focus is: its place among the tabbable controls, where Tab must move it, and any A11Y-005 problem. Runs in the page. */
function focusReport(targets: string): Focus {
  // A radio group is one Tab stop: its checked button, so an unchecked one beside it is skipped.
  // With nothing checked, Tab enters at the first radio going forward and the last going back.
  const visible = Array.from(document.querySelectorAll<HTMLElement>(targets)).filter(
    (t) => t.tabIndex >= 0 && !t.hasAttribute("disabled") && t.getClientRects().length > 0,
  );
  const group = (t: HTMLInputElement): HTMLInputElement[] =>
    visible.filter((o): o is HTMLInputElement => o instanceof HTMLInputElement && o.type === "radio" && o.name === t.name && o.form === t.form);
  const stopsIn = (t: HTMLElement): boolean => {
    if (!(t instanceof HTMLInputElement && t.type === "radio")) return true;
    const all = group(t);
    return all.some((o) => o.checked) ? t.checked : t === all[0];
  };
  const tabbable = visible.filter(stopsIn);
  const el = document.activeElement as HTMLElement | null;
  if (el === null || el === document.body) return { index: -1, next: tabbable.length > 0 ? 0 : -1, name: "", problems: [] };
  const index = tabbable.indexOf(el);
  // Source (tree) order: a focused error summary's own links come next.
  const next = tabbable.findIndex((t) => (el.compareDocumentPosition(t) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0);
  const name = (el.getAttribute("aria-label") ?? el.textContent).trim() || el.id;
  const problems: string[] = [];
  const style = getComputedStyle(el);
  if (style.outlineStyle === "none" && style.boxShadow === "none") problems.push(`${name}: no focus indicator`);
  const box = el.getBoundingClientRect();
  // A box counts as outside only past half a pixel (Chrome scrolls on fractional pixels).
  const out = box.top < -0.5 || box.left < -0.5 || box.bottom > innerHeight + 0.5 || box.right > innerWidth + 0.5;
  if (out) problems.push(`${name}: outside the viewport`);
  const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
  const ownLabel = el instanceof HTMLInputElement && [...(el.labels ?? [])].some((label) => hit !== null && label.contains(hit));
  if (hit !== null && hit !== el && !el.contains(hit) && !ownLabel) problems.push(`${name}: covered by <${hit.tagName}>`);
  return { index, next, name, problems };
}

const where = (page: Page): Promise<Focus> => page.evaluate(focusReport, TARGETS);

/** One Tab: focus moves to the next control in source order, visible and uncovered (A11Y-005). */
async function tab(page: Page): Promise<Focus> {
  const was = await where(page);
  await page.keyboard.press("Tab");
  const at = await where(page);
  expect(at.index, `Tab from "${was.name}" reaches the next control in source order`).toBe(was.next);
  expect(at.problems).toEqual([]);
  return at;
}

/** Tabs through every control and off the page; Shift+Tab then comes back to the last one (no trap). */
async function noTrap(page: Page): Promise<void> {
  let last = (await where(page)).index;
  for (let stop = 0; stop < 120; stop += 1) {
    const at = await tab(page);
    if (at.index === -1) break;
    last = at.index;
  }
  expect((await where(page)).index, "focus left the page after the last control").toBe(-1);
  await page.keyboard.press("Shift+Tab");
  expect((await where(page)).index, "Shift+Tab comes back to the last control").toBe(last);
  for (let i = last; i >= 0; i -= 1) {
    await page.keyboard.press("Shift+Tab");
    const at = await where(page);
    expect(at.index, "reverse source order").toBe(i - 1);
    expect(at.problems).toEqual([]);
  }
  // Traverse forward from before the first control, including controls before autofocus.
  for (let stop = 0; stop < 120; stop += 1) {
    if ((await tab(page)).index === -1) break;
  }
  expect((await where(page)).index, "forward traversal can leave the page").toBe(-1);
}

/** The pages already checked with axe and for a trap, by route. */
const scanned = new WeakMap<Page, Set<string>>();

/** axe at three widths on the page's route once, then back to 1280 px; no violation, nothing unreviewed (TD-A11Y-01). */
async function axeOnce(page: Page): Promise<void> {
  const route = new URL(page.url()).pathname.replace(/[0-9a-f-]{36}/, "{pick}");
  const state = `${route}:${await page.locator("main").innerText()}`;
  const seen = scanned.get(page) ?? new Set<string>();
  if (seen.has(state)) return;
  seen.add(state);
  scanned.set(page, seen);
  for (const width of WIDTHS) {
    await page.setViewportSize({ width, height: 900 });
    const { violations, incomplete } = await axeScan(page);
    expect(violations, `axe on ${route} at ${String(width)} px`).toEqual([]);
    const ruleOf = (result: string): string => result.split(":")[0] ?? result;
    const unreviewed = incomplete.filter((result) => !REVIEWED_INCOMPLETE.includes(`${ruleOf(result)} on ${route}`));
    expect(unreviewed, `TD-A11Y-01: unreviewed axe incomplete results on ${route} at ${String(width)} px`).toEqual([]);
  }
  await page.setViewportSize({ width: 1280, height: 900 });
  // Start from the existing focus; no programmatic focus or blur.
  await noTrap(page);
}

/** Observe actual Verify starts, not carrier messages or a guessed code. */
async function starts(phone: string): Promise<string[]> {
  const r = await fetch(`${STAND_IN}/_stand_in/twilio/verify/attempts?to=${encodeURIComponent(phone)}`);
  expect(r.status).toBe(200);
  const data = await r.json() as { attempts: { operation: string; channel: string }[] };
  return data.attempts.filter((a) => a.operation === "start").map((a) => a.channel);
}

/** D-6816: the landed pick page offers the call; the shared steps press the offer themselves. */
async function callOffered(page: Page, phone: string, before: string[]): Promise<void> {
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(/^Finish your pick for request \d+$/);
  await expect(page.locator("#code")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Call me with the code instead" })).toBeVisible();
  expect(await starts(phone)).toEqual(before);
  await axeOnce(page);
}

/** The press right after the final pick is the shared step's own call-offer press: one Verify call. */
async function callPress(target: Locator, phone: string): Promise<void> {
  await expect(target).toHaveAccessibleName("Call me with the code instead");
  const before = await starts(phone);
  await axeOnce(target.page());
  await j1.KEYBOARD.press(target);
  expect((await starts(phone)).slice(before.length)).toEqual(["call"]);
}

/** Decorate, do not replace, T222's exported editing and activation driver. */
async function rejectedQuote(j: j1.Journey, submit: Locator): Promise<void> {
  const note = j.page.getByLabel(/^Note for the homeowner/);
  const original = await note.inputValue();
  expect(original).not.toBe("");
  const count = psql(`SELECT count(*) FROM quotes.quote WHERE job_id='${j.job}'`);
  await j1.KEYBOARD.type(note, "Call 928-555-0199");
  await j1.KEYBOARD.press(submit);
  await expect(j.page.locator("#notes-error")).toBeVisible();
  expect(psql(`SELECT count(*) FROM quotes.quote WHERE job_id='${j.job}'`)).toBe(count);
  await axeOnce(j.page);
  await j1.KEYBOARD.type(note, original);
  await expect(note).toHaveValue(original);
}

function keyboard(phone: string, ip: string, diagnostic?: j1.Journey): Driver {
  let owed: { before: string[] } | null = null;
  // Backstop: a choose or type while the call is still owed means the shared step never pressed it.
  const settle = async (): Promise<void> => {
    if (owed === null) return;
    const { before } = owed;
    owed = null;
    expect((await starts(phone)).slice(before.length)).toEqual(["call"]);
  };
  return {
    async press(target) {
      if (owed !== null) {
        owed = null;
        return callPress(target, phone);
      }
      const page = target.page();
      await axeOnce(page);
      const final = await target.getAttribute("id") === "final-pick" && await page.locator("#share").isChecked();
      const before = final ? await starts(phone) : [];
      const label = (await target.textContent())?.trim() ?? "";
      if (label === "Next: get your code") await page.context().setExtraHTTPHeaders({ "x-real-ip": ip });
      // SEC-049: the core replays Stripe's webhook through the page context; a client address there is refused as the source.
      if (label.startsWith("Confirm and pay")) await page.context().setExtraHTTPHeaders({});
      if (diagnostic && /^Send quote for job \d+$/.test(label)) await rejectedQuote(diagnostic, target);
      await j1.KEYBOARD.press(target);
      if (final) {
        await callOffered(page, phone, before);
        owed = { before };
      }
      // Do not move focus after submit: core asserts the real error/result autofocus.
      // Scan the landed form before its next action, and terminal pages explicitly.
    },
    async choose(target) {
      await settle();
      await axeOnce(target.page());
      await j1.KEYBOARD.choose(target);
    },
    async type(target, value) {
      await settle();
      await axeOnce(target.page());
      await j1.KEYBOARD.type(target, value);
      await expect(target).toBeFocused();
      await expect(target).toHaveValue(value);
    },
  };
}

/**
 * J2's business checked Active on the latest ROC list at the app clock, as the daily ROC run would record it
 * (CARD-015, LIC-008). After J1 in one database the forward-only test clock is days past the database's
 * `now()`, which `check_license` stamps, and no daily run falls between J2's signup and its card, so the
 * business would have no check within 72 hours and no card. J1's newer list also lacks ROC100001, which
 * j2.ts `storeRocList` adds only when no list exists. As j4.ts `seedCooling` (D-3889). Fake data only.
 */
async function rocCheckedNow(j: j2.Journey): Promise<void> {
  const b = j.businesses[0];
  if (!b) throw new Error("missing signed-up business");
  const at = await j.control.now();
  const latest = "SELECT id, list_date FROM licensing.list_import WHERE source='roc' ORDER BY list_date DESC LIMIT 1";
  psql(`WITH li AS (${latest})
    INSERT INTO licensing.agency_record (import_id, source, list_date, license_number, class_code, status, issued_on)
    SELECT li.id, 'roc', li.list_date, 'ROC100001', 'R-37', 'active', '2015-06-01' FROM li
    WHERE NOT EXISTS (SELECT 1 FROM licensing.agency_record a WHERE a.import_id=li.id AND a.license_number='ROC100001')`);
  psql(`WITH li AS (${latest})
    INSERT INTO licensing.license_check (business_id, source, license_number, list_date, status, checked_at)
    SELECT '${b.id}', 'roc', 'ROC100001', li.list_date, 'active', '${at}'::timestamptz FROM li`);
}

/** CON-025: one served web-chat start, without an SMS consent substitute. */
test("A11Y-005 A11Y-021 CON-025 web-chat start by keyboard", async ({ page, control }) => {
  const phone = "+19285550137";
  const drive = keyboard(phone, "192.0.2.232");
  await j1.daytime(control);
  await page.context().setExtraHTTPHeaders({ "x-real-ip": "192.0.2.232" });
  await page.goto(keyedUrl() + "/request");
  await expect(page.locator('[data-fixed="WEB-014"]')).toBeVisible();
  await drive.type(page.getByLabel("What job do you need done?"), "AC blowing warm air");
  await drive.press(page.getByRole("button", { name: "Send", exact: true }));
  await expect(page.locator("main ol")).toContainText("AC blowing warm air");
  const before = await starts(phone);
  await drive.type(page.getByLabel("Your mobile number"), phone);
  await drive.press(page.getByRole("button", { name: "Text me a code" }));
  expect((await starts(phone)).slice(before.length)).toEqual(["sms"]);
  const reply = await fetch(`${STAND_IN}/_stand_in/twilio/code?to=${encodeURIComponent(phone)}`);
  expect(reply.status).toBe(200);
  const { code } = await reply.json() as { code: string };
  expect(code).toMatch(/^\d{6}$/);
  await drive.type(page.getByLabel("The code we texted you"), code === "000000" ? "111111" : "000000");
  await drive.press(page.getByRole("button", { name: "Check the code" }));
  await expect(page.locator("#chat-notice")).toContainText("That code doesn't match.");
  await drive.type(page.getByLabel("The code we texted you"), code);
  await drive.press(page.getByRole("button", { name: "Check the code" }));
  await expect(page.locator("#chat-notice")).toContainText("we've got your request");
  await axeOnce(page);
  // Contact binding is not inferred from the browser's success message.
  const contact = psql(`SELECT contact_id FROM privacy.contact_index WHERE purpose='homeowner-phone' AND digest=decode('${blindIndex("homeowner-phone", phone).toString("hex")}', 'hex')`);
  expect(contact).toMatch(/^[0-9a-f-]{36}$/);
  expect(psql(`SELECT channel FROM intake.consent_record r JOIN intake.homeowner h ON h.id=r.homeowner_id WHERE h.contact_id='${contact}'`)).toBe("web_chat");
  expect(psql(`SELECT count(*) FROM messaging.outbox WHERE recipient_id='${contact}'`)).toBe("0");
});

test("A11Y-005 A11Y-021 J1 full keyboard-only, axe and closing checks", async ({ page, control }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  const j = j1.journey(page, control, "+19285550160", "Vesper Larkwood", "16 Test Street");
  const drive = keyboard(j.from, "192.0.2.233", j);
  await page.context().setExtraHTTPHeaders({ "x-real-ip": "192.0.2.233" });
  try {
    await j1.start(j, "AC blowing warm air", drive);
    await j1.seedHvac(j, drive);
    await j1.step2Zip(j, drive);
    await j1.step3Questions(j, drive);
    await j1.step4Card(j, drive);
    await j1.step5Quotes(j, drive);
    await j1.step6Pick(j, drive);
    await axeOnce(page);
    await j1.pay(j, drive);
    await axeOnce(page);
    await j1.maskedCall(j, drive);
    await j1.dayThree(j, drive);
    await j1.closingChecks(j, drive);
  } finally { j1.dropHvac(j); }
});

test("A11Y-005 A11Y-021 J2 full keyboard-only, paid and separate no-charge closing checks", async ({ page, control }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  const j = j2.journey(page, control, "+19285550161", "Nerissa Thornbrook", "17 Test Street");
  const drive = keyboard(j.from, "192.0.2.234");
  await page.context().setExtraHTTPHeaders({ "x-real-ip": "192.0.2.234" });
  await j2.signup(j, drive);
  await j2.activate(j, drive);
  await rocCheckedNow(j);
  await j2.faucet(j, drive);
  await j2.firmQuote(j, drive);
  await j2.pickFirm(j, drive);
  await axeOnce(page);
  await j2.pay(j, drive);
  await axeOnce(page);
  await j2.statement(j, drive);
  await j2.closingChecks(j, drive);
  const other = j2.journey(page, control, "+19285550162", "Fable Brackenfield", "18 Test Street");
  const otherDrive = keyboard(other.from, "192.0.2.234");
  await j2.decline(other, j, otherDrive);
  await axeOnce(page);
  expect(other.pick).not.toBe(j.pick);
  await j2.closingNoCharge(other, otherDrive);
});
