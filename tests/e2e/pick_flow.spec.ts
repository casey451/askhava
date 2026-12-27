/// <reference types="node" />
// The quote page's pick review step in a browser (T055; TD-PICK-08, TD-PICK-24, TD-PICK-28,
// TD-PICK-30, TD-A11Y-02; PICK-016, PICK-017, A11Y-014, A11Y-031; D-1248 to D-1251).
//
// A job in Quotes ready with three quotes (#2 no longer available) is seeded through psql on
// DATABASE_URL, as tests/a11y/fixtures.ts does. Each POST goes with the browser's own headers
// (`Sec-Fetch-Site: same-origin`, `Origin: null` under `Referrer-Policy: no-referrer`; D-4292). The stored page
// pick and its result page are T187's (D-1248): here the final Pick shows "Nothing was picked" and
// nothing is picked (D-1251). The Spanish Terms line is checked in app/portals/src/tests/pick_flow.rs until the page
// reads the request's language (D-1249). Fake data only.
import { createHash, randomBytes } from "node:crypto";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { axeScan, WIDTHS } from "../a11y/fixtures";
import { test, expect } from "./fixtures";

/** The brand file the app embeds (app/core/data/brand.json, D-1932): expected brand words come from it. */
const BRAND = JSON.parse(readFileSync(join(import.meta.dirname, "..", "..", "app", "core", "data", "brand.json"), "utf8")) as {
  display_name: string;
};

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
      original, ai_read, confirmed, received_at, unavailable_at)
    SELECT j.id, gen_random_uuid(), 'firm', 19000, false, '', 'Sample wording from business ' || q.n,
      false, true, now() + q.n * interval '1 minute', CASE WHEN q.n = 2 THEN now() END
    FROM j, generate_series(1, 3) AS q(n)`;
  const done = spawnSync("psql", [process.env.DATABASE_URL ?? "", "-v", "ON_ERROR_STOP=1", "-q", "-c", sql], { encoding: "utf8" });
  if (done.status !== 0) throw new Error(`seeding the quote page failed: ${done.stderr}`);
  return `/q/${token}`;
}

async function openReview(page: Page, quote: number): Promise<string> {
  const path = seedQuotePage();
  await page.goto(path);
  const answer = page.waitForResponse((r) => r.request().method() === "POST");
  await page.getByRole("button", { name: `Pick #${String(quote)}` }).click();
  expect((await answer).status(), "the review step's POST").toBe(200);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(`Check your pick: quote #${String(quote)}`);
  return path;
}

test("TD-PICK-08 TD-PICK-24 PICK-017: the review step holds the code step, both PICK-017 lines and or reply 1 YES; Go back returns to the card", async ({ page }) => {
  const path = await openReview(page, 1);
  const main = page.locator("main");
  // PICK-029. This job has no linked homeowner, so the review cannot promise a text.
  await expect(main).toContainText("After you press Pick, we send you a 6-digit code. Type it on the next page to finish.");
  await expect(main).not.toContainText("we text a 6-digit code to your phone");
  await expect(main).toContainText("We'll pass your pick to the business and tell you when it's accepted.");
  await expect(main).toContainText("You're picking one business for this request. If it falls through, you can pick another quote.");
  await expect(main).toContainText(`You hire the business directly. ${BRAND.display_name} isn't part of your agreement with it.`);
  await expect(main).toContainText("or reply 1 YES");
  await page.getByRole("link", { name: "Go back" }).click();
  await expect(page).toHaveURL(new RegExp(`${path}\\?#quote-1$`));
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(/^Your quotes for request /);
  await expect(page.locator("#quote-1").getByRole("button", { name: "Pick #1" })).toBeVisible();
});

test("TD-PICK-30 PICK-016: in English, only the Terms line beside the final Pick, body size, link underlined in the header link colour; no $100 or liability words", async ({ page }) => {
  await openReview(page, 3);
  const beside = page.locator("#final-pick + p");
  await expect(beside).toHaveText("By picking, you agree to the Terms");
  await expect(page.locator("#final-pick ~ *")).toHaveCount(1);
  const look = await page.evaluate(() => {
    const style = (selector: string): CSSStyleDeclaration => {
      const node = document.querySelector(selector);
      if (node === null) throw new Error(`no ${selector}`);
      return getComputedStyle(node);
    };
    const line = style("#terms-line");
    const link = style("#terms-line a");
    return {
      lineSize: line.fontSize,
      bodySize: style("main li").fontSize,
      lineColour: line.color,
      linkColour: link.color,
      siteLinkColour: style("header a").color,
      underline: link.textDecorationLine,
    };
  });
  expect(look.lineSize).toBe(look.bodySize);
  expect(look.underline).toContain("underline");
  expect(look.linkColour).toBe(look.siteLinkColour);
  expect(look.linkColour).not.toBe(look.lineColour);
  const text = await page.locator("body").innerText();
  for (const banned of ["$100", "liability", "Liability", "key terms", "Key terms"]) expect(text).not.toContain(banned);
});

test("TD-PICK-28: the review step shows no end-time words", async ({ page }) => {
  await openReview(page, 1);
  const text = await page.locator("main").innerText();
  for (const banned of ["until", "confirm by", "a.m.", "p.m.", "business hours"]) expect(text).not.toContain(banned);
});

test("TD-A11Y-02: the final Pick is enabled and, before the code step, says nothing was picked", async ({ page }) => {
  await openReview(page, 1);
  await expect(page.getByRole("button", { name: "Pick #1" })).toBeEnabled();
  await page.locator("#share").check();
  await page.getByRole("button", { name: "Pick #1" }).click();
  await expect(page.locator("#pick-not-open")).toHaveText("Nothing was picked. Picking on this page isn't open yet, so no code was sent.");
  await expect(page.getByRole("button", { name: "Pick #1" })).toBeEnabled();
});

test("TD-A11Y-02: back on the quote page the status region is role=status, not assertive, and empty", async ({ page }) => {
  const path = await openReview(page, 1);
  await page.getByRole("link", { name: "Go back" }).click();
  await expect(page).toHaveURL(new RegExp(`${path}\\?#quote-1$`));
  const status = page.locator("#quote-status");
  await expect(status).toHaveAttribute("role", "status");
  await expect(status).not.toHaveAttribute("aria-live", "assertive");
  await expect(status).toBeEmpty();
});

test("TD-PICK-24 (axe part): the review step has no axe violation at 320, 768 and 1280 px", async ({ page }) => {
  await openReview(page, 1);
  for (const width of WIDTHS) {
    await page.setViewportSize({ width, height: 900 });
    const { violations } = await axeScan(page);
    expect(violations, `${String(width)} px`).toEqual([]);
  }
});
