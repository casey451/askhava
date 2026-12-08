// T222 J1 full core in the INT-043 order (docs/test-design.md section 5): CON-005, INT-002, INT-016,
// INT-017, INT-030, INT-039, INT-044, INT-027, INT-041, CARD-001, CARD-013, TXT-032, PICK-053, TXT-016,
// WORD-005, PICK-049, PICK-016, PICK-017, PICK-022, PICK-023, SEC-017, CALL-007, JOB-017, PICK-026, with
// TD-BIZ-22 and TD-BIZ-25's J1 half and the closing checks (TD-PRIV-02); D-5836, D-5979, D-6158, D-6165,
// D-6333. The steps live in ./j1_full (D-3892). Fake data only.
import { test } from "./fixtures";
import { closingChecks, dayThree, dropHvac, journey, maskedCall, pay, seedHvac, start, step2Zip, step3Questions, step4Card, step5Quotes, step6Pick } from "./j1_full";

test("J1 full SMS journey INT-043 through JOB-017", async ({ page, control }) => {
  test.setTimeout(300_000);
  const j = journey(page, control, "+19285550171", "Quillwyn Ashgrove", "861 Example Lane");
  try {
    // D-6849: the ROC import moves the clock to its slot, so it runs before her first text opens the request.
    await test.step("LIC-007 fixture businesses on the imported licences", () => seedHvac(j));
    await test.step("CON-005 first consent, no safety or heat", () => start(j, "AC blowing warm air"));
    await test.step("INT-016/017 ZIP and eligible coverage", () => step2Zip(j));
    await test.step("INT-030/039/044 urgency, questions, signed picture", () => step3Questions(j));
    await test.step("INT-027/041 CARD-001/013 summary and SEND", () => step4Card(j));
    await test.step("PICK-053 TXT-016 WORD-005 real ordered quotes", () => step5Quotes(j));
    await test.step("PICK-049/016/017 share and Verify", () => step6Pick(j));
    await test.step("PICK-022/023 SEC-017 payment and release", () => pay(j));
    await test.step("CALL-007 person-placed masked call", () => maskedCall(j));
    await test.step("JOB-017 PICK-026 day-three DONE and other quoter", () => dayThree(j));
    await test.step("TD-PRIV-02 TD-BIZ-22/25 closing evidence", () => closingChecks(j));
  } finally {
    dropHvac(j);
  }
});
