/// <reference types="node" />
// The business Confirm page's card step in a browser (T224; TD-FEE-25, TD-SEC-04; FEE-014,
// FEE-016, PICK-021, PICK-022; D-1479 to D-1481).
//
// These cases, all but one, do not test the page a business is served. They run the real page script
// (`app/portals/static/confirm_pay.ts`) against `confirmPage` below, an early hand copy of
// `app/portals/templates/confirm_pay.html`. The template has moved on: it also has the code step, the
// terms fields, the error list and the pause notice, and the copy has none of them. So these cases prove
// what the script does with an answer (a decline, a retry, a bank check, a double press, no Stripe.js),
// and would stay green if the served page broke. The served page is tested in confirm_served.spec.ts, its
// words in `app/portals/src/confirm_pay.rs`. Moving these cases to it is not done yet
// (docs/test-evidence.md). Playwright gives the copy, a fake Stripe that records each call (no network, no
// Stripe account) and, for each press, a made-up reply in the server's form. The one case on the served
// app is TD-SEC-04: a real homeowner quote page, seeded through psql on DATABASE_URL as pick_flow.spec.ts
// does, loads no Stripe.js.
// Fake data only.
import { createHash, randomBytes } from "node:crypto";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Page, Route } from "@playwright/test";
import ts from "typescript";
import { test, expect } from "./fixtures";

const ROOT = join(import.meta.dirname, "..", "..");
const CONFIRM = "/b/picks/00000000-0000-0000-0000-000000000007/confirm";

const confirmPage = (paid: boolean): string => `<!doctype html><html lang="en"><head><title>Confirm job 1042 | Laftly</title></head><body><main>
<h1>Confirm job 1042</h1>
<form method="post" action="${CONFIRM}" id="confirm-form" data-stripe-key="pk_test_fake" data-paid="${paid ? "yes" : "no"}" novalidate>
<input type="hidden" name="csrf" value="fake-csrf">
<input type="hidden" name="press" value="press-1">
<input type="hidden" name="payment_method" value="">
<div id="card-element"></div>
<p><input type="checkbox" id="save-card" name="save_card" value="yes"><label for="save-card">Save this card for next time</label></p>
<div id="confirm-status" role="status"></div>
<div id="confirm-error" role="alert"></div>
<button type="submit" id="confirm-button">${paid ? "Confirm and pay $75" : "Confirm"}</button>
</form>
<script src="https://js.stripe.com/v3/"></script>
<script type="module" src="/static/portals/confirm_pay.js"></script>
</main></body></html>`;

const FAKE_STRIPE = `window.stripeCalls = [];
window.Stripe = (key) => {
  window.stripeCalls.push("init " + key);
  return {
    elements: () => ({ create: () => ({ mount: (at) => window.stripeCalls.push("mount " + at) }) }),
    createPaymentMethod: async () => {
      window.stripeCalls.push("card");
      await window.cardHeld;
      if (window.cardReject) throw new Error(window.cardReject);
      if (window.cardResult) return window.cardResult;
      return { paymentMethod: { id: "pm_fake_card" } };
    },
    handleNextAction: async ({ clientSecret }) => { window.stripeCalls.push("3ds " + clientSecret); await window.bankHeld; return {}; },
  };
};`;

function compiledScript(): string {
  const source = readFileSync(join(ROOT, "app/portals/static/confirm_pay.ts"), "utf8");
  return ts.transpileModule(source, { compilerOptions: { target: ts.ScriptTarget.ES2022 } }).outputText;
}

type Reply = object | { status: number; body: string };

/** Serves the stand-in page, fake Stripe.js and the script; answers presses from `replies`. */
async function standIn(
  page: Page, replies: Reply[], paid = true, setup: "ready" | "missing" | "mount-failed" = "ready",
): Promise<string[]> {
  const posted: string[] = [];
  await page.route("https://js.stripe.com/v3/", (route) => {
    if (setup === "missing") return route.abort();
    const broken = `window.Stripe = () => ({ elements: () => ({
      create: () => ({ mount: () => { throw new Error("fake mount failure"); } })
    }) });`;
    return route.fulfill({ contentType: "text/javascript", body: setup === "ready" ? FAKE_STRIPE : broken });
  });
  await page.route("**/static/portals/confirm_pay.js", (route) => route.fulfill({ contentType: "text/javascript", body: compiledScript() }));
  await page.route(`**${CONFIRM}`, async (route: Route) => {
    if (route.request().method() === "GET") return route.fulfill({ contentType: "text/html", body: confirmPage(paid) });
    posted.push(route.request().postData() ?? "");
    const next = replies.shift() ?? {};
    if ("status" in next) return route.fulfill(next);
    return route.fulfill({ contentType: "application/json", body: JSON.stringify(next) });
  });
  await page.goto(CONFIRM);
  if (setup === "ready") await expect.poll(() => stripeCalls(page)).toContain("mount #card-element");
  return posted;
}

