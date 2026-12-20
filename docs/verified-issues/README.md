# Verified issues — remediation handoff

This folder is reserved for documentation only. No application code or tests are modified here. A candidate is not a confirmed defect merely because it appears in a prior review.

[Second review](second-pass.md) · [Outstanding evidence](remaining.md) · [All verdicts](log.csv)

## Completed review status

| Verdict | High | Medium | Low | Info | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| VALID | 3 | 121 | 408 | 14 | 546 |
| ALREADY_FIXED | 12 | 71 | 46 | 1 | 130 |
| NOT_A_BUG | 2 | 85 | 1215 | 90 | 1392 |
| DUPLICATE | 3 | 66 | 351 | 2 | 422 |
| UNSURE | 0 | 123 | 320 | 17 | 460 |

- Last L-ID checked: L-0394
- Checkpoint (UTC): 2026-12-20T01:09:26Z
- Historical checkpoint (L-0651, 2026-12-19T19:40:14.976Z): first bounded source-review checkpoint; 3 reports adjudicated. Security-category candidates were not processed in this checkpoint; only ordinary correctness reports were reviewed. No tests were executed. Main reviewed: `b493d96794f172ccc0124067cf0ec479e40fc71c`.

## Second pass progress

774 of 774 original UNSURE findings reassessed. The [original log](https://github.com/casey451/askhava/blob/cc3ae04677c1c948f530adae32799a9c8b735acf/docs/verified-issues/log.csv) preserves first-pass verdicts. The current log keeps one row per finding. Earlier reports remain available beneath each new assessment. Security conclusions rely on documented controls and recorded changes, without independent security testing.

## Queue reconciliation

The [review log](log.csv) accounts for all 2,950 listed findings (100%). Each row retains the main revision used for its assessment. The initial review excluded 19 board reservations. The supplemental review below covers those entries without changing board ownership. L-3210 is outside the candidate list.

## Checkpoint through L-1935

The 19 reserved security reports in batches 001–003 and 005–006 were reviewed in queue order against documented controls on main 96a52a5b760a1a9e1c0393aad98321a47f13a1bd with board 542aea19187ff1535b8745e40f5647d392a2a1f6. The cited revision was c689622aa5174f7c5047997243ecd85ce1d98c15. The review added 16 UNSURE referrals and three duplicates. The duplicate safety prompt reports point to L-1838 (already fixed). Emergency replay points to L-1941 (unverified). No security behavior was tested or confirmed.

## Report index

Start with VALID reports for proposed fixes and regression objectives. These include test defects. UNSURE reports require human review and include defensive referrals for unverified security claims. Duplicate rows point to the underlying assessment even when the original claim was dismissed or remains uncertain. Review was static. No tests or penetration testing were run and no application fixes were made.

### VALID · high (3)

[L-1673](high/L-1673.md) · [L-2219](high/L-2219.md) · [L-2506](high/L-2506.md)

### VALID · medium (121)

[L-0009](medium/L-0009.md) · [L-0052](medium/L-0052.md) · [L-0057](medium/L-0057.md) · [L-0064](medium/L-0064.md) · [L-0065](medium/L-0065.md) · [L-0136](medium/L-0136.md) · [L-0142](medium/L-0142.md) · [L-0200](medium/L-0200.md) · [L-0213](medium/L-0213.md) · [L-0336](medium/L-0336.md) · [L-0360](medium/L-0360.md) · [L-0381](medium/L-0381.md)

[L-0398](medium/L-0398.md) · [L-0473](medium/L-0473.md) · [L-0505](medium/L-0505.md) · [L-0569](medium/L-0569.md) · [L-0572](medium/L-0572.md) · [L-0573](medium/L-0573.md) · [L-0583](medium/L-0583.md) · [L-0634](medium/L-0634.md) · [L-0644](medium/L-0644.md) · [L-0658](medium/L-0658.md) · [L-0674](medium/L-0674.md) · [L-0711](medium/L-0711.md)

[L-0715](medium/L-0715.md) · [L-0719](medium/L-0719.md) · [L-0739](medium/L-0739.md) · [L-0748](medium/L-0748.md) · [L-0794](medium/L-0794.md) · [L-0864](medium/L-0864.md) · [L-0936](medium/L-0936.md) · [L-0942](medium/L-0942.md) · [L-1089](medium/L-1089.md) · [L-1415](medium/L-1415.md) · [L-1431](medium/L-1431.md) · [L-1472](medium/L-1472.md)

[L-1482](medium/L-1482.md) · [L-1499](medium/L-1499.md) · [L-1500](medium/L-1500.md) · [L-1567](medium/L-1567.md) · [L-1574](medium/L-1574.md) · [L-1580](medium/L-1580.md) · [L-1592](medium/L-1592.md) · [L-1593](medium/L-1593.md) · [L-1594](medium/L-1594.md) · [L-1595](medium/L-1595.md) · [L-1600](medium/L-1600.md) · [L-1604](medium/L-1604.md)

[L-1611](medium/L-1611.md) · [L-1615](medium/L-1615.md) · [L-1628](medium/L-1628.md) · [L-1633](medium/L-1633.md) · [L-1635](medium/L-1635.md) · [L-1662](medium/L-1662.md) · [L-1666](medium/L-1666.md) · [L-1670](medium/L-1670.md) · [L-1671](medium/L-1671.md) · [L-1672](medium/L-1672.md) · [L-1712](medium/L-1712.md) · [L-1778](medium/L-1778.md)

[L-1784](medium/L-1784.md) · [L-1792](medium/L-1792.md) · [L-1823](medium/L-1823.md) · [L-1846](medium/L-1846.md) · [L-1852](medium/L-1852.md) · [L-1858](medium/L-1858.md) · [L-1862](medium/L-1862.md) · [L-1865](medium/L-1865.md) · [L-1869](medium/L-1869.md) · [L-1883](medium/L-1883.md) · [L-1884](medium/L-1884.md) · [L-1888](medium/L-1888.md)

[L-1921](medium/L-1921.md) · [L-1981](medium/L-1981.md) · [L-1985](medium/L-1985.md) · [L-1988](medium/L-1988.md) · [L-2043](medium/L-2043.md) · [L-2049](medium/L-2049.md) · [L-2067](medium/L-2067.md) · [L-2068](medium/L-2068.md) · [L-2119](medium/L-2119.md) · [L-2132](medium/L-2132.md) · [L-2134](medium/L-2134.md) · [L-2140](medium/L-2140.md)

[L-2141](medium/L-2141.md) · [L-2158](medium/L-2158.md) · [L-2168](medium/L-2168.md) · [L-2214](medium/L-2214.md) · [L-2227](medium/L-2227.md) · [L-2228](medium/L-2228.md) · [L-2229](medium/L-2229.md) · [L-2235](medium/L-2235.md) · [L-2241](medium/L-2241.md) · [L-2280](medium/L-2280.md) · [L-2282](medium/L-2282.md) · [L-2287](medium/L-2287.md)

[L-2309](medium/L-2309.md) · [L-2415](medium/L-2415.md) · [L-2418](medium/L-2418.md) · [L-2425](medium/L-2425.md) · [L-2432](medium/L-2432.md) · [L-2433](medium/L-2433.md) · [L-2435](medium/L-2435.md) · [L-2438](medium/L-2438.md) · [L-2441](medium/L-2441.md) · [L-2445](medium/L-2445.md) · [L-2461](medium/L-2461.md) · [L-2661](medium/L-2661.md)

[L-2662](medium/L-2662.md) · [L-2689](medium/L-2689.md) · [L-2713](medium/L-2713.md) · [L-2723](medium/L-2723.md) · [L-2742](medium/L-2742.md) · [L-2748](medium/L-2748.md) · [L-2773](medium/L-2773.md) · [L-2797](medium/L-2797.md) · [L-2865](medium/L-2865.md) · [L-2912](medium/L-2912.md) · [L-2916](medium/L-2916.md) · [L-2921](medium/L-2921.md)

[L-2946](medium/L-2946.md)

### VALID · low (408)

[L-0016](low/L-0016.md) · [L-0019](low/L-0019.md) · [L-0022](low/L-0022.md) · [L-0025](low/L-0025.md) · [L-0027](low/L-0027.md) · [L-0031](low/L-0031.md) · [L-0038](low/L-0038.md) · [L-0039](low/L-0039.md) · [L-0047](low/L-0047.md) · [L-0056](low/L-0056.md) · [L-0061](low/L-0061.md) · [L-0070](low/L-0070.md)

[L-0072](low/L-0072.md) · [L-0080](low/L-0080.md) · [L-0097](low/L-0097.md) · [L-0105](low/L-0105.md) · [L-0109](low/L-0109.md) · [L-0110](low/L-0110.md) · [L-0111](low/L-0111.md) · [L-0115](low/L-0115.md) · [L-0116](low/L-0116.md) · [L-0126](low/L-0126.md) · [L-0128](low/L-0128.md) · [L-0134](low/L-0134.md)

[L-0135](low/L-0135.md) · [L-0137](low/L-0137.md) · [L-0140](low/L-0140.md) · [L-0143](low/L-0143.md) · [L-0146](low/L-0146.md) · [L-0150](low/L-0150.md) · [L-0155](low/L-0155.md) · [L-0156](low/L-0156.md) · [L-0167](low/L-0167.md) · [L-0179](low/L-0179.md) · [L-0197](low/L-0197.md) · [L-0212](low/L-0212.md)

[L-0215](low/L-0215.md) · [L-0220](low/L-0220.md) · [L-0226](low/L-0226.md) · [L-0229](low/L-0229.md) · [L-0244](low/L-0244.md) · [L-0249](low/L-0249.md) · [L-0255](low/L-0255.md) · [L-0262](low/L-0262.md) · [L-0270](low/L-0270.md) · [L-0281](low/L-0281.md) · [L-0284](low/L-0284.md) · [L-0289](low/L-0289.md)

[L-0293](low/L-0293.md) · [L-0304](low/L-0304.md) · [L-0306](low/L-0306.md) · [L-0307](low/L-0307.md) · [L-0311](low/L-0311.md) · [L-0317](low/L-0317.md) · [L-0319](low/L-0319.md) · [L-0323](low/L-0323.md) · [L-0325](low/L-0325.md) · [L-0327](low/L-0327.md) · [L-0342](low/L-0342.md) · [L-0343](low/L-0343.md)

[L-0346](low/L-0346.md) · [L-0347](low/L-0347.md) · [L-0352](low/L-0352.md) · [L-0356](low/L-0356.md) · [L-0367](low/L-0367.md) · [L-0370](low/L-0370.md) · [L-0371](low/L-0371.md) · [L-0372](low/L-0372.md) · [L-0373](low/L-0373.md) · [L-0379](low/L-0379.md) · [L-0400](low/L-0400.md) · [L-0402](low/L-0402.md)

[L-0403](low/L-0403.md) · [L-0410](low/L-0410.md) · [L-0413](low/L-0413.md) · [L-0414](low/L-0414.md) · [L-0415](low/L-0415.md) · [L-0417](low/L-0417.md) · [L-0441](low/L-0441.md) · [L-0442](low/L-0442.md) · [L-0443](low/L-0443.md) · [L-0467](low/L-0467.md) · [L-0482](low/L-0482.md) · [L-0488](low/L-0488.md)

[L-0489](low/L-0489.md) · [L-0492](low/L-0492.md) · [L-0499](low/L-0499.md) · [L-0500](low/L-0500.md) · [L-0507](low/L-0507.md) · [L-0511](low/L-0511.md) · [L-0516](low/L-0516.md) · [L-0519](low/L-0519.md) · [L-0521](low/L-0521.md) · [L-0528](low/L-0528.md) · [L-0530](low/L-0530.md) · [L-0533](low/L-0533.md)

[L-0538](low/L-0538.md) · [L-0542](low/L-0542.md) · [L-0544](low/L-0544.md) · [L-0545](low/L-0545.md) · [L-0553](low/L-0553.md) · [L-0563](low/L-0563.md) · [L-0574](low/L-0574.md) · [L-0575](low/L-0575.md) · [L-0576](low/L-0576.md) · [L-0590](low/L-0590.md) · [L-0595](low/L-0595.md) · [L-0601](low/L-0601.md)

[L-0604](low/L-0604.md) · [L-0609](low/L-0609.md) · [L-0616](low/L-0616.md) · [L-0620](low/L-0620.md) · [L-0626](low/L-0626.md) · [L-0629](low/L-0629.md) · [L-0638](low/L-0638.md) · [L-0643](low/L-0643.md) · [L-0656](low/L-0656.md) · [L-0662](low/L-0662.md) · [L-0663](low/L-0663.md) · [L-0675](low/L-0675.md)

[L-0676](low/L-0676.md) · [L-0679](low/L-0679.md) · [L-0680](low/L-0680.md) · [L-0681](low/L-0681.md) · [L-0698](low/L-0698.md) · [L-0699](low/L-0699.md) · [L-0700](low/L-0700.md) · [L-0701](low/L-0701.md) · [L-0709](low/L-0709.md) · [L-0722](low/L-0722.md) · [L-0724](low/L-0724.md) · [L-0757](low/L-0757.md)

[L-0769](low/L-0769.md) · [L-0772](low/L-0772.md) · [L-0774](low/L-0774.md) · [L-0775](low/L-0775.md) · [L-0777](low/L-0777.md) · [L-0789](low/L-0789.md) · [L-0803](low/L-0803.md) · [L-0808](low/L-0808.md) · [L-0816](low/L-0816.md) · [L-0828](low/L-0828.md) · [L-0841](low/L-0841.md) · [L-0862](low/L-0862.md)

[L-0863](low/L-0863.md) · [L-0871](low/L-0871.md) · [L-0879](low/L-0879.md) · [L-0894](low/L-0894.md) · [L-0898](low/L-0898.md) · [L-0906](low/L-0906.md) · [L-0923](low/L-0923.md) · [L-0926](low/L-0926.md) · [L-0927](low/L-0927.md) · [L-0928](low/L-0928.md) · [L-0931](low/L-0931.md) · [L-0932](low/L-0932.md)

[L-0933](low/L-0933.md) · [L-0938](low/L-0938.md) · [L-0956](low/L-0956.md) · [L-0960](low/L-0960.md) · [L-0963](low/L-0963.md) · [L-0967](low/L-0967.md) · [L-1210](low/L-1210.md) · [L-1255](low/L-1255.md) · [L-1277](low/L-1277.md) · [L-1315](low/L-1315.md) · [L-1338](low/L-1338.md) · [L-1395](low/L-1395.md)

[L-1404](low/L-1404.md) · [L-1410](low/L-1410.md) · [L-1419](low/L-1419.md) · [L-1423](low/L-1423.md) · [L-1436](low/L-1436.md) · [L-1440](low/L-1440.md) · [L-1442](low/L-1442.md) · [L-1445](low/L-1445.md) · [L-1469](low/L-1469.md) · [L-1470](low/L-1470.md) · [L-1487](low/L-1487.md) · [L-1495](low/L-1495.md)

[L-1496](low/L-1496.md) · [L-1497](low/L-1497.md) · [L-1505](low/L-1505.md) · [L-1506](low/L-1506.md) · [L-1521](low/L-1521.md) · [L-1535](low/L-1535.md) · [L-1540](low/L-1540.md) · [L-1546](low/L-1546.md) · [L-1560](low/L-1560.md) · [L-1561](low/L-1561.md) · [L-1563](low/L-1563.md) · [L-1588](low/L-1588.md)

[L-1602](low/L-1602.md) · [L-1606](low/L-1606.md) · [L-1623](low/L-1623.md) · [L-1626](low/L-1626.md) · [L-1630](low/L-1630.md) · [L-1634](low/L-1634.md) · [L-1645](low/L-1645.md) · [L-1648](low/L-1648.md) · [L-1650](low/L-1650.md) · [L-1653](low/L-1653.md) · [L-1654](low/L-1654.md) · [L-1655](low/L-1655.md)

[L-1657](low/L-1657.md) · [L-1659](low/L-1659.md) · [L-1661](low/L-1661.md) · [L-1663](low/L-1663.md) · [L-1667](low/L-1667.md) · [L-1680](low/L-1680.md) · [L-1686](low/L-1686.md) · [L-1688](low/L-1688.md) · [L-1692](low/L-1692.md) · [L-1699](low/L-1699.md) · [L-1711](low/L-1711.md) · [L-1721](low/L-1721.md)

[L-1726](low/L-1726.md) · [L-1727](low/L-1727.md) · [L-1733](low/L-1733.md) · [L-1741](low/L-1741.md) · [L-1747](low/L-1747.md) · [L-1748](low/L-1748.md) · [L-1749](low/L-1749.md) · [L-1751](low/L-1751.md) · [L-1752](low/L-1752.md) · [L-1762](low/L-1762.md) · [L-1786](low/L-1786.md) · [L-1790](low/L-1790.md)

[L-1791](low/L-1791.md) · [L-1796](low/L-1796.md) · [L-1801](low/L-1801.md) · [L-1820](low/L-1820.md) · [L-1827](low/L-1827.md) · [L-1831](low/L-1831.md) · [L-1836](low/L-1836.md) · [L-1849](low/L-1849.md) · [L-1854](low/L-1854.md) · [L-1873](low/L-1873.md) · [L-1874](low/L-1874.md) · [L-1875](low/L-1875.md)

[L-1877](low/L-1877.md) · [L-1878](low/L-1878.md) · [L-1880](low/L-1880.md) · [L-1881](low/L-1881.md) · [L-1904](low/L-1904.md) · [L-1919](low/L-1919.md) · [L-1926](low/L-1926.md) · [L-1933](low/L-1933.md) · [L-1944](low/L-1944.md) · [L-1948](low/L-1948.md) · [L-1961](low/L-1961.md) · [L-1964](low/L-1964.md)

[L-1973](low/L-1973.md) · [L-1974](low/L-1974.md) · [L-1977](low/L-1977.md) · [L-1983](low/L-1983.md) · [L-1989](low/L-1989.md) · [L-1992](low/L-1992.md) · [L-1995](low/L-1995.md) · [L-2005](low/L-2005.md) · [L-2008](low/L-2008.md) · [L-2011](low/L-2011.md) · [L-2014](low/L-2014.md) · [L-2016](low/L-2016.md)

[L-2019](low/L-2019.md) · [L-2020](low/L-2020.md) · [L-2021](low/L-2021.md) · [L-2026](low/L-2026.md) · [L-2027](low/L-2027.md) · [L-2032](low/L-2032.md) · [L-2042](low/L-2042.md) · [L-2048](low/L-2048.md) · [L-2056](low/L-2056.md) · [L-2057](low/L-2057.md) · [L-2060](low/L-2060.md) · [L-2061](low/L-2061.md)

[L-2066](low/L-2066.md) · [L-2073](low/L-2073.md) · [L-2080](low/L-2080.md) · [L-2087](low/L-2087.md) · [L-2089](low/L-2089.md) · [L-2093](low/L-2093.md) · [L-2097](low/L-2097.md) · [L-2099](low/L-2099.md) · [L-2112](low/L-2112.md) · [L-2117](low/L-2117.md) · [L-2120](low/L-2120.md) · [L-2127](low/L-2127.md)

[L-2135](low/L-2135.md) · [L-2137](low/L-2137.md) · [L-2143](low/L-2143.md) · [L-2153](low/L-2153.md) · [L-2156](low/L-2156.md) · [L-2185](low/L-2185.md) · [L-2194](low/L-2194.md) · [L-2195](low/L-2195.md) · [L-2200](low/L-2200.md) · [L-2203](low/L-2203.md) · [L-2204](low/L-2204.md) · [L-2216](low/L-2216.md)

[L-2230](low/L-2230.md) · [L-2239](low/L-2239.md) · [L-2250](low/L-2250.md) · [L-2254](low/L-2254.md) · [L-2260](low/L-2260.md) · [L-2271](low/L-2271.md) · [L-2272](low/L-2272.md) · [L-2284](low/L-2284.md) · [L-2290](low/L-2290.md) · [L-2313](low/L-2313.md) · [L-2321](low/L-2321.md) · [L-2331](low/L-2331.md)

[L-2356](low/L-2356.md) · [L-2362](low/L-2362.md) · [L-2366](low/L-2366.md) · [L-2378](low/L-2378.md) · [L-2383](low/L-2383.md) · [L-2388](low/L-2388.md) · [L-2401](low/L-2401.md) · [L-2414](low/L-2414.md) · [L-2428](low/L-2428.md) · [L-2429](low/L-2429.md) · [L-2430](low/L-2430.md) · [L-2436](low/L-2436.md)

[L-2437](low/L-2437.md) · [L-2439](low/L-2439.md) · [L-2460](low/L-2460.md) · [L-2465](low/L-2465.md) · [L-2471](low/L-2471.md) · [L-2472](low/L-2472.md) · [L-2473](low/L-2473.md) · [L-2476](low/L-2476.md) · [L-2480](low/L-2480.md) · [L-2486](low/L-2486.md) · [L-2487](low/L-2487.md) · [L-2488](low/L-2488.md)

[L-2492](low/L-2492.md) · [L-2523](low/L-2523.md) · [L-2524](low/L-2524.md) · [L-2525](low/L-2525.md) · [L-2529](low/L-2529.md) · [L-2533](low/L-2533.md) · [L-2542](low/L-2542.md) · [L-2543](low/L-2543.md) · [L-2544](low/L-2544.md) · [L-2545](low/L-2545.md) · [L-2548](low/L-2548.md) · [L-2550](low/L-2550.md)

[L-2552](low/L-2552.md) · [L-2553](low/L-2553.md) · [L-2557](low/L-2557.md) · [L-2560](low/L-2560.md) · [L-2565](low/L-2565.md) · [L-2568](low/L-2568.md) · [L-2574](low/L-2574.md) · [L-2584](low/L-2584.md) · [L-2585](low/L-2585.md) · [L-2589](low/L-2589.md) · [L-2595](low/L-2595.md) · [L-2598](low/L-2598.md)

[L-2616](low/L-2616.md) · [L-2629](low/L-2629.md) · [L-2654](low/L-2654.md) · [L-2658](low/L-2658.md) · [L-2673](low/L-2673.md) · [L-2675](low/L-2675.md) · [L-2680](low/L-2680.md) · [L-2681](low/L-2681.md) · [L-2682](low/L-2682.md) · [L-2684](low/L-2684.md) · [L-2694](low/L-2694.md) · [L-2710](low/L-2710.md)

[L-2714](low/L-2714.md) · [L-2718](low/L-2718.md) · [L-2720](low/L-2720.md) · [L-2724](low/L-2724.md) · [L-2729](low/L-2729.md) · [L-2736](low/L-2736.md) · [L-2760](low/L-2760.md) · [L-2766](low/L-2766.md) · [L-2774](low/L-2774.md) · [L-2790](low/L-2790.md) · [L-2793](low/L-2793.md) · [L-2799](low/L-2799.md)

[L-2801](low/L-2801.md) · [L-2804](low/L-2804.md) · [L-2806](low/L-2806.md) · [L-2819](low/L-2819.md) · [L-2820](low/L-2820.md) · [L-2836](low/L-2836.md) · [L-2840](low/L-2840.md) · [L-2844](low/L-2844.md) · [L-2850](low/L-2850.md) · [L-2857](low/L-2857.md) · [L-2858](low/L-2858.md) · [L-2859](low/L-2859.md)

[L-2862](low/L-2862.md) · [L-2866](low/L-2866.md) · [L-2868](low/L-2868.md) · [L-2873](low/L-2873.md) · [L-2876](low/L-2876.md) · [L-2881](low/L-2881.md) · [L-2895](low/L-2895.md) · [L-2896](low/L-2896.md) · [L-2902](low/L-2902.md) · [L-2909](low/L-2909.md) · [L-2911](low/L-2911.md) · [L-2925](low/L-2925.md)

### VALID · info (14)

[L-0042](info/L-0042.md) · [L-0071](info/L-0071.md) · [L-0344](info/L-0344.md) · [L-0522](info/L-0522.md) · [L-0767](info/L-0767.md) · [L-0969](info/L-0969.md) · [L-1558](info/L-1558.md) · [L-1608](info/L-1608.md) · [L-1754](info/L-1754.md) · [L-1892](info/L-1892.md) · [L-1997](info/L-1997.md) · [L-2098](info/L-2098.md)

[L-2478](info/L-2478.md) · [L-2900](info/L-2900.md)

### UNSURE · medium (123)

[L-0032](medium/L-0032.md) · [L-0103](medium/L-0103.md) · [L-0144](medium/L-0144.md) · [L-0157](medium/L-0157.md) · [L-0201](medium/L-0201.md) · [L-0206](medium/L-0206.md) · [L-0233](medium/L-0233.md) · [L-0238](medium/L-0238.md) · [L-0253](medium/L-0253.md) · [L-0267](medium/L-0267.md) · [L-0314](medium/L-0314.md) · [L-0369](medium/L-0369.md)

[L-0387](medium/L-0387.md) · [L-0393](medium/L-0393.md) · [L-0439](medium/L-0439.md) · [L-0474](medium/L-0474.md) · [L-0486](medium/L-0486.md) · [L-0549](medium/L-0549.md) · [L-0550](medium/L-0550.md) · [L-0566](medium/L-0566.md) · [L-0652](medium/L-0652.md) · [L-0792](medium/L-0792.md) · [L-0796](medium/L-0796.md) · [L-0800](medium/L-0800.md)

[L-0818](medium/L-0818.md) · [L-0821](medium/L-0821.md) · [L-0834](medium/L-0834.md) · [L-0872](medium/L-0872.md) · [L-0882](medium/L-0882.md) · [L-0896](medium/L-0896.md) · [L-0919](medium/L-0919.md) · [L-0922](medium/L-0922.md) · [L-0940](medium/L-0940.md) · [L-0972](medium/L-0972.md) · [L-0976](medium/L-0976.md) · [L-0987](medium/L-0987.md)

[L-0990](medium/L-0990.md) · [L-1051](medium/L-1051.md) · [L-1080](medium/L-1080.md) · [L-1102](medium/L-1102.md) · [L-1104](medium/L-1104.md) · [L-1133](medium/L-1133.md) · [L-1138](medium/L-1138.md) · [L-1151](medium/L-1151.md) · [L-1164](medium/L-1164.md) · [L-1176](medium/L-1176.md) · [L-1184](medium/L-1184.md) · [L-1190](medium/L-1190.md)

[L-1219](medium/L-1219.md) · [L-1220](medium/L-1220.md) · [L-1232](medium/L-1232.md) · [L-1240](medium/L-1240.md) · [L-1246](medium/L-1246.md) · [L-1287](medium/L-1287.md) · [L-1289](medium/L-1289.md) · [L-1290](medium/L-1290.md) · [L-1320](medium/L-1320.md) · [L-1353](medium/L-1353.md) · [L-1363](medium/L-1363.md) · [L-1364](medium/L-1364.md)

[L-1365](medium/L-1365.md) · [L-1370](medium/L-1370.md) · [L-1386](medium/L-1386.md) · [L-1392](medium/L-1392.md) · [L-1400](medium/L-1400.md) · [L-1401](medium/L-1401.md) · [L-1403](medium/L-1403.md) · [L-1425](medium/L-1425.md) · [L-1493](medium/L-1493.md) · [L-1510](medium/L-1510.md) · [L-1557](medium/L-1557.md) · [L-1578](medium/L-1578.md)

[L-1609](medium/L-1609.md) · [L-1613](medium/L-1613.md) · [L-1618](medium/L-1618.md) · [L-1638](medium/L-1638.md) · [L-1643](medium/L-1643.md) · [L-1772](medium/L-1772.md) · [L-1773](medium/L-1773.md) · [L-1916](medium/L-1916.md) · [L-1917](medium/L-1917.md) · [L-1935](medium/L-1935.md) · [L-1939](medium/L-1939.md) · [L-1967](medium/L-1967.md)

[L-1968](medium/L-1968.md) · [L-1996](medium/L-1996.md) · [L-1999](medium/L-1999.md) · [L-2041](medium/L-2041.md) · [L-2050](medium/L-2050.md) · [L-2094](medium/L-2094.md) · [L-2108](medium/L-2108.md) · [L-2175](medium/L-2175.md) · [L-2189](medium/L-2189.md) · [L-2226](medium/L-2226.md) · [L-2237](medium/L-2237.md) · [L-2259](medium/L-2259.md)

[L-2373](medium/L-2373.md) · [L-2398](medium/L-2398.md) · [L-2400](medium/L-2400.md) · [L-2514](medium/L-2514.md) · [L-2515](medium/L-2515.md) · [L-2520](medium/L-2520.md) · [L-2521](medium/L-2521.md) · [L-2535](medium/L-2535.md) · [L-2537](medium/L-2537.md) · [L-2540](medium/L-2540.md) · [L-2541](medium/L-2541.md) · [L-2547](medium/L-2547.md)

[L-2588](medium/L-2588.md) · [L-2612](medium/L-2612.md) · [L-2640](medium/L-2640.md) · [L-2647](medium/L-2647.md) · [L-2653](medium/L-2653.md) · [L-2706](medium/L-2706.md) · [L-2711](medium/L-2711.md) · [L-2716](medium/L-2716.md) · [L-2757](medium/L-2757.md) · [L-2780](medium/L-2780.md) · [L-2846](medium/L-2846.md) · [L-2867](medium/L-2867.md)

[L-2913](medium/L-2913.md) · [L-2917](medium/L-2917.md) · [L-2922](medium/L-2922.md)

### UNSURE · low (320)

[L-0013](low/L-0013.md) · [L-0015](low/L-0015.md) · [L-0017](low/L-0017.md) · [L-0028](low/L-0028.md) · [L-0029](low/L-0029.md) · [L-0033](low/L-0033.md) · [L-0055](low/L-0055.md) · [L-0078](low/L-0078.md) · [L-0099](low/L-0099.md) · [L-0102](low/L-0102.md) · [L-0104](low/L-0104.md) · [L-0106](low/L-0106.md)

[L-0118](low/L-0118.md) · [L-0119](low/L-0119.md) · [L-0120](low/L-0120.md) · [L-0121](low/L-0121.md) · [L-0125](low/L-0125.md) · [L-0130](low/L-0130.md) · [L-0152](low/L-0152.md) · [L-0158](low/L-0158.md) · [L-0160](low/L-0160.md) · [L-0162](low/L-0162.md) · [L-0164](low/L-0164.md) · [L-0168](low/L-0168.md)

[L-0170](low/L-0170.md) · [L-0171](low/L-0171.md) · [L-0172](low/L-0172.md) · [L-0177](low/L-0177.md) · [L-0181](low/L-0181.md) · [L-0183](low/L-0183.md) · [L-0189](low/L-0189.md) · [L-0190](low/L-0190.md) · [L-0192](low/L-0192.md) · [L-0195](low/L-0195.md) · [L-0202](low/L-0202.md) · [L-0204](low/L-0204.md)

[L-0205](low/L-0205.md) · [L-0251](low/L-0251.md) · [L-0258](low/L-0258.md) · [L-0263](low/L-0263.md) · [L-0264](low/L-0264.md) · [L-0277](low/L-0277.md) · [L-0278](low/L-0278.md) · [L-0282](low/L-0282.md) · [L-0302](low/L-0302.md) · [L-0308](low/L-0308.md) · [L-0309](low/L-0309.md) · [L-0335](low/L-0335.md)

[L-0338](low/L-0338.md) · [L-0361](low/L-0361.md) · [L-0362](low/L-0362.md) · [L-0364](low/L-0364.md) · [L-0366](low/L-0366.md) · [L-0368](low/L-0368.md) · [L-0377](low/L-0377.md) · [L-0388](low/L-0388.md) · [L-0389](low/L-0389.md) · [L-0394](low/L-0394.md) · [L-0397](low/L-0397.md) · [L-0404](low/L-0404.md)

[L-0405](low/L-0405.md) · [L-0422](low/L-0422.md) · [L-0427](low/L-0427.md) · [L-0428](low/L-0428.md) · [L-0432](low/L-0432.md) · [L-0433](low/L-0433.md) · [L-0434](low/L-0434.md) · [L-0436](low/L-0436.md) · [L-0437](low/L-0437.md) · [L-0476](low/L-0476.md) · [L-0477](low/L-0477.md) · [L-0481](low/L-0481.md)

[L-0491](low/L-0491.md) · [L-0503](low/L-0503.md) · [L-0508](low/L-0508.md) · [L-0518](low/L-0518.md) · [L-0526](low/L-0526.md) · [L-0556](low/L-0556.md) · [L-0578](low/L-0578.md) · [L-0581](low/L-0581.md) · [L-0599](low/L-0599.md) · [L-0600](low/L-0600.md) · [L-0613](low/L-0613.md) · [L-0628](low/L-0628.md)

[L-0645](low/L-0645.md) · [L-0697](low/L-0697.md) · [L-0702](low/L-0702.md) · [L-0703](low/L-0703.md) · [L-0716](low/L-0716.md) · [L-0734](low/L-0734.md) · [L-0735](low/L-0735.md) · [L-0754](low/L-0754.md) · [L-0797](low/L-0797.md) · [L-0802](low/L-0802.md) · [L-0805](low/L-0805.md) · [L-0812](low/L-0812.md)

[L-0813](low/L-0813.md) · [L-0817](low/L-0817.md) · [L-0822](low/L-0822.md) · [L-0852](low/L-0852.md) · [L-0854](low/L-0854.md) · [L-0867](low/L-0867.md) · [L-0869](low/L-0869.md) · [L-0873](low/L-0873.md) · [L-0874](low/L-0874.md) · [L-0877](low/L-0877.md) · [L-0880](low/L-0880.md) · [L-0885](low/L-0885.md)

[L-0891](low/L-0891.md) · [L-0893](low/L-0893.md) · [L-0895](low/L-0895.md) · [L-0897](low/L-0897.md) · [L-0912](low/L-0912.md) · [L-0913](low/L-0913.md) · [L-0914](low/L-0914.md) · [L-0917](low/L-0917.md) · [L-0920](low/L-0920.md) · [L-0925](low/L-0925.md) · [L-0949](low/L-0949.md) · [L-0950](low/L-0950.md)

[L-0952](low/L-0952.md) · [L-0962](low/L-0962.md) · [L-0964](low/L-0964.md) · [L-0966](low/L-0966.md) · [L-0968](low/L-0968.md) · [L-0973](low/L-0973.md) · [L-0978](low/L-0978.md) · [L-1014](low/L-1014.md) · [L-1057](low/L-1057.md) · [L-1065](low/L-1065.md) · [L-1082](low/L-1082.md) · [L-1084](low/L-1084.md)

[L-1091](low/L-1091.md) · [L-1114](low/L-1114.md) · [L-1139](low/L-1139.md) · [L-1143](low/L-1143.md) · [L-1157](low/L-1157.md) · [L-1169](low/L-1169.md) · [L-1177](low/L-1177.md) · [L-1202](low/L-1202.md) · [L-1236](low/L-1236.md) · [L-1241](low/L-1241.md) · [L-1259](low/L-1259.md) · [L-1263](low/L-1263.md)

[L-1272](low/L-1272.md) · [L-1274](low/L-1274.md) · [L-1282](low/L-1282.md) · [L-1284](low/L-1284.md) · [L-1291](low/L-1291.md) · [L-1298](low/L-1298.md) · [L-1301](low/L-1301.md) · [L-1333](low/L-1333.md) · [L-1345](low/L-1345.md) · [L-1346](low/L-1346.md) · [L-1356](low/L-1356.md) · [L-1373](low/L-1373.md)

[L-1375](low/L-1375.md) · [L-1382](low/L-1382.md) · [L-1383](low/L-1383.md) · [L-1384](low/L-1384.md) · [L-1385](low/L-1385.md) · [L-1387](low/L-1387.md) · [L-1389](low/L-1389.md) · [L-1393](low/L-1393.md) · [L-1394](low/L-1394.md) · [L-1428](low/L-1428.md) · [L-1435](low/L-1435.md) · [L-1438](low/L-1438.md)

[L-1441](low/L-1441.md) · [L-1443](low/L-1443.md) · [L-1447](low/L-1447.md) · [L-1457](low/L-1457.md) · [L-1467](low/L-1467.md) · [L-1480](low/L-1480.md) · [L-1491](low/L-1491.md) · [L-1494](low/L-1494.md) · [L-1511](low/L-1511.md) · [L-1513](low/L-1513.md) · [L-1525](low/L-1525.md) · [L-1527](low/L-1527.md)

[L-1548](low/L-1548.md) · [L-1549](low/L-1549.md) · [L-1577](low/L-1577.md) · [L-1581](low/L-1581.md) · [L-1586](low/L-1586.md) · [L-1622](low/L-1622.md) · [L-1641](low/L-1641.md) · [L-1735](low/L-1735.md) · [L-1804](low/L-1804.md) · [L-1819](low/L-1819.md) · [L-1857](low/L-1857.md) · [L-1861](low/L-1861.md)

[L-1863](low/L-1863.md) · [L-1932](low/L-1932.md) · [L-1934](low/L-1934.md) · [L-1936](low/L-1936.md) · [L-1941](low/L-1941.md) · [L-1962](low/L-1962.md) · [L-2003](low/L-2003.md) · [L-2023](low/L-2023.md) · [L-2024](low/L-2024.md) · [L-2025](low/L-2025.md) · [L-2037](low/L-2037.md) · [L-2044](low/L-2044.md)

[L-2045](low/L-2045.md) · [L-2046](low/L-2046.md) · [L-2047](low/L-2047.md) · [L-2072](low/L-2072.md) · [L-2079](low/L-2079.md) · [L-2102](low/L-2102.md) · [L-2104](low/L-2104.md) · [L-2105](low/L-2105.md) · [L-2107](low/L-2107.md) · [L-2129](low/L-2129.md) · [L-2133](low/L-2133.md) · [L-2152](low/L-2152.md)

[L-2174](low/L-2174.md) · [L-2186](low/L-2186.md) · [L-2191](low/L-2191.md) · [L-2193](low/L-2193.md) · [L-2212](low/L-2212.md) · [L-2251](low/L-2251.md) · [L-2274](low/L-2274.md) · [L-2275](low/L-2275.md) · [L-2281](low/L-2281.md) · [L-2289](low/L-2289.md) · [L-2298](low/L-2298.md) · [L-2312](low/L-2312.md)

[L-2320](low/L-2320.md) · [L-2323](low/L-2323.md) · [L-2325](low/L-2325.md) · [L-2327](low/L-2327.md) · [L-2334](low/L-2334.md) · [L-2368](low/L-2368.md) · [L-2382](low/L-2382.md) · [L-2390](low/L-2390.md) · [L-2394](low/L-2394.md) · [L-2395](low/L-2395.md) · [L-2396](low/L-2396.md) · [L-2397](low/L-2397.md)

[L-2399](low/L-2399.md) · [L-2403](low/L-2403.md) · [L-2407](low/L-2407.md) · [L-2408](low/L-2408.md) · [L-2419](low/L-2419.md) · [L-2451](low/L-2451.md) · [L-2452](low/L-2452.md) · [L-2463](low/L-2463.md) · [L-2467](low/L-2467.md) · [L-2503](low/L-2503.md) · [L-2508](low/L-2508.md) · [L-2516](low/L-2516.md)

[L-2517](low/L-2517.md) · [L-2522](low/L-2522.md) · [L-2534](low/L-2534.md) · [L-2538](low/L-2538.md) · [L-2539](low/L-2539.md) · [L-2549](low/L-2549.md) · [L-2554](low/L-2554.md) · [L-2556](low/L-2556.md) · [L-2561](low/L-2561.md) · [L-2562](low/L-2562.md) · [L-2582](low/L-2582.md) · [L-2583](low/L-2583.md)

[L-2592](low/L-2592.md) · [L-2594](low/L-2594.md) · [L-2613](low/L-2613.md) · [L-2614](low/L-2614.md) · [L-2619](low/L-2619.md) · [L-2621](low/L-2621.md) · [L-2633](low/L-2633.md) · [L-2634](low/L-2634.md) · [L-2635](low/L-2635.md) · [L-2636](low/L-2636.md) · [L-2637](low/L-2637.md) · [L-2638](low/L-2638.md)

[L-2645](low/L-2645.md) · [L-2648](low/L-2648.md) · [L-2650](low/L-2650.md) · [L-2651](low/L-2651.md) · [L-2652](low/L-2652.md) · [L-2665](low/L-2665.md) · [L-2670](low/L-2670.md) · [L-2674](low/L-2674.md) · [L-2676](low/L-2676.md) · [L-2678](low/L-2678.md) · [L-2679](low/L-2679.md) · [L-2685](low/L-2685.md)

[L-2697](low/L-2697.md) · [L-2700](low/L-2700.md) · [L-2701](low/L-2701.md) · [L-2702](low/L-2702.md) · [L-2703](low/L-2703.md) · [L-2704](low/L-2704.md) · [L-2705](low/L-2705.md) · [L-2707](low/L-2707.md) · [L-2709](low/L-2709.md) · [L-2737](low/L-2737.md) · [L-2739](low/L-2739.md) · [L-2741](low/L-2741.md)

[L-2745](low/L-2745.md) · [L-2756](low/L-2756.md) · [L-2758](low/L-2758.md) · [L-2767](low/L-2767.md) · [L-2772](low/L-2772.md) · [L-2784](low/L-2784.md) · [L-2785](low/L-2785.md) · [L-2787](low/L-2787.md) · [L-2788](low/L-2788.md) · [L-2805](low/L-2805.md) · [L-2810](low/L-2810.md) · [L-2812](low/L-2812.md)

[L-2815](low/L-2815.md) · [L-2817](low/L-2817.md) · [L-2834](low/L-2834.md) · [L-2871](low/L-2871.md) · [L-2885](low/L-2885.md) · [L-2928](low/L-2928.md) · [L-2937](low/L-2937.md) · [L-2938](low/L-2938.md)

### UNSURE · info (17)

[L-0040](info/L-0040.md) · [L-0075](info/L-0075.md) · [L-0076](info/L-0076.md) · [L-0123](info/L-0123.md) · [L-0169](info/L-0169.md) · [L-0221](info/L-0221.md) · [L-0231](info/L-0231.md) · [L-0242](info/L-0242.md) · [L-0462](info/L-0462.md) · [L-0695](info/L-0695.md) · [L-1409](info/L-1409.md) · [L-1450](info/L-1450.md)

[L-1531](info/L-1531.md) · [L-1537](info/L-1537.md) · [L-2329](info/L-2329.md) · [L-2393](info/L-2393.md) · [L-2622](info/L-2622.md)

## Reassessment through L-0394 · 2026-12-20T01:09:26Z

15 cross-checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 4 VALID, 0 NOT_A_BUG, 0 ALREADY_FIXED, 3 DUPLICATE, 8 UNSURE.

[L-2078](low/L-2078.md) · [L-2342](low/L-2342.md) · [L-2051](low/L-2051.md) · [L-2102](low/L-2102.md) · [L-2050](medium/L-2050.md) · [L-2041](medium/L-2041.md) · [L-2042](low/L-2042.md) · [L-2043](medium/L-2043.md) · [L-2044](low/L-2044.md) · [L-2045](low/L-2045.md) · [L-2046](low/L-2046.md) · [L-2047](low/L-2047.md) · [L-2048](low/L-2048.md) · [L-2049](medium/L-2049.md) · [L-0394](low/L-0394.md)

## Reassessment through L-0050 · 2026-12-20T01:05:43Z

23 cross-checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 10 NOT_A_BUG, 9 ALREADY_FIXED, 0 DUPLICATE, 4 UNSURE.

[L-1847](high/L-1847.md) · [L-0107](low/L-0107.md) · [L-0621](medium/L-0621.md) · [L-0899](medium/L-0899.md) · [L-0902](medium/L-0902.md) · [L-0395](medium/L-0395.md) · [L-0750](medium/L-0750.md) · [L-1612](medium/L-1612.md) · [L-1613](medium/L-1613.md) · [L-1620](medium/L-1620.md) · [L-1621](medium/L-1621.md) · [L-1996](medium/L-1996.md) · [L-1999](medium/L-1999.md) · [L-2181](medium/L-2181.md) · [L-2601](medium/L-2601.md) · [L-2215](high/L-2215.md) · [L-1539](medium/L-1539.md) · [L-2211](low/L-2211.md) · [L-2674](low/L-2674.md) · [L-0108](low/L-0108.md) · [L-0159](low/L-0159.md) · [L-0547](low/L-0547.md) · [L-0050](low/L-0050.md)

## Reassessment through L-2622 · 2026-12-20T01:02:54Z

28 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 9 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 19 UNSURE.

[L-2347](low/L-2347.md) · [L-2396](low/L-2396.md) · [L-2871](low/L-2871.md) · [L-0462](info/L-0462.md) · [L-0614](info/L-0614.md) · [L-0695](info/L-0695.md) · [L-1296](info/L-1296.md) · [L-1450](info/L-1450.md) · [L-0075](info/L-0075.md) · [L-0076](info/L-0076.md) · [L-0169](info/L-0169.md) · [L-0240](info/L-0240.md) · [L-0242](info/L-0242.md) · [L-1409](info/L-1409.md) · [L-0040](info/L-0040.md) · [L-0123](info/L-0123.md) · [L-2393](info/L-2393.md) · [L-0221](info/L-0221.md) · [L-1531](info/L-1531.md) · [L-1537](info/L-1537.md) · [L-2329](info/L-2329.md) · [L-0231](info/L-0231.md) · [L-0580](info/L-0580.md) · [L-1188](info/L-1188.md) · [L-1533](info/L-1533.md) · [L-2151](info/L-2151.md) · [L-2376](info/L-2376.md) · [L-2622](info/L-2622.md)

## Reassessment through L-1410 · 2026-12-20T01:02:37Z

12 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 1 VALID, 4 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 7 UNSURE.

[L-0797](low/L-0797.md) · [L-0812](low/L-0812.md) · [L-0813](low/L-0813.md) · [L-0925](low/L-0925.md) · [L-0949](low/L-0949.md) · [L-0961](low/L-0961.md) · [L-0962](low/L-0962.md) · [L-0966](low/L-0966.md) · [L-1158](low/L-1158.md) · [L-1159](low/L-1159.md) · [L-1362](low/L-1362.md) · [L-1410](low/L-1410.md)

## Reassessment through L-0600 · 2026-12-20T01:02:23Z

24 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 5 VALID, 11 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 8 UNSURE.

[L-0219](low/L-0219.md) · [L-0220](low/L-0220.md) · [L-0729](low/L-0729.md) · [L-0255](low/L-0255.md) · [L-0269](low/L-0269.md) · [L-0270](low/L-0270.md) · [L-0371](low/L-0371.md) · [L-0480](low/L-0480.md) · [L-0552](low/L-0552.md) · [L-0554](low/L-0554.md) · [L-0561](low/L-0561.md) · [L-0562](low/L-0562.md) · [L-1177](low/L-1177.md) · [L-1373](low/L-1373.md) · [L-1798](low/L-1798.md) · [L-2473](low/L-2473.md) · [L-2522](low/L-2522.md) · [L-2652](low/L-2652.md) · [L-2697](low/L-2697.md) · [L-0294](low/L-0294.md) · [L-0308](low/L-0308.md) · [L-0309](low/L-0309.md) · [L-0466](low/L-0466.md) · [L-0600](low/L-0600.md)

## Reassessment through L-1577 · 2026-12-20T01:01:39Z

18 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 3 VALID, 6 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 9 UNSURE.

[L-1606](low/L-1606.md) · [L-1659](low/L-1659.md) · [L-1880](low/L-1880.md) · [L-2387](low/L-2387.md) · [L-2812](low/L-2812.md) · [L-0050](low/L-0050.md) · [L-0277](low/L-0277.md) · [L-0298](low/L-0298.md) · [L-0361](low/L-0361.md) · [L-0551](low/L-0551.md) · [L-1368](low/L-1368.md) · [L-2281](low/L-2281.md) · [L-2323](low/L-2323.md) · [L-2399](low/L-2399.md) · [L-0153](low/L-0153.md) · [L-0172](low/L-0172.md) · [L-0182](low/L-0182.md) · [L-1577](low/L-1577.md)

## Reassessment through L-1404 · 2026-12-20T01:01:11Z

18 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 2 VALID, 5 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 11 UNSURE.

[L-2585](low/L-2585.md) · [L-2665](low/L-2665.md) · [L-2702](low/L-2702.md) · [L-2704](low/L-2704.md) · [L-2707](low/L-2707.md) · [L-2752](low/L-2752.md) · [L-2772](low/L-2772.md) · [L-2778](low/L-2778.md) · [L-2784](low/L-2784.md) · [L-2834](low/L-2834.md) · [L-2864](low/L-2864.md) · [L-2875](low/L-2875.md) · [L-2893](low/L-2893.md) · [L-0258](low/L-0258.md) · [L-0195](low/L-0195.md) · [L-0427](low/L-0427.md) · [L-1057](low/L-1057.md) · [L-1404](low/L-1404.md)

## Reassessment through L-2562 · 2026-12-20T01:00:43Z

12 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 3 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 9 UNSURE.

[L-1578](medium/L-1578.md) · [L-1641](low/L-1641.md) · [L-2274](low/L-2274.md) · [L-2292](low/L-2292.md) · [L-2299](low/L-2299.md) · [L-2324](low/L-2324.md) · [L-2327](low/L-2327.md) · [L-2397](low/L-2397.md) · [L-2403](low/L-2403.md) · [L-2407](low/L-2407.md) · [L-2556](low/L-2556.md) · [L-2562](low/L-2562.md)

## Reassessment through L-1509 · 2026-12-20T01:00:23Z

24 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 3 VALID, 11 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 10 UNSURE.

[L-0297](low/L-0297.md) · [L-0299](low/L-0299.md) · [L-0300](low/L-0300.md) · [L-0302](low/L-0302.md) · [L-0306](low/L-0306.md) · [L-0367](low/L-0367.md) · [L-0389](low/L-0389.md) · [L-0697](low/L-0697.md) · [L-0854](low/L-0854.md) · [L-0973](low/L-0973.md) · [L-1185](low/L-1185.md) · [L-1201](low/L-1201.md) · [L-1241](low/L-1241.md) · [L-1298](low/L-1298.md) · [L-1305](low/L-1305.md) · [L-1347](low/L-1347.md) · [L-1372](low/L-1372.md) · [L-1374](low/L-1374.md) · [L-1394](low/L-1394.md) · [L-1415](medium/L-1415.md) · [L-1441](low/L-1441.md) · [L-1443](low/L-1443.md) · [L-1490](low/L-1490.md) · [L-1509](low/L-1509.md)

## Reassessment through L-0282 · 2026-12-20T00:59:26Z

24 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 3 VALID, 8 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 13 UNSURE.

[L-1050](low/L-1050.md) · [L-1221](low/L-1221.md) · [L-1387](low/L-1387.md) · [L-1508](low/L-1508.md) · [L-1532](low/L-1532.md) · [L-1741](low/L-1741.md) · [L-1926](low/L-1926.md) · [L-2024](low/L-2024.md) · [L-2072](low/L-2072.md) · [L-2123](low/L-2123.md) · [L-2251](low/L-2251.md) · [L-2295](low/L-2295.md) · [L-2325](low/L-2325.md) · [L-2395](low/L-2395.md) · [L-2539](low/L-2539.md) · [L-2645](low/L-2645.md) · [L-2648](low/L-2648.md) · [L-2650](low/L-2650.md) · [L-2699](low/L-2699.md) · [L-0192](low/L-0192.md) · [L-0548](low/L-0548.md) · [L-0278](low/L-0278.md) · [L-0281](low/L-0281.md) · [L-0282](low/L-0282.md)

## Reassessment through L-0978 · 2026-12-20T00:59:08Z

14 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 1 VALID, 1 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 12 UNSURE.

[L-0394](low/L-0394.md) · [L-0433](low/L-0433.md) · [L-0436](low/L-0436.md) · [L-0491](low/L-0491.md) · [L-0547](low/L-0547.md) · [L-0578](low/L-0578.md) · [L-0581](low/L-0581.md) · [L-0629](low/L-0629.md) · [L-0873](low/L-0873.md) · [L-0874](low/L-0874.md) · [L-0880](low/L-0880.md) · [L-0913](low/L-0913.md) · [L-0918](low/L-0918.md) · [L-0978](low/L-0978.md)

## Reassessment through L-0388 · 2026-12-20T00:58:09Z

18 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 1 VALID, 4 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 13 UNSURE.

[L-0119](low/L-0119.md) · [L-0120](low/L-0120.md) · [L-0121](low/L-0121.md) · [L-0145](low/L-0145.md) · [L-0159](low/L-0159.md) · [L-0164](low/L-0164.md) · [L-0170](low/L-0170.md) · [L-1282](low/L-1282.md) · [L-1527](low/L-1527.md) · [L-2538](low/L-2538.md) · [L-0125](low/L-0125.md) · [L-0924](low/L-0924.md) · [L-2460](low/L-2460.md) · [L-2922](medium/L-2922.md) · [L-0207](low/L-0207.md) · [L-0251](low/L-0251.md) · [L-0259](low/L-0259.md) · [L-0388](low/L-0388.md)

## Reassessment through L-0108 · 2026-12-20T00:57:54Z

19 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 10 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 9 UNSURE.

[L-2104](low/L-2104.md) · [L-2110](low/L-2110.md) · [L-2186](low/L-2186.md) · [L-2320](low/L-2320.md) · [L-2334](low/L-2334.md) · [L-2464](low/L-2464.md) · [L-2546](low/L-2546.md) · [L-2745](low/L-2745.md) · [L-2765](low/L-2765.md) · [L-2808](low/L-2808.md) · [L-2885](low/L-2885.md) · [L-2928](low/L-2928.md) · [L-0028](low/L-0028.md) · [L-0062](low/L-0062.md) · [L-0154](low/L-0154.md) · [L-1117](low/L-1117.md) · [L-0020](low/L-0020.md) · [L-0023](low/L-0023.md) · [L-0108](low/L-0108.md)

## Reassessment through L-2085 · 2026-12-20T00:56:43Z

26 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 6 VALID, 8 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 12 UNSURE.

[L-1467](low/L-1467.md) · [L-1480](low/L-1480.md) · [L-1560](low/L-1560.md) · [L-1561](low/L-1561.md) · [L-1581](low/L-1581.md) · [L-1595](medium/L-1595.md) · [L-1650](low/L-1650.md) · [L-1655](low/L-1655.md) · [L-1658](low/L-1658.md) · [L-1660](low/L-1660.md) · [L-1719](low/L-1719.md) · [L-1723](low/L-1723.md) · [L-1747](low/L-1747.md) · [L-1782](low/L-1782.md) · [L-1834](low/L-1834.md) · [L-2041](medium/L-2041.md) · [L-2042](low/L-2042.md) · [L-2043](medium/L-2043.md) · [L-2044](low/L-2044.md) · [L-2045](low/L-2045.md) · [L-2046](low/L-2046.md) · [L-2047](low/L-2047.md) · [L-2048](low/L-2048.md) · [L-2049](medium/L-2049.md) · [L-2084](low/L-2084.md) · [L-2085](low/L-2085.md)

## Reassessment through L-1417 · 2026-12-20T00:56:08Z

15 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 1 VALID, 10 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 4 UNSURE.

[L-0321](low/L-0321.md) · [L-0404](low/L-0404.md) · [L-0502](low/L-0502.md) · [L-0526](low/L-0526.md) · [L-0669](low/L-0669.md) · [L-0687](low/L-0687.md) · [L-0689](low/L-0689.md) · [L-0802](low/L-0802.md) · [L-1134](low/L-1134.md) · [L-1207](low/L-1207.md) · [L-1224](low/L-1224.md) · [L-1315](low/L-1315.md) · [L-1375](low/L-1375.md) · [L-1396](low/L-1396.md) · [L-1417](low/L-1417.md)

## Reassessment through L-0185 · 2026-12-20T00:55:52Z

16 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 10 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 6 UNSURE.

[L-1936](low/L-1936.md) · [L-1993](low/L-1993.md) · [L-2096](low/L-2096.md) · [L-2296](low/L-2296.md) · [L-2311](low/L-2311.md) · [L-2706](medium/L-2706.md) · [L-2944](low/L-2944.md) · [L-0546](low/L-0546.md) · [L-1381](low/L-1381.md) · [L-1746](low/L-1746.md) · [L-2050](medium/L-2050.md) · [L-2298](low/L-2298.md) · [L-2339](medium/L-2339.md) · [L-2368](low/L-2368.md) · [L-2787](low/L-2787.md) · [L-0185](low/L-0185.md)

## Reassessment through L-1861 · 2026-12-20T00:55:00Z

15 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 1 VALID, 5 NOT_A_BUG, 0 ALREADY_FIXED, 1 DUPLICATE, 8 UNSURE.

[L-1423](low/L-1423.md) · [L-0021](low/L-0021.md) · [L-0165](low/L-0165.md) · [L-0230](low/L-0230.md) · [L-0432](low/L-0432.md) · [L-0477](low/L-0477.md) · [L-0716](low/L-0716.md) · [L-0940](medium/L-0940.md) · [L-1420](low/L-1420.md) · [L-1598](medium/L-1598.md) · [L-1609](medium/L-1609.md) · [L-1622](low/L-1622.md) · [L-1720](low/L-1720.md) · [L-1735](low/L-1735.md) · [L-1861](low/L-1861.md)

## Reassessment through L-0055 · 2026-12-20T00:54:47Z

19 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 4 NOT_A_BUG, 4 ALREADY_FIXED, 0 DUPLICATE, 11 UNSURE.

[L-2659](low/L-2659.md) · [L-2672](low/L-2672.md) · [L-2676](low/L-2676.md) · [L-2678](low/L-2678.md) · [L-2679](low/L-2679.md) · [L-2685](low/L-2685.md) · [L-2687](low/L-2687.md) · [L-2688](low/L-2688.md) · [L-2701](low/L-2701.md) · [L-2703](low/L-2703.md) · [L-2750](low/L-2750.md) · [L-2809](low/L-2809.md) · [L-2810](low/L-2810.md) · [L-2815](low/L-2815.md) · [L-2817](low/L-2817.md) · [L-2818](low/L-2818.md) · [L-2934](low/L-2934.md) · [L-2937](low/L-2937.md) · [L-0055](low/L-0055.md)

## Reassessment through L-2651 · 2026-12-20T00:54:31Z

21 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 1 NOT_A_BUG, 4 ALREADY_FIXED, 0 DUPLICATE, 16 UNSURE.

[L-2451](low/L-2451.md) · [L-2452](low/L-2452.md) · [L-2467](low/L-2467.md) · [L-2517](low/L-2517.md) · [L-2519](low/L-2519.md) · [L-2549](low/L-2549.md) · [L-2554](low/L-2554.md) · [L-2578](low/L-2578.md) · [L-2579](low/L-2579.md) · [L-2581](low/L-2581.md) · [L-2583](low/L-2583.md) · [L-2594](low/L-2594.md) · [L-2613](low/L-2613.md) · [L-2614](low/L-2614.md) · [L-2619](low/L-2619.md) · [L-2621](low/L-2621.md) · [L-2632](low/L-2632.md) · [L-2633](low/L-2633.md) · [L-2636](low/L-2636.md) · [L-2637](low/L-2637.md) · [L-2651](low/L-2651.md)

## Reassessment through L-2408 · 2026-12-20T00:53:59Z

20 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 2 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 18 UNSURE.

[L-1548](low/L-1548.md) · [L-1549](low/L-1549.md) · [L-1565](low/L-1565.md) · [L-1804](low/L-1804.md) · [L-1819](low/L-1819.md) · [L-1932](low/L-1932.md) · [L-1934](low/L-1934.md) · [L-1962](low/L-1962.md) · [L-2023](low/L-2023.md) · [L-2037](low/L-2037.md) · [L-2051](low/L-2051.md) · [L-2079](low/L-2079.md) · [L-2083](low/L-2083.md) · [L-2102](low/L-2102.md) · [L-2107](low/L-2107.md) · [L-2191](low/L-2191.md) · [L-2212](low/L-2212.md) · [L-2289](low/L-2289.md) · [L-2390](low/L-2390.md) · [L-2408](low/L-2408.md)

## Reassessment through L-1525 · 2026-12-20T00:53:46Z

22 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 3 NOT_A_BUG, 1 ALREADY_FIXED, 0 DUPLICATE, 18 UNSURE.

[L-1333](low/L-1333.md) · [L-1335](low/L-1335.md) · [L-1345](low/L-1345.md) · [L-1346](low/L-1346.md) · [L-1356](low/L-1356.md) · [L-1379](low/L-1379.md) · [L-1382](low/L-1382.md) · [L-1383](low/L-1383.md) · [L-1384](low/L-1384.md) · [L-1385](low/L-1385.md) · [L-1389](low/L-1389.md) · [L-1390](low/L-1390.md) · [L-1435](low/L-1435.md) · [L-1438](low/L-1438.md) · [L-1447](low/L-1447.md) · [L-1457](low/L-1457.md) · [L-1491](low/L-1491.md) · [L-1494](low/L-1494.md) · [L-1511](low/L-1511.md) · [L-1513](low/L-1513.md) · [L-1518](low/L-1518.md) · [L-1525](low/L-1525.md)

## Reassessment through L-1301 · 2026-12-20T00:53:32Z

21 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 6 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 15 UNSURE.

[L-1077](low/L-1077.md) · [L-1082](low/L-1082.md) · [L-1091](low/L-1091.md) · [L-1114](low/L-1114.md) · [L-1135](low/L-1135.md) · [L-1139](low/L-1139.md) · [L-1143](low/L-1143.md) · [L-1157](low/L-1157.md) · [L-1167](low/L-1167.md) · [L-1169](low/L-1169.md) · [L-1198](low/L-1198.md) · [L-1236](low/L-1236.md) · [L-1257](low/L-1257.md) · [L-1259](low/L-1259.md) · [L-1263](low/L-1263.md) · [L-1272](low/L-1272.md) · [L-1274](low/L-1274.md) · [L-1280](low/L-1280.md) · [L-1284](low/L-1284.md) · [L-1291](low/L-1291.md) · [L-1301](low/L-1301.md)

## Reassessment through L-1065 · 2026-12-20T00:52:37Z

15 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 5 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 10 UNSURE.

[L-0858](low/L-0858.md) · [L-0867](low/L-0867.md) · [L-0877](low/L-0877.md) · [L-0891](low/L-0891.md) · [L-0914](low/L-0914.md) · [L-0917](low/L-0917.md) · [L-0920](low/L-0920.md) · [L-0950](low/L-0950.md) · [L-0952](low/L-0952.md) · [L-0964](low/L-0964.md) · [L-0979](low/L-0979.md) · [L-0983](low/L-0983.md) · [L-1054](low/L-1054.md) · [L-1056](low/L-1056.md) · [L-1065](low/L-1065.md)

## Reassessment through L-0852 · 2026-12-20T00:52:23Z

19 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 1 NOT_A_BUG, 1 ALREADY_FIXED, 1 DUPLICATE, 16 UNSURE.

[L-0366](low/L-0366.md) · [L-0368](low/L-0368.md) · [L-0377](low/L-0377.md) · [L-0422](low/L-0422.md) · [L-0428](low/L-0428.md) · [L-0434](low/L-0434.md) · [L-0437](low/L-0437.md) · [L-0456](low/L-0456.md) · [L-0508](low/L-0508.md) · [L-0518](low/L-0518.md) · [L-0556](low/L-0556.md) · [L-0599](low/L-0599.md) · [L-0628](low/L-0628.md) · [L-0668](low/L-0668.md) · [L-0754](low/L-0754.md) · [L-0805](low/L-0805.md) · [L-0817](low/L-0817.md) · [L-0824](low/L-0824.md) · [L-0852](low/L-0852.md)

## Reassessment through L-0362 · 2026-12-20T00:52:09Z

23 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 4 NOT_A_BUG, 3 ALREADY_FIXED, 0 DUPLICATE, 16 UNSURE.

[L-0822](low/L-0822.md) · [L-1426](low/L-1426.md) · [L-1941](low/L-1941.md) · [L-2025](low/L-2025.md) · [L-2039](low/L-2039.md) · [L-2129](low/L-2129.md) · [L-2152](low/L-2152.md) · [L-2174](low/L-2174.md) · [L-2193](low/L-2193.md) · [L-2275](low/L-2275.md) · [L-2312](low/L-2312.md) · [L-2561](low/L-2561.md) · [L-2615](low/L-2615.md) · [L-2634](low/L-2634.md) · [L-2638](low/L-2638.md) · [L-2741](low/L-2741.md) · [L-2756](low/L-2756.md) · [L-2849](low/L-2849.md) · [L-0202](low/L-0202.md) · [L-0265](low/L-0265.md) · [L-0266](low/L-0266.md) · [L-0268](low/L-0268.md) · [L-0362](low/L-0362.md)

## Reassessment through L-0703 · 2026-12-20T00:51:37Z

19 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 3 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 16 UNSURE.

[L-2705](low/L-2705.md) · [L-2709](low/L-2709.md) · [L-2739](low/L-2739.md) · [L-2758](low/L-2758.md) · [L-2767](low/L-2767.md) · [L-2788](low/L-2788.md) · [L-2805](low/L-2805.md) · [L-2847](low/L-2847.md) · [L-2938](low/L-2938.md) · [L-0013](low/L-0013.md) · [L-0017](low/L-0017.md) · [L-0093](low/L-0093.md) · [L-0102](low/L-0102.md) · [L-0183](low/L-0183.md) · [L-0190](low/L-0190.md) · [L-0364](low/L-0364.md) · [L-0397](low/L-0397.md) · [L-0459](low/L-0459.md) · [L-0703](low/L-0703.md)

## Reassessment through L-2700 · 2026-12-20T00:51:23Z

19 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 7 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 12 UNSURE.

[L-1318](low/L-1318.md) · [L-1428](low/L-1428.md) · [L-1586](low/L-1586.md) · [L-1857](low/L-1857.md) · [L-1863](low/L-1863.md) · [L-2012](low/L-2012.md) · [L-2018](low/L-2018.md) · [L-2210](low/L-2210.md) · [L-2255](low/L-2255.md) · [L-2301](low/L-2301.md) · [L-2382](low/L-2382.md) · [L-2394](low/L-2394.md) · [L-2427](low/L-2427.md) · [L-2508](low/L-2508.md) · [L-2516](low/L-2516.md) · [L-2582](low/L-2582.md) · [L-2592](low/L-2592.md) · [L-2635](low/L-2635.md) · [L-2700](low/L-2700.md)

## Reassessment through L-1014 · 2026-12-20T00:51:08Z

20 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 5 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 15 UNSURE.

[L-0204](low/L-0204.md) · [L-0205](low/L-0205.md) · [L-0264](low/L-0264.md) · [L-0385](low/L-0385.md) · [L-0386](low/L-0386.md) · [L-0405](low/L-0405.md) · [L-0463](low/L-0463.md) · [L-0481](low/L-0481.md) · [L-0503](low/L-0503.md) · [L-0613](low/L-0613.md) · [L-0696](low/L-0696.md) · [L-0734](low/L-0734.md) · [L-0798](low/L-0798.md) · [L-0869](low/L-0869.md) · [L-0885](low/L-0885.md) · [L-0893](low/L-0893.md) · [L-0895](low/L-0895.md) · [L-0897](low/L-0897.md) · [L-0912](low/L-0912.md) · [L-1014](low/L-1014.md)

## Reassessment through L-0189 · 2026-12-20T00:50:14Z

19 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 3 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 16 UNSURE.

[L-0029](low/L-0029.md) · [L-0033](low/L-0033.md) · [L-0078](low/L-0078.md) · [L-0099](low/L-0099.md) · [L-0104](low/L-0104.md) · [L-0106](low/L-0106.md) · [L-0118](low/L-0118.md) · [L-0130](low/L-0130.md) · [L-0149](low/L-0149.md) · [L-0158](low/L-0158.md) · [L-0160](low/L-0160.md) · [L-0162](low/L-0162.md) · [L-0168](low/L-0168.md) · [L-0171](low/L-0171.md) · [L-0175](low/L-0175.md) · [L-0177](low/L-0177.md) · [L-0178](low/L-0178.md) · [L-0181](low/L-0181.md) · [L-0189](low/L-0189.md)

## Reassessment through L-0015 · 2026-12-20T00:49:57Z

19 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 4 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 15 UNSURE.

[L-0152](low/L-0152.md) · [L-0263](low/L-0263.md) · [L-0335](low/L-0335.md) · [L-0476](low/L-0476.md) · [L-0645](low/L-0645.md) · [L-0702](low/L-0702.md) · [L-0735](low/L-0735.md) · [L-0916](low/L-0916.md) · [L-0989](low/L-0989.md) · [L-1202](low/L-1202.md) · [L-1393](low/L-1393.md) · [L-1402](low/L-1402.md) · [L-1430](low/L-1430.md) · [L-2003](low/L-2003.md) · [L-2105](low/L-2105.md) · [L-2211](low/L-2211.md) · [L-2463](low/L-2463.md) · [L-2534](low/L-2534.md) · [L-0015](low/L-0015.md)

## Reassessment through L-2642 · 2026-12-20T00:49:34Z

15 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 4 VALID, 6 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 5 UNSURE.

[L-0818](medium/L-0818.md) · [L-0922](medium/L-0922.md) · [L-2200](low/L-2200.md) · [L-2668](low/L-2668.md) · [L-2711](medium/L-2711.md) · [L-2780](medium/L-2780.md) · [L-2785](low/L-2785.md) · [L-2794](medium/L-2794.md) · [L-0058](low/L-0058.md) · [L-0064](medium/L-0064.md) · [L-0163](low/L-0163.md) · [L-0441](low/L-0441.md) · [L-0775](low/L-0775.md) · [L-1682](low/L-1682.md) · [L-2642](low/L-2642.md)

## Reassessment through L-2514 · 2026-12-20T00:49:18Z

20 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 4 NOT_A_BUG, 0 ALREADY_FIXED, 1 DUPLICATE, 15 UNSURE.

[L-1967](medium/L-1967.md) · [L-1968](medium/L-1968.md) · [L-1996](medium/L-1996.md) · [L-1999](medium/L-1999.md) · [L-2015](medium/L-2015.md) · [L-2094](medium/L-2094.md) · [L-2133](low/L-2133.md) · [L-2181](medium/L-2181.md) · [L-2182](medium/L-2182.md) · [L-2226](medium/L-2226.md) · [L-2237](medium/L-2237.md) · [L-2305](medium/L-2305.md) · [L-2342](low/L-2342.md) · [L-2373](medium/L-2373.md) · [L-2391](medium/L-2391.md) · [L-2398](medium/L-2398.md) · [L-2400](medium/L-2400.md) · [L-2503](low/L-2503.md) · [L-2505](medium/L-2505.md) · [L-2514](medium/L-2514.md)

## Reassessment through L-2180 · 2026-12-20T00:48:18Z

23 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 11 NOT_A_BUG, 1 ALREADY_FIXED, 0 DUPLICATE, 11 UNSURE.

[L-2716](medium/L-2716.md) · [L-2732](medium/L-2732.md) · [L-2757](medium/L-2757.md) · [L-0144](medium/L-0144.md) · [L-1906](medium/L-1906.md) · [L-2215](high/L-2215.md) · [L-0762](medium/L-0762.md) · [L-0233](medium/L-0233.md) · [L-0369](medium/L-0369.md) · [L-0549](medium/L-0549.md) · [L-0550](medium/L-0550.md) · [L-0721](medium/L-0721.md) · [L-0972](medium/L-0972.md) · [L-1055](medium/L-1055.md) · [L-1371](medium/L-1371.md) · [L-1493](medium/L-1493.md) · [L-1539](medium/L-1539.md) · [L-1559](high/L-1559.md) · [L-1714](low/L-1714.md) · [L-1743](medium/L-1743.md) · [L-2169](medium/L-2169.md) · [L-2179](medium/L-2179.md) · [L-2180](medium/L-2180.md)

## Reassessment through L-2674 · 2026-12-20T00:48:04Z

20 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 0 NOT_A_BUG, 5 ALREADY_FIXED, 0 DUPLICATE, 15 UNSURE.

[L-2515](medium/L-2515.md) · [L-2520](medium/L-2520.md) · [L-2521](medium/L-2521.md) · [L-2526](medium/L-2526.md) · [L-2535](medium/L-2535.md) · [L-2537](medium/L-2537.md) · [L-2540](medium/L-2540.md) · [L-2541](medium/L-2541.md) · [L-2547](medium/L-2547.md) · [L-2587](medium/L-2587.md) · [L-2588](medium/L-2588.md) · [L-2591](medium/L-2591.md) · [L-2599](low/L-2599.md) · [L-2601](medium/L-2601.md) · [L-2640](medium/L-2640.md) · [L-2647](medium/L-2647.md) · [L-2653](medium/L-2653.md) · [L-2670](low/L-2670.md) · [L-2671](low/L-2671.md) · [L-2674](low/L-2674.md)

## Reassessment through L-1935 · 2026-12-20T00:47:25Z

20 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 3 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 17 UNSURE.

[L-1353](medium/L-1353.md) · [L-1363](medium/L-1363.md) · [L-1364](medium/L-1364.md) · [L-1365](medium/L-1365.md) · [L-1370](medium/L-1370.md) · [L-1386](medium/L-1386.md) · [L-1392](medium/L-1392.md) · [L-1400](medium/L-1400.md) · [L-1401](medium/L-1401.md) · [L-1566](low/L-1566.md) · [L-1612](medium/L-1612.md) · [L-1613](medium/L-1613.md) · [L-1621](medium/L-1621.md) · [L-1638](medium/L-1638.md) · [L-1643](medium/L-1643.md) · [L-1713](medium/L-1713.md) · [L-1905](medium/L-1905.md) · [L-1916](medium/L-1916.md) · [L-1917](medium/L-1917.md) · [L-1935](medium/L-1935.md)

## Reassessment through L-1290 · 2026-12-20T00:47:11Z

20 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 8 NOT_A_BUG, 0 ALREADY_FIXED, 1 DUPLICATE, 11 UNSURE.

[L-1126](medium/L-1126.md) · [L-1132](medium/L-1132.md) · [L-1136](medium/L-1136.md) · [L-1138](medium/L-1138.md) · [L-1147](medium/L-1147.md) · [L-1151](medium/L-1151.md) · [L-1152](medium/L-1152.md) · [L-1164](medium/L-1164.md) · [L-1175](medium/L-1175.md) · [L-1176](medium/L-1176.md) · [L-1190](medium/L-1190.md) · [L-1191](medium/L-1191.md) · [L-1219](medium/L-1219.md) · [L-1220](medium/L-1220.md) · [L-1229](medium/L-1229.md) · [L-1240](medium/L-1240.md) · [L-1246](medium/L-1246.md) · [L-1260](medium/L-1260.md) · [L-1287](medium/L-1287.md) · [L-1290](medium/L-1290.md)

## Reassessment through L-1104 · 2026-12-20T00:46:44Z

20 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 8 NOT_A_BUG, 1 ALREADY_FIXED, 0 DUPLICATE, 11 UNSURE.

[L-0821](medium/L-0821.md) · [L-0829](medium/L-0829.md) · [L-0834](medium/L-0834.md) · [L-0835](medium/L-0835.md) · [L-0846](medium/L-0846.md) · [L-0849](medium/L-0849.md) · [L-0875](medium/L-0875.md) · [L-0900](medium/L-0900.md) · [L-0901](medium/L-0901.md) · [L-0968](low/L-0968.md) · [L-0976](medium/L-0976.md) · [L-0987](medium/L-0987.md) · [L-0990](medium/L-0990.md) · [L-1038](medium/L-1038.md) · [L-1051](medium/L-1051.md) · [L-1072](medium/L-1072.md) · [L-1080](medium/L-1080.md) · [L-1084](low/L-1084.md) · [L-1102](medium/L-1102.md) · [L-1104](medium/L-1104.md)

## Reassessment through L-0819 · 2026-12-20T00:46:01Z

15 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 3 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 12 UNSURE.

[L-0314](medium/L-0314.md) · [L-0338](low/L-0338.md) · [L-0384](medium/L-0384.md) · [L-0387](medium/L-0387.md) · [L-0393](medium/L-0393.md) · [L-0395](medium/L-0395.md) · [L-0439](medium/L-0439.md) · [L-0474](medium/L-0474.md) · [L-0486](medium/L-0486.md) · [L-0566](medium/L-0566.md) · [L-0591](medium/L-0591.md) · [L-0652](medium/L-0652.md) · [L-0750](medium/L-0750.md) · [L-0792](medium/L-0792.md) · [L-0819](medium/L-0819.md)

## Reassessment through L-0267 · 2026-12-20T00:45:44Z

25 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 6 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 19 UNSURE.

[L-2175](medium/L-2175.md) · [L-2259](medium/L-2259.md) · [L-2612](medium/L-2612.md) · [L-2846](medium/L-2846.md) · [L-2867](medium/L-2867.md) · [L-2913](medium/L-2913.md) · [L-2917](medium/L-2917.md) · [L-0107](low/L-0107.md) · [L-0751](medium/L-0751.md) · [L-0882](medium/L-0882.md) · [L-1378](medium/L-1378.md) · [L-1618](medium/L-1618.md) · [L-1620](medium/L-1620.md) · [L-2405](medium/L-2405.md) · [L-2737](low/L-2737.md) · [L-0032](medium/L-0032.md) · [L-0800](medium/L-0800.md) · [L-0194](medium/L-0194.md) · [L-0201](medium/L-0201.md) · [L-0203](medium/L-0203.md) · [L-0206](medium/L-0206.md) · [L-0238](medium/L-0238.md) · [L-0253](medium/L-0253.md) · [L-0261](medium/L-0261.md) · [L-0267](medium/L-0267.md)

## Reassessment through L-2108 · 2026-12-20T00:44:59Z

22 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 4 NOT_A_BUG, 0 ALREADY_FIXED, 0 DUPLICATE, 18 UNSURE.

[L-0094](medium/L-0094.md) · [L-0103](medium/L-0103.md) · [L-0478](medium/L-0478.md) · [L-0621](medium/L-0621.md) · [L-0796](medium/L-0796.md) · [L-0872](medium/L-0872.md) · [L-0896](medium/L-0896.md) · [L-0899](medium/L-0899.md) · [L-0902](medium/L-0902.md) · [L-0919](medium/L-0919.md) · [L-1112](medium/L-1112.md) · [L-1184](medium/L-1184.md) · [L-1232](medium/L-1232.md) · [L-1320](medium/L-1320.md) · [L-1403](medium/L-1403.md) · [L-1425](medium/L-1425.md) · [L-1772](medium/L-1772.md) · [L-1773](medium/L-1773.md) · [L-1867](medium/L-1867.md) · [L-1939](medium/L-1939.md) · [L-2078](low/L-2078.md) · [L-2108](medium/L-2108.md)

## Reassessment through L-2832 · 2026-12-20T00:42:35Z

22 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 4 VALID, 10 NOT_A_BUG, 1 ALREADY_FIXED, 0 DUPLICATE, 7 UNSURE.

[L-0651](medium/L-0651.md) · [L-1637](medium/L-1637.md) · [L-1778](medium/L-1778.md) · [L-1928](medium/L-1928.md) · [L-2033](medium/L-2033.md) · [L-2723](medium/L-2723.md) · [L-2844](low/L-2844.md) · [L-1587](medium/L-1587.md) · [L-0557](medium/L-0557.md) · [L-0738](medium/L-0738.md) · [L-1133](medium/L-1133.md) · [L-1289](medium/L-1289.md) · [L-1510](medium/L-1510.md) · [L-1557](medium/L-1557.md) · [L-2189](medium/L-2189.md) · [L-0027](low/L-0027.md) · [L-0157](medium/L-0157.md) · [L-0659](medium/L-0659.md) · [L-1543](medium/L-1543.md) · [L-1787](medium/L-1787.md) · [L-2419](low/L-2419.md) · [L-2832](medium/L-2832.md)

## Reassessment through L-2811 · 2026-12-20T00:40:56Z

13 checked at 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. 0 VALID, 0 NOT_A_BUG, 12 ALREADY_FIXED, 0 DUPLICATE, 1 UNSURE.

[L-1847](high/L-1847.md) · [L-1507](high/L-1507.md) · [L-2781](high/L-2781.md) · [L-0678](medium/L-0678.md) · [L-0889](medium/L-0889.md) · [L-0752](medium/L-0752.md) · [L-0886](low/L-0886.md) · [L-0887](low/L-0887.md) · [L-1832](medium/L-1832.md) · [L-2649](low/L-2649.md) · [L-2698](medium/L-2698.md) · [L-2813](low/L-2813.md) · [L-2811](low/L-2811.md)

## Checkpoint through L-2828

2931 logged. Ordinary priorities 2926–2950 from batch 118 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `96a52a5b760a1a9e1c0393aad98321a47f13a1bd`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2151](info/L-2151.md) (UNSURE), [L-2376](info/L-2376.md) (UNSURE), [L-2478](info/L-2478.md) (VALID), [L-2622](info/L-2622.md) (UNSURE).

