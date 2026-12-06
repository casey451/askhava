/// <reference types="node" />
// Journey J4, the vendor outage, end to end with the mouse (T119; docs/test-design.md section 5 J4
// and its closing checks, TD-TXT-15, TD-PRIV-02; TXT-014, TXT-015, TXT-022, TXT-023, TXT-024,
// WEB-007, WEB-009, FEE-016, FEE-018, FEE-021, FEE-029, INT-003, INT-021; D-3844, D-3889, D-5657,
// D-5716). One test on the keyed binary: steps 1 and 2 By text, then web-and-email for steps 3 to 5
// and the closing checks (tests/e2e/j4.ts); late project (D-3893); `afterAll` restores the mode
// and the banner as read at the start. Fake data only.
import { test } from "./fixtures";
import { MOUSE } from "./j3";
import { before, begin, closingChecks, restore, step1Retries, step2Suspension, step3Stripe, step4Ai, step5Recover, type Before } from "./j4";

// Four retry rounds, a 4-hour Stripe-down wait and a nightly reconcile on the worker's app clock.
test.setTimeout(900_000);

let was: Before | undefined;

test.afterAll(async ({ browser }) => {
  if (was !== undefined) await restore(browser, was);
});

test("J4 TD-TXT-15: Twilio refusing and suspended, Stripe unreachable, the AI down, recovery and the closing checks", async ({ page, control }) => {
  was = before();
  const j = begin(page, control, MOUSE);
  await test.step("1. refused texts retry 3 times, then email and portal, or Casey's call-back (TXT-014, TXT-015)", () => step1Retries(j));
  await test.step("2. suspension recorded: texting paused, banner, web chat, call list, safety text (TXT-022 to TXT-024, WEB-007, WEB-009)", () => step2Suspension(j));
  await test.step("3. Stripe unreachable at Confirm: keys per attempt, 4-hour release, late success refunded once (FEE-016, FEE-018, FEE-021)", () => step3Stripe(j));
  await test.step("4. the AI down: fixed questions at once, safety text for sparks (INT-021, INT-003)", () => step4Ai(j));
  await test.step("5. recovery and the nightly reconcile (FEE-029)", () => step5Recover(j));
  await test.step("closing checks (TD-PRIV-02, TD-TXT-15)", () => closingChecks(j));
});