function stripeCalls(page: Page): Promise<string[]> {
  return page.evaluate(() => (window as unknown as { stripeCalls: string[] }).stripeCalls);
}

/** A job in Quotes ready with one quote, its link token stored; returns the page path. */
function seedQuotePage(): string {
  const token = randomBytes(32).toString("hex");
  const hash = createHash("sha256").update(token).digest("hex");
  const sql = `WITH j AS (INSERT INTO jobs.job (status, emergency, created_at, status_at, timer_from)
      VALUES ('quotes_ready', false, now(), now(), now()) RETURNING id),
    n AS (UPDATE jobs.job_number_next SET next = next + 1 RETURNING next - 1 AS n),
    num AS (INSERT INTO jobs.job_number (number, job_id, issued_at) SELECT n.n, j.id, now() FROM n, j),
    t AS (INSERT INTO jobs.quote_token (job_id, salt, key_version, token_hash, issued_at)
      SELECT id, decode(md5(random()::text), 'hex'), 1, decode('${hash}', 'hex'), now() FROM j)
    INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, confirm_on_site, notes,
      original, ai_read, confirmed, received_at)
    SELECT j.id, gen_random_uuid(), 'firm', 19000, false, '', 'Sample wording from a business',
      false, true, now() FROM j`;
  const done = spawnSync("psql", [process.env.DATABASE_URL ?? "", "-v", "ON_ERROR_STOP=1", "-q", "-c", sql], { encoding: "utf8" });
  if (done.status !== 0) throw new Error(`seeding the quote page failed: ${done.stderr}`);
  return `/q/${token}`;
}

test("L-0572: overlapping submits share a card attempt until a deliberate retry", async ({ page }) => {
  const posted = await standIn(page, [
    { state: "declined", message: "Your card was declined.", next_press: "press-2" },
    { state: "waiting", message: "Payment sent.", next_press: null },
  ]);
  await page.evaluate(() => {
    const held = window as unknown as { cardHeld: Promise<void>; releaseCard: () => void };
    held.cardHeld = new Promise((release) => { held.releaseCard = release; });
  });
  const button = page.locator("#confirm-button");
  await button.focus();
  await button.press("Enter");
  await expect(page.getByRole("status")).toContainText("Sending your confirmation");
  await expect(button).toBeEnabled();
  await expect(button).toBeFocused();
  await page.locator("#save-card").check();
  await button.click();
  expect((await stripeCalls(page)).filter((call) => call === "card")).toHaveLength(1);
  expect(posted).toHaveLength(0);
  await page.evaluate(() => { (window as unknown as { releaseCard: () => void }).releaseCard(); });
  await expect(page.getByRole("alert")).toHaveText("Your card was declined.");
  await expect(page.getByRole("status")).toHaveText("");
  expect(posted).toHaveLength(1);
  expect(posted[0]).toContain("press=press-1");
  expect(posted[0]).not.toContain("save_card");
  await button.click();
  await expect(page.getByRole("status")).toHaveText("Payment sent.");
  expect(posted).toHaveLength(2);
  expect(posted[1]).toContain("press=press-2");
  expect(posted[1]).toContain("save_card=yes");
});

