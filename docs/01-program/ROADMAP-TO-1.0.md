# Roadmap to version 1.0

This is the plan to the first release, version 1.0, and the record of every checkpoint on
the way. It is updated in the same change as each checkpoint. The issue tracker holds the
detail; this page is the summary.

## Rules of work

The repository owner set these on 2026-12-13. They are recorded in issue #345.

1. **The local gate decides a merge.** `./scripts/ci-local.sh` runs every step of the CI
   workflows on the exact commit. A change merges only when every step passes. GitHub
   Actions is not counted on: it started no job for months (#93), and waiting for it was
   closed as not planned (#301).
2. **Every piece of work is a GitHub issue** before it is done, and the issue is closed
   with a note that says what changed and how it was checked.
3. **Decisions are taken by the AI agent working on this repository**, under the owner's
   delegation, and written into `docs/05-architecture/decisions/`. The owner can reverse
   any of them.
4. **Each change is tested, merged and recorded on its own**: a changelog entry, the
   documents and README sections that describe the changed behaviour, and a row in the
   checkpoint table below.
5. **Limits no decision lifts.** The servers stay read-only. TLS verification is never
   weakened. No test is skipped or weakened to pass the gate. Tests do not contact a live
   portal unless a person opts in. No legal conclusion is written.

## What version 1.0 contains

Every issue in the seven backlog milestones is closed: either done, or closed as not
planned with the reason written on the issue.

| Milestone | Outcome |
|---|---|
| 1 | Architecture baseline and owner decisions |
| 2 | Verified build, supply chain and first release |
| 3 | Truthful, complete and faithful results |
| 4 | Security, privacy and abuse resistance |
| 5 | Shared semantics and Tunisian reference data |
| 6 | Measured performance and efficient upstream use |
| 7 | Stable contracts, client compatibility and developer readiness |

Some work cannot be done without a person. It does not block 1.0, it stays open, and the
release notes will list it:

- A qualified lawyer's review of reuse terms (#118) and of personal data in relayed rows
  (#146).
- Written reuse terms requested from publishers whose terms are missing or unclear (#169).
- Anything that needs the owner's GitHub account: billing for Actions, repository
  visibility, signed attestations.
- Measurements that need a live portal, from a network that can reach it.

## Order of work

1. **Decisions.** Done on 2026-12-13: they close or unblock the most work.
2. **Priority 1 defects and release blockers.**
3. **Priority 2 work**, milestone by milestone, in dependency order.
4. **Priority 3 work.**
5. **The release**: built and checked by the local scripts, then tagged. Which platforms
   get pre-built binaries without Actions runners is settled in the release issue (#55).

## Checkpoints

| Date | What landed | Issues closed | Local gate |
|---|---|---|---|
| 2026-12-13 | The architecture audit, its code review, its debt register and thirteen proposed decision records | #94 | 10 of 11 steps passed; the rustdoc step failed and was fixed in the next change |
| 2026-12-13 | Two doc comments stopped linking to private items, so the rustdoc build passes | #344 | 11 of 11 steps; 1,313 tests passed |
| 2026-12-13 | The dependency scan passes again, covers the fuzz lockfile and gates a release; an INS dimension nested too deep is refused instead of ending the process | #236, #258 | 11 of 11 steps; 1,321 tests passed |
| 2026-12-13 | The thirteen decision records are decided; this roadmap is added | #109 to #112, #114 to #117, #119, #120, #122 to #145, #267 | 11 of 11 steps; 1,321 tests passed |
| 2026-12-13 | The workbook reader flags merged labels, hidden sheets and sheets that will not open, and reads a label followed by year columns as a header | #194 | 11 of 11 steps; the test count is in the pull request |
| 2026-12-13 | A cached answer reports when its value was fetched, not when it was read | #159 | 11 of 11 steps; the test count is in the pull request |
| 2026-12-13 | CSV reading says when it guessed the separator or the character set, or cut a cell | #195 | 11 of 11 steps; the test count is in the pull request |
| 2026-12-13 | Two dead openbaladiati hosts are no longer download hosts | #209 | 11 of 11 steps; the test count is in the pull request |
| 2026-12-13 | Public mode is gone from the remote edge | #366 | 11 of 11 steps; the test count is in the pull request |
| 2026-12-13 | The Interior `search` tool finds Arabic titles, and a failed Arabic read is no longer "both read" | #291 | 11 of 11 steps; the test count is in the pull request |

## What is next

- Priority 1 work still open: hostile files held to the documented bounds (#208), Arabic
  titles in the Interior search (#291), failures named in multi-portal answers (#150, #152,
  #256), the local gate and the local release route (#346, #378), the release workflow
  defects (#242, #243, #244), the reuse-conditions register (#168, #178) and the register of
  columns that may hold person-level data (#230).
- Then priority 2 and priority 3 work, in bundles of related issues. The open issues of each
  milestone are the list; the decisions added 22 of them (#356 to #377).
- The release is the last step (#55). It is built by the local route (#378): version 1.0.0,
  with pre-built archives for the platforms that build on a Linux host and a source install
  for the others.
