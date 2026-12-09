// T968, TD-PRIV-02; PRIV-005/006/016/017/019/020/028; D-3891, D-3892, D-6334, D-6794, D-6933. Fake data only.
// The J2 sentinel: T970's `runSentinelJourney` runs J2's own steps, unchanged, on the J2 canaries, and
// T967's `runSentinel` scans every non-vault table, the server logs, cards, pages and pre-release
// business texts and emails at the pre-release and closing checkpoints against `verifyCheckpoint`'s
// exact recipient, release and disclosure inventory. Sentry envelopes and AI-stand-in input are T958's
// residual (D-6693, `journey_proof.ts:5`); AI transport proof is T966's.
import { expect } from "@playwright/test";
import { test } from "./fixtures";
import { keyedUrl, psql } from "./keyed";
import { runSentinelJourney } from "./j2_full";
import { captureControls, detectorControls, runSentinel } from "./sentinel_helpers";
import { verifyCheckpoint } from "./sentinel_inventory";

/** D-6794: this spec's own sign-up address; `j2_full.ts` signs up from `JOURNEY_IP`, which j2_full.spec.ts spends. */
const SENTINEL_IP = "192.0.2.68";
const JOURNEY_IP = "192.0.2.181";
/** Today's sign-ups counted for one client IP (`portals.signups_per_ip`, `rate_limit::ip_bucket`). */
function signups(ip: string): number {
  return Number(psql(`SELECT coalesce(sum(hits),0) FROM core.rate_limit WHERE bucket='portals.signups_per_ip:ip:${ip}'`));
}

test("TD-PRIV-02 J2 detector positive and harmless controls", () => {
  detectorControls();
});

test("TD-PRIV-02 J2 bounded process capture controls", () => {
  captureControls();
});

test("TD-PRIV-02 J2 full served journey, pre-release and closing privacy scans", async ({ page, browser, control }) => {
  test.setTimeout(1_800_000);
  // The journey's `signup` sets its own context header, so this spec's address goes on each request it routes.
  const served = `${keyedUrl()}/**`;
  await page.context().route(served, (route) => route.continue({ headers: { ...route.request().headers(), "x-real-ip": SENTINEL_IP } }));
  const before = { own: signups(SENTINEL_IP), journey: signups(JOURNEY_IP) };
  try {
    await runSentinel("J2", page, browser, control, runSentinelJourney, verifyCheckpoint);
  } finally {
    await page.context().unroute(served);
  }
  expect(signups(SENTINEL_IP) - before.own).toBe(1);
  expect(signups(JOURNEY_IP)).toBe(before.journey);
});
