// T120, TD-PRIV-02 (TD-PRIV-13's panic, log-shape and schema cases are T966's Rust tests); PRIV-005/006/016/017/019/028;
// D-3891, D-6334, D-6792, D-6982, D-7006. Fake data only.
// The J1 sentinel: `j1_full.ts`'s `runSentinelJourney` runs J1's own steps, unchanged, on the J1 canary
// (`canaries("J1")`, +19285550148): intake, photo, name and address, card, both quotes, the page pick,
// the settled Confirm and charge, the released pick, the masked call, day three and the closing checks.
// T967's `runSentinel` scans every non-vault table, the server logs, cards, pages and pre-release
// business texts and emails at the pre-release (business Confirm page, before the press) and closing
// checkpoints against `verifyCheckpoint`'s exact recipient, release and disclosure inventory, so only
// the released business sees the spec-authorized fields and never her phone (PRIV-005, PRIV-006).
// Residuals for T958: the journey Sentry envelope and AI-stand-in input clauses (D-6792,
// `journey_proof.ts:5`) and the per-checkpoint keyed-web log proof (D-6982); AI transport proof is T966's.
import { test } from "./fixtures";
import { runSentinelJourney } from "./j1_full";
import { captureControls, detectorControls, runSentinel } from "./sentinel_helpers";
import { verifyCheckpoint } from "./sentinel_inventory";

test("TD-PRIV-02 J1 detector positive and harmless controls", () => {
  detectorControls();
});

test("TD-PRIV-02 J1 bounded process capture controls", () => {
  captureControls();
});

test("TD-PRIV-02 J1 full served journey, pre-release and closing privacy scans", async ({ page, browser, control }) => {
  test.setTimeout(1_800_000);
  await runSentinel("J1", page, browser, control, runSentinelJourney, verifyCheckpoint);
});