## Prior checkpoint through L-1732

2906 logged. Ordinary priorities 2901–2925 from batch 117 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `96a52a5b760a1a9e1c0393aad98321a47f13a1bd`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0356](low/L-0356.md) (VALID), [L-1188](info/L-1188.md) (UNSURE), [L-1533](info/L-1533.md) (UNSURE), [L-1558](info/L-1558.md) (VALID).

## Prior checkpoint through L-2074

2881 logged. Ordinary priorities 2876–2900 from batch 116 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `96a52a5b760a1a9e1c0393aad98321a47f13a1bd`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0071](info/L-0071.md) (VALID), [L-0221](info/L-0221.md) (UNSURE), [L-0767](info/L-0767.md) (VALID), [L-1531](info/L-1531.md) (UNSURE), [L-1537](info/L-1537.md) (UNSURE), [L-2098](info/L-2098.md) (VALID), [L-2329](info/L-2329.md) (UNSURE), [L-0231](info/L-0231.md) (UNSURE), [L-0344](info/L-0344.md) (VALID), [L-0580](info/L-0580.md) (UNSURE), [L-0969](info/L-0969.md) (VALID).

## Prior checkpoint through L-0068

2856 logged. Ordinary priorities 2851–2875 from batch 115 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `96a52a5b760a1a9e1c0393aad98321a47f13a1bd`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0519](low/L-0519.md) (VALID), [L-0150](low/L-0150.md) (VALID), [L-1997](info/L-1997.md) (VALID), [L-0042](info/L-0042.md) (VALID), [L-0522](info/L-0522.md) (VALID), [L-1608](info/L-1608.md) (VALID), [L-1754](info/L-1754.md) (VALID), [L-1892](info/L-1892.md) (VALID), [L-2900](info/L-2900.md) (VALID).