test("TD-FEE-25 FEE-016: a decline shows at once and the next press uses the next attempt's press ID", async ({ page }) => {
  const posted = await standIn(page, [
    { state: "declined", message: "Your card was declined. Nothing was charged. Try again or use another card.", next_press: "press-2" },
    { state: "waiting", message: "Payment sent. You'll get the homeowner's details as soon as Stripe confirms it.", next_press: null },
  ]);
  await expect(page.locator("#save-card")).not.toBeChecked();
  await page.getByRole("button", { name: "Confirm and pay $75" }).click();
  await expect(page.locator("#confirm-error")).toHaveText(/^Your card was declined/);
  expect(posted[0]).toContain("press=press-1");
  expect(posted[0]).toContain("payment_method=pm_fake_card");
  expect(posted[0]).not.toMatch(/4242|cvc|card_number/i);
  await page.getByRole("button", { name: "Confirm and pay $75" }).click();
  await expect(page.locator("#confirm-status")).toHaveText(/as soon as Stripe confirms it/);
  await expect(page.locator("#confirm-error")).toHaveText("");
  expect(posted[1]).toContain("press=press-2");
});

test("TD-FEE-25 FEE-014: a bank approval runs Stripe's 3-D Secure step in the page", async ({ page }) => {
  const posted = await standIn(page, [
    { state: "approve", message: "Your bank wants to check this payment. Follow the steps in the window it opens.", next_press: null, client_secret: "pi_fake_secret_fake" },
  ]);
  // D-3100, D-3813: the fake bank step and the server's state answer are held until the lines
  // before them are seen, then released.
  await page.evaluate(() => {
    const held = window as unknown as { bankHeld: Promise<void>; releaseBank: () => void };
    held.bankHeld = new Promise((release) => { held.releaseBank = release; });
  });
  const stateAsks: string[] = [];
  let releaseState = (): void => undefined;
  const stateHeld = new Promise<void>((release) => { releaseState = release; });
  await page.route(`**${CONFIRM}`, async (route: Route) => {
    const request = route.request();
    if (request.method() !== "GET" || request.headers().accept !== "application/json") return route.fallback();
    stateAsks.push(request.method());
    await stateHeld;
    const state = { state: "waiting", message: "Payment sent. You'll get the homeowner's details as soon as Stripe confirms it.", next_press: null };
    return route.fulfill({ contentType: "application/json", body: JSON.stringify(state) });
  });
  await page.getByRole("button", { name: "Confirm and pay $75" }).click();
  await expect(page.locator("#confirm-status")).toHaveText(/Your bank wants to check/);
  await expect.poll(() => stripeCalls(page)).toContain("3ds pi_fake_secret_fake");
  const button = page.locator("#confirm-button");
  await button.click();
  await expect(page.locator("#confirm-status")).toHaveText(/Your bank wants to check/);
  await page.evaluate(() => { (window as unknown as { releaseBank: () => void }).releaseBank(); });
  await expect(page.locator("#confirm-status")).toHaveText(/^Checking with your bank/);
  await expect.poll(() => stateAsks).toEqual(["GET"]);
  await button.click();
  await expect(page.locator("#confirm-status")).toHaveText(/^Checking with your bank/);
  expect((await stripeCalls(page)).filter((call) => call === "card" || call.startsWith("3ds "))).toEqual([
    "card", "3ds pi_fake_secret_fake",
  ]);
  expect(posted).toHaveLength(1);
  releaseState();
  await expect(page.locator("#confirm-status")).toHaveText(/as soon as Stripe confirms it/);
  await expect(page.locator("#confirm-error")).toHaveText("");
  await expect(page).toHaveURL(new RegExp(`${CONFIRM}$`));
});

test("TD-FEE-40 FEE-045: a $0 Confirm posts no card unless the save box is ticked", async ({ page }) => {
  const waiting = { state: "waiting", message: "Payment sent. You'll get the homeowner's details as soon as Stripe confirms it.", next_press: null };
  const posted = await standIn(page, [{ status: 500, body: "" }, waiting, waiting], false);
  await page.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(page.locator("#confirm-error")).toHaveText(/press the button again/);
  expect(posted[0]).toMatch(/payment_method=(&|$)/);
  expect(await stripeCalls(page)).not.toContain("card");
  await page.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(page.locator("#confirm-status")).toHaveText(/as soon as Stripe confirms it/);
  await expect(page.locator("#confirm-error")).toHaveText("");
  expect(posted[1]).toContain("press=press-1");
  expect(posted[1]).toMatch(/payment_method=(&|$)/);
  await page.locator("#save-card").check();
  await page.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect.poll(() => posted.length).toBe(3);
  expect(posted[2]).toContain("payment_method=pm_fake_card");
  expect(posted[2]).toContain("save_card=yes");
});

