/// <reference types="node" />
// The built browser files served at /static/<crate>/ in a browser (T362, TD-SEC-62; PICK-009,
// A11Y-033, SEC-012; D-2633, D-1235).
//
// `Ci` runs `npm run build` before the journeys, so `app/portals/static/quote_page.js` exists and
// the CI server (no `LAFTLY_STATIC_DIR`) serves it from the repository. A job in Quotes ready with
// one quote is seeded through psql on DATABASE_URL, as pick_flow.spec.ts does; the page's script
// must load as JavaScript under the security headers with no console error, and a quote stored
// after load must give one status line, "1 new quote added below.", on the next 30-second poll
// (Playwright's clock runs it at once). Fake data only.
import { createHash, randomBytes } from "node:crypto";
import { spawnSync } from "node:child_process";
import type { Page } from "@playwright/test";
import { test, expect } from "./fixtures";

function psql(sql: string): void {
  const done = spawnSync("psql", [process.env.DATABASE_URL ?? "", "-v", "ON_ERROR_STOP=1", "-q", "-c", sql], { encoding: "utf8" });
  if (done.status !== 0) throw new Error(`psql failed: ${done.stderr}`);
}

/** A fake quote on the job whose quote-page token hashes to `hash`, received `minutes` from now. */
function addQuote(hash: string, minutes: number): void {
  psql(`INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, confirm_on_site, notes,
      original, ai_read, confirmed, received_at)
    SELECT job_id, gen_random_uuid(), 'firm', 19000, false, '', 'Sample wording T362 ${String(minutes)}',
      false, true, now() + interval '${String(minutes)} minutes'
    FROM jobs.quote_token WHERE token_hash = decode('${hash}', 'hex')`);
}

/** An open job or a job in Quotes ready with one quote; returns the page path and the token's hash. */
function seedQuotePage(status: "open" | "quotes_ready" = "quotes_ready"): { path: string; hash: string } {
  const token = randomBytes(32).toString("hex");
  const hash = createHash("sha256").update(token).digest("hex");
  psql(`WITH j AS (INSERT INTO jobs.job (status, emergency, created_at, status_at, timer_from)
      VALUES ('${status}', false, now(), now(), now()) RETURNING id),
    n AS (UPDATE jobs.job_number_next SET next = next + 1 RETURNING next - 1 AS n),
    num AS (INSERT INTO jobs.job_number (number, job_id, issued_at) SELECT n.n, j.id, now() FROM n, j)
    INSERT INTO jobs.quote_token (job_id, salt, key_version, token_hash, issued_at)
      SELECT id, decode(md5(random()::text), 'hex'), 1, decode('${hash}', 'hex'), now() FROM j`);
  if (status === "quotes_ready") addQuote(hash, 1);
  return { path: `/q/${token}`, hash };
}

test("TD-SEC-62 PICK-009 A11Y-033 SEC-012: the quote page's script loads with no console error and a later quote gives one status line", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  page.on("pageerror", (error) => errors.push(error.message));
  await page.clock.install();
  const { path, hash } = seedQuotePage();
  const script = page.waitForResponse((r) => new URL(r.url()).pathname === "/static/portals/quote_page.js");
  await page.goto(path);
  const served = await script;
  expect(served.status(), "the script's answer").toBe(200);
  const headers = served.headers();
  expect(headers["content-type"]).toContain("javascript");
  expect(headers["x-content-type-options"]).toBe("nosniff");
  expect(headers["content-security-policy"]).toContain("object-src 'none'");
  const status = page.locator("#quote-status");
  await expect(status).toHaveText("");
  await expect(page.locator("#quotes li[data-number]")).toHaveCount(1);
  addQuote(hash, 2);
  await page.clock.runFor(30_000);
  await expect(page.locator("#quotes li[data-number]")).toHaveCount(2);
  await expect(status).toHaveText("1 new quote added below.");
  expect(errors, "console errors").toEqual([]);
});

test("A11Y-033 PICK-053: announce edits and keep a choice only while its package matches", async ({ page }) => {
  await page.clock.install();
  await page.clock.pauseAt(new Date(Date.now() + 60_000));
  const { path, hash } = seedQuotePage();
  const job = `WHERE job_id = (SELECT job_id FROM jobs.quote_token WHERE token_hash = decode('${hash}', 'hex'))`;
  psql(`UPDATE quotes.quote SET format = 'tiers', amount_cents = NULL,
    tier_names = ARRAY['Basic', 'Plus'], tier_cents = ARRAY[10000, 80000]::bigint[] ${job}`);
  await page.goto(path);
  const status = page.locator("#quote-status");
  const plus = page.locator("#quote-1-tier-2");
  await expect(page.locator("#quote-1 .reply")).toHaveText("or reply 1 YES to get a link. Use the link to choose a package.");
  await plus.check();

  psql(`UPDATE quotes.quote SET tier_cents[1] = 12000, edited_at = now() ${job}`);
  await page.clock.runFor(30_000);
  await expect(status).toHaveText("1 quote changed. Check the updated quote.");
  await expect(plus).toBeChecked();

  psql(`UPDATE quotes.quote SET tier_cents[2] = 85000, edited_at = now() ${job}`);
  addQuote(hash, 2);
  await page.clock.runFor(30_000);
  await expect(status).toHaveText("1 new quote added below. 1 quote changed. Check the updated quote.");
  await expect(plus).not.toBeChecked();
  await expect(page.locator("#quote-2 .reply")).toHaveText("or reply 2 YES");
});

