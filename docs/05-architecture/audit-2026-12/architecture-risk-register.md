# Architecture risk register

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. One record per material risk. Ratings are qualitative and are given only where the evidence supports one; an unknown is recorded as unknown, never as low. Index: [README](README.md).

Risks were derived by grouping the verified answer records, their gaps, the verified code-review findings and the technical-debt items by shared cause and consequence, so a risk is a condition with a cause and an effect rather than a single gap. Each risk is rated Critical, High, Medium or Low from its likelihood and impact; the rating is a proposal for the accountable owner to confirm, and no risk is rated Critical because no condition found has been shown to cause irreversible harm. Unknown means the likelihood or impact cannot responsibly be judged from the evidence, usually because it depends on an undecided offering or a legal reading, and Unknown is not Low: each such risk states what would settle it.

## Summary

| Risk | Title | Rating | Likelihood | Impact | Confidence | Owner (role) | Issues |
|---|---|---|---|---|---|---|---|
| [R-01](#r-01) | Silent alteration of tabular content: spreadsheet and CSV files can be read wrongly with no caveat | High | High | High | Medium | Technical Lead | [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116), [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119), [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123), [#124](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/124), [#194](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/194), [#158](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/158), [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234) |
| [R-02](#r-02) | Silent omission and partial failure presented as complete results in search and multi-indicator tools | High | High | High | High | Technical Lead | [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144), [#145](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/145), [#188](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/188), [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150), [#166](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/166), [#152](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/152) |
| [R-03](#r-03) | Reuse, attribution and commercial-use terms of the data are not established, and results do not carry them | Unknown | High | Unknown | Medium | Legal Counsel | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115), [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116), [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119), [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146), [#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168), [#178](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/178), [#182](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/182), [#169](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/169), [#183](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/183), [#179](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/179) |
| [R-04](#r-04) | Supply-chain and CI verdict is missing: yanked serde releases fail the dependency scan and GitHub Actions starts no job | High | High | High | High | Technical Lead | [#227](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/227), [#236](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/236), [#237](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/237), [#238](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/238), [#344](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/344), [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133) |
| [R-05](#r-05) | Hostile or corrupted portal files can exhaust memory or time, or abort the process that serves every caller | High | Medium | High | Medium | Security Owner | [#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131), [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132), [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133), [#134](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/134), [#161](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/161), [#167](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/167), [#208](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/208), [#241](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/241) |
| [R-06](#r-06) | Cached answers are reported as freshly retrieved, and source period and update time are not separated from retrieval time | Medium | High | Medium | High | Technical Lead | [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116), [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119), [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135), [#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136), [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#138](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/138), [#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151), [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159), [#165](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/165) |
| [R-07](#r-07) | Untrusted portal text reaches the model without a uniform success-path sanitisation backstop | Medium | Medium | Medium | Medium | Security Owner | [#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131), [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132), [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133), [#134](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/134), [#211](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/211), [#212](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/212), [#213](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/213), [#214](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/214), [#225](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/225), [#335](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/335), [#341](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/341) |
| [R-08](#r-08) | Remote edge offers only a shared anonymous bearer, one global rate bucket and no audit trail or revocation | Medium | Medium | Medium | Medium | Security Owner | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115), [#127](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/127), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#129](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/129), [#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130), [#164](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/164), [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186), [#219](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/219), [#220](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/220), [#221](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/221), [#222](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/222), [#225](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/225), [#226](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/226), [#227](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/227), [#248](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/248), [#249](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/249) |
| [R-09](#r-09) | Source fragility: portal shapes, hosts and markup can change without a signal, and live evidence is manual | Medium | High | Medium | Medium | Technical Lead | [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135), [#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136), [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#138](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/138), [#193](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/193), [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200), [#240](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/240), [#197](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/197), [#205](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/205), [#206](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/206) |
| [R-10](#r-10) | Place identity is inconsistent: governorates are matched by three non-agreeing implementations and by substring | Medium | Medium | Medium | Medium | Data Steward | [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123), [#124](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/124), [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125), [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126), [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224), [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229), [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228) |
| [R-11](#r-11) | Numbers, dates, units and missing-value markers can be misread across sources | Medium | Medium | Medium | Medium | Technical Lead | [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123), [#124](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/124), [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125), [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126), [#196](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/196), [#233](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/233), [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234), [#184](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/184) |
| [R-12](#r-12) | Arabic and French handling gaps cause silent non-matches and mislabelled language | Medium | High | Medium | Medium | Product Owner | [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125), [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126), [#171](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/171), [#191](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/191), [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229), [#232](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/232) |
| [R-13](#r-13) | Performance is unmeasured and worst-case latency is unbounded by any overall budget | Medium | Medium | Medium | Medium | Technical Lead | [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112), [#113](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/113), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144), [#145](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/145), [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147), [#148](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/148), [#149](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/149), [#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151), [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153), [#157](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/157), [#160](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/160), [#161](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/161), [#167](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/167), [#170](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/170), [#171](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/171), [#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176), [#177](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/177), [#180](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/180), [#198](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/198), [#199](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/199), [#204](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/204), [#241](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/241), [#336](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/336) |
| [R-14](#r-14) | Release process has never been exercised and its documented behaviour contradicts the workflows | Medium | High | Medium | High | Technical Lead | [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139), [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140), [#141](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/141), [#142](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/142), [#189](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/189), [#202](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/202), [#242](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/242), [#243](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/243), [#244](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/244), [#245](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/245), [#246](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/246), [#247](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/247), [#236](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/236), [#237](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/237) |
| [R-15](#r-15) | Product boundary is undecided: value unit, analytical scope, orchestration and extension model | Medium | High | Medium | High | Product Owner | [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), [#110](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/110), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112), [#113](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/113), [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139), [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) |
| [R-16](#r-16) | Documentation and decision drift: documents state behaviour, guarantees or test status the code does not support | Medium | High | Medium | High | Technical Lead | [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139), [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140), [#141](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/141), [#142](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/142), [#174](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/174), [#175](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/175), [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186), [#187](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/187), [#192](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/192), [#203](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/203), [#239](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/239), [#251](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/251), [#252](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/252), [#253](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/253), [#254](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/254), [#207](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/207), [#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156), [#218](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/218) |
| [R-17](#r-17) | Single-maintainer and review process risk: no enforced review or required checks | Medium | Medium | Medium | Low | Technical Lead | [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133), [#142](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/142) |
| [R-18](#r-18) | Test evidence is thin where harm is highest: source-text ledgers, ignored live suites and four-server contract coverage | Medium | Medium | Medium | Medium | Technical Lead | [#173](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/173), [#201](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/201), [#172](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/172), [#221](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/221) |
| [R-19](#r-19) | Dead and third-party-controlled hosts remain on the HTTPS download allowlist, and redirect failures can pass as bodies | Medium | Low | High | Medium | Security Owner | [#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131), [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132), [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133), [#134](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/134), [#209](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/209), [#210](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/210), [#138](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/138) |
| [R-20](#r-20) | Cache correctness and durability: weak keys, unchecked disk entries and soft-404 caching | Low | Medium | Low | Medium | Technical Lead | [#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131), [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132), [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133), [#134](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/134), [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135), [#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136), [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#138](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/138), [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153), [#187](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/187), [#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151) |
| [R-21](#r-21) | Client interoperability and protocol evolution are asserted rather than evidenced | Low | Medium | Low | Medium | Product Owner | [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), [#110](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/110), [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139), [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140), [#141](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/141), [#142](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/142), [#162](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/162), [#163](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/163), [#172](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/172), [#173](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/173), [#174](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/174), [#175](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/175), [#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176), [#181](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/181), [#189](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/189), [#190](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/190), [#201](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/201), [#202](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/202), [#203](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/203), [#221](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/221) |
| [R-22](#r-22) | Personal data in portal rows may be relayed to AI clients with no classification or handling posture | Unknown | Unknown | Unknown | Low | Legal Counsel | [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146), [#226](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/226), [#230](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/230), [#231](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/231) |
| [R-23](#r-23) | No tenant, entitlement, quota or metering concept exists if the product is to be sold or hosted for multiple customers | Unknown | Unknown | Unknown | High | Commercial Owner | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115), [#127](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/127), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#129](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/129), [#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130) |

## Records

<a id="r-01"></a>

### R-01 — Silent alteration of tabular content: spreadsheet and CSV files can be read wrongly with no caveat

| Field | Value |
|---|---|
| Rating | High |
| Likelihood | High — The review reproduced each case on constructed inputs: merged-cell labels dropped, decimal-comma CSV garbled, year-label headers classed as data, non-UTF-8 CSV decoded as Windows-1252. One case is shown on a recorded portal table: on the interior delegation table, 250 of 274 rows lose their governorate because a row-spanned cell is not expanded ([CR-032](code-review.md#cr-032)). Real Tunisian portal workbooks are otherwise not available offline, so how often other files hit these paths is not established, but the code paths are the default ones for every spreadsheet. |
| Impact | High — Answers are consumed by AI clients and then by people who cannot see the source file. A wrong number or a lost row label presented with header confidence High is a wrong answer that looks correct, which is the core harm for a data-access product. |
| Confidence in the assessment | Medium — Behaviour is confirmed by code reading and reproduction on synthetic inputs. No fixture of a real Tunisian workbook layout exists, and the portals were unreachable from the audit container, so prevalence is unknown. |
| Accountable role | Technical Lead |
| Affected questions | [Q045](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q045), [Q048](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q048), [Q155](11-security-architecture.md#q155), [Q063](06-data-representation-query-model-and-analytical-execution.md#q063), [Q068](06-data-representation-query-model-and-analytical-execution.md#q068) |
| GitHub issues | [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116) Decide the quality signals every result envelope commits to and what is explicitly not measured, [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117) Decide a date vocabulary that separates source period, source update time and retrieval time, [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source, [#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119) Decide the rule for combining sources and for any paid capability before one is built, [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122) Decide the canonical-model strategy and which entity types receive shared identity first, [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources, [#124](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/124) Decide how cross-dataset relationships are represented: fields on results or a persisted link index, [#194](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/194) Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows, [#158](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/158) Rows dropped by validation are counted and explained in the tool result, not only in logs, [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234) Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source |
| Milestone | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3), [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) |

**Cause and contributing conditions.** The tabular reader in `tn-tabular` guesses header rows, delimiters, encodings and column types from content and does not report when a guess drops, shifts or clamps data. Merged cells, hidden sheets, year-label headers, cell-length cuts and Excel date serials are each handled by a default that discards information rather than raising a caveat. Rows dropped by validation are logged, not returned to the caller.

**Potential consequence.** A model or a person receives rows with null labels, shifted columns, mojibake instead of Arabic, clamped dates or missing later rows, and nothing in the result says so. Decisions or published statements built on the answer inherit the error, and the product's credibility as a faithful relay of government data is damaged.

**Evidence.**

- `crates/tn-tabular/src/parse.rs:421` - XLSX merged cells are not expanded, so rows under a merged label cell carry a null label ([CR-008](code-review.md#cr-008)).
- `crates/tn-tabular/src/parse.rs:664` - a semicolon-delimited CSV with decimal commas comes back garbled with header confidence High and no caveat ([CR-009](code-review.md#cr-009)).
- `crates/tn-tabular/src/parse.rs:437` - a hidden sheet is returned as the default sheet with no caveat; `crates/tn-tabular/src/parse.rs:618` - impossible date serials become plausible clamped dates.
- `crates/tn-html-crawl/src/interieur.rs:739` - a row-spanned governorate cell is not expanded, so most rows of the delegation table lose their governorate.
- [Q045](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q045) and [Q048](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q048) records: decision and implementation of loss reporting are not in place; rows dropped by validation are reported only to logs.

**Existing controls and their evidence.** Size and row bounds exist, and the result type has a caveat mechanism and a truncated flag (`TabularTable::needs_caveat`), but it ignores dropped columns and none of the cases above sets it. No fixture of a real Tunisian workbook layout exists to catch regressions (debt [TD-021](tech-debt-register.md#td-021)).

**Proposed treatment.** PROPOSED: the Technical Lead approves a rule that any transformation that discards or reinterprets source content must raise a caveat or a flag, then implements the fixes tracked by [#194](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/194), [#194](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/194), [#158](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/158), [#158](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/158) and [#194](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/194), and documents the semantics under [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234). The Data Steward is asked to supply a small corpus of real workbook layouts (see [#171](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/171)) so the fixes can be tested against real shapes.

---

<a id="r-02"></a>

### R-02 — Silent omission and partial failure presented as complete results in search and multi-indicator tools

| Field | Value |
|---|---|
| Rating | High |
| Likelihood | High — Deep-research `search` returns an empty successful result when every portal fails and omits failed portals without naming them; multi-indicator INS answers omit an indicator that returned nothing. Portal outages and rate-limit queueing are expected conditions for the government portals this product depends on; the transport portal has not answered since 2026-10-12 ([#66](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/66)), so a deep search across portals already runs with one portal missing. |
| Impact | High — An empty or partial answer is read by an AI client as 'nothing exists' or 'this is everything'. The harm is a confident wrong negative or an incomplete comparison, and the caller has no field from which to detect it. |
| Confidence in the assessment | High — Confirmed in code by several independent reviewers and recorded in answer records for six questions. Not established: the frequency of portal outages in production, because live evidence was not collectable. |
| Accountable role | Technical Lead |
| Affected questions | [Q019](02-capability-architecture-and-mcp-surface.md#q019), [Q020](02-capability-architecture-and-mcp-surface.md#q020), [Q031](03-source-integration-and-data-acquisition.md#q031), [Q081](07-workflow-orchestration-results-and-failure-semantics.md#q081), [Q085](07-workflow-orchestration-results-and-failure-semantics.md#q085), [Q086](07-workflow-orchestration-results-and-failure-semantics.md#q086), [Q209](12-performance-architecture.md#q209) |
| GitHub issues | [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results, [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121) Decide the supported result-delivery patterns and a per-tool response-size budget, [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows, [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144) Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies, [#145](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/145) Decide whether to amend the no-load-testing decision to allow offline application-level stress and soak tests, [#188](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/188) Climate date windows older than the latest 2,000 rows return rows or state the oldest date read, [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) Generic search names failed or timed-out portals, signals truncation and errors when every portal fails, [#166](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/166) Search hits identify their portal and retrieval time and carry caveat fields like other tool results, [#152](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/152) Multi-indicator INS answers name every requested indicator that returned no series |
| Milestone | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3), [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) |

**Cause and contributing conditions.** The shared result contract has no field for 'a source was left out' or 'this list was cut'; the deep `search` door logs omissions instead of returning them. A request that queues behind this process's own rate limiter is reported as a portal outage. Failure paths of `search`, `fetch` and `get_resource_schema` have no behavioural test.

**Potential consequence.** Users and agents conclude that a topic has no open data, or compare incomplete series, without a signal to retry or to try another source. The README promise of answering from a sibling portal is not what the code does.

**Evidence.**

- `crates/tn-ckan-server/src/server.rs:1161-1202` - failed portals are logged, not returned, and an all-portals failure yields an empty success ([CR-005](code-review.md#cr-005)).
- `crates/tn-ins-client/src/server.rs:898-934` - a requested indicator that returns nothing is silently absent when others return data ([CR-039](code-review.md#cr-039)).
- `crates/tn-html-crawl/src/environnement_server.rs:546-583` - Environment `fetch` returns the first 50 rows with no truncation or paging signal.
- [Q081](07-workflow-orchestration-results-and-failure-semantics.md#q081) and [Q086](07-workflow-orchestration-results-and-failure-semantics.md#q086) records: the completeness vocabulary (complete, partial, truncated) is undecided and unimplemented.

**Existing controls and their evidence.** Several tools do return caveats and a truncated flag, and generic errors are classified. None of these cover the deep `search` door or multi-indicator INS answers, and no test exercises the failure paths (debt [TD-012](tech-debt-register.md#td-012)).

**Proposed treatment.** PROPOSED: define the response-completeness vocabulary ([#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120)) and the failure-semantics policy ([#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156)), then fix the silent omissions through [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150), [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150), [#152](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/152), [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) and [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) with behavioural tests. The Technical Lead owns the work; the Product Owner approves the vocabulary.

---

<a id="r-03"></a>

### R-03 — Reuse, attribution and commercial-use terms of the data are not established, and results do not carry them

| Field | Value |
|---|---|
| Rating | Unknown |
| Likelihood | High — The condition exists today as fact: only one tool returns a licence string, the portals publish differing or placeholder terms, and the README states a licence that the fixtures do not support. Whether any particular reuse is a problem is a legal question and is not judged here. |
| Impact | Unknown — The impact rests on a legal reading that this audit does not make. If a source condition such as mandatory attribution applies, results that omit it could breach it for every downstream user, and any paid offer built on the data would be exposed. Because the size of that exposure depends on a legal reading, impact and rating are recorded as Unknown, not Low; the qualified legal review requested in [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) would settle it. The related gaps are marked P1. Nothing here is a finding of breach. |
| Confidence in the assessment | Medium — Per-source terms were collected from fixtures and public pages by the research notes; several portals were unreachable, and one fixture record per portal is a thin sample. No legal interpretation was performed. |
| Accountable role | Legal Counsel |
| Affected questions | [Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057), [Q058](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q058), [Q059](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059), [Q247](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q247), [Q249](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q249), [Q250](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q250) |
| GitHub issues | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering, [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115) Decide whether multi-tenant hosting is in scope and, if so, the tenant isolation model, [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116) Decide the quality signals every result envelope commits to and what is explicitly not measured, [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117) Decide a date vocabulary that separates source period, source update time and retrieval time, [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source, [#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119) Decide the rule for combining sources and for any paid capability before one is built, [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146) Decide the personal-data handling posture for portal rows relayed to AI clients, [#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168) A machine-readable reuse-conditions register covers every served source and allowlisted resource host, [#178](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/178) Data-bearing results carry the producer, the licence as published and the source's last-update date, [#182](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/182) README licence section names the licences actually observed per source instead of 'Licence Ouverte', [#169](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/169) Written reuse terms requested from publishers whose terms are missing, placeholder or ambiguous, [#183](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/183) Documentation carries a reviewed table of governing instruments and a not-legal-advice notice, [#179](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/179) Joined, cached and reshaped results list every contributing source-terms reference and a derived flag |
| Milestone | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |

**Cause and contributing conditions.** The code models only the licence identifier and title and surfaces them in one tool. There is no per-source terms register, no attribution or last-update field in data-bearing results, no rule for derived or combined data, and no recorded legal review of Tunisian reuse terms.

**Potential consequence.** Downstream users receive data with no stated conditions, and the maintainers cannot answer whether commercial redistribution, combination or paid access is permitted for any source. A future commercial decision would be blocked or taken blind.

**Evidence.**

- `README.md:1341-1343` - states that data is most commonly under a Licence Ouverte; the fixtures carry the national licence, `other-open` and `other-at` and no such string ([CR-071](code-review.md#cr-071)).
- [Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057) record: operative terms are clear only for national-portal records; placeholders and all-rights-reserved statements leave reuse rights unestablished.
- The audit's external research on source licences: per-source terms differ and several state no licence URL; flagged as requiring qualified legal review.

**Existing controls and their evidence.** `get_dataset_metadata` returns the licence string where the portal provides one, and some tools return a source line. There is no register and no guard that a data-bearing result carries terms.

**Proposed treatment.** PROPOSED: Legal Counsel performs the code review requested in [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) (the same request appears as [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) and [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118)); the Data Steward builds the register ([#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168)) and requests written terms where missing ([#169](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/169)); the Technical Lead carries licence, attribution and date in results ([#178](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/178), [#178](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/178)). The README sentence is corrected under [#182](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/182). Any commercial rule is the Commercial Owner's decision ([#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119)).

---

<a id="r-04"></a>

### R-04 — Supply-chain and CI verdict is missing: yanked serde releases fail the dependency scan and GitHub Actions starts no job

| Field | Value |
|---|---|
| Rating | High |
| Likelihood | High — Both conditions are observed at the audit commit: the dependency scan fails locally and every workflow job is refused before it starts because of the account billing condition. |
| Impact | High — With no CI verdict, formatting, lint, tests, the conformance suite and the scan are not enforced on any change, and eight dependency pull requests sit unreviewed. A release cut now would ship with no automated gate. The impact is bounded by the fact that the same checks pass locally. |
| Confidence in the assessment | High — Local runs of the test suite, formatting, lint and documentation guard passed; `cargo deny check` failed on three yanked crates; [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) records the billing annotation on every run. Not established: whether the billing block is resolved after the audit date. |
| Accountable role | Technical Lead |
| Affected questions | [Q157](11-security-architecture.md#q157), [Q156](11-security-architecture.md#q156), [Q174](11-security-architecture.md#q174) |
| GitHub issues | [#227](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/227) Security incident runbook covers credential compromise, public-mode abuse and vulnerable releases, [#236](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/236) Dependency scan is green and gates every release: yanked serde replaced, audit and deny run before publish, [#237](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/237) Every GitHub Action is pinned to a full commit SHA, enforced by a workflow-hygiene test, [#238](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/238) Dependabot pull requests pass the commit-reference check and never bump the MSRV toolchain pin, [#344](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/344) Rustdoc builds cleanly under -D warnings: a public doc comment links to a private constant in the PDF reader, [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133) Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors |
| Milestone | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4), [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) |

**Cause and contributing conditions.** Account billing blocks hosted runners; the lockfile pins serde, serde_core and serde_derive 1.0.229, which the registry has yanked while `deny.toml` denies yanked crates; release verification has no scan gate and runs without the lockfile; Actions are referenced by mutable tag; the fuzz lockfile resolves independently.

**Potential consequence.** Regressions and vulnerable or withdrawn dependencies can reach `main` and a release without any automated signal; a compromised mutable Action tag would run with write and attestation permissions; users cannot rely on the claimed supply-chain controls.

**Evidence.**

- `deny.toml:4-5` - `yanked = "deny"`; the local `cargo deny check` run failed with three yanked-crate errors.
- `.github/workflows/release.yml:135-138` - release verification runs fmt, clippy and tests without `--locked` and with no cargo-audit or cargo-deny step ([CR-001](code-review.md#cr-001)).
- `.github/workflows/fuzz.yml:42` - Actions referenced by mutable tag ([CR-012](code-review.md#cr-012)).
- [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) records that no job has started on `main` since commit `5e9ca31`: every job is refused with an account-payments or spending-limit annotation ([TD-001](tech-debt-register.md#td-001)).

**Existing controls and their evidence.** Local verification passes; `security_floors.rs` hand-maintains version floors; the scan tools exist in configuration. None of these run automatically while Actions is blocked.

**Proposed treatment.** PROPOSED: the Technical Lead updates the lockfile and gates releases on the scan ([#236](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/236)), pins Actions to commit SHAs ([#237](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/237)) and fixes Dependabot handling ([#238](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/238)); the owner of the GitHub account resolves billing, tracked in [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) and [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68). Change review for security-sensitive files is a decision under [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133).

---

<a id="r-05"></a>

### R-05 — Hostile or corrupted portal files can exhaust memory or time, or abort the process that serves every caller

| Field | Value |
|---|---|
| Rating | High |
| Likelihood | Medium — Inputs must come from a portal-listed file or response, which is normally government-controlled, so a hostile file requires a compromised or abused source or a pathological legitimate file. Constructed inputs of a few kilobytes to megabytes trigger the failures, so the barrier is low once such a file is listed. |
| Impact | High — Parsing runs in the same process that serves all remote callers. A crash or multi-gigabyte allocation takes the whole server down; for INS, deeply nested XML aborts the process rather than returning an error. |
| Confidence in the assessment | Medium — Reproduced on synthetic inputs by the code review; real exposure depends on what portals serve and on the host's memory limits, which are out of scope for this audit. |
| Accountable role | Security Owner |
| Affected questions | [Q155](11-security-architecture.md#q155), [Q146](11-security-architecture.md#q146), [Q221](12-performance-architecture.md#q221), [Q224](12-performance-architecture.md#q224) |
| GitHub issues | [#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131) Decide parser isolation for portal files: in-process guards only or a resource-limited child process, [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132) Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope, [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133) Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors, [#134](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/134) Decide how outbound tool arguments are bounded as a possible exfiltration channel, [#161](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/161) Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot, [#167](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/167) Oversize, too-slow and unsupported file failures are remembered briefly instead of retried per call, [#208](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/208) Hostile spreadsheet and PDF files stay within the documented memory and time bounds before and during parsing, [#241](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/241) Worst-case CPU time and peak memory of the heaviest legal call per tool are measured and budgeted |
| Milestone | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4), [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) |

**Cause and contributing conditions.** Memory and time bounds for XLS shared strings, PDF text output and XML nesting are hand-maintained models of third-party library behaviour that the code review showed can be exceeded. Downloaded bytes are held before a parse slot is granted, and there is no cap on in-flight calls.

**Potential consequence.** A single crafted or corrupted file makes the server fail for every caller, or degrades it for minutes. In public remote mode any caller who can make the server open such a file can repeat it.

**Evidence.**

- `crates/tn-ins-client/src/elements.rs:110` - unbounded element nesting aborts the whole process ([CR-006](code-review.md#cr-006)).
- `crates/tn-tabular/src/parse.rs:264` - a 1.2 MB XLS takes 7.7 GB of memory ([CR-007](code-review.md#cr-007)).
- `crates/tn-tabular/src/pdf.rs:278` - a 1 KB PDF passes the guard and makes the extractor write gigabytes of text ([CR-010](code-review.md#cr-010)).
- [Q155](11-security-architecture.md#q155) record: documented bounds are still exceeded by hostile inputs.

**Existing controls and their evidence.** `pdf_guard`, size caps, a two-slot parse semaphore, a request deadline and fuzz targets exist. The code review showed that the guards and bounds can be exceeded by the inputs above; fuzzing has not run in CI during the billing block.

**Proposed treatment.** PROPOSED: the Security Owner decides parser isolation ([#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131)); the Technical Lead fixes the bound violations ([#208](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/208)) and adds admission control ([#161](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/161)). Memory limits of the host are an infrastructure matter and out of scope here; the application-level requirement is that no input can abort the process.

---

<a id="r-06"></a>

### R-06 — Cached answers are reported as freshly retrieved, and source period and update time are not separated from retrieval time

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | High — A cache hit inside the freshness window is stamped with the call time in the interior, environment and INS servers and for CKAN file reads, so every such hit is mislabelled; this is the normal path. |
| Impact | Medium — Entries are up to 12 to 24 hours old per the code review, so the practical error is bounded for slowly changing statistics. It matters when a user cites 'retrieved now' as evidence of currency, and it hides source-side staleness altogether. |
| Confidence in the assessment | High — Confirmed in code; no end-to-end test checks that cached answers carry their true age (debt [TD-004](tech-debt-register.md#td-004)). Source update cadence per portal is not measured. |
| Accountable role | Technical Lead |
| Affected questions | [Q026](03-source-integration-and-data-acquisition.md#q026), [Q029](03-source-integration-and-data-acquisition.md#q029), [Q044](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q044), [Q049](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q049), [Q053](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q053), [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056) |
| GitHub issues | [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116) Decide the quality signals every result envelope commits to and what is explicitly not measured, [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117) Decide a date vocabulary that separates source period, source update time and retrieval time, [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source, [#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119) Decide the rule for combining sources and for any paid capability before one is built, [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135) Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export, [#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136) Decide the acceptable staleness of each information type so cache windows can be aligned to it, [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137) Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope, [#138](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/138) Decide whether operators need a way to withdraw a dataset or resource without a release, [#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151) Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel, [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time, [#165](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/165) Row-returning results state the covered period, declared update cadence and the source's own update indicator |
| Milestone | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3), [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) |

**Cause and contributing conditions.** The cache entry keeps its stored time, but several callers stamp `retrieved_at` as now and do not record source-side update time. There is no shared vocabulary that separates source-stated period, source update time and retrieval time.

**Potential consequence.** Provenance asserts a fetch that did not happen, so users and auditors cannot tell how old an answer is. A stale portal state can persist unnoticed.

**Evidence.**

- `crates/tn-cache/src/entry.rs:46-51` - `stale_age` exists and returns an age only for stale values, so fresh hits carry no age ([CR-016](code-review.md#cr-016)).
- [Q044](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q044) record: cache age is not reported on fresh hits.
- [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056) record: period and update cadence are not exposed on row-returning results.

**Existing controls and their evidence.** Stale values served after a failed refresh do carry an age caveat; the envelope has a cache-aware constructor. Fresh hits are not covered.

**Proposed treatment.** PROPOSED: report cache age on fresh hits ([#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159), [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159), [#165](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/165)), record source update time ([#165](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/165)), and have the Data Steward and Product Owner agree the date vocabulary ([#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117), [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117)). The staleness requirement per information type is a Product Owner decision ([#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136)).

---

<a id="r-07"></a>

### R-07 — Untrusted portal text reaches the model without a uniform success-path sanitisation backstop

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — Portal-supplied titles, descriptions, column names, cell text and scraped URLs are relayed to models. Sanitisation is applied per tool and covered by a test only for hidden characters, so a missed path is plausible; exploitation requires an attacker who can edit portal content. |
| Impact | Medium — A hidden instruction in a dataset description could steer a connected agent. The server is read-only, which limits direct harm, but the agent's other tools are outside this repository's control. |
| Confidence in the assessment | Medium — Two bypass paths were confirmed in code (caveats in fetch metadata; scraped workbook URLs). The behavioural test sweep is narrow, so other paths are neither confirmed nor excluded. |
| Accountable role | Security Owner |
| Affected questions | [Q158](11-security-architecture.md#q158), [Q161](11-security-architecture.md#q161), [Q154](11-security-architecture.md#q154), [Q162](11-security-architecture.md#q162) |
| GitHub issues | [#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131) Decide parser isolation for portal files: in-process guards only or a resource-limited child process, [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132) Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope, [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133) Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors, [#134](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/134) Decide how outbound tool arguments are bounded as a possible exfiltration channel, [#211](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/211) Untrusted-content gaps closed: metadata caveats scrubbed, scraped URLs checked, sanitisation tests strict, [#212](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/212) Read-only behaviour enforced at the HTTP client and verified by a recording fake portal across every tool, [#213](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/213) Every free-text and list tool argument has an enforced size limit, and clients clamp page arguments, [#214](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/214) DataStore sort and field arguments are checked against a grammar and known columns before reaching CKAN, [#225](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/225) Signed-off threat model lists assets, threat actors, trust boundaries and abuse cases for each MCP capability, [#335](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/335) Every successful tool result passes through one dispatch-level sanitisation backstop, not per-tool opt-in, [#341](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/341) Identifiers are validated inside each client, so malformed ids fail before any portal request |
| Milestone | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4) |

**Cause and contributing conditions.** Sanitisation is opt-in per tool rather than applied where dispatch sees every result, provenance URL redaction is a caller convention, and the integrity position for content beyond transport security is undecided.

**Potential consequence.** A future tool or an edge case can pass portal text unsanitised; a compromised or malicious portal record can carry instructions or misleading text to the model.

**Evidence.**

- `crates/tn-mcp-common/src/discovery.rs:129` - caveats rendered into fetch metadata bypass the hidden-character scrub ([CR-129](code-review.md#cr-129)).
- `crates/tn-html-crawl/src/environnement_server.rs:268` - scraped workbook URLs are returned unsanitised ([CR-105](code-review.md#cr-105)).
- `tests/conformance/tests/sanitisation_behaviour.rs:329` - the behavioural sweep covers only hidden characters and required arguments ([CR-062](code-review.md#cr-062)).

**Existing controls and their evidence.** A shared sanitiser, redaction of provenance URLs by convention, a read-only tool surface and a golden-pinned tool list exist.

**Proposed treatment.** PROPOSED: add a success-path backstop in dispatch ([TD-009](tech-debt-register.md#td-009) describes it) and close the two bypass paths under [#211](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/211) and [#211](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/211); the Security Owner records the content-integrity position under [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132).

---

<a id="r-08"></a>

### R-08 — Remote edge offers only a shared anonymous bearer, one global rate bucket and no audit trail or revocation

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — Whether the remote mode is exposed to untrusted callers depends on a deployment decision not made in the repository, and the product owner has not decided the identity model. If exposed, the weaknesses are active by construction. |
| Impact | Medium — Data is public and tools are read-only, so confidentiality impact is limited. One caller can starve all others, a leaked token cannot be revoked individually without a restart, and no attributable record exists to investigate abuse. |
| Confidence in the assessment | Medium — Code facts are confirmed. Not established: any real deployment's exposure, which is out of scope. The documented per-client limits are contradicted by the code. |
| Accountable role | Security Owner |
| Affected questions | [Q117](11-security-architecture.md#q117), [Q121](11-security-architecture.md#q121), [Q123](11-security-architecture.md#q123), [Q128](11-security-architecture.md#q128), [Q163](11-security-architecture.md#q163), [Q168](11-security-architecture.md#q168), [Q171](11-security-architecture.md#q171) |
| GitHub issues | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering, [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115) Decide whether multi-tenant hosting is in scope and, if so, the tenant isolation model, [#127](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/127) Decide which identity classes the product needs and whether OAuth-only clients are v1 targets, [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128) Decide the remote-mode authorization model and when credential revocation and external token validation apply, [#129](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/129) Decide the abuse-prevention model for remote deployments and whether public mode is acceptable, [#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130) Decide the security audit-event model for remote mode: events, fields, retention and access, [#164](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/164) Security governance documented: threat model, data-handling statement and security incident runbook, [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186) TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps, [#219](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/219) Remote edge reloads its token file without restart, so a removed or rotated bearer token is refused at once, [#220](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/220) Remote edge throttles failed authentication and counts auth failures and rate-limit refusals per peer, [#221](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/221) Protocol-abuse tests prove the HTTP edge answers malformed requests safely and without internal detail, [#222](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/222) Client-supplied tool and argument names cannot forge or corrupt log lines in the human log format, [#225](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/225) Signed-off threat model lists assets, threat actors, trust boundaries and abuse cases for each MCP capability, [#226](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/226) Data-handling statement says what the servers keep, log and cache, and which controls operators must provide, [#227](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/227) Security incident runbook covers credential compromise, public-mode abuse and vulnerable releases, [#248](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/248) Hosted example configuration ships no token value the server would accept as strong, [#249](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/249) Remote edge rate limit is kept per caller and is not charged for requests that never reach a portal |
| Milestone | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4), [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) |

**Cause and contributing conditions.** Authentication is a shared opaque token (or none in public mode); the limiter is one global bucket; failures are not throttled or counted as security events; the token cannot be reloaded; a placeholder token from an example file is accepted as strong; request-body timeouts bound idle gaps, not total time.

**Potential consequence.** A single anonymous caller can deny service to others, abuse cannot be attributed, a leaked token needs a restart to remove, and documentation tells operators that per-client caps exist when they do not.

**Evidence.**

- `crates/tn-mcp-remote/src/serve.rs:467` - a single limiter is charged for every authenticated request ([CR-042](code-review.md#cr-042)).
- `crates/tn-mcp-remote/src/slow.rs:60` - body timeout limits idle gaps only ([CR-043](code-review.md#cr-043)).
- `examples/hosted/env.example:43` - placeholder `TN_MCP_TOKEN` accepted as strong ([CR-057](code-review.md#cr-057)).
- [Q117](11-security-architecture.md#q117) record: shared bearer only; OAuth 2.1 validation tracked in [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57).

**Existing controls and their evidence.** A token check that logs the failure reason without returning it, a global rate limit, Origin and Host checks, request-size limits and body timeouts exist; remote-mode abuse tests are absent ([CR-061](code-review.md#cr-061)).

**Proposed treatment.** PROPOSED: the Product Owner and Security Owner decide the identity and authorisation model ([#127](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/127), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128)) with [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57); then add credential lifecycle ([#219](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/219), [#219](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/219)), authentication throttling ([#220](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/220)), audit events ([#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130)) and protocol-abuse tests ([#221](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/221)). Correct the per-client claim under [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186).

---

<a id="r-09"></a>

### R-09 — Source fragility: portal shapes, hosts and markup can change without a signal, and live evidence is manual

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | High — The product depends on eight portals run by different institutions, some parked or already dead, one scraped from HTML. Drift is expected over time; three of six documented drift signals are never emitted, and the interior server emits none. |
| Impact | Medium — Drift tends to produce errors or empty results; combined with silent-omission paths this can turn into wrong answers. Impact is limited by per-portal isolation. |
| Confidence in the assessment | Medium — Offline evidence only; portals were unreachable from the audit container, live suites are ignored by default and pass when the portal is unreachable, and fixtures are schema-only recordings. |
| Accountable role | Technical Lead |
| Affected questions | [Q022](03-source-integration-and-data-acquisition.md#q022), [Q024](03-source-integration-and-data-acquisition.md#q024), [Q028](03-source-integration-and-data-acquisition.md#q028), [Q030](03-source-integration-and-data-acquisition.md#q030) |
| GitHub issues | [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135) Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export, [#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136) Decide the acceptable staleness of each information type so cache windows can be aligned to it, [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137) Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope, [#138](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/138) Decide whether operators need a way to withdraw a dataset or resource without a release, [#193](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/193) Adding a portal, tool or source follows one documented path, with portal lists derived from one place, [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200) Survey per source the validators, range and modified-since support and observed update cadence, [#240](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/240) Drift baseline writes are race-free across processes and a reported drift is not silently absorbed, [#197](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/197) Machine-checked source register: owner, access method, format, cadence, limits, last verification, [#205](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/205) Uniform drift detection: the interior server emits drift signals and every signal kind has an emitter, [#206](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/206) Written source-adapter contract with per-family capability descriptors and a per-source lifecycle table |
| Milestone | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6), [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7), [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |

**Cause and contributing conditions.** No source register or adapter contract exists; each family is wired by hand; drift detection is non-uniform and reports once then absorbs the change; live checks are manual.

**Potential consequence.** A portal change is found by users rather than by the project; adding a portal touches many files; parked portals keep consuming maintenance attention.

**Evidence.**

- `docs/04-ops-reference/OBSERVABILITY.md:139-146` - three of six documented drift signals are never emitted ([CR-056](code-review.md#cr-056)).
- `crates/tn-observability/src/drift.rs:321` - drift is reported once, then absorbed into the baseline ([CR-045](code-review.md#cr-045)).
- `crates/tn-ckan-server/tests/common/mod.rs:17-47` - live suites return green when the portal is unreachable ([CR-102](code-review.md#cr-102)).

**Existing controls and their evidence.** Per-portal drift signals for some servers, recorded fixtures, a manual live characterisation process and a refusal of plaintext portals by option.

**Proposed treatment.** PROPOSED: create a machine-checked source register ([#197](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/197)), a source-adapter contract ([#206](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/206)) and uniform drift detection ([#205](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/205)); measure update cadence ([#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200)). Parked-portal retention is a Product Owner decision ([TD-078](tech-debt-register.md#td-078)).

---

<a id="r-10"></a>

### R-10 — Place identity is inconsistent: governorates are matched by three non-agreeing implementations and by substring

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — Matching differs by crate, the shared table lacks at least one published spelling, there are no stable codes, and a substring fallback runs silently. Cross-source joins are a likely user workflow. |
| Impact | Medium — A false merge or missed match gives wrong regional figures, and a spurious extra row can double totals with no error. |
| Confidence in the assessment | Medium — Divergence is confirmed in code; real-world frequency is not measured, and no authoritative geography source has been chosen. |
| Accountable role | Data Steward |
| Affected questions | [Q034](04-canonical-data-model-and-semantic-interoperability.md#q034), [Q040](04-canonical-data-model-and-semantic-interoperability.md#q040), [Q043](04-canonical-data-model-and-semantic-interoperability.md#q043), [Q241](04-canonical-data-model-and-semantic-interoperability.md#q241), [Q243](04-canonical-data-model-and-semantic-interoperability.md#q243) |
| GitHub issues | [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122) Decide the canonical-model strategy and which entity types receive shared identity first, [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources, [#124](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/124) Decide how cross-dataset relationships are represented: fields on results or a persisted link index, [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125) Decide the authoritative, versioned source for Tunisian administrative geography and reference registries, [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126) Decide language and script labelling of returned text and the cross-language query policy, [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224) Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results, [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229) Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms, [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228) Place filters resolve by code into typed match, ambiguous or none results and never merge distinct places |
| Milestone | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) |

**Cause and contributing conditions.** Governorate and delegation names are free text joined by ad hoc keys, with accent folding that omits combining marks and letters such as the Tunisian gaf.

**Potential consequence.** Wrong or lost regions in joins across INS, Interior and Environment results.

**Evidence.**

- `crates/tn-html-crawl/src/divisions.rs:625-646` - the join has only a lower bound on rows, so an extra row becomes a governorate and doubles totals ([CR-030](code-review.md#cr-030)).
- `crates/tn-mcp-common/src/governorates.rs:64-89` - the shared table does not know a published spelling ([CR-133](code-review.md#cr-133)).
- [Q043](04-canonical-data-model-and-semantic-interoperability.md#q043) record: no shared entity identity.

**Existing controls and their evidence.** A shared governorate table and a fold function exist and are used by some tools.

**Proposed treatment.** PROPOSED: the Data Steward selects the authoritative source ([#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125), [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125)); the Technical Lead builds a versioned gazetteer ([#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224), [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224)) and replaces substring matching ([#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228)).

---

<a id="r-11"></a>

### R-11 — Numbers, dates, units and missing-value markers can be misread across sources

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — Number and date parsing is re-implemented in five crates with different rules, and locale formats, scale words and unit strings are not specified. |
| Impact | Medium — Misread values such as '1,234' read as 1.234 produce wrong magnitudes in calculations that agents may perform. |
| Confidence in the assessment | Medium — Confirmed on constructed inputs; the proportion of real values affected is unknown. |
| Accountable role | Technical Lead |
| Affected questions | [Q246](04-canonical-data-model-and-semantic-interoperability.md#q246), [Q034](04-canonical-data-model-and-semantic-interoperability.md#q034), [Q047](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q047), [Q063](06-data-representation-query-model-and-analytical-execution.md#q063), [Q068](06-data-representation-query-model-and-analytical-execution.md#q068) |
| GitHub issues | [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122) Decide the canonical-model strategy and which entity types receive shared identity first, [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources, [#124](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/124) Decide how cross-dataset relationships are represented: fields on results or a persisted link index, [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125) Decide the authoritative, versioned source for Tunisian administrative geography and reference registries, [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126) Decide language and script labelling of returned text and the cross-language query policy, [#196](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/196) Numbers and dates in spreadsheets are never silently misread: digit grouping, date serials, integer floats, [#233](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/233) Periods, units, currency and language tags returned as normalised companions beside verbatim source values, [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234) Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source, [#184](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/184) Results declare which returned fields are source, normalised, calculated or inferred values |
| Milestone | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5), [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |

**Cause and contributing conditions.** No shared parsing and semantics contract; unit and scale information is carried in free text; missing, suppressed and not-applicable values are not distinguished.

**Potential consequence.** Wrong magnitudes or dates reach users, and values cannot be compared across sources.

**Evidence.**

- `crates/tn-tabular/src/table.rs:47` - inferred types treat '1,234' as 1.234 and 'NaN' as a number ([CR-053](code-review.md#cr-053)).
- `crates/tn-ins-client/src/elements.rs:74` - an update timestamp is printed next to figures without a stated meaning ([CR-121](code-review.md#cr-121)).

**Existing controls and their evidence.** Verbatim cell text is preserved in most results and type inference is advisory.

**Proposed treatment.** PROPOSED: write the data-semantics contract ([#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234), [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234)), a shared parser ([#196](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/196)) and a value-class annotation ([#184](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/184)); the Data Steward defines missing-value semantics ([#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123)).

---

<a id="r-12"></a>

### R-12 — Arabic and French handling gaps cause silent non-matches and mislabelled language

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | High — Users query in Arabic and French; the interior server advertises Arabic search but matches only French titles, `title_ar` holds French on real portal records, and decomposed accents do not match. |
| Impact | Medium — Empty results for valid queries and wrong language labels degrade recall and trust, mainly for Arabic users, without failing visibly. |
| Confidence in the assessment | Medium — Confirmed in code and against recorded portal records; no Arabic or French benchmark exists to measure recall. |
| Accountable role | Product Owner |
| Affected questions | [Q239](04-canonical-data-model-and-semantic-interoperability.md#q239), [Q240](04-canonical-data-model-and-semantic-interoperability.md#q240), [Q242](04-canonical-data-model-and-semantic-interoperability.md#q242), [Q251](04-canonical-data-model-and-semantic-interoperability.md#q251), [Q252](12-performance-architecture.md#q252) |
| GitHub issues | [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125) Decide the authoritative, versioned source for Tunisian administrative geography and reference registries, [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126) Decide language and script labelling of returned text and the cross-language query policy, [#171](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/171) Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers, [#191](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/191) French and Arabic user guides, a FR/AR/EN glossary and a scripted, dated prompt-to-answer gallery, [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229) Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms, [#232](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/232) Localized Arabic and French fixture corpus with table-driven tests for names, places, numbers and dates |
| Milestone | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5), [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6), [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) |

**Cause and contributing conditions.** The shared fold function does not remove combining marks; language fields are taken from portal field names rather than detected; no fixture corpus exists for Arabic and French text.

**Potential consequence.** Arabic-speaking users receive empty or French results presented as Arabic; cross-language search is unreliable.

**Evidence.**

- `crates/tn-mcp-common/src/text.rs:138` - `fold` does not strip combining marks ([CR-041](code-review.md#cr-041)).
- `crates/tn-html-crawl/src/interieur_server.rs:326` - generic search advertises Arabic and matches only French ([CR-033](code-review.md#cr-033)).

**Existing controls and their evidence.** Arabic-aware normalisation exists in part, and some Arabic fallback logic is implemented.

**Proposed treatment.** PROPOSED: close normalisation gaps ([#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229)), label language and script ([#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126)) and add a localised fixture corpus ([#232](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/232), [#171](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/171)); the Product Owner decides the cross-language query policy ([#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126)).

---

<a id="r-13"></a>

### R-13 — Performance is unmeasured and worst-case latency is unbounded by any overall budget

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — No benchmark, load test, latency budget or service objective exists; retries are bounded per request but not per call, and fan-out tools issue uncached unbounded requests. |
| Impact | Medium — A degraded portal makes every post-expiry read wait out the retry window, abandoned parses hold the two slots, and identical concurrent calls multiply upstream load. No numbers are claimed here; none were measured. |
| Confidence in the assessment | Medium — Mechanisms are confirmed in code; magnitudes are not measured because no harness exists and the portals were unreachable. |
| Accountable role | Technical Lead |
| Affected questions | [Q175](12-performance-architecture.md#q175), [Q178](12-performance-architecture.md#q178), [Q199](12-performance-architecture.md#q199), [Q206](12-performance-architecture.md#q206), [Q208](12-performance-architecture.md#q208), [Q221](12-performance-architecture.md#q221) |
| GitHub issues | [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine, [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112) Decide the orchestration boundary between client-driven tool calls and server-side composite tools, [#113](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/113) Decide which operations accept several identifiers per call and the per-call caps that apply, [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results, [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121) Decide the supported result-delivery patterns and a per-tool response-size budget, [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows, [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144) Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies, [#145](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/145) Decide whether to amend the no-load-testing decision to allow offline application-level stress and soak tests, [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures, [#148](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/148) Benchmark crate with committed baselines for parsing, sanitising, serialising and size checks, [#149](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/149) Retries of one upstream request share an overall time budget shorter than the tool deadline, [#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151) Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel, [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153) Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version, [#157](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/157) Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window, [#160](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/160) Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped, [#161](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/161) Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot, [#167](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/167) Oversize, too-slow and unsupported file failures are remembered briefly instead of retried per call, [#170](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/170) Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles, [#171](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/171) Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers, [#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176) Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task, [#177](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/177) CI fails when a golden tool response exceeds its byte ceiling and reports benchmark changes on pull requests, [#180](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/180) A client that stops reading progress notifications cannot hold a tool call past its deadline, [#198](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/198) Measure INS indicator search and key lookup time on the largest dimension and decide on an index, [#199](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/199) Selectors, parsed coordinates and folded names are prepared once, not on every call and page, [#204](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/204) Evaluate resource ids in search summaries and sample rows in schema output against call counts, [#241](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/241) Worst-case CPU time and peak memory of the heaviest legal call per tool are measured and budgeted, [#336](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/336) Large JSON bodies are parsed off the async workers and each workbook is decompressed and copied once |
| Milestone | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6), [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3), [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) |

**Cause and contributing conditions.** Retry, deadline and cache refresh are separate mechanisms with no overall budget; a stale value is served only after a refresh fails; expensive failures are not remembered; there is no admission control.

**Potential consequence.** Slow or unavailable answers for clients, and load multiplied onto government portals, which could provoke blocking.

**Evidence.**

- `crates/tn-http/src/client.rs:426-475` - the retry loop has no elapsed-time bound, so worst-case latency is far above any client timeout ([CR-036](code-review.md#cr-036)).
- `crates/tn-cache/src/cache.rs:540-650` - a stale complete value is served only after the refresh failed ([CR-014](code-review.md#cr-014)).
- `crates/tn-ckan-server/src/climate.rs:530-539` - unbounded fan-out without single-flight ([CR-018](code-review.md#cr-018)).

**Existing controls and their evidence.** A per-host rate limiter, a per-call deadline, retry with backoff and a two-slot parse semaphore exist; no measurement validates them.

**Proposed treatment.** PROPOSED: the Product Owner decides workload classes and objectives ([#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143)); the Technical Lead adds a measurement harness ([#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147), [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147)) and then budgets and bounds ([#149](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/149), [#160](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/160), [#161](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/161)).

---

<a id="r-14"></a>

### R-14 — Release process has never been exercised and its documented behaviour contradicts the workflows

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | High — No tag or release exists; the tag workflow pushes with a token that does not start the release workflow; the SBOM job can describe the default branch rather than the tag. |
| Impact | Medium — The first release attempt is likely to fail or produce an attestation that describes the wrong source; users could not verify provenance of released artifacts. |
| Confidence in the assessment | High — Confirmed by reading the workflows; behaviour cannot be run while Actions is blocked. |
| Accountable role | Technical Lead |
| Affected questions | [Q157](11-security-architecture.md#q157), [Q174](11-security-architecture.md#q174), [Q156](11-security-architecture.md#q156) |
| GitHub issues | [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas, [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions, [#141](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/141) Decide the MCP protocol-version floor and the rule for retiring old protocol revisions, [#142](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/142) Decide the security rule and pre-release review required for new MCP capabilities and material changes, [#189](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/189) Release produces validated MCP Registry server.json and MCPB bundles so the servers can be found and installed, [#202](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/202) Deprecation convention written; CI fails when contract changes since the last release lack a migration note, [#242](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/242) Release SBOM is generated from the tag being released, not the default branch, [#243](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/243) Creating a release tag starts the release workflow, or the runbook states the manual step, [#244](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/244) Release container image contains a CA trust store so TLS clients can be built in it, [#245](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/245) Investigate whether image and latest tags can ship while the GitHub Release fails, [#246](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/246) Release and CI workflows keep tag names and step outputs out of shell text; curl guard covers combined flags, [#247](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/247) Workflow tests guard locked builds, release checkout refs, Dependabot messages and the image TLS capability, [#236](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/236) Dependency scan is green and gates every release: yanked serde replaced, audit and deny run before publish, [#237](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/237) Every GitHub Action is pinned to a full commit SHA, enforced by a workflow-hygiene test |
| Milestone | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7), [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4), [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) |

**Cause and contributing conditions.** Release workflows were written without a first run, and documentation drifted from them.

**Potential consequence.** Delayed or incorrect first release; misleading supply-chain attestations.

**Evidence.**

- `.github/workflows/tag.yml:81-83` - push with the default token does not start `release.yml` ([CR-003](code-review.md#cr-003)).
- `.github/workflows/release.yml:218-221` - SBOM job checks out the default branch on a publishing dispatch ([CR-002](code-review.md#cr-002)).

**Existing controls and their evidence.** A dry-run path and a tag check script exist; neither has run on a hosted runner.

**Proposed treatment.** PROPOSED: after CI is restored, run the dry run and fix the defects through the findings listed; define the pre-release security review under [#142](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/142).

---

<a id="r-15"></a>

### R-15 — Product boundary is undecided: value unit, analytical scope, orchestration and extension model

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | High — The audit found no recorded decision on the product abstraction, analytical scope, server-side orchestration or extension model; roadmap items are open under [#76](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/76) to [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83). |
| Impact | Medium — Undecided scope makes prioritisation arbitrary and risks building a local engine, commercial tiers or aggregated server that later has to be reversed. No direct user harm. |
| Confidence in the assessment | High — The absence of decisions is verified; the consequences are inference. |
| Accountable role | Product Owner |
| Affected questions | [Q001](01-product-boundary-and-value-proposition.md#q001), [Q033](04-canonical-data-model-and-semantic-interoperability.md#q033), [Q060](06-data-representation-query-model-and-analytical-execution.md#q060), [Q074](07-workflow-orchestration-results-and-failure-semantics.md#q074), [Q101](09-evolution-versioning-and-extensibility.md#q101), [Q089](08-mcp-protocol-client-interoperability-and-developer-experience.md#q089) |
| GitHub issues | [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model, [#110](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/110) Decide the v1 client and transport targets and how search and fetch behave across installed servers, [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine, [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112) Decide the orchestration boundary between client-driven tool calls and server-side composite tools, [#113](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/113) Decide which operations accept several identifiers per call and the per-call caps that apply, [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas, [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122) Decide the canonical-model strategy and which entity types receive shared identity first, [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions |
| Milestone | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6), [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) |

**Cause and contributing conditions.** Decisions are scattered in prose and the changelog; there is no ADR set.

**Potential consequence.** Inconsistent capabilities across servers, rework, and unclear answers to which workflows are in scope.

**Evidence.**

- [Q001](01-product-boundary-and-value-proposition.md#q001) record: decision UNDECIDED.
- [Q060](06-data-representation-query-model-and-analytical-execution.md#q060) record: analytical scope undecided.
- [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) lists unticked owner decisions.

**Existing controls and their evidence.** README and ARCHITECTURE describe what exists; no decision log.

**Proposed treatment.** PROPOSED: the Product Owner records the decisions as ADRs, starting with [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112) and [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109).

---

<a id="r-16"></a>

### R-16 — Documentation and decision drift: documents state behaviour, guarantees or test status the code does not support

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | High — Numerous confirmed instances: per-client rate limits, portal fallback, 'Tested' client matrix without evidence, SQL endpoint status, drift signals, hand-maintained statistics. |
| Impact | Medium — Operators and clients make decisions on false statements; maintainers cannot trust docs as evidence. |
| Confidence in the assessment | High — Each instance is verified against code. |
| Accountable role | Technical Lead |
| Affected questions | [Q012](02-capability-architecture-and-mcp-surface.md#q012), [Q071](06-data-representation-query-model-and-analytical-execution.md#q071), [Q090](08-mcp-protocol-client-interoperability-and-developer-experience.md#q090), [Q111](10-commercial-access-entitlements-and-usage-accounting.md#q111), [Q215](12-performance-architecture.md#q215) |
| GitHub issues | [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas, [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions, [#141](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/141) Decide the MCP protocol-version floor and the rule for retiring old protocol revisions, [#142](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/142) Decide the security rule and pre-release review required for new MCP capabilities and material changes, [#174](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/174) COMPATIBILITY.md documents protocol-feature support and client-capability behaviour, checked by a test, [#175](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/175) Client support claims in COMPATIBILITY.md are backed by a dated client-verification log and a guard, [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186) TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps, [#187](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/187) state-and-cache-policy.md matches the code: TTL-only refresh triggers and a stated per-key single-flight rule, [#192](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/192) CONTRIBUTING.md has an 'Adding or renaming a tool' checklist with naming and schema authoring rules, [#203](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/203) Each tool's documentation separates interface-owned output fields from pass-through source fields, [#239](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/239) README tool-reference argument tables are generated from or checked against the advertised tool schemas, [#251](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/251) Operations and spec documents state the rate limits, caches and measurements the code implements, [#252](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/252) Reference documents agree on line and variable counts, portal status, fix scope and live-testing claims, [#253](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/253) INS documentation matches behaviour: the filters argument, tool count, observation guarantee and cache scope, [#254](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/254) Security policy and runbooks cover every pinned-certificate profile and fetch trust anchors safely, [#207](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/207) ARCHITECTURE.md lists every place a new portal must be added and its stated counts are reproducible, [#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156) Failure-semantics policy written in COMPATIBILITY.md and sibling-portal fallback claims corrected, [#218](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/218) DatastoreQuery documentation states the injection surface, not a stale HTTP 500, as the reason SQL is refused |
| Milestone | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7), [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4), [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6), [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |

**Cause and contributing conditions.** Hand-maintained counts and claims, and no ADR or documentation drift guards beyond a partial documentation check.

**Potential consequence.** Operators and clients form wrong expectations from documents, such as per-client rate limits or portal fallback, and maintainers lose a trustworthy reference.

**Evidence.**

- `README.md:88` - claims every tool is exercised against live portals while transport is down ([CR-067](code-review.md#cr-067)).
- `docs/04-ops-reference/KNOWN-LIMITATIONS.md:163-166` - says INS dimension ids are never taken from a tool argument, although `get_ins_observations` takes a filters map ([CR-055](code-review.md#cr-055)).

**Existing controls and their evidence.** `scripts/check-docs.sh` passes; it checks structure, not these claims.

**Proposed treatment.** PROPOSED: correct the instances through the listed gaps, add guards ([#239](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/239)) and keep decisions in ADRs.

---

<a id="r-17"></a>

### R-17 — Single-maintainer and review process risk: no enforced review or required checks

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — CODEOWNERS names a single owner, rulesets and required checks are unavailable on the current plan according to [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) item 1, and CI is blocked, so no gate stands between a change and `main`. |
| Impact | Medium — Mistakes and sensitive-file changes (golden contract files, workflows, allowlist) are not independently reviewed; knowledge is concentrated. |
| Confidence in the assessment | Low — Only repository evidence was examined; team size and out-of-band practices are unknown. |
| Accountable role | Technical Lead |
| Affected questions | [Q156](11-security-architecture.md#q156), [Q174](11-security-architecture.md#q174), [Q159](11-security-architecture.md#q159) |
| GitHub issues | [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133) Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors, [#142](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/142) Decide the security rule and pre-release review required for new MCP capabilities and material changes |
| Milestone | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4) |

**Cause and contributing conditions.** Governance settings and tooling are limited; CI tooling is thousands of lines of shell.

**Potential consequence.** Defects or unsafe changes to security-sensitive files can reach `main` without independent review, and project knowledge sits with one person.

**Evidence.**

- `CODEOWNERS:6` names a single owner, and nothing makes review or checks mandatory ([TD-018](tech-debt-register.md#td-018); rated plausible, not confirmed, by the code review).

**Existing controls and their evidence.** Conformance tests pin tool lists and some workflow properties; local checks.

**Proposed treatment.** PROPOSED: the Security Owner decides how changes to security-sensitive files are reviewed ([#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133), [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133)); requiring code-owner review needs repository settings that [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) (items 1, 2 and 5) leaves to the repository owner.

---

<a id="r-18"></a>

### R-18 — Test evidence is thin where harm is highest: source-text ledgers, ignored live suites and four-server contract coverage

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — Failure paths, single-portal binaries and remote-mode abuse have little or no behavioural test, and several guards grep source text. |
| Impact | Medium — Regressions in the places the other risks sit would not be caught. |
| Confidence in the assessment | Medium — Coverage gaps are confirmed; their effect is inference. |
| Accountable role | Technical Lead |
| Affected questions | [Q099](09-evolution-versioning-and-extensibility.md#q099), [Q159](11-security-architecture.md#q159), [Q090](08-mcp-protocol-client-interoperability-and-developer-experience.md#q090), [Q139](11-security-architecture.md#q139) |
| GitHub issues | [#173](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/173) A non-rmcp MCP client exercises every server, and protocol suites cover the single-portal binaries, [#201](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/201) Golden contract record pins tool objects, schemas and server instructions of all eight binaries, [#172](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/172) Raw-HTTP conformance tests pin the MCP wire behaviour inherited from the SDK, including stateless sessions, [#221](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/221) Protocol-abuse tests prove the HTTP edge answers malformed requests safely and without internal detail |
| Milestone | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7), [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4) |

**Cause and contributing conditions.** Tests grew around source-text ledgers; the frozen contract covers four servers.

**Potential consequence.** Silent regressions in single-portal binaries and failure paths.

**Evidence.**

- `tests/conformance/tests/single_portal.rs:65` - single-portal binaries tested for names only ([CR-063](code-review.md#cr-063)).
- `tests/conformance/tests/read_only.rs:60` - write guard is a string grep ([CR-060](code-review.md#cr-060)).

**Existing controls and their evidence.** The workspace test suite passed locally at the audit commit and a conformance suite exists, but see the gaps above.

**Proposed treatment.** PROPOSED: extend contract goldens ([#201](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/201), [#201](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/201)), add protocol-abuse tests ([#221](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/221)) and behavioural checks replacing ledgers.

---

<a id="r-19"></a>

### R-19 — Dead and third-party-controlled hosts remain on the HTTPS download allowlist, and redirect failures can pass as bodies

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Low — Exploitation needs a portal record with an HTTPS URL on such a host. One listed domain already serves an unrelated site and another does not resolve, so control by a third party is not hypothetical; today every portal URL on these hosts is plain HTTP, which is refused, and no exploit was observed. |
| Impact | High — A portal-listed HTTPS URL on such a host would be fetched with the public-CA trust profile and parsed, so third-party bytes would reach the parsers that [R-05](architecture-risk-register.md#r-05) shows can abort the shared process, and third-party text would reach the model as data. The related gap is marked P1. |
| Confidence in the assessment | Medium — Allowlist contents confirmed; no exploit was attempted. |
| Accountable role | Security Owner |
| Affected questions | [Q142](11-security-architecture.md#q142), [Q143](11-security-architecture.md#q143) |
| GitHub issues | [#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131) Decide parser isolation for portal files: in-process guards only or a resource-limited child process, [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132) Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope, [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133) Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors, [#134](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/134) Decide how outbound tool arguments are bounded as a possible exfiltration channel, [#209](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/209) Dead and third-party-controlled hosts removed from the HTTPS resource-download allowlist, [#210](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/210) A redirect-hop limit or an unfollowed 3xx response is returned as an error, never as a resource body, [#138](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/138) Decide whether operators need a way to withdraw a dataset or resource without a release |
| Milestone | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4), [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) |

**Cause and contributing conditions.** Hosts discovered during recon were kept after the portal died; hop cap and unfollowed 3xx are returned as successes.

**Potential consequence.** Wider fetch surface than needed; wrong content treated as data.

**Evidence.**

- `crates/tn-http/src/allowlist.rs:81-90` - dead and third-party domains stay on the allowlist ([CR-113](code-review.md#cr-113)).
- `crates/tn-http/src/tls.rs:495-498` - redirect cap returned as a success ([CR-037](code-review.md#cr-037)).

**Existing controls and their evidence.** A host allowlist, redirect allowlist test, DNS public-address guard.

**Proposed treatment.** PROPOSED: remove the hosts ([#209](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/209), [#209](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/209)) and treat redirect failures as errors ([#210](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/210)).

---

<a id="r-20"></a>

### R-20 — Cache correctness and durability: weak keys, unchecked disk entries and soft-404 caching

| Field | Value |
|---|---|
| Rating | Low |
| Likelihood | Medium — The parsed-file key lacks portal and URL, disk entries have no version or integrity check, expired entries linger, and a soft-404 page can be cached. |
| Impact | Low — Mostly stale or wrong-file reads for bounded periods; tampering requires write access to the cache directory. |
| Confidence in the assessment | Medium — Confirmed in code; no incident evidence. |
| Accountable role | Technical Lead |
| Affected questions | [Q027](03-source-integration-and-data-acquisition.md#q027), [Q156](11-security-architecture.md#q156), [Q214](12-performance-architecture.md#q214), [Q215](12-performance-architecture.md#q215) |
| GitHub issues | [#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131) Decide parser isolation for portal files: in-process guards only or a resource-limited child process, [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132) Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope, [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133) Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors, [#134](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/134) Decide how outbound tool arguments are bounded as a possible exfiltration channel, [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135) Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export, [#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136) Decide the acceptable staleness of each information type so cache windows can be aligned to it, [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137) Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope, [#138](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/138) Decide whether operators need a way to withdraw a dataset or resource without a release, [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153) Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version, [#187](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/187) state-and-cache-policy.md matches the code: TTL-only refresh triggers and a stated per-key single-flight rule, [#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151) Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel |
| Milestone | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4), [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6), [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) |

**Cause and contributing conditions.** The cache was built per server without a shared key and integrity design: keys omit portal and file URL, disk entries carry no version or hash, and expiry is only checked at read.

**Potential consequence.** A stale or wrong-file parse can be served until the entry expires, and a tampered cache directory would be trusted without any check.

**Evidence.**

- `crates/tn-cache/src/cache.rs:316-337` - expired entries are skipped at open but never deleted ([CR-073](code-review.md#cr-073)).
- `crates/tn-html-crawl/src/interieur_server.rs:723-752` - soft-404 cached for 24 h ([CR-109](code-review.md#cr-109)).

**Existing controls and their evidence.** TTL, size caps, memory-first reads.

**Proposed treatment.** PROPOSED: re-key parsed-file cache ([#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153), [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153)) and decide the tamper control ([#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132)).

---

<a id="r-21"></a>

### R-21 — Client interoperability and protocol evolution are asserted rather than evidenced

| Field | Value |
|---|---|
| Rating | Low |
| Likelihood | Medium — The client matrix claims 'Tested' without a dated log; wire behaviour is owned by the SDK and not pinned over raw HTTP; no non-SDK client was run. |
| Impact | Low — Failures would show as client incompatibility, not data errors. |
| Confidence in the assessment | Medium — The audit's external research on the MCP specification establishes the standard; compatibility of real clients was not tested here. |
| Accountable role | Product Owner |
| Affected questions | [Q087](08-mcp-protocol-client-interoperability-and-developer-experience.md#q087), [Q088](08-mcp-protocol-client-interoperability-and-developer-experience.md#q088), [Q089](08-mcp-protocol-client-interoperability-and-developer-experience.md#q089), [Q090](08-mcp-protocol-client-interoperability-and-developer-experience.md#q090) |
| GitHub issues | [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model, [#110](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/110) Decide the v1 client and transport targets and how search and fetch behave across installed servers, [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas, [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions, [#141](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/141) Decide the MCP protocol-version floor and the rule for retiring old protocol revisions, [#142](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/142) Decide the security rule and pre-release review required for new MCP capabilities and material changes, [#162](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/162) MCP wire behaviour and client interoperability are proven by tests and dated client runs, not asserted, [#163](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/163) Users and contributors can install, connect, learn and extend the servers without guesswork, [#172](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/172) Raw-HTTP conformance tests pin the MCP wire behaviour inherited from the SDK, including stateless sessions, [#173](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/173) A non-rmcp MCP client exercises every server, and protocol suites cover the single-portal binaries, [#174](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/174) COMPATIBILITY.md documents protocol-feature support and client-capability behaviour, checked by a test, [#175](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/175) Client support claims in COMPATIBILITY.md are backed by a dated client-verification log and a guard, [#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176) Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task, [#181](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/181) fetch resolves or correctly refuses every resource id a fetched dataset advertises, including PDFs, [#189](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/189) Release produces validated MCP Registry server.json and MCPB bundles so the servers can be found and installed, [#190](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/190) Ready-made, test-parsed client configurations exist for every client named as a v1 target, [#201](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/201) Golden contract record pins tool objects, schemas and server instructions of all eight binaries, [#202](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/202) Deprecation convention written; CI fails when contract changes since the last release lack a migration note, [#203](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/203) Each tool's documentation separates interface-owned output fields from pass-through source fields, [#221](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/221) Protocol-abuse tests prove the HTTP edge answers malformed requests safely and without internal detail |
| Milestone | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7), [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4), [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) |

**Cause and contributing conditions.** Compatibility claims were written without recording which client, version and date were tried, and SDK-owned wire behaviour is not pinned by raw-HTTP tests.

**Potential consequence.** Users may adopt a client the project has never tried, and an SDK upgrade could change wire behaviour without any test failing.

**Evidence.**

- [Q090](08-mcp-protocol-client-interoperability-and-developer-experience.md#q090) record: matrix claims lack evidence.

**Existing controls and their evidence.** Protocol conformance suite for four servers.

**Proposed treatment.** PROPOSED: add a dated client-verification log ([#175](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/175)) and wire tests ([#172](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/172)); the owner decides the protocol-floor policy ([#141](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/141)).

---

<a id="r-22"></a>

### R-22 — Personal data in portal rows may be relayed to AI clients with no classification or handling posture

| Field | Value |
|---|---|
| Rating | Unknown |
| Likelihood | Unknown — No classification of portal datasets for person-level columns exists, so how many datasets carry personal data is unknown. A survey ([#230](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/230)) would settle it. |
| Impact | Unknown — Impact depends on what the datasets hold and on a Tunisian data-protection reading that requires qualified legal review; none was made here. |
| Confidence in the assessment | Low — The absence of classification and filtering is verified; nothing is established about the actual content of portal data. |
| Accountable role | Legal Counsel |
| Affected questions | [Q147](11-security-architecture.md#q147), [Q148](11-security-architecture.md#q148), [Q149](11-security-architecture.md#q149), [Q150](11-security-architecture.md#q150), [Q248](11-security-architecture.md#q248), [Q151](11-security-architecture.md#q151) |
| GitHub issues | [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146) Decide the personal-data handling posture for portal rows relayed to AI clients, [#226](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/226) Data-handling statement says what the servers keep, log and cache, and which controls operators must provide, [#230](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/230) Dated register of portal datasets and columns that may hold person-level data, with method and coverage, [#231](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/231) One register-driven hook omits or masks designated person-level columns in every row-returning tool |
| Milestone | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4) |

**Cause and contributing conditions.** The servers relay rows verbatim and have no column omit or redact hook.

**Potential consequence.** Possible relay of person-level data to third-party models; obligations not assessed.

**Evidence.**

- [Q147](11-security-architecture.md#q147) record: no classification mechanism.
- The audit's external research on Tunisian law: applying the data-protection law to this product needs qualified legal review.

**Existing controls and their evidence.** None specific; the data is public on the portals.

**Proposed treatment.** PROPOSED: Legal Counsel decides the posture ([#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146)); the Data Steward surveys datasets ([#230](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/230)); then add a register-driven hook ([#231](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/231)).

---

<a id="r-23"></a>

### R-23 — No tenant, entitlement, quota or metering concept exists if the product is to be sold or hosted for multiple customers

| Field | Value |
|---|---|
| Rating | Unknown |
| Likelihood | Unknown — Depends on whether a commercial or multi-tenant offer is decided; no decision is recorded. The Commercial Owner's decision under [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) would settle it. |
| Impact | Unknown — If no hosted offer is made, impact is nil; if one is, absence of isolation, identities and metering blocks it. |
| Confidence in the assessment | High — The absence is verified in code and documentation (no tenant, plan or usage concept anywhere in the tree); consequences depend on an undecided strategy. |
| Accountable role | Commercial Owner |
| Affected questions | [Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103), [Q104](10-commercial-access-entitlements-and-usage-accounting.md#q104), [Q105](10-commercial-access-entitlements-and-usage-accounting.md#q105), [Q106](10-commercial-access-entitlements-and-usage-accounting.md#q106), [Q107](10-commercial-access-entitlements-and-usage-accounting.md#q107), [Q108](10-commercial-access-entitlements-and-usage-accounting.md#q108), [Q109](10-commercial-access-entitlements-and-usage-accounting.md#q109), [Q110](10-commercial-access-entitlements-and-usage-accounting.md#q110), [Q111](10-commercial-access-entitlements-and-usage-accounting.md#q111), [Q129](11-security-architecture.md#q129), [Q130](11-security-architecture.md#q130), [Q131](11-security-architecture.md#q131), [Q132](11-security-architecture.md#q132), [Q133](11-security-architecture.md#q133), [Q008](01-product-boundary-and-value-proposition.md#q008), [Q167](11-security-architecture.md#q167) |
| GitHub issues | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering, [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115) Decide whether multi-tenant hosting is in scope and, if so, the tenant isolation model, [#127](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/127) Decide which identity classes the product needs and whether OAuth-only clients are v1 targets, [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128) Decide the remote-mode authorization model and when credential revocation and external token validation apply, [#129](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/129) Decide the abuse-prevention model for remote deployments and whether public mode is acceptable, [#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130) Decide the security audit-event model for remote mode: events, fields, retention and access |
| Milestone | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1), [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4) |

**Cause and contributing conditions.** The design targets a single-operator, public-data tool; shared bearer tokens have no identity.

**Potential consequence.** Any paid or multi-customer offer would need design from scratch.

**Evidence.**

- [Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103) to [Q111](10-commercial-access-entitlements-and-usage-accounting.md#q111) records: no commercial access model.
- `crates/tn-mcp-remote/src/serve.rs:467` - one global limiter.

**Existing controls and their evidence.** None; none required while the product is not offered commercially.

**Proposed treatment.** PROPOSED: the Commercial Owner and Product Owner record the decisions first ([#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115)); the proposal is that no tenant, entitlement or metering design starts before then.

---