## Prior checkpoint through L-2071

2831 logged. Ordinary priorities 2837–2850 from batch 114 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `96a52a5b760a1a9e1c0393aad98321a47f13a1bd`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0080](low/L-0080.md) (VALID), [L-0123](info/L-0123.md) (UNSURE), [L-2393](info/L-2393.md) (UNSURE).

## Prior checkpoint through L-0040

2817 logged. Defensive referrals for priorities 2826–2836 from batch 114 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `96a52a5b760a1a9e1c0393aad98321a47f13a1bd`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-0614](info/L-0614.md) (UNSURE), [L-0695](info/L-0695.md) (UNSURE), [L-1296](info/L-1296.md) (UNSURE), [L-1450](info/L-1450.md) (UNSURE), [L-0075](info/L-0075.md) (UNSURE), [L-0076](info/L-0076.md) (UNSURE), [L-0169](info/L-0169.md) (UNSURE), [L-0240](info/L-0240.md) (UNSURE), [L-0242](info/L-0242.md) (UNSURE), [L-1409](info/L-1409.md) (UNSURE), [L-0040](info/L-0040.md) (UNSURE).

## Prior checkpoint through L-0462

2806 logged. Defensive referrals for priorities 2825–2825 from batch 113 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `96a52a5b760a1a9e1c0393aad98321a47f13a1bd`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-0462](info/L-0462.md) (UNSURE).

