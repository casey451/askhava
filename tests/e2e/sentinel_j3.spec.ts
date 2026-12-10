// T969, TD-PRIV-02; PRIV-005/006/016/017/019/020/028; D-3891, D-3892, D-6334, D-6948, D-6982, D-6983. Fake data only.
// The J3 sentinel: `j3.ts`'s `runSentinelJourney` runs J3's own steps, unchanged, on the J3 canaries
// (sign-in, pause, refund, fee mode, safe mode and STOP, audit log, closing checks and By text), and T967's `runSentinel` scans every non-vault table, the server logs, cards, pages and
// pre-release business texts and emails at the pre-release and closing checkpoints against
// `verifyCheckpoint`'s exact recipient, release and disclosure inventory. Sentry envelopes and AI-stand-in
// input are T958's residual (D-6693, `journey_proof.ts:5`); AI transport proof is T966's.
import { test } from "./fixtures";
import { runSentinelJourney } from "./j3";
import { captureControls, detectorControls, runSentinel } from "./sentinel_helpers";
import { verifyCheckpoint } from "./sentinel_inventory";

test("TD-PRIV-02 J3 detector positive and harmless controls", () => {
  detectorControls();
});

test("TD-PRIV-02 J3 bounded process capture controls", () => {
  captureControls();
});

test("TD-PRIV-02 J3 full served journey, pre-release and closing privacy scans", async ({ page, browser, control }) => {
  test.setTimeout(1_800_000);
  await runSentinel("J3", page, browser, control, runSentinelJourney, verifyCheckpoint);
});