test("A11Y-033: closing before the first quote ends the wait and announces closure", async ({ page }) => {
  await page.clock.install();
  const { path, hash } = seedQuotePage("open");
  await page.goto(path);
  await expect(page.locator("#no-quotes")).toHaveText("No quotes yet. New quotes show up here as they come in.");
  await expect(page.locator("#close-request")).toBeVisible();
  psql(`UPDATE jobs.job SET status = 'closed', status_at = now()
    WHERE id = (SELECT job_id FROM jobs.quote_token WHERE token_hash = decode('${hash}', 'hex'))`);
  await page.clock.runFor(30_000);
  const closed = "This request is closed. No quotes came in.";
  await expect(page.locator("#quote-status")).toHaveText(closed);
  await expect(page.locator("#no-quotes, #close-request, #updates")).toHaveCount(0);
  await page.reload();
  await expect(page.locator("#no-quotes")).toHaveText(closed);
  await expect(page.locator("#quote-status")).toBeEmpty();
});

// The poller reads only headers on error. Chromium can leave the unused body
// pending, so wait for the browser to receive the status before advancing time.
async function observePoll(page: Page): Promise<void> {
  await page.evaluate(() => {
    const request = window.fetch.bind(window);
    window.fetch = async (...args) => {
      const response = await request(...args);
      if (response.url === location.href) {
        document.documentElement.dataset.pollStatus = String(response.status);
      }
      return response;
    };
  });
}

test("PICK-009 L-0583: a temporary failure preserves the list, then the final poll removes Pick buttons", async ({ page }) => {
  await page.clock.install();
  await page.clock.pauseAt(new Date(Date.now() + 60_000));
  const { path, hash } = seedQuotePage();
  await page.goto(path);
  const status = page.locator("#quote-status");
  await status.evaluate((node) => {
    const observer = new MutationObserver((records) => {
      const count = Number(node.getAttribute("data-announcements") ?? 0);
      node.setAttribute("data-announcements", String(count + records.length));
    });
    observer.observe(node, { childList: true });
  });
  await observePoll(page);
  let polls = 0;
  await page.route(path, async (route) => {
    polls += 1;
    if (polls === 1) {
      await route.fulfill({ status: 503, headers: { "Retry-After": "60" } });
    } else {
      await route.continue();
    }
  });
  const failed = page.waitForResponse((r) => r.status() === 503);
  await page.clock.runFor(30_000);
  await failed;
  await expect(page.locator("html")).toHaveAttribute("data-poll-status", "503");
  await expect(page.locator("#quotes li[data-number]")).toHaveCount(1);
  await expect(status).toBeEmpty();
  addQuote(hash, 2);
  await page.clock.runFor(30_000);
  expect(polls).toBe(1);
  await page.clock.runFor(30_000);
  await expect(page.locator("#quotes li[data-number]")).toHaveCount(2);
  await expect(status).toHaveText("1 new quote added below.");
  await expect(status).toHaveAttribute("data-announcements", "1");
  await expect(page.locator('#quotes [data-pickable="true"]')).toHaveCount(2);
  await page.locator("#quote-1 button").first().focus();
  await expect(page.locator("#quote-1 button").first()).toBeFocused();
  psql(`UPDATE jobs.job SET status = 'closed', status_at = now()
    WHERE id = (SELECT job_id FROM jobs.quote_token WHERE token_hash = decode('${hash}', 'hex'))`);
  await page.clock.runFor(30_000);
  await expect(page.locator("#quotes")).toHaveAttribute("data-live", "false");
  await expect(page.locator('#quotes [data-pickable="false"]')).toHaveCount(2);
  await expect(page.locator("#quotes button")).toHaveCount(0);
  await expect(page.locator("#quote-1")).toBeFocused();
  await page.clock.runFor(120_000);
  expect(polls).toBe(3);
  await expect(status).toHaveAttribute("data-announcements", "1");
});

test("PICK-009 L-0583: a rate limit waits for its HTTP date and a missing page ends polling", async ({ page }) => {
  await page.clock.install();
  const start = new Date(Date.now() + 60_000);
  await page.clock.pauseAt(start);
  const { path } = seedQuotePage();
  await page.goto(path);
  const retryAt = new Date(start.getTime() + 120_000).toUTCString();
  await observePoll(page);
  let polls = 0;
  await page.route(path, async (route) => {
    polls += 1;
    if (polls === 1) {
      await route.fulfill({ status: 429, headers: { "Retry-After": retryAt } });
    } else {
      await route.fulfill({ status: 404 });
    }
  });
  const limited = page.waitForResponse((r) => r.status() === 429);
  await page.clock.runFor(30_000);
  await limited;
  await expect(page.locator("html")).toHaveAttribute("data-poll-status", "429");
  await page.clock.runFor(60_000);
  expect(polls).toBe(1);
  const gone = page.waitForResponse((r) => r.status() === 404);
  await page.clock.runFor(30_000);
  await gone;
  await expect(page.locator("html")).toHaveAttribute("data-poll-status", "404");
  await page.clock.runFor(120_000);
  expect(polls).toBe(2);
  await expect(page.locator("#quote-status")).toBeEmpty();
});
