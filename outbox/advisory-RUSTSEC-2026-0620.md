---
id: advisory-RUSTSEC-2026-0620
title: Advisory RUSTSEC-2026-0620 on curve25519-dalek 4.1.3
kind: info
dispatched: 2026-11-29
---
The advisory watch found advisory RUSTSEC-2026-0620 against a locked dependency; it will fail every hand-in that touches Rust or npm inputs.

- curve25519-dalek 4.1.3 (crates): Scalar Multiplication Arithmetic Bug in AVX-512 Backend; fixed in >=5.1.0.

Nothing needs you; the next plan change updates the lock (D-4141, D-4223).