## Prior checkpoint through L-0055

2805 logged. Defensive referrals for priorities 826–835 from batch 034 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-2810](low/L-2810.md) (UNSURE), [L-2811](low/L-2811.md) (UNSURE), [L-2815](low/L-2815.md) (UNSURE), [L-2817](low/L-2817.md) (UNSURE), [L-2818](low/L-2818.md) (UNSURE), [L-2934](low/L-2934.md) (UNSURE), [L-2937](low/L-2937.md) (UNSURE), [L-0055](low/L-0055.md) (UNSURE).

## Prior checkpoint through L-2809

2795 logged. Defensive referrals for priorities 801–825 from batch 033 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-2594](low/L-2594.md) (UNSURE), [L-2613](low/L-2613.md) (UNSURE), [L-2614](low/L-2614.md) (UNSURE), [L-2619](low/L-2619.md) (UNSURE), [L-2621](low/L-2621.md) (UNSURE), [L-2632](low/L-2632.md) (UNSURE), [L-2633](low/L-2633.md) (UNSURE), [L-2636](low/L-2636.md) (UNSURE), [L-2637](low/L-2637.md) (UNSURE), [L-2651](low/L-2651.md) (UNSURE), [L-2659](low/L-2659.md) (UNSURE), [L-2672](low/L-2672.md) (UNSURE), [L-2676](low/L-2676.md) (UNSURE), [L-2678](low/L-2678.md) (UNSURE), [L-2679](low/L-2679.md) (UNSURE), [L-2685](low/L-2685.md) (UNSURE), [L-2687](low/L-2687.md) (UNSURE), [L-2688](low/L-2688.md) (UNSURE), [L-2701](low/L-2701.md) (UNSURE), [L-2703](low/L-2703.md) (UNSURE), [L-2750](low/L-2750.md) (UNSURE), [L-2809](low/L-2809.md) (UNSURE).