test("FEE-041: an over-limit answer shows the portal link", async ({ page }) => {
  await standIn(page, [
    { state: "ended", message: "This would go over your monthly fee limit, so nothing was charged and the pick has ended. You can change the limit in your portal.", next_press: null, link: "/b" },
  ]);
  await page.getByRole("button", { name: "Confirm and pay $75" }).click();
  await expect(page.locator("#confirm-status")).toContainText("monthly fee limit");
  await expect(page.locator("#confirm-status").getByRole("link", { name: "Go to your portal" })).toHaveAttribute("href", "/b");
});

test("TD-SEC-04: a served page other than Confirm (the homeowner's quote page) loads no Stripe.js", async ({ page }) => {
  const loads: string[] = [];
  page.on("request", (request) => loads.push(request.url()));
  const answer = await page.goto(seedQuotePage());
  expect(answer?.status(), "a real page, not an error page").toBe(200);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  expect(loads.filter((url) => url.includes("stripe.com"))).toEqual([]);
  expect(await page.locator("script[src*='stripe']").count()).toBe(0);
});

for (const setup of ["missing", "mount-failed"] as const) {
  test(`FEE-014 L-0573: paid Confirm stays on the form with Stripe ${setup}`, async ({ page }) => {
    const posted = await standIn(page, [], true, setup);
    await page.locator("#confirm-button").click();
    await expect(page.getByRole("alert")).toContainText("Reload this page to try again");
    await expect(page.locator("#confirm-button")).toBeEnabled();
    await expect(page.locator('input[name="press"]')).toHaveValue("press-1");
    expect(posted).toEqual([]);
  });

  test(`FEE-045 L-0573: $0 Confirm requires a working card form only to save with Stripe ${setup}`, async ({ page }) => {
    const posted = await standIn(page, [{ state: "waiting", message: "Checking the job." }], false, setup);
    const save = page.locator("#save-card");
    await save.check();
    await page.locator("#confirm-button").click();
    await expect(page.getByRole("alert")).toContainText("Reload this page to try again");
    await expect(save).toBeChecked();
    expect(posted).toEqual([]);
    await save.uncheck();
    await page.locator("#confirm-button").click();
    await expect(page.getByRole("status")).toHaveText("Checking the job.");
    await expect(page.getByRole("alert")).toBeEmpty();
    expect(posted).toHaveLength(1);
    const body = new URLSearchParams(posted[0]);
    expect(body.get("press")).toBe("press-1");
    expect(body.get("payment_method")).toBe("");
    expect(body.has("save_card")).toBe(false);
  });
}

test("FEE-011: review a changed waiver from the code page without reposting", async ({ page }) => {
  const posted = await standIn(page, [{
    state: "try_later", message: "Nothing was charged. Check the introduction fee again before confirming.",
    next_press: "press-2", link: "./confirm", link_label: "Review the fee",
  }], false);
  await page.evaluate((path) => { history.replaceState(null, "", path); }, CONFIRM + "/code");
  await page.getByRole("button", { name: "Confirm", exact: true }).click();
  await page.getByRole("link", { name: "Review the fee" }).click();
  await expect(page).toHaveURL(CONFIRM);
  expect(posted).toHaveLength(1);
});

test("L-0575: a failed retry removes the previous link as soon as the press starts", async ({ page }) => {
  const posted = await standIn(page, [
    { state: "try_later", message: "Review the fee before confirming.", next_press: "press-2", link: "./confirm" },
    { status: 503, body: "" },
  ]);
  const button = page.locator("#confirm-button");
  const status = page.getByRole("status");
  await button.click();
  await expect(status.getByRole("link")).toBeVisible();
  await page.evaluate(() => {
    const held = window as unknown as { cardHeld: Promise<void>; releaseCard: () => void };
    held.cardHeld = new Promise((release) => { held.releaseCard = release; });
  });
  await button.click();
  await expect(status).toContainText("Sending your confirmation");
  await expect(status.locator("a")).toHaveCount(0);
  await page.evaluate(() => { (window as unknown as { releaseCard: () => void }).releaseCard(); });
  await expect(page.getByRole("alert")).toContainText("press the button again");
  await expect(status).toBeEmpty();
  expect(posted).toHaveLength(2);
  expect(posted[1]).toContain("press=press-2");
});

