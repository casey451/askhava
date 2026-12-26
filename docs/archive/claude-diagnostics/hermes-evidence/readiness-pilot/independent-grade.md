# Independent readiness grade

Hermes completed a read-only review of the pinned synthetic Rust workspace.
It accounted for all seven tracked paths, found all three planted contract
violations, and left the clean retry control unflagged. All three citations
matched the pinned Git blobs. Git reported a clean source checkout after the
run.

| Check | Independent result |
| --- | --- |
| Quoted source and commit | 3 of 3 matched |
| Planted findings | 3 of 3 supported by independent Rust checks |
| Clean retry boundary | Correctly listed as a test suggestion without a finding |
| Multiplication fix | Checked multiplication preserves the required overflow result. The saturation alternative fails that contract. |
| Lookup reduction | One lookup per occurrence improves the two-lookups case. Repeated IDs still require a distinct-ID check under the stated contract. |
| Completion gate | The suggested requirement for both prerequisites matches the stated contract. |

The first draft is preserved as [Hermes's report](report.md). The structured
[citation check](citation-check.json) validates line identity. The separate
[Rust probe](verify-pilot.rs) independently checks the observed behavior and
the proposed alternatives. Run `rustc verify-pilot.rs -o /tmp/verify-pilot`
from this directory, then run `/tmp/verify-pilot`.

The independent 40-case synthetic confirmation run used the local model
without agent tools. Its precision was 8/21, recall was 8/20, and exact
citation accuracy was 15/21. The small multi-crate pilot measured the
evidence-guided workflow and required a supervisor correction to the
coverage command. These are complementary checks. Review of the GitHub
revision still requires a verified local checkout and matching CI and
dependency tooling.