## Prior checkpoint through L-2583

2770 logged. Defensive referrals for priorities 776–800 from batch 032 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-2037](low/L-2037.md) (UNSURE), [L-2051](low/L-2051.md) (UNSURE), [L-2079](low/L-2079.md) (UNSURE), [L-2083](low/L-2083.md) (UNSURE), [L-2102](low/L-2102.md) (UNSURE), [L-2107](low/L-2107.md) (UNSURE), [L-2191](low/L-2191.md) (UNSURE), [L-2212](low/L-2212.md) (UNSURE), [L-2289](low/L-2289.md) (UNSURE), [L-2390](low/L-2390.md) (UNSURE), [L-2408](low/L-2408.md) (UNSURE), [L-2451](low/L-2451.md) (UNSURE), [L-2452](low/L-2452.md) (UNSURE), [L-2467](low/L-2467.md) (UNSURE), [L-2517](low/L-2517.md) (UNSURE), [L-2519](low/L-2519.md) (UNSURE), [L-2549](low/L-2549.md) (UNSURE), [L-2554](low/L-2554.md) (UNSURE), [L-2578](low/L-2578.md) (UNSURE), [L-2579](low/L-2579.md) (UNSURE), [L-2581](low/L-2581.md) (UNSURE), [L-2583](low/L-2583.md) (UNSURE).

## Prior checkpoint through L-2023

2745 logged. Defensive referrals for priorities 751–775 from batch 031 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-1383](low/L-1383.md) (UNSURE), [L-1384](low/L-1384.md) (UNSURE), [L-1385](low/L-1385.md) (UNSURE), [L-1389](low/L-1389.md) (UNSURE), [L-1390](low/L-1390.md) (UNSURE), [L-1435](low/L-1435.md) (UNSURE), [L-1438](low/L-1438.md) (UNSURE), [L-1447](low/L-1447.md) (UNSURE), [L-1457](low/L-1457.md) (UNSURE), [L-1491](low/L-1491.md) (UNSURE), [L-1494](low/L-1494.md) (UNSURE), [L-1511](low/L-1511.md) (UNSURE), [L-1513](low/L-1513.md) (UNSURE), [L-1518](low/L-1518.md) (UNSURE), [L-1525](low/L-1525.md) (UNSURE), [L-1548](low/L-1548.md) (UNSURE), [L-1549](low/L-1549.md) (UNSURE), [L-1565](low/L-1565.md) (UNSURE), [L-1804](low/L-1804.md) (UNSURE), [L-1819](low/L-1819.md) (UNSURE), [L-1932](low/L-1932.md) (UNSURE), [L-1934](low/L-1934.md) (UNSURE), [L-1962](low/L-1962.md) (UNSURE), [L-2023](low/L-2023.md) (UNSURE).

## Prior checkpoint through L-1382

2720 logged. Defensive referrals for priorities 726–750 from batch 030 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-1135](low/L-1135.md) (UNSURE), [L-1139](low/L-1139.md) (UNSURE), [L-1143](low/L-1143.md) (UNSURE), [L-1157](low/L-1157.md) (UNSURE), [L-1167](low/L-1167.md) (UNSURE), [L-1169](low/L-1169.md) (UNSURE), [L-1198](low/L-1198.md) (UNSURE), [L-1236](low/L-1236.md) (UNSURE), [L-1257](low/L-1257.md) (UNSURE), [L-1259](low/L-1259.md) (UNSURE), [L-1263](low/L-1263.md) (UNSURE), [L-1272](low/L-1272.md) (UNSURE), [L-1274](low/L-1274.md) (UNSURE), [L-1280](low/L-1280.md) (UNSURE), [L-1284](low/L-1284.md) (UNSURE), [L-1291](low/L-1291.md) (UNSURE), [L-1301](low/L-1301.md) (UNSURE), [L-1333](low/L-1333.md) (UNSURE), [L-1335](low/L-1335.md) (UNSURE), [L-1345](low/L-1345.md) (UNSURE), [L-1346](low/L-1346.md) (UNSURE), [L-1356](low/L-1356.md) (UNSURE), [L-1379](low/L-1379.md) (UNSURE), [L-1382](low/L-1382.md) (UNSURE).

## Prior checkpoint through L-1114

2695 logged. Defensive referrals for priorities 701–725 from batch 029 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-0877](low/L-0877.md) (UNSURE), [L-0891](low/L-0891.md) (UNSURE), [L-0914](low/L-0914.md) (UNSURE), [L-0917](low/L-0917.md) (UNSURE), [L-0920](low/L-0920.md) (UNSURE), [L-0950](low/L-0950.md) (UNSURE), [L-0952](low/L-0952.md) (UNSURE), [L-0964](low/L-0964.md) (UNSURE), [L-0979](low/L-0979.md) (UNSURE), [L-0983](low/L-0983.md) (UNSURE), [L-1054](low/L-1054.md) (UNSURE), [L-1056](low/L-1056.md) (UNSURE), [L-1065](low/L-1065.md) (UNSURE), [L-1077](low/L-1077.md) (UNSURE), [L-1082](low/L-1082.md) (UNSURE), [L-1091](low/L-1091.md) (UNSURE), [L-1114](low/L-1114.md) (UNSURE).

## Prior checkpoint through L-0867

2670 logged. Defensive referrals for priorities 676–700 from batch 028 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-0368](low/L-0368.md) (UNSURE), [L-0377](low/L-0377.md) (UNSURE), [L-0422](low/L-0422.md) (UNSURE), [L-0428](low/L-0428.md) (UNSURE), [L-0434](low/L-0434.md) (UNSURE), [L-0437](low/L-0437.md) (UNSURE), [L-0456](low/L-0456.md) (UNSURE), [L-0508](low/L-0508.md) (UNSURE), [L-0518](low/L-0518.md) (UNSURE), [L-0556](low/L-0556.md) (UNSURE), [L-0599](low/L-0599.md) (UNSURE), [L-0628](low/L-0628.md) (UNSURE), [L-0668](low/L-0668.md) (UNSURE), [L-0754](low/L-0754.md) (UNSURE), [L-0805](low/L-0805.md) (UNSURE), [L-0817](low/L-0817.md) (UNSURE), [L-0824](low/L-0824.md) (UNSURE), [L-0852](low/L-0852.md) (UNSURE), [L-0858](low/L-0858.md) (UNSURE), [L-0867](low/L-0867.md) (UNSURE).

## Prior checkpoint through L-0366

2645 logged. Defensive referrals for priorities 651–675 from batch 027 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-0703](low/L-0703.md) (UNSURE), [L-0822](low/L-0822.md) (UNSURE), [L-1426](low/L-1426.md) (UNSURE), [L-1941](low/L-1941.md) (UNSURE), [L-2025](low/L-2025.md) (UNSURE), [L-2039](low/L-2039.md) (UNSURE), [L-2129](low/L-2129.md) (UNSURE), [L-2152](low/L-2152.md) (UNSURE), [L-2174](low/L-2174.md) (UNSURE), [L-2193](low/L-2193.md) (UNSURE), [L-2275](low/L-2275.md) (UNSURE), [L-2312](low/L-2312.md) (UNSURE), [L-2561](low/L-2561.md) (UNSURE), [L-2615](low/L-2615.md) (UNSURE), [L-2634](low/L-2634.md) (UNSURE), [L-2638](low/L-2638.md) (UNSURE), [L-2741](low/L-2741.md) (UNSURE), [L-2756](low/L-2756.md) (UNSURE), [L-2849](low/L-2849.md) (UNSURE), [L-0202](low/L-0202.md) (UNSURE), [L-0265](low/L-0265.md) (UNSURE), [L-0266](low/L-0266.md) (UNSURE), [L-0268](low/L-0268.md) (UNSURE), [L-0362](low/L-0362.md) (UNSURE), [L-0366](low/L-0366.md) (UNSURE).

## Prior checkpoint through L-0459

2620 logged. Defensive referrals for priorities 626–650 from batch 026 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-2508](low/L-2508.md) (UNSURE), [L-2516](low/L-2516.md) (UNSURE), [L-2582](low/L-2582.md) (UNSURE), [L-2592](low/L-2592.md) (UNSURE), [L-2635](low/L-2635.md) (UNSURE), [L-2700](low/L-2700.md) (UNSURE), [L-2705](low/L-2705.md) (UNSURE), [L-2709](low/L-2709.md) (UNSURE), [L-2739](low/L-2739.md) (UNSURE), [L-2758](low/L-2758.md) (UNSURE), [L-2767](low/L-2767.md) (UNSURE), [L-2788](low/L-2788.md) (UNSURE), [L-2805](low/L-2805.md) (UNSURE), [L-2847](low/L-2847.md) (UNSURE), [L-2938](low/L-2938.md) (UNSURE), [L-0013](low/L-0013.md) (UNSURE), [L-0017](low/L-0017.md) (UNSURE), [L-0093](low/L-0093.md) (UNSURE), [L-0102](low/L-0102.md) (UNSURE), [L-0183](low/L-0183.md) (UNSURE), [L-0190](low/L-0190.md) (UNSURE), [L-0364](low/L-0364.md) (UNSURE), [L-0397](low/L-0397.md) (UNSURE), [L-0459](low/L-0459.md) (UNSURE).

## Prior checkpoint through L-2427

2595 logged. Defensive referrals for priorities 601–625 from batch 025 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-0613](low/L-0613.md) (UNSURE), [L-0696](low/L-0696.md) (UNSURE), [L-0734](low/L-0734.md) (UNSURE), [L-0798](low/L-0798.md) (UNSURE), [L-0869](low/L-0869.md) (UNSURE), [L-0885](low/L-0885.md) (UNSURE), [L-0893](low/L-0893.md) (UNSURE), [L-0895](low/L-0895.md) (UNSURE), [L-0897](low/L-0897.md) (UNSURE), [L-0912](low/L-0912.md) (UNSURE), [L-1014](low/L-1014.md) (UNSURE), [L-1318](low/L-1318.md) (UNSURE), [L-1428](low/L-1428.md) (UNSURE), [L-1586](low/L-1586.md) (UNSURE), [L-1857](low/L-1857.md) (UNSURE), [L-1863](low/L-1863.md) (UNSURE), [L-2012](low/L-2012.md) (UNSURE), [L-2018](low/L-2018.md) (UNSURE), [L-2210](low/L-2210.md) (UNSURE), [L-2255](low/L-2255.md) (UNSURE), [L-2301](low/L-2301.md) (UNSURE), [L-2382](low/L-2382.md) (UNSURE), [L-2394](low/L-2394.md) (UNSURE), [L-2427](low/L-2427.md) (UNSURE).

## Prior checkpoint through L-0503

2570 logged. Defensive referrals for priorities 576–600 from batch 024 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-0104](low/L-0104.md) (UNSURE), [L-0106](low/L-0106.md) (UNSURE), [L-0118](low/L-0118.md) (UNSURE), [L-0130](low/L-0130.md) (UNSURE), [L-0149](low/L-0149.md) (UNSURE), [L-0158](low/L-0158.md) (UNSURE), [L-0160](low/L-0160.md) (UNSURE), [L-0162](low/L-0162.md) (UNSURE), [L-0168](low/L-0168.md) (UNSURE), [L-0171](low/L-0171.md) (UNSURE), [L-0175](low/L-0175.md) (UNSURE), [L-0177](low/L-0177.md) (UNSURE), [L-0178](low/L-0178.md) (UNSURE), [L-0181](low/L-0181.md) (UNSURE), [L-0189](low/L-0189.md) (UNSURE), [L-0204](low/L-0204.md) (UNSURE), [L-0205](low/L-0205.md) (UNSURE), [L-0264](low/L-0264.md) (UNSURE), [L-0385](low/L-0385.md) (UNSURE), [L-0386](low/L-0386.md) (UNSURE), [L-0405](low/L-0405.md) (UNSURE), [L-0463](low/L-0463.md) (UNSURE), [L-0481](low/L-0481.md) (UNSURE), [L-0503](low/L-0503.md) (UNSURE).

## Prior checkpoint through L-0099

2545 logged. Defensive referrals for priorities 552–575 from batch 023 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Documentation only. Unverified security claims require human review. No testing. [L-0152](low/L-0152.md) (UNSURE), [L-0263](low/L-0263.md) (UNSURE), [L-0335](low/L-0335.md) (UNSURE), [L-0476](low/L-0476.md) (UNSURE), [L-0645](low/L-0645.md) (UNSURE), [L-0702](low/L-0702.md) (UNSURE), [L-0735](low/L-0735.md) (UNSURE), [L-0916](low/L-0916.md) (UNSURE), [L-0989](low/L-0989.md) (UNSURE), [L-1202](low/L-1202.md) (UNSURE), [L-1393](low/L-1393.md) (UNSURE), [L-1402](low/L-1402.md) (UNSURE), [L-1430](low/L-1430.md) (UNSURE), [L-2003](low/L-2003.md) (UNSURE), [L-2105](low/L-2105.md) (UNSURE), [L-2211](low/L-2211.md) (UNSURE), [L-2463](low/L-2463.md) (UNSURE), [L-2534](low/L-2534.md) (UNSURE), [L-0015](low/L-0015.md) (UNSURE), [L-0029](low/L-0029.md) (UNSURE), [L-0033](low/L-0033.md) (UNSURE), [L-0078](low/L-0078.md) (UNSURE), [L-0099](low/L-0099.md) (UNSURE).

## Prior checkpoint through L-2892

2521 logged. Ordinary priorities 2801–2824 from batch 113 at `c689622aa5174f7c5047997243ecd85ce1d98c15`, reviewed at main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2472](low/L-2472.md) (VALID), [L-2543](low/L-2543.md) (VALID), [L-2574](low/L-2574.md) (VALID), [L-2718](low/L-2718.md) (VALID), [L-2724](low/L-2724.md) (VALID), [L-2866](low/L-2866.md) (VALID), [L-2871](low/L-2871.md) (UNSURE).

## Prior checkpoint through L-2471

