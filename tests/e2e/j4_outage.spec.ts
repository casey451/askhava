/// <reference types="node" />
import { test } from "./fixtures";
import { MOUSE } from "./j3";
import { before, begin, closingChecks, restore, step1Retries, step2Suspension, step3Stripe, step4Ai, step5Recover, type Before } from "./j4";
test.setTimeout(900_000);
let was: Before | undefined;
test.afterAll(async ({ browser }) => {
  test.setTimeout(180_000); // restore walks the owner's controls back step by step (sign-in, step-up, up to six saves)
  if (was !== undefined) await restore(browser, was);
});
test("J4 TD-TXT-15: Twilio refusing and suspended, Stripe unreachable, the AI down, recovery and the closing checks", async ({ page, control }) => {
  was = before();
  const j = await begin(page, control, MOUSE);
  await test.step("1. refused texts retry 3 times, then email and portal, or Casey's call-back (TXT-014, TXT-015)", () => step1Retries(j));
  await test.step("2. suspension recorded: texting paused, banner, web chat, call list, safety text (TXT-022 to TXT-024, WEB-007, WEB-009)", () => step2Suspension(j));
  await test.step("3. Stripe unreachable at Confirm: keys per attempt, 4-hour release, late success refunded once (FEE-016, FEE-018, FEE-021)", () => step3Stripe(j));
  await test.step("4. the AI down: fixed questions at once, safety text for sparks (INT-021, INT-003)", () => step4Ai(j));
  await test.step("5. recovery and the nightly reconcile (FEE-029)", () => step5Recover(j));
  await test.step("closing checks (TD-PRIV-02, TD-TXT-15)", () => closingChecks(j));
});
