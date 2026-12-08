// T851 J2, TD-BIZ-22/25, TD-PRIV-02; BIZ-052, PICK-053, PICK-045, PICK-050, FEE-015; D-5836, D-5979, D-6165. Fake data only.
import { test } from "./fixtures";
import { journey, signup, activate, faucet, firmQuote, pickFirm, pay, statement, decline, closingChecks, closingNoCharge, secondRequest } from "./j2_full";

test("J2 full SMS journey signup through paid introduction and statement", async ({ page, control }) => {
  test.setTimeout(1_500_000);
  const j = journey(page, control, "+19285550181", "Zelda Juniper", "181 Example Quince Lane");
  await test.step("CON-019 LIC-006/027 signup and identity", () => signup(j));
  await test.step("BIZ-016/052/040/036 activation and email only", () => activate(j));
  await test.step("CARD-020 real faucet request", () => faucet(j));
  // D-6487: the second job's request goes the same morning, so one 5 p.m. digest lists both.
  const other = journey(page, control, "+19285550182", "Mira Hawthorn", "182 Sample Sorrel Road");
  await test.step("CARD-020 second real faucet request, same morning", () => secondRequest(other, j));
  await test.step("CARD-022 PICK-007/053/052 firm quote", () => firmQuote(j));
  await test.step("PICK-045/050 pick notice", () => pickFirm(j));
  await test.step("PICK-022 SEC-017 FEE-015 paid confirm", () => pay(j));
  await test.step("BIZ-015 FEE-030 exact statement CSV", () => statement(j));
  await test.step("TD-PRIV-02 TD-BIZ-22/25 paid closing evidence", () => closingChecks(j));
  await test.step("PICK-050 separate real pick Can't take it", () => decline(other, j));
  await test.step("M06 TD-PRIV-02 independent no-charge closing evidence", () => closingNoCharge(other));
});