2497 logged. Ordinary priorities 2776–2800 compared batch 112 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b71881052be3087309490d10e1d6148c281634a7`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2321](low/L-2321.md) (VALID), [L-2347](low/L-2347.md) (UNSURE), [L-2356](low/L-2356.md) (VALID), [L-2388](low/L-2388.md) (VALID), [L-2396](low/L-2396.md) (UNSURE), [L-2439](low/L-2439.md) (VALID), [L-2471](low/L-2471.md) (VALID).

## Prior checkpoint through L-2245

2472 logged. Ordinary priorities 2751–2775 compared batch 111 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1410](low/L-1410.md) (UNSURE), [L-1496](low/L-1496.md) (VALID), [L-1727](low/L-1727.md) (VALID), [L-2097](low/L-2097.md) (VALID), [L-2099](low/L-2099.md) (VALID).

## Prior checkpoint through L-1362

2447 logged. Ordinary priorities 2726–2750 compared batch 110 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0925](low/L-0925.md) (UNSURE), [L-0949](low/L-0949.md) (UNSURE), [L-0961](low/L-0961.md) (UNSURE), [L-0962](low/L-0962.md) (UNSURE), [L-0966](low/L-0966.md) (UNSURE), [L-1158](low/L-1158.md) (UNSURE), [L-1159](low/L-1159.md) (UNSURE), [L-1362](low/L-1362.md) (UNSURE).

## Prior checkpoint through L-0838

2422 logged. Ordinary priorities 2701–2725 compared batch 109 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0466](low/L-0466.md) (UNSURE), [L-0600](low/L-0600.md) (UNSURE), [L-0700](low/L-0700.md) (VALID), [L-0724](low/L-0724.md) (VALID), [L-0797](low/L-0797.md) (UNSURE), [L-0812](low/L-0812.md) (UNSURE), [L-0813](low/L-0813.md) (UNSURE).

## Prior checkpoint through L-0458

2397 logged. Ordinary priorities 2676–2700 compared batch 108 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0294](low/L-0294.md) (UNSURE), [L-0304](low/L-0304.md) (VALID), [L-0308](low/L-0308.md) (UNSURE), [L-0309](low/L-0309.md) (UNSURE), [L-0343](low/L-0343.md) (VALID), [L-0347](low/L-0347.md) (VALID), [L-0372](low/L-0372.md) (VALID), [L-0070](low/L-0070.md) (previous UNSURE confirmed as a test assertion gap).

## Prior checkpoint through L-0059

2372 logged. Ordinary priorities 2651–2675 compared batch 107 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1177](low/L-1177.md) (UNSURE), [L-1373](low/L-1373.md) (UNSURE), [L-1798](low/L-1798.md) (UNSURE), [L-2473](low/L-2473.md) (UNSURE), [L-2522](low/L-2522.md) (UNSURE), [L-2652](low/L-2652.md) (UNSURE), [L-2697](low/L-2697.md) (UNSURE), [L-2714](low/L-2714.md) (VALID).

## Prior checkpoint through L-1097

2347 logged. Ordinary priorities 2626–2650 compared batch 106 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0370](low/L-0370.md) (VALID), [L-0371](low/L-0371.md) (UNSURE), [L-0402](low/L-0402.md) (VALID), [L-0413](low/L-0413.md) (VALID), [L-0480](low/L-0480.md) (UNSURE), [L-0552](low/L-0552.md) (UNSURE), [L-0554](low/L-0554.md) (UNSURE), [L-0561](low/L-0561.md) (UNSURE), [L-0562](low/L-0562.md) (UNSURE), [L-0574](low/L-0574.md) (VALID), [L-0604](low/L-0604.md) (VALID).

## Prior checkpoint through L-0348

2322 logged. Ordinary priorities 2601–2625 compared batch 105 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1577](low/L-1577.md) (UNSURE), [L-0070](low/L-0070.md) (UNSURE), [L-0219](low/L-0219.md) (UNSURE), [L-0220](low/L-0220.md) (UNSURE), [L-0699](low/L-0699.md) (VALID), [L-2840](low/L-2840.md) (VALID), [L-0729](low/L-0729.md) (UNSURE), [L-0255](low/L-0255.md) (UNSURE), [L-0269](low/L-0269.md) (UNSURE), [L-0270](low/L-0270.md) (UNSURE), [L-0346](low/L-0346.md) (VALID).

## Prior checkpoint through L-0661

2297 logged. Ordinary priorities 2576–2600 compared batch 104 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2748](medium/L-2748.md) (VALID), [L-2760](low/L-2760.md) (VALID), [L-2799](low/L-2799.md) (VALID), [L-2804](low/L-2804.md) (VALID), [L-2865](medium/L-2865.md) (VALID), [L-2925](low/L-2925.md) (VALID), [L-0126](low/L-0126.md) (VALID), [L-0153](low/L-0153.md) (UNSURE), [L-0172](low/L-0172.md) (UNSURE), [L-0182](low/L-0182.md) (UNSURE).

## Prior checkpoint through L-2729

2272 logged. Ordinary priorities 2551–2575 compared batch 103 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2254](low/L-2254.md) (VALID), [L-2281](low/L-2281.md) (UNSURE), [L-2313](low/L-2313.md) (VALID), [L-2323](low/L-2323.md) (UNSURE), [L-2378](low/L-2378.md) (VALID), [L-2399](low/L-2399.md) (UNSURE), [L-2401](low/L-2401.md) (VALID), [L-2552](low/L-2552.md) (VALID), [L-2565](low/L-2565.md) (VALID), [L-2710](low/L-2710.md) (VALID), [L-2729](low/L-2729.md) (VALID).

## Prior checkpoint through L-2158

2247 logged. Ordinary priorities 2526–2550 compared batch 102 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1686](low/L-1686.md) (VALID), [L-1711](low/L-1711.md) (VALID), [L-1751](low/L-1751.md) (VALID), [L-1752](low/L-1752.md) (VALID), [L-1791](low/L-1791.md) (VALID), [L-1796](low/L-1796.md) (VALID), [L-1827](low/L-1827.md) (VALID), [L-1831](low/L-1831.md) (VALID), [L-1873](low/L-1873.md) (VALID), [L-1964](low/L-1964.md) (VALID), [L-2019](low/L-2019.md) (VALID), [L-2027](low/L-2027.md) (VALID), [L-2134](medium/L-2134.md) (VALID), [L-2143](low/L-2143.md) (VALID), [L-2158](medium/L-2158.md) (VALID).

## Prior checkpoint through L-1623

2222 logged. Ordinary priorities 2501–2525 compared batch 101 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1368](low/L-1368.md) (UNSURE), [L-1419](low/L-1419.md) (VALID), [L-1470](low/L-1470.md) (VALID), [L-1521](low/L-1521.md) (VALID), [L-1535](low/L-1535.md) (VALID), [L-1563](low/L-1563.md) (VALID), [L-1602](low/L-1602.md) (VALID), [L-1623](low/L-1623.md) (VALID).

## Prior checkpoint through L-1193

2197 logged. Ordinary priorities 2476–2500 compared batch 100 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0871](low/L-0871.md) (VALID), [L-0931](low/L-0931.md) (VALID).

## Prior checkpoint through L-0564

2172 logged. Ordinary priorities 2451–2475 compared batch 099 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0307](low/L-0307.md) (VALID), [L-0317](low/L-0317.md) (VALID), [L-0319](low/L-0319.md) (VALID), [L-0325](low/L-0325.md) (VALID), [L-0361](low/L-0361.md) (UNSURE), [L-0373](low/L-0373.md) (VALID), [L-0379](low/L-0379.md) (VALID), [L-0410](low/L-0410.md) (VALID), [L-0442](low/L-0442.md) (VALID), [L-0467](low/L-0467.md) (VALID), [L-0488](low/L-0488.md) (VALID), [L-0492](low/L-0492.md) (VALID), [L-0499](low/L-0499.md) (VALID), [L-0511](low/L-0511.md) (VALID), [L-0528](low/L-0528.md) (VALID), [L-0551](low/L-0551.md) (UNSURE), [L-0563](low/L-0563.md) (VALID).

## Prior checkpoint through L-0298

2147 logged. Ordinary priorities 2426–2450 compared batch 098 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2387](low/L-2387.md) (UNSURE), [L-2428](low/L-2428.md) (VALID), [L-2488](low/L-2488.md) (VALID), [L-2492](low/L-2492.md) (VALID), [L-2557](low/L-2557.md) (VALID), [L-2598](low/L-2598.md) (VALID), [L-2812](low/L-2812.md) (UNSURE), [L-2858](low/L-2858.md) (VALID), [L-0050](low/L-0050.md) (UNSURE), [L-0056](low/L-0056.md) (VALID), [L-0311](low/L-0311.md) (VALID), [L-0443](low/L-0443.md) (VALID), [L-0545](low/L-0545.md) (VALID), [L-0277](low/L-0277.md) (UNSURE), [L-0298](low/L-0298.md) (UNSURE).

## Prior checkpoint through L-2383

2122 logged. Ordinary priorities 2401–2425 compared batch 097 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1606](low/L-1606.md) (UNSURE), [L-1626](low/L-1626.md) (VALID), [L-1630](low/L-1630.md) (VALID), [L-1659](low/L-1659.md) (UNSURE), [L-1680](low/L-1680.md) (VALID), [L-1721](low/L-1721.md) (VALID), [L-1786](low/L-1786.md) (VALID), [L-1880](low/L-1880.md) (UNSURE), [L-1948](low/L-1948.md) (VALID), [L-2014](low/L-2014.md) (VALID), [L-2021](low/L-2021.md) (VALID), [L-2026](low/L-2026.md) (VALID), [L-2032](low/L-2032.md) (VALID), [L-2239](low/L-2239.md) (VALID), [L-2383](low/L-2383.md) (VALID), L-1416 (previous NOT_A_BUG consolidated under L-2021 after confirming redundant transfer, with no latency claim), L-2000 (previous NOT_A_BUG consolidated under L-2032 after confirming redundant transfer, with no latency claim).

## Prior checkpoint through L-1541

2097 logged. Ordinary priorities 2376–2400 compared batch 096 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0808](low/L-0808.md) (VALID), [L-0894](low/L-0894.md) (VALID), [L-0898](low/L-0898.md) (VALID), [L-1057](low/L-1057.md) (UNSURE), [L-1404](low/L-1404.md) (UNSURE), [L-2555](low/L-2555.md) (previous VALID consolidated under L-2553).

## Prior checkpoint through L-0529

2072 logged. Ordinary priorities 2351–2375 compared batch 095 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0116](low/L-0116.md) (VALID), [L-0128](low/L-0128.md) (VALID), [L-0137](low/L-0137.md) (VALID), [L-0143](low/L-0143.md) (VALID), [L-0258](low/L-0258.md) (UNSURE), [L-0097](low/L-0097.md) (VALID), [L-0111](low/L-0111.md) (VALID), [L-0179](low/L-0179.md) (VALID), [L-2290](low/L-2290.md) (VALID), [L-2658](low/L-2658.md) (VALID), [L-0195](low/L-0195.md) (UNSURE), [L-0427](low/L-0427.md) (UNSURE).

## Prior checkpoint through L-0109

2047 logged. Ordinary priorities 2326–2350 compared batch 094 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2859](low/L-2859.md) (VALID), [L-2864](low/L-2864.md) (UNSURE), [L-2868](low/L-2868.md) (VALID), [L-2875](low/L-2875.md) (UNSURE), [L-2876](low/L-2876.md) (VALID), [L-2893](low/L-2893.md) (UNSURE), [L-2916](medium/L-2916.md) (VALID), [L-0109](low/L-0109.md) (VALID).

## Prior checkpoint through L-2843

2022 logged. Ordinary priorities 2301–2325 compared batch 093 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2704](low/L-2704.md) (UNSURE), [L-2707](low/L-2707.md) (UNSURE), [L-2752](low/L-2752.md) (UNSURE), [L-2766](low/L-2766.md) (VALID), [L-2772](low/L-2772.md) (UNSURE), [L-2778](low/L-2778.md) (UNSURE), [L-2784](low/L-2784.md) (UNSURE), [L-2834](low/L-2834.md) (UNSURE).

## Prior checkpoint through L-2702

1997 logged. Ordinary priorities 2276–2300 compared batch 092 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2562](low/L-2562.md) (UNSURE), [L-2568](low/L-2568.md) (VALID), [L-2585](low/L-2585.md) (UNSURE), [L-2629](low/L-2629.md) (VALID), [L-2665](low/L-2665.md) (UNSURE), [L-2702](low/L-2702.md) (UNSURE).

## Prior checkpoint through L-2556

1972 logged. Ordinary priorities 2251–2275 compared batch 091 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2480](low/L-2480.md) (VALID), [L-2486](low/L-2486.md) (VALID), [L-2487](low/L-2487.md) (VALID), [L-2525](low/L-2525.md) (VALID), [L-2542](low/L-2542.md) (VALID), [L-2555](low/L-2555.md) (VALID), [L-2556](low/L-2556.md) (UNSURE).

## Prior checkpoint through L-2443

1947 logged. Ordinary priorities 2226–2250 compared batch 090 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2362](low/L-2362.md) (VALID), [L-2397](low/L-2397.md) (UNSURE), [L-2403](low/L-2403.md) (UNSURE), [L-2407](low/L-2407.md) (UNSURE), [L-2435](medium/L-2435.md) (VALID), [L-2436](low/L-2436.md) (VALID), [L-2438](medium/L-2438.md) (VALID).

## Prior checkpoint through L-2338

1922 logged. Ordinary priorities 2201–2225 compared batch 089 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2260](low/L-2260.md) (VALID), [L-2274](low/L-2274.md) (UNSURE), [L-2292](low/L-2292.md) (UNSURE), [L-2299](low/L-2299.md) (UNSURE), [L-2324](low/L-2324.md) (UNSURE), [L-2327](low/L-2327.md) (UNSURE), [L-1481](low/L-1481.md) (previous UNSURE linked to L-1482).

## Prior checkpoint through L-2231

1897 logged. Ordinary priorities 2176–2200 compared batch 088 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2137](low/L-2137.md) (VALID), [L-2141](medium/L-2141.md) (VALID), [L-2230](low/L-2230.md) (VALID).

## Prior checkpoint through L-2106

1872 logged. Ordinary priorities 2151–2175 compared batch 087 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1983](low/L-1983.md) (VALID), [L-1995](low/L-1995.md) (VALID), [L-2068](medium/L-2068.md) (VALID), [L-2080](low/L-2080.md) (VALID).

## Prior checkpoint through L-1953

1847 logged. Ordinary priorities 2126–2150 compared batch 086 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1849](low/L-1849.md) (VALID), [L-1854](low/L-1854.md) (VALID), [L-1933](low/L-1933.md) (VALID).

## Prior checkpoint through L-1842

1822 logged. Ordinary priorities 2101–2125 compared batch 085 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1790](low/L-1790.md) (VALID), [L-1820](low/L-1820.md) (VALID).

## Prior checkpoint through L-1739

1797 logged. Ordinary priorities 2076–2100 compared batch 084 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1641](low/L-1641.md) (UNSURE), [L-1692](low/L-1692.md) (VALID).

## Prior checkpoint through L-1634

1772 logged. Ordinary priorities 2051–2075 compared batch 083 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1546](low/L-1546.md) (VALID), [L-1578](medium/L-1578.md) (UNSURE), [L-1634](low/L-1634.md) (VALID).

## Prior checkpoint through L-1509

1747 logged. Ordinary priorities 2026–2050 compared batch 082 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1415](medium/L-1415.md) (UNSURE), [L-1441](low/L-1441.md) (UNSURE), [L-1443](low/L-1443.md) (UNSURE), [L-1481](low/L-1481.md) (UNSURE), [L-1487](low/L-1487.md) (VALID), [L-1490](low/L-1490.md) (UNSURE), [L-1497](low/L-1497.md) (VALID), [L-1509](low/L-1509.md) (UNSURE).

## Prior checkpoint through L-1394

1722 logged. Ordinary priorities 2001–2025 compared batch 081 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1298](low/L-1298.md) (UNSURE), [L-1305](low/L-1305.md) (UNSURE), [L-1347](low/L-1347.md) (UNSURE), [L-1372](low/L-1372.md) (UNSURE), [L-1374](low/L-1374.md) (UNSURE), [L-1394](low/L-1394.md) (UNSURE).

## Prior checkpoint through L-1278

1697 logged. Ordinary priorities 1976–2000 compared batch 080 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1201](low/L-1201.md) (UNSURE), [L-1241](low/L-1241.md) (UNSURE).

## Prior checkpoint through L-1199

1672 logged. Ordinary priorities 1951–1975 compared batch 079 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1185](low/L-1185.md) (UNSURE).

## Prior checkpoint through L-0981

1647 logged. Ordinary priorities 1926–1950 compared batch 078 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0854](low/L-0854.md) (UNSURE), [L-0863](low/L-0863.md) (VALID), [L-0864](medium/L-0864.md) (VALID), [L-0923](low/L-0923.md) (VALID), [L-0933](low/L-0933.md) (VALID), [L-0956](low/L-0956.md) (VALID), [L-0960](low/L-0960.md) (VALID), [L-0967](low/L-0967.md) (VALID), [L-0973](low/L-0973.md) (UNSURE).

## Prior checkpoint through L-0833

1622 logged. Ordinary priorities 1901–1925 compared batch 077 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0662](low/L-0662.md) (VALID), [L-0663](low/L-0663.md) (VALID), [L-0697](low/L-0697.md) (UNSURE), [L-0789](low/L-0789.md) (VALID), [L-0828](low/L-0828.md) (VALID).

## Prior checkpoint through L-0632

1597 logged. Ordinary priorities 1876–1900 compared batch 076 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0414](low/L-0414.md) (VALID), [L-0415](low/L-0415.md) (VALID), [L-0533](low/L-0533.md) (VALID), [L-0590](low/L-0590.md) (VALID).

## Prior checkpoint through L-0409

1572 logged. Ordinary priorities 1851–1875 compared batch 075 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0302](low/L-0302.md) (UNSURE), [L-0306](low/L-0306.md) (UNSURE), [L-0327](low/L-0327.md) (VALID), [L-0342](low/L-0342.md) (VALID), [L-0367](low/L-0367.md) (UNSURE), [L-0389](low/L-0389.md) (UNSURE).

## Prior checkpoint through L-0300

1547 logged. Ordinary priorities 1826–1850 compared batch 074 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0278](low/L-0278.md) (UNSURE), [L-0281](low/L-0281.md) (UNSURE), [L-0282](low/L-0282.md) (UNSURE), [L-0284](low/L-0284.md) (VALID), [L-0289](low/L-0289.md) (VALID), [L-0293](low/L-0293.md) (VALID), [L-0297](low/L-0297.md) (UNSURE), [L-0299](low/L-0299.md) (UNSURE), [L-0300](low/L-0300.md) (UNSURE).

## Prior checkpoint through L-0548

1522 logged. Ordinary priorities 1801–1825 compared batch 073 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0025](low/L-0025.md) (VALID), [L-0039](low/L-0039.md) (VALID), [L-0061](low/L-0061.md) (VALID), [L-0192](low/L-0192.md) (UNSURE), [L-0489](low/L-0489.md) (VALID), [L-0548](low/L-0548.md) (UNSURE).

## Prior checkpoint through L-2888

1497 logged. Ordinary priorities 1776–1800 compared batch 072 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2645](low/L-2645.md) (UNSURE), [L-2648](low/L-2648.md) (UNSURE), [L-2650](low/L-2650.md) (UNSURE), [L-2654](low/L-2654.md) (VALID), [L-2699](low/L-2699.md) (UNSURE), [L-2790](low/L-2790.md) (VALID), [L-2836](low/L-2836.md) (VALID), [L-2857](low/L-2857.md) (VALID).

## Prior checkpoint through L-2628

1472 logged. Ordinary priorities 1751–1775 compared batch 071 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2523](low/L-2523.md) (VALID), [L-2533](low/L-2533.md) (VALID), [L-2539](low/L-2539.md) (UNSURE), [L-2544](low/L-2544.md) (VALID), [L-2545](low/L-2545.md) (VALID), [L-2548](low/L-2548.md) (VALID), [L-2589](low/L-2589.md) (VALID), [L-2616](low/L-2616.md) (VALID).

## Prior checkpoint through L-2421

1447 logged. Ordinary priorities 1726–1750 compared batch 070 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2228](medium/L-2228.md) (VALID), [L-2235](medium/L-2235.md) (VALID), [L-2250](low/L-2250.md) (VALID), [L-2251](low/L-2251.md) (UNSURE), [L-2295](low/L-2295.md) (UNSURE), [L-2325](low/L-2325.md) (UNSURE), [L-2395](low/L-2395.md) (UNSURE).

## Prior checkpoint through L-2196

1422 logged. Ordinary priorities 1701–1725 compared batch 069 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1989](low/L-1989.md) (VALID), [L-2024](low/L-2024.md) (UNSURE), [L-2066](low/L-2066.md) (VALID), [L-2072](low/L-2072.md) (UNSURE), [L-2073](low/L-2073.md) (VALID), [L-2117](low/L-2117.md) (VALID), [L-2123](low/L-2123.md) (UNSURE), [L-2127](low/L-2127.md) (VALID), [L-2135](low/L-2135.md) (VALID), [L-2156](low/L-2156.md) (VALID), [L-2194](low/L-2194.md) (VALID).

## Prior checkpoint through L-1954

1397 logged. Ordinary priorities 1676–1700 compared batch 068 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1733](low/L-1733.md) (VALID), [L-1741](low/L-1741.md) (UNSURE), [L-1926](low/L-1926.md) (UNSURE).

## Prior checkpoint through L-1552

1372 logged. Ordinary priorities 1651–1675 compared batch 067 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1387](low/L-1387.md) (UNSURE), [L-1436](low/L-1436.md) (VALID), [L-1469](low/L-1469.md) (VALID), [L-1472](medium/L-1472.md) (VALID), [L-1495](low/L-1495.md) (VALID), [L-1508](low/L-1508.md) (UNSURE), [L-1532](low/L-1532.md) (UNSURE), [L-1540](low/L-1540.md) (VALID).

## Prior checkpoint through L-1351

1347 logged. Ordinary priorities 1626–1650 compared batch 066 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1221](low/L-1221.md) (UNSURE), [L-1277](low/L-1277.md) (VALID).

## Prior checkpoint through L-1153

1322 logged. Ordinary priorities 1601–1625 compared batch 065 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0978](low/L-0978.md) (UNSURE), [L-1050](low/L-1050.md) (UNSURE), [L-1089](medium/L-1089.md) (VALID).

## Prior checkpoint through L-0943

1297 logged. Ordinary priorities 1576–1600 compared batch 064 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0873](low/L-0873.md) (UNSURE), [L-0874](low/L-0874.md) (UNSURE), [L-0880](low/L-0880.md) (UNSURE), [L-0913](low/L-0913.md) (UNSURE), [L-0918](low/L-0918.md) (UNSURE), [L-0927](low/L-0927.md) (VALID).

## Prior checkpoint through L-0770

1272 logged. Ordinary priorities 1551–1575 compared batch 063 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0656](low/L-0656.md) (VALID), [L-0674](medium/L-0674.md) (VALID), [L-0680](low/L-0680.md) (VALID), [L-0681](low/L-0681.md) (VALID), [L-0709](low/L-0709.md) (VALID), [L-0739](medium/L-0739.md) (VALID).

## Prior checkpoint through L-0629

1247 logged. Ordinary priorities 1526–1550 compared batch 062 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0388](low/L-0388.md) (UNSURE), [L-0394](low/L-0394.md) (UNSURE), [L-0433](low/L-0433.md) (UNSURE), [L-0436](low/L-0436.md) (UNSURE), [L-0491](low/L-0491.md) (UNSURE), [L-0547](low/L-0547.md) (UNSURE), [L-0553](low/L-0553.md) (VALID), [L-0578](low/L-0578.md) (UNSURE), [L-0581](low/L-0581.md) (UNSURE), [L-0620](low/L-0620.md) (VALID), [L-0629](low/L-0629.md) (UNSURE).

## Prior checkpoint through L-0313

1222 logged. Ordinary priorities 1501–1525 compared batch 061 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2204](low/L-2204.md) (VALID), [L-2460](low/L-2460.md) (UNSURE), [L-2922](medium/L-2922.md) (UNSURE), [L-0197](low/L-0197.md) (VALID), [L-0207](low/L-0207.md) (UNSURE), [L-0244](low/L-0244.md) (VALID), [L-0251](low/L-0251.md) (UNSURE), [L-0259](low/L-0259.md) (UNSURE), [L-2195](low/L-2195.md) (earlier UNSURE confirmed through L-2065).

## Prior checkpoint through L-2059

1197 logged. Ordinary priorities 1476–1500 compared batch 060 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2476](low/L-2476.md) (VALID), [L-2538](low/L-2538.md) (UNSURE), [L-2742](medium/L-2742.md) (VALID), [L-2862](low/L-2862.md) (VALID), [L-2911](low/L-2911.md) (VALID), [L-0125](low/L-0125.md) (UNSURE), [L-0155](low/L-0155.md) (VALID), [L-0924](low/L-0924.md) (UNSURE), [L-0129](low/L-0129.md) (earlier UNSURE resolved as NOT_A_BUG after checking downstream trimming).

## Prior checkpoint through L-2384

1172 logged. Ordinary priorities 1451–1475 compared batch 059 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-1726](low/L-1726.md) (VALID), [L-1919](low/L-1919.md) (VALID), [L-2061](low/L-2061.md) (VALID), [L-2087](low/L-2087.md) (VALID), [L-2195](low/L-2195.md) (UNSURE), [L-2309](medium/L-2309.md) (VALID).

## Prior checkpoint through L-1562

1147 logged. Ordinary priorities 1426–1450 compared batch 058 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0698](low/L-0698.md) (VALID), [L-0777](low/L-0777.md) (VALID), [L-0928](low/L-0928.md) (VALID), [L-1282](low/L-1282.md) (UNSURE), [L-1527](low/L-1527.md) (UNSURE).

## Prior checkpoint through L-0643

1122 logged. Ordinary priorities 1413–1425 compared batch 057 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0167](low/L-0167.md) (VALID), [L-0170](low/L-0170.md) (UNSURE), [L-0473](medium/L-0473.md) (VALID), [L-0505](medium/L-0505.md) (VALID), [L-0530](low/L-0530.md) (VALID), [L-0643](low/L-0643.md) (VALID).

## Prior checkpoint through L-0164

1109 logged. Ordinary priorities 1401–1412 compared batch 057 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0121](low/L-0121.md) (UNSURE), [L-0129](low/L-0129.md) (UNSURE), [L-0135](low/L-0135.md) (VALID), [L-0140](low/L-0140.md) (VALID), [L-0145](low/L-0145.md) (UNSURE), [L-0156](low/L-0156.md) (VALID), [L-0159](low/L-0159.md) (UNSURE), [L-0164](low/L-0164.md) (UNSURE).

## Prior checkpoint through L-0120

1097 logged. Ordinary priorities 1393–1400 compared batch 056 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0108](low/L-0108.md) (UNSURE), [L-0110](low/L-0110.md) (VALID), [L-0115](low/L-0115.md) (VALID), [L-0119](low/L-0119.md) (UNSURE), [L-0120](low/L-0120.md) (UNSURE).

## Prior checkpoint through L-0105

1089 logged. Ordinary priorities 1376–1392 compared batch 056 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0016](low/L-0016.md) (VALID), [L-0020](low/L-0020.md) (UNSURE), [L-0023](low/L-0023.md) (UNSURE), [L-0031](low/L-0031.md) (VALID), [L-0105](low/L-0105.md) (VALID).

## Prior checkpoint through L-0002

1072 logged. Ordinary priorities 1360–1375 compared batch 055 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0926](low/L-0926.md) (VALID), [L-1117](low/L-1117.md) (UNSURE), [L-2056](low/L-2056.md) (VALID), [L-2112](low/L-2112.md) (VALID).

## Prior checkpoint through L-0154

1056 logged. Ordinary priorities 1351–1359 compared batch 055 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-0028](low/L-0028.md) (UNSURE), [L-0038](low/L-0038.md) (VALID), [L-0047](low/L-0047.md) (VALID), [L-0062](low/L-0062.md) (UNSURE), [L-0072](low/L-0072.md) (VALID), [L-0154](low/L-0154.md) (UNSURE).

## Prior checkpoint through L-2947

1047 logged. Ordinary priorities 1339–1350 compared batch 054 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2896](low/L-2896.md) (VALID), [L-2902](low/L-2902.md) (VALID), [L-2921](medium/L-2921.md) (VALID), [L-2928](low/L-2928.md) (UNSURE), [L-2946](medium/L-2946.md) (VALID).

## Prior checkpoint through L-2886

1035 logged. Ordinary priorities 1326–1338 compared batch 054 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2801](low/L-2801.md) (VALID), [L-2806](low/L-2806.md) (VALID), [L-2808](low/L-2808.md) (UNSURE), [L-2850](low/L-2850.md) (VALID), [L-2881](low/L-2881.md) (VALID), [L-2885](low/L-2885.md) (UNSURE).

## Prior checkpoint through L-2765

1022 logged. Ordinary priorities 1313–1325 compared batch 053 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2673](low/L-2673.md) (VALID), [L-2675](low/L-2675.md) (VALID), [L-2680](low/L-2680.md) (VALID), [L-2681](low/L-2681.md) (VALID), [L-2682](low/L-2682.md) (VALID), [L-2684](low/L-2684.md) (VALID), [L-2713](medium/L-2713.md) (VALID), [L-2720](low/L-2720.md) (VALID), [L-2745](low/L-2745.md) (UNSURE), [L-2765](low/L-2765.md) (UNSURE).

## Prior checkpoint through L-2646

1009 logged. Ordinary priorities 1301–1312 compared batch 053 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2524](low/L-2524.md) (VALID), [L-2529](low/L-2529.md) (VALID), [L-2546](low/L-2546.md) (UNSURE), [L-2550](low/L-2550.md) (VALID), [L-2553](low/L-2553.md) (VALID), [L-2560](low/L-2560.md) (VALID), [L-2584](low/L-2584.md) (VALID), [L-2595](low/L-2595.md) (VALID).

## Prior checkpoint through L-2474

997 logged. Ordinary priorities 1290–1300 compared batch 052 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `80e1c0b4fa1b0d1f29297299170b521dee1d7839`. Source and test inspection only. [L-2414](low/L-2414.md) (VALID), [L-2418](medium/L-2418.md) (VALID), [L-2429](low/L-2429.md) (VALID), [L-2430](low/L-2430.md) (VALID), [L-2437](low/L-2437.md) (VALID), [L-2464](low/L-2464.md) (UNSURE), [L-2465](low/L-2465.md) (VALID).

## Prior checkpoint through L-2350

986 logged. Ordinary priorities 1276–1289 compared batch 052 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2280](medium/L-2280.md) (VALID), [L-2284](low/L-2284.md) (VALID), [L-2320](low/L-2320.md) (UNSURE), [L-2331](low/L-2331.md) (VALID), [L-2334](low/L-2334.md) (UNSURE).

## Prior checkpoint through L-2272

972 logged. Ordinary priorities 1264–1275 compared batch 051 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2186](low/L-2186.md) (UNSURE), [L-2203](low/L-2203.md) (VALID), [L-2216](low/L-2216.md) (VALID), [L-2229](medium/L-2229.md) (VALID), [L-2271](low/L-2271.md) (VALID), [L-2272](low/L-2272.md) (VALID).

## Prior checkpoint through L-2162

960 logged. Ordinary priorities 1251–1263 compared batch 051 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2085](low/L-2085.md) (UNSURE), [L-2093](low/L-2093.md) (VALID), [L-2104](low/L-2104.md) (UNSURE), [L-2110](low/L-2110.md) (UNSURE), [L-2120](low/L-2120.md) (VALID).

## Prior checkpoint through L-2084

947 logged. Ordinary priorities 1239–1250 compared batch 050 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2041](medium/L-2041.md) (UNSURE), [L-2042](low/L-2042.md) (UNSURE), [L-2043](medium/L-2043.md) (UNSURE), [L-2044](low/L-2044.md) (UNSURE), [L-2045](low/L-2045.md) (UNSURE), [L-2046](low/L-2046.md) (UNSURE), [L-2047](low/L-2047.md) (UNSURE), [L-2048](low/L-2048.md) (UNSURE), [L-2049](medium/L-2049.md) (UNSURE), [L-2060](low/L-2060.md) (VALID), [L-2084](low/L-2084.md) (UNSURE).

## Prior checkpoint through L-2031

935 logged. Ordinary priorities 1226–1238 compared batch 050 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1961](low/L-1961.md) (VALID), [L-1974](low/L-1974.md) (VALID), [L-1977](low/L-1977.md) (VALID), [L-1981](medium/L-1981.md) (VALID), [L-1992](low/L-1992.md) (VALID), [L-2005](low/L-2005.md) (VALID), [L-2008](low/L-2008.md) (VALID), [L-2011](low/L-2011.md) (VALID), [L-2016](low/L-2016.md) (VALID).

## Prior checkpoint through L-1950

922 logged. Ordinary priorities 1213–1225 compared batch 049 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1877](low/L-1877.md) (VALID), [L-1878](low/L-1878.md) (VALID), [L-1883](medium/L-1883.md) (VALID), [L-1884](medium/L-1884.md) (VALID), [L-1944](low/L-1944.md) (VALID).

## Prior checkpoint through L-1874

909 logged. Ordinary priorities 1201–1212 compared batch 049 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1762](low/L-1762.md) (VALID), [L-1782](low/L-1782.md) (UNSURE), [L-1834](low/L-1834.md) (UNSURE), [L-1852](medium/L-1852.md) (VALID), [L-1858](medium/L-1858.md) (VALID), [L-1874](low/L-1874.md) (VALID).

## Prior checkpoint through L-1761

897 logged. Ordinary priorities 1188–1200 compared batch 048 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1688](low/L-1688.md) (VALID), [L-1719](low/L-1719.md) (UNSURE), [L-1723](low/L-1723.md) (UNSURE), [L-1747](low/L-1747.md) (UNSURE), [L-1748](low/L-1748.md) (VALID), [L-1749](low/L-1749.md) (VALID).

## Prior checkpoint through L-1678

884 logged. Ordinary priorities 1176–1187 compared batch 048 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1653](low/L-1653.md) (VALID), [L-1654](low/L-1654.md) (VALID), [L-1655](low/L-1655.md) (UNSURE), [L-1657](low/L-1657.md) (VALID), [L-1658](low/L-1658.md) (UNSURE), [L-1660](low/L-1660.md) (UNSURE), [L-1661](low/L-1661.md) (VALID), [L-1663](low/L-1663.md) (VALID), [L-1666](medium/L-1666.md) (VALID), [L-1667](low/L-1667.md) (VALID).

## Prior checkpoint through L-1651

872 logged. Ordinary priorities 1167–1175 compared batch 047 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1628](medium/L-1628.md) (VALID), [L-1633](medium/L-1633.md) (VALID), [L-1645](low/L-1645.md) (VALID), [L-1648](low/L-1648.md) (VALID), [L-1650](low/L-1650.md) (UNSURE).

## Prior checkpoint through L-1615

863 logged. Ordinary priorities 1160–1166 compared batch 047 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1592](medium/L-1592.md) (VALID), [L-1593](medium/L-1593.md) (VALID), [L-1594](medium/L-1594.md) (VALID), [L-1595](medium/L-1595.md) (UNSURE), [L-1600](medium/L-1600.md) (VALID), [L-1604](medium/L-1604.md) (VALID), [L-1615](medium/L-1615.md) (VALID).

## Prior checkpoint through L-1582

856 logged. Ordinary priorities 1151–1159 compared batch 047 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1560](low/L-1560.md) (UNSURE), [L-1561](low/L-1561.md) (UNSURE), [L-1581](low/L-1581.md) (UNSURE).

## Prior checkpoint through L-1505

847 logged. Ordinary priorities 1137–1150 compared batch 046 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1396](low/L-1396.md) (UNSURE), [L-1417](low/L-1417.md) (UNSURE), [L-1440](low/L-1440.md) (VALID), [L-1442](low/L-1442.md) (VALID), [L-1445](low/L-1445.md) (VALID), [L-1467](low/L-1467.md) (UNSURE), [L-1480](low/L-1480.md) (UNSURE), [L-1505](low/L-1505.md) (VALID).

## Prior checkpoint through L-1375

833 logged. Ordinary priorities 1126–1136 compared batch 046 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1255](low/L-1255.md) (VALID), [L-1315](low/L-1315.md) (UNSURE), [L-1375](low/L-1375.md) (UNSURE).

## Prior checkpoint through L-1224

822 logged. Ordinary priorities 1113–1125 compared batch 045 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1134](low/L-1134.md) (UNSURE), [L-1207](low/L-1207.md) (UNSURE), [L-1224](low/L-1224.md) (UNSURE).

## Prior checkpoint through L-1110

809 logged. Ordinary priorities 1101–1112 compared batch 045 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only.

## Prior checkpoint through L-1059

797 logged. Ordinary priorities 1087–1100 compared batch 044 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only.

## Prior checkpoint through L-1009

783 logged. Ordinary priorities 1076–1086 compared batch 044 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only.

## Prior checkpoint through L-0947

772 logged. Ordinary priorities 1062–1075 compared batch 043 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0802](low/L-0802.md) (UNSURE), [L-0803](low/L-0803.md) (VALID), [L-0879](low/L-0879.md) (VALID), [L-0906](low/L-0906.md) (VALID), [L-0932](low/L-0932.md) (VALID), [L-0938](low/L-0938.md) (VALID).

## Prior checkpoint through L-0780

758 logged. Ordinary priorities 1051–1061 compared batch 043 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0669](low/L-0669.md) (UNSURE), [L-0687](low/L-0687.md) (UNSURE), [L-0689](low/L-0689.md) (UNSURE), [L-0772](low/L-0772.md) (VALID), [L-0774](low/L-0774.md) (VALID).

## Prior checkpoint through L-0626

747 logged. Ordinary priorities 1038–1050 compared batch 042 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0595](low/L-0595.md) (VALID), [L-0601](low/L-0601.md) (VALID), [L-0616](low/L-0616.md) (VALID), [L-0626](low/L-0626.md) (VALID).

## Prior checkpoint through L-0585

734 logged. Ordinary priorities 1026–1037 compared batch 042 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0526](low/L-0526.md) (UNSURE), [L-0538](low/L-0538.md) (VALID), [L-0544](low/L-0544.md) (VALID), [L-0576](low/L-0576.md) (VALID).

## Prior checkpoint through L-0524

722 logged. Ordinary priorities 1015–1025 compared batch 041 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0482](low/L-0482.md) (VALID), [L-0502](low/L-0502.md) (UNSURE), [L-0507](low/L-0507.md) (VALID), [L-0516](low/L-0516.md) (VALID).

## Prior checkpoint through L-0426

711 logged. Ordinary priorities 1001–1014 compared batch 041 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0321](low/L-0321.md) (UNSURE), [L-0398](medium/L-0398.md) (VALID), [L-0400](low/L-0400.md) (VALID), [L-0404](low/L-0404.md) (UNSURE), [L-0417](low/L-0417.md) (VALID).

## Prior checkpoint through L-0271

697 logged. Ordinary priorities 988–1000 compared batch 040 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2298](low/L-2298.md) (UNSURE), [L-2339](medium/L-2339.md) (UNSURE), [L-2368](low/L-2368.md) (UNSURE), [L-2787](low/L-2787.md) (UNSURE), [L-0185](low/L-0185.md) (UNSURE), [L-0212](low/L-0212.md) (VALID), [L-0215](low/L-0215.md) (VALID), [L-0226](low/L-0226.md) (VALID), [L-0262](low/L-0262.md) (VALID).

## Prior checkpoint through L-2282

684 logged. Ordinary priorities 976–987 compared batch 040 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1381](low/L-1381.md) (UNSURE), [L-1611](medium/L-1611.md) (VALID), [L-1746](low/L-1746.md) (UNSURE), [L-2050](medium/L-2050.md) (UNSURE), [L-2214](medium/L-2214.md) (VALID), [L-2282](medium/L-2282.md) (VALID).

## Prior checkpoint through L-1205

672 logged. Ordinary priorities 963–975 compared batch 039 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2912](medium/L-2912.md) (VALID), [L-2944](low/L-2944.md) (UNSURE), [L-0546](low/L-0546.md) (UNSURE).

## Prior checkpoint through L-2786

659 logged. Ordinary priorities 951–962 compared batch 039 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2366](low/L-2366.md) (VALID), [L-2706](medium/L-2706.md) (UNSURE), [L-2774](low/L-2774.md) (VALID).

## Prior checkpoint through L-2361

647 logged. Ordinary priorities 938–950 compared batch 038 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2287](medium/L-2287.md) (VALID), [L-2296](low/L-2296.md) (UNSURE), [L-2311](low/L-2311.md) (UNSURE).

## Prior checkpoint through L-2153

634 logged. Ordinary priorities 926–937 compared batch 038 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2020](low/L-2020.md) (VALID), [L-2089](low/L-2089.md) (VALID), [L-2096](low/L-2096.md) (UNSURE), [L-2153](low/L-2153.md) (VALID).

## Prior checkpoint through L-1993

622 logged. Ordinary priorities 914–925 compared batch 037 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1836](low/L-1836.md) (VALID), [L-1846](medium/L-1846.md) (VALID), [L-1861](low/L-1861.md) (UNSURE), [L-1881](low/L-1881.md) (VALID), [L-1921](medium/L-1921.md) (VALID), [L-1936](low/L-1936.md) (UNSURE), [L-1993](low/L-1993.md) (UNSURE).

## Prior checkpoint through L-1812

610 logged. Ordinary priorities 901–913 compared batch 037 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1662](medium/L-1662.md) (VALID), [L-1671](medium/L-1671.md) (VALID), [L-1720](low/L-1720.md) (UNSURE), [L-1735](low/L-1735.md) (UNSURE), [L-1801](low/L-1801.md) (VALID).

## Prior checkpoint through L-1622

597 logged. Ordinary priorities 888–900 compared batch 036 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1210](low/L-1210.md) (VALID), [L-1338](low/L-1338.md) (VALID), [L-1420](low/L-1420.md) (UNSURE), [L-1598](medium/L-1598.md) (UNSURE), [L-1609](medium/L-1609.md) (UNSURE), [L-1622](low/L-1622.md) (UNSURE).

## Prior checkpoint through L-0940

584 logged. Ordinary priorities 876–887 compared batch 036 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0575](low/L-0575.md) (VALID), [L-0609](low/L-0609.md) (VALID), [L-0701](low/L-0701.md) (VALID), [L-0716](low/L-0716.md) (UNSURE), [L-0769](low/L-0769.md) (VALID), [L-0816](low/L-0816.md) (VALID), [L-0940](medium/L-0940.md) (UNSURE).

## Prior checkpoint through L-0500

572 logged. Ordinary priorities 864–875 compared batch 035 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0323](low/L-0323.md) (VALID), [L-0403](low/L-0403.md) (VALID), [L-0432](low/L-0432.md) (UNSURE), [L-0477](low/L-0477.md) (UNSURE), [L-0500](low/L-0500.md) (VALID).

## Prior checkpoint through L-0230

560 logged. Ordinary priorities 851–863 compared batch 035 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0022](low/L-0022.md) (VALID), [L-0134](low/L-0134.md) (VALID), [L-0142](medium/L-0142.md) (VALID), [L-0146](low/L-0146.md) (VALID), [L-0165](low/L-0165.md) (UNSURE), [L-0230](low/L-0230.md) (UNSURE).

## Prior checkpoint through L-0021

547 logged. Ordinary priorities 836–850 compared batch 034 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0229](low/L-0229.md) (VALID), [L-1423](low/L-1423.md) (UNSURE), [L-2057](low/L-2057.md) (VALID), [L-0021](low/L-0021.md) (UNSURE).

## Prior checkpoint through L-2822

532 logged. Security priorities 176–187 in batch 008. 10 unconfirmed human referrals. 2 duplicates. 0 already fixed. Reviewed defensive documentation on main `123740d86f20221bd54c848b90c57d7df2f490d2` against the control topics cited by Hermes. No security tests or application tests run. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. All 551 high and medium candidates reconciled at this checkpoint. 532 logged and 19 reserved by Hermes.

## Prior checkpoint through L-2647

520 logged. Security priorities 151–175 in batch 007. 21 unconfirmed human referrals. 3 duplicates. 1 already fixed. Reviewed defensive documentation on main `123740d86f20221bd54c848b90c57d7df2f490d2` against the control topics cited by Hermes. No security tests or application tests run. Board `33ad5d057be92a367f4c0822479003bc6d95b883`.

## Prior checkpoint through L-2391

495 logged. Security priorities 126–150 in batch 006. 16 unconfirmed human referrals. 1 duplicates of earlier reviews. Reviewed defensive documentation on main `123740d86f20221bd54c848b90c57d7df2f490d2` against the control topics cited by Hermes. No security tests or application tests run. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Excluded as logged or reserved — L-1643, L-1713, L-1833, L-1840, L-1905, L-1916, L-1917, L-1935.

## Prior checkpoint through L-1613

478 logged. Security priorities 101–125 in batch 005. 23 unconfirmed human referrals. Reviewed defensive documentation on main `123740d86f20221bd54c848b90c57d7df2f490d2` against the control topics cited by Hermes. No security tests or application tests run. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Excluded as logged or reserved — L-1621, L-1638.

## Prior checkpoint through L-1175

455 logged. Security priorities 76–100 in batch 004. 25 unconfirmed human referrals. Reviewed defensive documentation on main `123740d86f20221bd54c848b90c57d7df2f490d2` against the control topics cited by Hermes. No security tests or application tests run. Board `33ad5d057be92a367f4c0822479003bc6d95b883`.

## Prior checkpoint through L-0849

430 logged. Security priorities 51–75 in batch 003. 24 unconfirmed human referrals. Reviewed defensive documentation on main `123740d86f20221bd54c848b90c57d7df2f490d2` against the control topics cited by Hermes. No security tests or application tests run. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Excluded as logged or reserved — L-0750.

## Prior checkpoint through L-0238

406 logged. Security priorities 26–50 in batch 002. 21 unconfirmed human referrals. Reviewed defensive documentation on main `123740d86f20221bd54c848b90c57d7df2f490d2` against the control topics cited by Hermes. No security tests or application tests run. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Excluded as logged or reserved — L-0751, L-1618, L-1620, L-1942.

## Prior checkpoint through L-1425

385 logged. Security priorities 4–25 in batch 001. 18 unconfirmed human referrals. Reviewed defensive documentation on main `123740d86f20221bd54c848b90c57d7df2f490d2` against the control topics cited by Hermes. No security tests or application tests run. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Excluded as logged or reserved — L-1772, L-1773, L-1867, L-1939.

## Prior checkpoint through L-0054

367 logged. Ordinary priorities 551–551 compared batch 023 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only.

## Prior checkpoint through L-2909

366 logged. Ordinary priorities 538–550 compared batch 022 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1682](low/L-1682.md) (UNSURE), [L-2140](medium/L-2140.md) (VALID), [L-2642](low/L-2642.md) (UNSURE), [L-2694](low/L-2694.md) (VALID), [L-2793](low/L-2793.md) (VALID), [L-2895](low/L-2895.md) (VALID), [L-2909](low/L-2909.md) (VALID).

## Prior checkpoint through L-0862

353 logged. Ordinary priorities 526–537 compared batch 022 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0064](medium/L-0064.md) (UNSURE), [L-0065](medium/L-0065.md) (VALID), [L-0136](medium/L-0136.md) (VALID), [L-0163](low/L-0163.md) (UNSURE), [L-0719](medium/L-0719.md) (VALID), [L-0441](low/L-0441.md) (UNSURE), [L-0542](low/L-0542.md) (VALID), [L-0775](low/L-0775.md) (UNSURE), [L-0862](low/L-0862.md) (VALID).

## Prior checkpoint through L-0063

341 logged. Ordinary priorities 511–525 compared batch 021 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2711](medium/L-2711.md) (UNSURE), [L-2780](medium/L-2780.md) (UNSURE), [L-2785](low/L-2785.md) (UNSURE), [L-2794](medium/L-2794.md) (UNSURE), [L-2797](medium/L-2797.md) (VALID), [L-0052](medium/L-0052.md) (VALID), [L-0058](low/L-0058.md) (UNSURE).

## Prior checkpoint through L-2689

326 logged. Ordinary priorities 501–510 compared batch 021 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `123740d86f20221bd54c848b90c57d7df2f490d2`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2461](medium/L-2461.md) (VALID), [L-2506](high/L-2506.md) (VALID), [L-2661](medium/L-2661.md) (VALID), [L-2662](medium/L-2662.md) (VALID), [L-2668](low/L-2668.md) (UNSURE), [L-2689](medium/L-2689.md) (VALID).

## Prior checkpoint through L-2441

316 logged. Ordinary priorities 487–500 compared batch 020 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2241](medium/L-2241.md) (VALID), [L-2415](medium/L-2415.md) (VALID), [L-2432](medium/L-2432.md) (VALID), [L-2433](medium/L-2433.md) (VALID), [L-2441](medium/L-2441.md) (VALID).

## Prior checkpoint through L-2219

302 logged. Ordinary priorities 476–486 compared batch 020 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2067](medium/L-2067.md) (VALID), [L-2169](medium/L-2169.md) (UNSURE), [L-2179](medium/L-2179.md) (UNSURE), [L-2180](medium/L-2180.md) (UNSURE), [L-2185](low/L-2185.md) (VALID), [L-2200](low/L-2200.md) (UNSURE), [L-2219](high/L-2219.md) (VALID).

## Prior checkpoint through L-1988

291 logged. Ordinary priorities 472–475 compared batch 019 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1743](medium/L-1743.md) (UNSURE), [L-1862](medium/L-1862.md) (VALID), [L-1988](medium/L-1988.md) (VALID).

## Prior checkpoint through L-1716

287 logged. Ordinary priorities 462–471 compared batch 019 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1588](low/L-1588.md) (VALID), [L-1699](low/L-1699.md) (VALID), [L-1714](low/L-1714.md) (UNSURE).

## Prior checkpoint through L-1574

277 logged. Ordinary priorities 451–461 compared batch 019 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1493](medium/L-1493.md) (UNSURE), [L-1499](medium/L-1499.md) (VALID), [L-1500](medium/L-1500.md) (VALID), [L-1506](low/L-1506.md) (VALID), [L-1539](medium/L-1539.md) (UNSURE), [L-1559](high/L-1559.md) (UNSURE), [L-1567](medium/L-1567.md) (VALID), [L-1574](medium/L-1574.md) (VALID).

## Prior checkpoint through L-1476

266 logged. Ordinary priorities 446–450 compared batch 018 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1371](medium/L-1371.md) (UNSURE).

## Prior checkpoint through L-1359

261 logged. Ordinary priorities 435–445 compared batch 018 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only.

## Prior checkpoint through L-1103

250 logged. Ordinary priorities 426–434 compared batch 018 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0963](low/L-0963.md) (VALID), [L-0972](medium/L-0972.md) (UNSURE), [L-1055](medium/L-1055.md) (UNSURE).

## Prior checkpoint through L-0936

241 logged. Ordinary priorities 418–425 compared batch 017 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0794](medium/L-0794.md) (VALID), [L-0818](medium/L-0818.md) (UNSURE), [L-0841](low/L-0841.md) (VALID), [L-0922](medium/L-0922.md) (UNSURE), [L-0936](medium/L-0936.md) (VALID).

## Prior checkpoint through L-0757

233 logged. Ordinary priorities 410–417 compared batch 017 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0715](medium/L-0715.md) (VALID), [L-0721](medium/L-0721.md) (UNSURE), [L-0722](low/L-0722.md) (VALID), [L-0757](low/L-0757.md) (VALID).

## Prior checkpoint through L-0679

225 logged. Ordinary priorities 401–409 compared batch 017 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0572](medium/L-0572.md) (VALID), [L-0573](medium/L-0573.md) (VALID), [L-0583](medium/L-0583.md) (VALID), [L-0644](medium/L-0644.md) (VALID), [L-0675](low/L-0675.md) (VALID), [L-0676](low/L-0676.md) (VALID), [L-0679](low/L-0679.md) (VALID).

## Prior checkpoint through L-0559

216 logged. Ordinary priorities 393–400 compared batch 016 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0369](medium/L-0369.md) (UNSURE), [L-0549](medium/L-0549.md) (UNSURE), [L-0550](medium/L-0550.md) (UNSURE).

## Prior checkpoint through L-0360

208 logged. Ordinary priorities 383–392 compared batch 016 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0213](medium/L-0213.md) (VALID), [L-0233](medium/L-0233.md) (UNSURE), [L-0336](medium/L-0336.md) (VALID), [L-0352](low/L-0352.md) (VALID), [L-0360](medium/L-0360.md) (VALID).

## Prior checkpoint through L-2128

198 logged. Ordinary priorities 376–382 compared batch 016 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2215](high/L-2215.md) (UNSURE), [L-2873](low/L-2873.md) (VALID), [L-0200](medium/L-0200.md) (VALID), [L-0762](medium/L-0762.md) (UNSURE).

## Prior checkpoint through L-2132

191 logged. Ordinary priorities 366–375 compared batch 015 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0009](medium/L-0009.md) (VALID), [L-0144](medium/L-0144.md) (UNSURE), [L-1906](medium/L-1906.md) (UNSURE), [L-2132](medium/L-2132.md) (VALID).

## Prior checkpoint through L-2837

181 logged. Ordinary priorities 357–365 compared batch 015 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-2227](medium/L-2227.md) (VALID), [L-2419](low/L-2419.md) (UNSURE), [L-2425](medium/L-2425.md) (VALID), [L-2736](low/L-2736.md) (VALID), [L-2832](medium/L-2832.md) (UNSURE).

## Prior checkpoint through L-1869

172 logged. Ordinary priorities 351–356 compared batch 015 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `cdda6e001a2c120c5b2d0966be75e5f6400d31f8`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1787](medium/L-1787.md) (UNSURE), [L-1823](medium/L-1823.md) (VALID), [L-1865](medium/L-1865.md) (VALID), [L-1869](medium/L-1869.md) (VALID).

## Prior checkpoint through L-1625

166 logged. Ordinary priorities 345–350 compared batch 014 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-1482](medium/L-1482.md) (VALID), [L-1543](medium/L-1543.md) (UNSURE).

## Prior checkpoint through L-0779

160 logged. Ordinary priorities 339–344 compared batch 014 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0659](medium/L-0659.md) (UNSURE).

## Prior checkpoint through L-0569

154 logged. Ordinary priorities 333–338 compared batch 014 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `33ad5d057be92a367f4c0822479003bc6d95b883`. Source and test inspection only. [L-0057](medium/L-0057.md) (VALID), [L-0157](medium/L-0157.md) (UNSURE), [L-0569](medium/L-0569.md) (VALID).

## Prior checkpoint through L-0027

148 logged. Ordinary priorities 326–332 compared batch 014 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-0019](low/L-0019.md) (VALID), [L-0027](medium/L-0027.md) (UNSURE).

## Prior checkpoint through L-2820

141 logged. Ordinary priorities 319–325 compared batch 013 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-2773](medium/L-2773.md) (VALID), [L-2820](low/L-2820.md) (VALID).

## Prior checkpoint through L-2730

134 logged. Ordinary priorities 314–318 compared batch 013 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-2189](medium/L-2189.md) (UNSURE), [L-2445](medium/L-2445.md) (VALID).

## Prior checkpoint through L-2119

129 logged. Ordinary priorities 308–313 compared batch 013 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1888](medium/L-1888.md) (VALID), [L-1985](medium/L-1985.md) (VALID), [L-2119](medium/L-2119.md) (VALID).

## Prior checkpoint through L-1875

123 logged. Ordinary priorities 301–307 compared batch 013 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1875](low/L-1875.md) (VALID).

## Prior checkpoint through L-1792

116 logged. Ordinary priorities 297–300 compared batch 012 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1784](medium/L-1784.md) (VALID), [L-1792](medium/L-1792.md) (VALID).

## Prior checkpoint through L-1712

112 logged. Ordinary priorities 295–296 compared batch 012 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1712](medium/L-1712.md) (VALID).

## Prior checkpoint through L-1677

110 logged. Ordinary priorities 286–294 compared batch 012 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1672](medium/L-1672.md) (VALID), [L-1673](high/L-1673.md) (VALID).

## Prior checkpoint through L-1635

101 logged. Ordinary priorities 283–285 compared batch 012 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1635](medium/L-1635.md) (VALID).

## Prior checkpoint through L-1580

98 logged. Ordinary priorities 280–282 compared batch 012 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1510](medium/L-1510.md) (UNSURE), [L-1557](medium/L-1557.md) (UNSURE), [L-1580](medium/L-1580.md) (VALID).

## Prior checkpoint through L-1483

95 logged. Ordinary priorities 276–279 compared batch 012 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1289](medium/L-1289.md) (UNSURE).

## Prior checkpoint through L-1186

91 logged. Ordinary priorities 269–275 compared batch 011 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1133](medium/L-1133.md) (UNSURE).

## Prior checkpoint through L-1100

84 logged. Ordinary priorities 264–268 compared batch 011 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only.

## Prior checkpoint through L-1041

79 logged. Ordinary priorities 257–263 compared batch 011 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-0942](medium/L-0942.md) (VALID).

## Prior checkpoint through L-0793

72 logged. Ordinary priorities 251–256 compared batch 011 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-0738](medium/L-0738.md) (UNSURE).

## Prior checkpoint through L-0725

66 logged. Ordinary priorities 246–250 compared batch 010 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-0658](medium/L-0658.md) (VALID).

## Prior checkpoint through L-0650

61 logged. Ordinary priorities 241–245 compared batch 010 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-0634](medium/L-0634.md) (VALID), [L-0638](low/L-0638.md) (VALID).

## Prior checkpoint through L-0582

56 logged. Ordinary priorities 236–240 compared batch 010 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-0521](low/L-0521.md) (VALID), [L-0557](medium/L-0557.md) (UNSURE).

## Prior checkpoint through L-0381

51 logged. Ordinary priorities 231–235 compared batch 010 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-0249](low/L-0249.md) (VALID), [L-0381](medium/L-0381.md) (VALID).

## Prior checkpoint through L-0748

46 logged. Ordinary priorities 226–230 compared batch 010 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-2168](medium/L-2168.md) (VALID), [L-2819](low/L-2819.md) (VALID), [L-0748](medium/L-0748.md) (VALID).

## Prior checkpoint through L-1904

41 logged. Ordinary priorities 221–225 compared batch 009 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1904](low/L-1904.md) (VALID).

## Prior checkpoint through L-1587

36 logged. Ordinary priorities 216–220 compared batch 009 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1431](medium/L-1431.md) (VALID), [L-1587](medium/L-1587.md) (UNSURE).

## Prior checkpoint through L-2845

31 logged. Ordinary priorities 211–215 compared batch 009 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-2723](medium/L-2723.md) (UNSURE), [L-2844](medium/L-2844.md) (UNSURE).

## Prior checkpoint through L-2371

26 logged. Ordinary priorities 206–210 compared batch 009 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1973](low/L-1973.md) (VALID), [L-2033](medium/L-2033.md) (UNSURE).

## Prior checkpoint through L-1945

21 logged. Ordinary priorities 201–205 compared batch 009 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board `6179e86e7540a7ba793dde212e31610fc251d537`. Source and test inspection only. [L-1778](medium/L-1778.md) and [L-1928](medium/L-1928.md) remain unconfirmed.

## Prior checkpoint through L-1763

16 logged of 2,950. Five remain unconfirmed, including three security referrals. Medium security referrals remain pending from priority 4.

- [L-1670](medium/L-1670.md) is confirmed at the call eligibility decision. [L-1637](medium/L-1637.md) is unconfirmed.
- Ordinary priorities 196–200 compared batch 008 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Board checked at `6179e86e7540a7ba793dde212e31610fc251d537`. No tests executed.

## Prior checkpoint through L-1429

11 logged of 2,950, including three unconfirmed high-impact referrals. Medium security referrals remain pending from priority 4.

- [L-0711](medium/L-0711.md) and [L-1395](low/L-1395.md) are confirmed within their stated scope.
- [L-1847](high/L-1847.md), [L-1507](high/L-1507.md) and [L-2781](high/L-2781.md) require human security review. Referral records alone do not establish a defect.
- Ordinary priorities 191–195 compared batch 008 at `c689622aa5174f7c5047997243ecd85ce1d98c15` with main `b493d96794f172ccc0124067cf0ec479e40fc71c`. Source references in these reports use that main revision. Board checked at `6179e86e7540a7ba793dde212e31610fc251d537`. No tests executed.

## Fix-ready report template

- **L-ID / title:** original tracking identifier and concise defect description
- **Severity and confidence:** prior label, reviewed label, and material assumptions
- **Affected behavior:** intended behavior compared with observed or source-established behavior
- **Evidence:** relevant source revision and safe code references, distinguishing source inspection from executed tests
- **Scope:** affected components, relevant caller or dependency context, and conditions that remain unverified
- **Remediation:** files or components that should change, the intended contract or invariant, and a bounded implementation recommendation
- **Regression-test objective:** expected behavior before and after the correction; record actual execution separately from a proposed test
- **Sensitive impact:** whether security, money, privacy, or text consent is affected
- **Related IDs:** known duplicate or shared-root-cause references, when established
- **Acceptance criteria:** what must be true before the fix can be considered complete

Keep sensitive security details and actionable exploitation or reproduction instructions out of this public repository; use an appropriately restricted owner-controlled review channel for details that should not be public. Ordinary software defects can be described in detail.

A completed report should minimize repeat investigation for the eventual implementer, without presenting uncertain claims as verified facts. Checkpoint only whole reviewed items, and count a batch only after its documentation is complete.