const TRY_AGAIN = "We couldn't get an answer. Check your connection and press the button again.";
const CARD_FIELDS = "Check the card number, expiry date and security code, then press the button again.";

test("L-0574: a rejected payment-method request asks to retry and posts no card", async ({ page }) => {
  const posted = await standIn(page, [{ state: "waiting", message: "Payment sent.", next_press: null }]);
  await page.evaluate(() => {
    (window as unknown as { cardReject: string }).cardReject = "provider outage detail 4242";
  });
  await page.getByRole("button", { name: "Confirm and pay $75" }).click();
  await expect(page.locator("#confirm-error")).toHaveText(TRY_AGAIN);
  await expect(page.locator("#confirm-error")).not.toContainText("Check the card number");
  await expect(page.locator("#confirm-error")).not.toContainText("provider outage");
  await expect(page.locator("#confirm-error")).not.toContainText("4242");
  expect(posted).toEqual([]);
});

test("L-0574: a validation error keeps field guidance, hides provider text and posts no card", async ({ page }) => {
  const posted = await standIn(page, [{ state: "waiting", message: "Payment sent.", next_press: null }]);
  await page.evaluate(() => {
    (window as unknown as { cardResult: object }).cardResult = {
      error: { type: "validation_error", message: "Your card number is incomplete. raw-provider-detail" },
    };
  });
  await page.getByRole("button", { name: "Confirm and pay $75" }).click();
  await expect(page.locator("#confirm-error")).toHaveText(CARD_FIELDS);
  await expect(page.locator("#confirm-error")).not.toContainText("incomplete");
  await expect(page.locator("#confirm-error")).not.toContainText("raw-provider-detail");
  expect(posted).toEqual([]);
});

test("L-0574: a refused card keeps field guidance, hides provider text and posts no card", async ({ page }) => {
  const posted = await standIn(page, [{ state: "waiting", message: "Payment sent.", next_press: null }]);
  await page.evaluate(() => {
    (window as unknown as { cardResult: object }).cardResult = {
      error: { type: "card_error", message: "Your card was declined. raw-provider-detail" },
    };
  });
  await page.getByRole("button", { name: "Confirm and pay $75" }).click();
  await expect(page.locator("#confirm-error")).toHaveText(CARD_FIELDS);
  await expect(page.locator("#confirm-error")).not.toContainText("declined");
  await expect(page.locator("#confirm-error")).not.toContainText("raw-provider-detail");
  expect(posted).toEqual([]);
});

test("L-0574: a Stripe error that is not about the card asks to retry and hides provider text", async ({ page }) => {
  const posted = await standIn(page, [{ state: "waiting", message: "Payment sent.", next_press: null }]);
  await page.evaluate(() => {
    (window as unknown as { cardResult: object }).cardResult = {
      error: { type: "api_connection_error", message: "provider outage detail 4242" },
    };
  });
  await page.getByRole("button", { name: "Confirm and pay $75" }).click();
  await expect(page.locator("#confirm-error")).toHaveText(TRY_AGAIN);
  await expect(page.locator("#confirm-error")).not.toContainText("Check the card number");
  await expect(page.locator("#confirm-error")).not.toContainText("provider outage");
  expect(posted).toEqual([]);
});

test("L-0574: a successful payment method still posts and shows the server reply", async ({ page }) => {
  const posted = await standIn(page, [{ state: "waiting", message: "Payment sent.", next_press: null }]);
  await page.getByRole("button", { name: "Confirm and pay $75" }).click();
  await expect(page.locator("#confirm-status")).toHaveText("Payment sent.");
  await expect(page.locator("#confirm-error")).toHaveText("");
  expect(posted).toHaveLength(1);
  expect(posted[0]).toContain("payment_method=pm_fake_card");
});

test("L-0575: a card error replaces the previous waiting message without a second POST", async ({ page }) => {
  const posted = await standIn(page, [{ state: "waiting", message: "Checking the job." }], false, "missing");
  const button = page.locator("#confirm-button");
  await button.click();
  await expect(page.getByRole("status")).toHaveText("Checking the job.");
  await page.locator("#save-card").check();
  await button.click();
  await expect(page.getByRole("alert")).toContainText("Reload this page to try again");
  await expect(page.getByRole("status")).toBeEmpty();
  expect(posted).toHaveLength(1);
});
