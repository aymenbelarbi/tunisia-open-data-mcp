# Owner actions

This page lists every step that waits on you, the repository owner, or on a person you
appoint: a lawyer, a reviewer, a tester, or someone on a network that reaches the portals. The
AI agent that maintains the repository cannot take these steps. Each needs you in person, a
qualified person, money or a key, a product decision, or live requests to government portals
that the project does not make by default.

Each item came from a GitHub issue that was closed when the item moved here, most of them on
2026-12-20. The issue was closed as moved, and the work it describes is still to do.

## Contents

- [All items at a glance](#all-items-at-a-glance)
- [Publish the release](#publish-the-release)
- [Change repository settings](#change-repository-settings)
- [Write to the publishers](#write-to-the-publishers)
- [Get a qualified legal review](#get-a-qualified-legal-review)
- [Decide](#decide)
- [Run or allow live portal checks](#run-or-allow-live-portal-checks)
- [Ask a person with the right skill or machine](#ask-a-person-with-the-right-skill-or-machine)
- [Pay for a model evaluation](#pay-for-a-model-evaluation)
- [Get an account or a key for a geographic source](#get-an-account-or-a-key-for-a-geographic-source)
- [Decisions already taken for you](#decisions-already-taken-for-you)
- [How to record that an item is done](#how-to-record-that-an-item-is-done)

## All items at a glance

![A dependency diagram of the owner actions that wait for one another. Publishing the release pages, OA-01, comes before listing the servers in the MCP Registry, OA-40. The publishers' answers, OA-05, feed the legal review of reuse terms, OA-07, which the same lawyer can join with OA-09. Deciding on Windows, OA-15, decides whether the worker tests, OA-36, are required. Accepting the residual risks, OA-13, comes before the sign-off of the threat model, OA-32. Choosing models and a budget, OA-39, comes before the recorded gallery of OA-19. All other items can start today.](../assets/diagrams/owner-dependencies.svg)

The groups below are in the order that unblocks the most: publishing first, then the
settings, then the letters and the legal review, because their answers take the longest to
come back. A finished item is removed; the last section says how.

| Id | Item | Kind | From | What waits on it |
|---|---|---|---|---|
| OA-01 | Publish versions 1.0.0 to 1.9.0, the first public releases | publish | #55, #68, #483, #485, #508, #515, #522, #531, #545, #618 | The first release pages anyone can download from, and a tag for every version |
| OA-03 | Turn on Dependabot alerts and check private vulnerability reporting | account setting | #68 | Security alerts reaching you; the reporting route in `SECURITY.md` |
| OA-04 | Delete eight leftover branches | account setting | #68 | A clean branch list |
| OA-05 | Ask publishers in writing for their reuse terms | letter to a publisher | #169 | Register entries that say "not established"; input to OA-07 |
| OA-06 | Report the broken `*.data.gov.tn` certificate chain | letter to a publisher | #68 | Removing the pinned intermediate certificate |
| OA-07 | Qualified review of each source's reuse terms, then the instruments table | legal review | #118, #183 | Attribution wording, notice languages, the instruments table and its README notice |
| OA-08 | Qualified review of personal data in relayed rows | legal review | #146, #231 | Any omit-or-mask hook; the position for hosted operators and users |
| OA-09 | Qualified review of two questions from the security documents | legal review | #68 | Log retention advice; what to do after a token compromise |
| OA-10 | Qualified review of the table preview's third-party notices | legal review | #68 | Confidence that the shipped notices are enough |
| OA-11 | Qualified review of the legally current delegation count | legal review | #68, #668, #729 | An answer to "how many delegations" that names one figure |
| OA-12 | Set a response-size budget per tool | decision | #121, #68 | The machine-readable budget file and its size-regression test |
| OA-13 | Accept or change the threat model's two residual risks | decision | #68 | The threat model's sign-off |
| OA-14 | Set the triage timeline promised in `SECURITY.md` | decision | #68 | A dated promise to vulnerability reporters |
| OA-15 | Decide whether Windows is a supported platform | decision | #68 | Who owns the Windows tests; OA-36 |
| OA-18 | Decide agridata coverage for four subjects | decision | #92 | New search terms or tool descriptions for rain, irrigation, GDA and hill lakes |
| OA-19 | Choose the guides' languages and appoint an Arabic reviewer | decision | #191, #68 | French and Arabic guides, a three-language glossary, a recorded gallery |
| OA-21 | Steps for the workflows on GitHub Actions | decision | #55, #68 | The workflow route: attestations, a container image, scheduled runs |
| OA-22 | Ask the transport portal's contact about the outage | live portal access | #66, #68 | The transport tools and their unverified figures |
| OA-23 | Renew two recorded portal fixtures and set what may run on a schedule | live portal access | #277 | The certificate-chain test fixture, which expired on 2026-12-26 |
| OA-24 | Survey validators, ranges and update cadence per source | live portal access | #200 | The retrieval mode and refresh window of each source |
| OA-25 | Inventory the Tunisian reference registries | live portal access | #223 | Any registry beyond the 24 governorates |
| OA-26 | Record real portal files in Arabic encodings and local workbook layouts | live portal access | #269 | Tests on real files, beside the synthetic ones |
| OA-27 | Record one monthly INS indicator | live portal access | #68 | Keeping or removing the monthly code path |
| OA-28 | Measure the climate paging ceiling | live portal access | #68 | Confirming the provisional ceiling of 5 pages |
| OA-29 | Record current culture and statistics portal fixtures | live portal access | #68 | Replacing the hand-built fixtures |
| OA-30 | Record answers for the tools the performance harness cannot measure | live portal access | #68 | Performance figures for every tool |
| OA-31 | List the live resources readable only as XLS or PDF | live portal access | #68 | Knowing how many datasets depend on the parser worker |
| OA-32 | Security Owner signs off the threat model and the data-handling page | person with a skill | #68 | Both pages leave "awaiting review" |
| OA-33 | Run a tabletop exercise of the incident runbook with people | person with a skill | #68 | A measured containment time |
| OA-34 | Data Steward reviews three reference documents | person with a skill | #68 | Recorded reviews in each document |
| OA-35 | Run real assistants against a built server and record each run | person with a skill | #68 | Any "Tested." label in the client table |
| OA-36 | Run the parser-worker tests on macOS and Windows | person with a skill | #68 | The worker's memory reader verified beyond Linux |
| OA-37 | Run a nightly fuzzing session | person with a skill | #68 | Fuzzing beyond one two-minute run per target and the stable seed replay |
| OA-38 | Optional: review the CPU-time and memory budgets | person with a skill | #68 | A human check of budgets set from one machine |
| OA-39 | Choose models and a budget for the model evaluation | money or credentials | #176 | Any measurement of how models use the tools |
| OA-40 | List the servers in the MCP Registry | publish | #189 | Clients that find servers through the registry |
| OA-41 | Optional: supply icons for the servers and their tools | person with a skill | #451 | Icons in clients that show them |
| OA-44 | Upload the launch film to GitHub so the README plays it | publish | #489 | A player in the README in place of the linked cover |
| OA-45 | Run one request to the statistics portal from Tunisia | live portal access | #490, #502 | Indicator search and observations from INS again |
| OA-47 | Report the glyph-width defect to the authors of `pdf-extract` | report to a library | #615 | Removing `crates/tn-tabular/src/pdf_widths.rs` |
| OA-48 | Check five sites from a computer in Tunisia | live portal access | #790, #590 | Census and survey workbooks opened for the first time; the Central Bank, tenders and trade checked as thoroughly as the rest |
| OA-49 | Optional: open a Copernicus Data Space account | money or credentials | #693 | The publisher's own Sentinel files, in place of open copies |
| OA-50 | Optional: open a Google Earth Engine account | money or credentials | #693 | Dynamic World land cover, which has no open route |
| OA-51 | Optional: open a NASA Earthdata login | money or credentials | #693 | The JPL water-mass product, in place of NASA Goddard's open file |
| OA-52 | Optional: open a JAXA account | money or credentials | #693 | JAXA's own elevation files, in place of an open copy |
| OA-53 | Optional: get an OpenTopography API key | money or credentials | #693 | Its elevation API, for your own use only |
| OA-54 | Optional: get a Global Fishing Watch token, and settle its licence first | money or credentials | #693 | Fishing activity at sea, which is left out today |
| OA-55 | Optional: get an OpenAQ API key | money or credentials | #693 | Air quality measurements, which are left out today |
| OA-56 | Ask the city of Sousse to make two map layers public again | letter to a publisher | #693 | The city's sector limits of 2020 and its urban growth layers |
| OA-57 | Ask five bodies for boundaries, lists and written terms | letter to a publisher | #680, #682, #728, #731 | Official outlines in place of the World Bank's; municipalities; stations and voting centres |
| OA-63 | Tell the agriculture catalogue that its certificate has run out | letter to a publisher | #820 | Every agriculture tool: since 2026-12-26 no request to the catalogue has succeeded |
| OA-58 | Qualified review of the questions on geographic data | legal review | #680, #681, #682 | Confidence in the outlines' origin, and a position on coordinates and robots files |
| OA-59 | Run the relay and the programs on a machine in Tunisia | live portal access | #696, #699, #700, #702 | Reading from abroad the sites that answer only inside Tunisia |
| OA-62 | Record the Tunisian public sites once, from a connection in Tunisia | live portal access | #688 | Knowing which of these sites publish layers, and under which terms. Each one that passes the rules can then be added (#770) |
| OA-60 | Have the French and the Arabic of the website read | person with a skill | #779, #780 | Nothing. The pages are public in three languages and no native reader has checked two of them |
| OA-61 | Say which release carries the geography program | decision | #767 | The release itself. Until then the program is built from source only |

## Publish the release

![You start from the files handed over for versions 1.0.0 to 1.9.0. Check the files against SHA256SUMS. From a clone with ordinary git access, run the commands of RELEASE-GUIDE.md in order: fetch main, create the tags on the commits it names, push them, then create the release page of each of the ten versions with its files. Once the pages exist you can list the servers in the MCP Registry, which also needs your sign-in.](../assets/diagrams/owner-publish-path.svg)

### OA-01 Publish versions 1.0.0 to 1.9.0, the first public releases

Push the tags and create the release pages of versions 1.0.0, 1.1.0, 1.2.0, 1.2.1, 1.3.0, 1.4.0, 1.5.0, 1.6.0, 1.7.0 and 1.9.0, because
the agent's session is refused both. No tag and no release page exist on GitHub (checked 2027-01-01): the
session's push of the eighteen tags of the earlier versions was refused on 2026-12-21 with
HTTP 403, and so were the tag and the release page of 1.9.0 on 2027-01-01.

**The shortest way is 1.9.0 alone.** Its folder has a script: `sh publish.sh` checks the files, sets the tag and
opens the release page, with the GitHub CLI signed in to your account. The earlier versions can follow or stay
without a page.

| Version | Date | What it brings |
|---|---|---|
| 1.0.0 | 2026-12-21 | the first release made for the public |
| 1.1.0 | 2026-12-22 | a statistics server that answers from a recorded catalogue while INS refuses requests |
| 1.2.0 | 2026-12-22 | two more checks of the protocol's official conformance suite passed; faster standard streams on Linux |
| 1.2.1 | 2026-12-22 | answers after the input ends; a call with no network refused in three seconds |
| 1.3.0 | 2026-12-22 | what the comparison with the specification's text left open on the servers' side |
| 1.4.0 | 2026-12-23 | an OAuth 2.1 mode, and HTTP sessions for clients of earlier revisions |
| 1.5.0 | 2026-12-28 | the state budget and the public debt |
| 1.6.0 | 2026-12-28 | the monthly bulletins and the text of the finance laws |
| 1.7.0 | 2026-12-28 | the energy ministry's monthly report and yearly balances |
| 1.9.0 | 2027-01-01 | food prices, rain, the Central Bank, public tenders, foreign trade, the census files, the Humanitarian Data Exchange and reported water cuts |

There is no 1.8.0. If you publish all ten, go from the oldest to the newest, so that GitHub shows 1.9.0 as latest. After
1.9.0, an older version needs `--latest=false`.

Each version is built in the agent's session, from the commit that carries it on `main`, and
handed to you as a folder of files. One `RELEASE-GUIDE.md` holds every command below with its
commits and file names. The files are not in the repository. If you no longer have them, the
runbook [release-local.md](../06-runbooks/release-local.md) builds them again from the commit
that [`release-history.txt`](../../tests/conformance/golden/release-history.txt) lists for
each version.

Two things you did on 2026-12-21, and one to leave as it is:

- The repository carries its new name, `tunisia-open-data-mcp`, with a description. You
  renamed it; the agent's own request to change a repository setting had been refused that
  day. Every link in the documents points at the new address, and GitHub redirects the old
  one for web links and for git. In an existing clone,
  `git remote set-url origin https://github.com/aymenbelarbi/tunisia-open-data-mcp.git`
  points it at the new address (not run here). The About box has no topics yet; `mcp`,
  `model-context-protocol`, `mcp-server`, `open-data`, `tunisia`, `ckan` and `rust` would fit.
- The repository is public. The agent read `private: false` from GitHub's API that day, and
  then searched every commit reachable from any branch, 1,073 of them, for ten kinds of
  credential pattern. It found none. That is a pattern search and not a full secret scan.
- Leave the release workflow disabled until the tags are pushed and the page exists. The agent
  disabled `.github/workflows/release.yml` in the repository's Actions settings on
  2026-12-21, because it starts when a `v*` tag is pushed and the tags of the earlier
  versions must not build a release.

Then publish:

1. In each of the ten folders of handed-over files, check them. The command prints `OK` for
   each file:

   ```sh
   sha256sum -c --ignore-missing SHA256SUMS      # Linux
   shasum -a 256 -c --ignore-missing SHA256SUMS  # macOS
   ```

2. From a clone with ordinary git access, run the commands of `RELEASE-GUIDE.md` in order: fetch
   `main`, create one annotated tag for each of the twenty-eight versions on the commit that
   [`release-history.txt`](../../tests/conformance/golden/release-history.txt) lists for it
   (`v0.1.0` to `v0.17.0`, then `v1.0.0`, `v1.1.0`, `v1.2.0`, `v1.2.1`, `v1.3.0`, `v1.4.0`, `v1.5.0`, `v1.6.0`, `v1.7.0` and `v1.9.0`),
   push the tags, then create the release pages of the last ten, each with the files of its
   folder.

Only 1.0.0, 1.1.0, 1.2.0, 1.2.1, 1.3.0, 1.4.0, 1.5.0, 1.6.0, 1.7.0 and 1.9.0 get a release page. The earlier versions were never published: each gets a tag,
so that its source stays reachable under the number the changelog gives it
([ADR-0016](../05-architecture/decisions/ADR-0016-project-name-and-release-numbering.md)).

A tag is permanent: never move it. The runbook's
[Publishing](../06-runbooks/release-local.md#publishing) section explains why and gives the
same commands in general form.

What a release holds, and what it lacks, is in its `release-manifest.txt` and in the
runbook's section
[What this route produces, and what it does not](../06-runbooks/release-local.md#what-this-route-produces-and-what-it-does-not).
The local route produces no build-provenance attestation and no container image.

Version 1.0.0 is the first version you publish, so read the migration notes at the top of the
0.11.0 and 0.12.0 sections of [`CHANGELOG.md`](../../CHANGELOG.md) first: later sections do
not repeat them.

A public repository with a published page also allows three install routes that are not
written today: a `cargo install --locked --git` line in the README, `cargo binstall` metadata
and a Homebrew tap (#451, item MCP-16).

Once the pages exist, the agent updates the release status block in the README and the
runbook, and later versions are published the same way. To let a later tag build a release on
GitHub, turn the workflow back on with `gh workflow enable release.yml` (not run here).

From #55, from #68 (item 7, the tag route, and the comment of 2026-12-19 asking to publish the
versions then numbered 1.6.0 and 1.7.0), and from #483, #485, #508, #515, #522, #531 and #618.

### OA-40 List the servers in the MCP Registry

List the bundled programs in the MCP Registry, if you want clients to find them there. From
0.15.0, the release route writes one `server.json` for each bundled program
and checks it offline against a copy of the registry's schema
([BUNDLES.md](../04-ops-reference/BUNDLES.md#the-mcp-registry-entry)). Nothing has been sent
to the registry, and whether it accepts these files has not been tried.

Listing needs three things that only you have or decide: a published release (OA-01), your
sign-in to the registry, and the namespace. The repository is public since 2026-12-21, which
the registry also needs. The files use `io.github.aymenbelarbi`, which the
registry verifies by your GitHub sign-in. The steps are in
[RELEASE.md](../04-ops-reference/RELEASE.md#the-mcp-registry).

From #189.

### OA-44 Upload the launch film to GitHub so the README plays it

Upload `docs/assets/launch/tunisia-open-data-mcp-launch.mp4` to GitHub from a browser, so
that the README can show a player in place of the linked cover. Until then the cover opens
the film in the browser's own player, from a copy of the committed file on a third-party
CDN. GitHub's documentation says an MP4 of up to 10 MB can be attached to an issue, a pull
request or a comment in the browser; the film is 6.6 MB. The agent's session has no browser
signed in to GitHub.

1. Open any issue of the repository and drag the MP4 into the comment box. GitHub replaces
   it with an address under `github.com/user-attachments/`. Copy the address; the comment
   need not be posted.
2. In `README.md`, put that address on a line of its own between the two `launch-film`
   markers, in place of the linked cover.
3. Look at the README on GitHub. A README that carries such an address is reported to show a
   player; this was not tried here. If it shows a bare link instead, restore the cover.

[`LAUNCH-FILM.md`](../07-reference/LAUNCH-FILM.md#how-the-readme-shows-it) says what was
checked.

From #489.

## Change repository settings

### OA-03 Turn on Dependabot alerts and check private vulnerability reporting

In Settings, Code security, turn on Dependabot alerts and Dependabot security updates. On
2026-11-27 the API reported both disabled. The agent's session could not read their state on
2026-12-20.

On the same page, confirm whether private vulnerability reporting is on.
[`SECURITY.md`](../../SECURITY.md) sends reporters to GitHub Security Advisories, so a
reporter needs it.

Dependabot's version-update pull requests already arrive, configured by
[`.github/dependabot.yml`](../../.github/dependabot.yml). Alerts and security updates are
separate settings.

Once done, record the date here. Nothing in the repository changes.

From #68, item 4.

### OA-04 Delete eight leftover branches

Delete the eight branches below. The agent's session is refused when it deletes a branch.
GitHub's comparison with `main` on 2026-12-20 gave the middle column.

| Branch | Compared with `main` | Why it is safe to delete |
|---|---|---|
| `tmp-ref-probe` | 0 commits ahead, 273 behind | It holds nothing `main` lacks |
| `history/pre-2026-08-17` | 0 commits ahead, 273 behind | It holds nothing `main` lacks |
| `claude/new-project-planning-pj5hei` | 0 commits ahead, 59 behind | It holds nothing `main` lacks |
| `dependabot/github_actions/actions/checkout-7` | 1 commit ahead | Its pull request #444 was merged by squash, so `main` has the change under another commit |
| `dependabot/cargo/scraper-0.29.0` | 1 commit ahead | Its pull request #91 is closed; the branch holds only that proposed bump |
| `dependabot/github_actions/actions/attest-build-provenance-4` | 1 commit ahead | Its pull request #85 is closed; the branch holds only that proposed bump |
| `dependabot/github_actions/docker/login-action-4` | 1 commit ahead | Its pull request #86 is closed; the branch holds only that proposed bump |
| `dependabot/github_actions/dtolnay/rust-toolchain-1.120` | 1 commit ahead | Its pull request #87 is closed; the branch holds only that proposed bump |

1. Confirm the first three still hold nothing unique. Each command prints `ancestor`:

   ```sh
   git fetch origin
   git merge-base --is-ancestor origin/tmp-ref-probe origin/main && echo ancestor
   git merge-base --is-ancestor origin/history/pre-2026-08-17 origin/main && echo ancestor
   git merge-base --is-ancestor origin/claude/new-project-planning-pj5hei origin/main && echo ancestor
   ```

2. Delete all eight:

   ```sh
   git push origin --delete tmp-ref-probe history/pre-2026-08-17 \
     claude/new-project-planning-pj5hei \
     dependabot/github_actions/actions/checkout-7 \
     dependabot/cargo/scraper-0.29.0 \
     dependabot/github_actions/actions/attest-build-provenance-4 \
     dependabot/github_actions/docker/login-action-4 \
     dependabot/github_actions/dtolnay/rust-toolchain-1.120
   ```

The agent's working branch, `claude/focused-ramanujan-clqlul`, stays: it is where each
change is prepared before it merges.

From #68, item 6, and a check of the branch list on 2026-12-20.

## Write to the publishers

Start these letters early: a publisher may take months to answer, or never answer.

### OA-05 Ask publishers in writing for their reuse terms

Send a written request, in your name, to each publisher whose reuse terms are missing,
placeholder or ambiguous. The answers feed the legal review in
[OA-07](#oa-07-qualified-review-of-each-sources-reuse-terms-then-the-instruments-table).

The repository records what each publisher states in the
[reuse-conditions register](../07-reference/reuse-conditions-register.md). Every entry is
`unreviewed`, and no entry was read from a live portal. #169 found these gaps:

| Publisher | What the repository holds |
|---|---|
| Environment ministry | The page that links its workbooks states no licence; its footer reads "Tous droits reserves" |
| Transport portal | The sample record carries the placeholder licence `other-at` with no licence URL |
| Culture portal (openculture) | All 330 records link `http://fr.data.gov.tn/38-les-licences.htm`, a page of the national portal's old site that was not read. A sample record carries the placeholder `other-open` with no text |
| INS | The conditions on the institute's main site allow reuse with attribution (read 2026-12-19); whether they cover the data portal is not established |
| Municipal and procurement hosts on the resource allowlist | Terms unknown |
| Finance ministry, energy ministry and agriculture observatory (publishers of files) | No terms found on 2026-12-27 |

1. List the questions per source: which licence covers the files and records served,
   whether a tool that returns excerpts may reuse them, what attribution is required, and
   whether the INS terms cover the data portal. State no legal conclusion in the request.
2. Have a qualified lawyer approve the wording before sending.
3. Find each publisher's official contact route. For the CKAN portals the national portal's
   operator may be the right route.
4. Send each request and record the date, the office written to, the channel and a copy of
   the text where the register entry can point to it. Commit no personal contact detail and
   no credential.
5. Record each answer, or a dated absence of answer, with the register entry. The entry stays
   `unreviewed` until the lawyer concludes.
6. Set a date to ask again where no answer came, and decide whether you accept a permanent
   `unreviewed` status for those sources.

Accept one risk before sending: a refusal or a restrictive answer can be worse than silence.

Once answers arrive, the agent updates the register entries in
[`reuse-conditions.json`](../../crates/tn-mcp-common/data/reuse-conditions.json) and writes a
short findings note for the lawyer.

From #169.

### OA-06 Report the broken `*.data.gov.tn` certificate chain

Report the broken certificate chain to the national portal's operator and record the date.
[`SECURITY.md`](../../SECURITY.md) and
[`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md) name the address.

The server presents the wrong intermediate certificate, so the chain cannot build. On
2026-12-11 and again on 2026-12-21 it was still broken for `catalog.data.gov.tn`, `registre.data.gov.tn` and
`opendata.interieur.gov.tn`. The servers work around it by pinning the correct intermediate
as an extra trust anchor; certificate verification is never turned off.

Once the operator fixes the chain, the live drift run prints `chain complete: yes` for the
host, and the agent can remove the pin for it.

From #68, item 25.

### OA-47 Report the glyph-width defect to the authors of `pdf-extract`

`pdf-extract` 0.12.1, and its main branch on 2026-12-28, drop the glyph widths a PDF writes as
a range. The servers correct this themselves (`crates/tn-tabular/src/pdf_widths.rs`), so nothing
waits on the report except removing that file. The agent does not write to outside projects.
Open an issue at <https://github.com/jrmuizel/pdf-extract/issues> with this text, or change it:

> **Glyph widths given as a range in `/W` are ignored**
>
> In `PdfCIDFont::new` (0.12.1, src/lib.rs), the branch for the form `c_first c_last w` reads
> `w[i]` for all three values:
>
> ```rust
> let c_first = w[i].as_i64().expect("first should be num");
> let c_last = w[i].as_i64().expect("last should be num");
> let c_width = as_num(&w[i]);
> for id in c_first..c_last {
> ```
>
> The range is empty, so each of its glyphs keeps the default width, and `PlainTextOutput` no
> longer sees the gap before the next column. Expected: `w[i + 1]` for the last code, `w[i + 2]`
> for the width, and `c_first..=c_last`, because the range includes its last code (ISO 32000-1,
> 9.7.4.3).

From #615.

### OA-57 Ask five bodies for boundaries, lists and written terms

The geographic tools draw delegations with the World Bank's outlines, because no Tunisian body publishes its own as
data ([ADR-0038](../05-architecture/decisions/ADR-0038-boundaries-of-delegations.md)). Five letters can change that:

| Write to | Ask for |
|---|---|
| The statistics institute | The boundary layers of the census of 2024, with their reference system, date and terms. Its map viewer serves drawings only. Ask as well whether its conditions of use cover the census workbooks |
| The World Bank, `data@worldbankgroup.org` | From which source and of what date its Tunisian delegations come, since their codes equal those of another set |
| The ministry in charge of local affairs | Whether its list of 350 municipalities is current and under which terms it can be reused; the record says only "Public" |
| The election authority | Written terms for the coordinates of voting centres |
| The railway company | Written terms for the coordinates of stations |

Follow the steps of [OA-05](#oa-05-ask-publishers-in-writing-for-their-reuse-terms): a lawyer reads the wording first,
and the date, the office and the answer are recorded in the
[reuse-conditions register](../07-reference/reuse-conditions-register.md).

Once the institute sends outlines, the agent replaces the recorded file by the steps of
[`geo-data.md`](../06-runbooks/geo-data.md#take-a-new-edition) and marks their source `national`.

From #680, #682, #728 and #731.

### OA-63 Tell the agriculture catalogue that its certificate has run out

The certificate of `catalog.agridata.tn` ran out on 2026-12-26 at 07:18 UTC. Every program that checks certificates, browsers
and these servers alike, refuses the site since then. The operator may not know.

1. See whether it is still so:

   ```sh
   echo | openssl s_client -connect catalog.agridata.tn:443 -servername catalog.agridata.tn 2>/dev/null | openssl x509 -noout -enddate
   ```

2. If the date is in the past, write to the ministry of agriculture, whose portal is [agridata.tn](http://www.agridata.tn). Two sentences are
   enough: the certificate of `catalog.agridata.tn` ran out on 2026-12-26, and programs can read the catalogue again once it is
   renewed.
3. When it is renewed, reopen #820 and tell the agent. #820 has the four steps that move the catalogue to its open pages. The
   weekly table of the job `reach` shows the renewal by itself: the word `CERT_HAS_EXPIRED` disappears from the row.

From #820.

## Get a qualified legal review

Each item here needs a qualified lawyer. The repository draws no legal conclusion anywhere,
and the agent cannot supply one. A review counts only when it is signed and dated in the
repository.

### OA-07 Qualified review of each source's reuse terms, then the instruments table

A qualified lawyer gives a signed written opinion on what each source's terms permit for a
tool that returns, combines and caches the data and might later offer paid access. The
opinion covers the national portal, agridata, transport, openculture, INS, the Interior
ministry and the Environment ministry, and states permitted and prohibited uses, attribution
wording, rules for combining sources, and open questions. The lawyer and you, as product
owner, also decide which languages notices appear in and whether publisher text is shown
verbatim.

What the repository does today is an engineering posture, decided under your delegation in
[ADR-0004](../05-architecture/decisions/ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md):
each result relays the source's own stated terms verbatim, in the published language, with
where and when they were read; no code decides what is permitted; and the README's Licence
section says it is not legal advice and that no qualified lawyer has reviewed it.

The inputs for the lawyer exist: the
[reuse-conditions register](../07-reference/reuse-conditions-register.md), the product
definition in
[ADR-0001](../05-architecture/decisions/ADR-0001-product-boundary-and-operating-modes.md),
and the answers from [OA-05](#oa-05-ask-publishers-in-writing-for-their-reuse-terms). #183
lists legal instruments found in public texts by a non-lawyer, as a starting point only.

1. Send the lawyer the register, the product definition, a plain description of what the
   tools do with data (return, combine, cache) and the publishers' answers.
2. Ask the questions above, per source.
3. Record the signed opinion and its date in the repository.
4. With the lawyer, agree the layout of a table of governing instruments: the instrument,
   what it says in the lawyer's words, the sources it concerns, the date reviewed, the
   reviewer's role, and "not established" where the lawyer could not conclude.
5. The lawyer approves the table text before it is merged.

Once the opinion is in, the agent marks the register entries that the lawyer cleared, adds
the instruments table under `docs/`, adds the not-legal-advice notice and a link to it in the
README's Licence section, and adds a check to `scripts/check-docs.sh` that the link and each
row's review date are present. Any future paid offering also waits on this opinion
([ADR-0008](../05-architecture/decisions/ADR-0008-tenancy-entitlements-and-metering.md)).

From #118 and #183.

### OA-08 Qualified review of personal data in relayed rows

A lawyer qualified in Tunisian law, with the Data Steward, decides how the servers handle
portal rows that may identify people, for each role: the software author, a hosted operator
and an end user.

Today the servers relay rows as the portal published them, with no filter, no enrichment and
no joining of person-level data. That is the engineering posture decided under your
delegation in
[ADR-0013](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md).
It states a position for the software author only. The dated
[register of datasets and columns](../07-reference/PERSONAL-DATA-REGISTER-2026-12-18.md)
that may hold person-level data is the factual input; it was built from recorded fixtures
only and says what it did not examine.

1. Send the lawyer the questions listed in
   [ADR-0013, What stays open](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md#what-stays-open):
   whether relaying rows that identify natural persons is processing, who is responsible in
   each role, whether sending rows to a model provider abroad is a transfer, and which
   obligations on purpose, minimisation, retention and data-subject rights apply. Their
   status there is "not yet sent to counsel".
2. Send the register with them.
3. Ask the lawyer and the Data Steward to choose among the options #146 records, without a
   preferred answer: relay as published with a documented posture; omit or mask designated
   columns at one central point; exclude datasets or sources; or aggregate, which changes
   source values.

If the review names datasets or columns to omit or mask, the agent builds the single hook
of #231 in the row-assembly path, with a caveat naming what was removed and a conformance
test over every row-returning tool. If the review asks for no filtering, that is recorded
and no hook is built.

From #146 and #231.

### OA-09 Qualified review of two questions from the security documents

A qualified lawyer answers two questions that the security documents leave open:

1. Whether the peer addresses and token labels in the remote-mode security log are personal
   data under the applicable law. The
   [data-handling page](../04-ops-reference/DATA-HANDLING.md#flagged-for-review) makes no
   legal statement.
2. Whether a notification duty applies after a token is compromised. The incident runbook
   [incident-response.md](../06-runbooks/incident-response.md) makes no legal statement.

#68 notes that both belong with the review in
[OA-07](#oa-07-qualified-review-of-each-sources-reuse-terms-then-the-instruments-table), so
one engagement can cover them.

Once answered, the agent records the answers in the data-handling page and the runbook.

From #68 (comment of 2026-12-19, from #226 and #227).

### OA-10 Qualified review of the table preview's third-party notices

A qualified reviewer says whether the notices shipped with the table preview are
sufficient. The page embeds `app-with-deps.js` of `@modelcontextprotocol/ext-apps` 2.2.0,
which also holds code from other packages.
[`THIRD-PARTY-NOTICES.txt`](../../crates/tn-ckan-server/widget/THIRD-PARTY-NOTICES.txt) lists
those packages and the licences they declare, and ships in the release archive and in each
bundle since 0.14.0.

Once reviewed, the agent records the outcome and date beside the notices, or changes them as
the reviewer asks.

From #68 (comment of 2026-12-19, from #445).

### OA-11 Qualified review of the legally current delegation count

A qualified reviewer says which count of delegations is the current legal one. Three figures
are published:

| Count | Where |
|---|---|
| 264 | One list of the Interior ministry's portal; the code list of the statistics institute before the census of 2024 |
| 274 | Another page of the same portal |
| 279 | The census of 2024 |

Seven decrees of 2015 to 2020, each amending decree 96-543 of 1 April 1996, create the 15
delegations between the first figure and the last. They were read in the official gazette on
2026-12-25, and
[`divisions-notes.tsv`](../../crates/tn-geo/data/divisions-notes.tsv) gives the number, date
and page of each. What a lawyer has to say is whether a decree since then changed the list.

The geographic tools use the census list and name the edition in each answer
([ADR-0031](../05-architecture/decisions/ADR-0031-administrative-levels-and-editions.md)). They
call no figure the legal one.

Once answered, the agent records the answer in the [crosswalk](../07-reference/crosswalk.md)
entry and in ADR-0031.

From #68 (comment of 2026-12-19, from #359), #668 and #729.

### OA-58 Qualified review of the questions on geographic data

A lawyer qualified in Tunisian law answers the questions on
[the page that lists them](../07-reference/GEO-LEGAL-QUESTIONS.md), each with the text it turns on. Three of them decide
something in the product today:

1. whether the World Bank's licence is enough for the outlines of delegations, whose codes equal those of a set with
   stricter terms;
2. whether publishing maps or boundaries of Tunisia needs an agreement or a filing;
3. whether a coordinate in a request is personal data.

It can be one engagement with [OA-07](#oa-07-qualified-review-of-each-sources-reuse-terms-then-the-instruments-table).
Send the page, [ADR-0037](../05-architecture/decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md) and
ADR-0038, and ask for a signed and dated opinion.

Once the opinion is in, the agent records it beside each question. If the first answer is no, the outlines leave the
next release, and the tools that need them say so.

From #680, #681 and #682.

## Decide

These are product decisions. Where an issue recorded options, they are given with what each
costs; where it recorded a recommendation, it is named as the issue's.

### OA-12 Set a response-size budget per tool

Set, per tool, how many bytes and estimated tokens a result should target. The measurement
the budget starts from exists:
[RESPONSE-SIZES.md](../04-ops-reference/RESPONSE-SIZES.md) gives each tool's result size on
the recorded fixtures, split by envelope part, and states it sets no budget.

The rest of #121 is decided in
[ADR-0006](../05-architecture/decisions/ADR-0006-result-paging-completeness-and-failure-semantics.md):
results are delivered inline, by offset paging and through the `search` and `fetch` pair;
the duplicated `warnings` and the text mirror stay; and the 1 MiB refusal is the only
enforced bound today. #121 asks you to set the numbers from that measurement.

A lower budget may refuse results that clients use today, because a result over a bound is
refused, never cut silently.

Once you give the numbers, the agent commits them as a machine-readable budget file, names
it in ADR-0006, and adds the size-regression test that reads it.

From #121, and the response-size half of item 15 in #68. The per-call deadline, the other
half, is decided: 600 seconds
([ADR-0012](../05-architecture/decisions/ADR-0012-performance-objectives-and-benchmarking.md)).

### OA-13 Accept or change the threat model's two residual risks

Accept, or change, the two residual risks that the
[threat model](THREAT-MODEL.md) states: prompt injection through portal text, and what a
holder of a valid token can do. The threat model says both wait for that decision.

Once you decide, the agent records your answer and date in the threat model. Its sign-off
by the Security Owner is
[OA-32](#oa-32-security-owner-signs-off-the-threat-model-and-the-data-handling-page).

From #68 (comment of 2026-12-19, from #225).

### OA-14 Set the triage timeline promised in `SECURITY.md`

Decide what [`SECURITY.md`](../../SECURITY.md) promises a vulnerability reporter. Today it
says to expect an acknowledgement within a few working days, and gives no triage timeline.

Once you decide, the agent writes the timeline into `SECURITY.md`.

From #68 (comment of 2026-12-19, from #227).

### OA-15 Decide whether Windows is a supported platform

Decide whether Windows is a supported platform for version 1. If it is, name who owns the
Windows test leg. Today there is no pre-built Windows archive: the [README](../../README.md)
tells Windows users to build from source. It names no Windows build prerequisites; those are
written once Windows is decided (#451, item DOC-03).

The parser worker's memory reader has run on Linux only; its Windows reader follows the
documented output of `tasklist` and is unverified
([parser-worker.md](../05-architecture/parser-worker.md)). If Windows is supported, the
worker tests in [OA-36](#oa-36-run-the-parser-worker-tests-on-macos-and-windows) become a
release requirement.

Known since 2026-12-21: the programs of that day compile for Windows with warnings denied, and
link, on the Linux build machine. None has been started on Windows
([Platforms](COMPATIBILITY.md#platforms)).

Once you decide, the agent records it in [COMPATIBILITY.md](COMPATIBILITY.md) and the README.

From #68, item 10.

### OA-18 Decide agridata coverage for four subjects

For four subjects on the agriculture portal, decide whether to build a shortcut, route the
subject to the generic tools, or refuse it with a measured reason, following
[resource-map.md](../06-runbooks/resource-map.md).

The survey of 2026-08-03
([`agridata_datastore_schemas.json`](../../fixtures/ckan/agridata_datastore_schemas.json))
counted the resources no shortcut reaches by title words. Every one is still reachable
through `search_tunisian_open_data` with `portal: agridata`, then `query_tabular_dataset`.

| Subject | Resources | Reached by no shortcut | Options #92 records |
|---|---|---|---|
| Rainfall summaries | 15 | all 15 | Add `text:pluviometrie OR text:precipitation` to a subject; give them a shortcut of their own; or leave them to the generic search and say so in the climate tools' descriptions |
| Irrigated perimeters | 32 | 27 | Add `text:perimetre` to the water subject, or not |
| Development groups (GDA) | 18 | 16 | Treat them like the SMSA cooperatives if the shape is the same |
| Hill lakes and dams | 21 | 8 | Add `text:lac` only after measuring it, because it is broad |

Re-run the survey first: the counts are from 2026-08-03, and the fixture's provenance note
says it went through an intercepting proxy. The survey reads the live portal, so it needs
the same access as the items in [Run or allow live portal checks](#run-or-allow-live-portal-checks).

Once you decide, the agent changes the search terms or descriptions in
`crates/tn-ckan-server/src/agri.rs` and `climate.rs` and records the measurement.

From #92.

### OA-19 Choose the guides' languages and appoint an Arabic reviewer

Decide who the user guides are written for and in which languages, in which order, and
appoint a fluent Arabic speaker to review Arabic text.

The primary consumer is decided: an AI assistant acting for a person
([ADR-0001](../05-architecture/decisions/ADR-0001-product-boundary-and-operating-modes.md),
decision 1). How the servers treat language is decided in
[ADR-0003](../05-architecture/decisions/ADR-0003-multilingual-text-and-tunisian-reference-data.md),
which also records that only you can assign an Arabic reviewer. The reader-language order of
the documentation is still open. All documentation is in English today, including the
[user guide](../04-ops-reference/USER-GUIDE.md) and the
[glossary](../07-reference/glossary.md), which defines the interface's own vocabulary in
English only.

#191 asks for, once you decide:

1. A user guide in each language you choose, written or reviewed by a fluent speaker;
   machine translation alone does not count.
2. A glossary of the project's terms in French, Arabic and English.
3. A gallery of prompts and answers recorded by a script, each dated. Recording sends prompts
   to a model, so it needs the model access and budget of
   [OA-39](#oa-39-choose-models-and-a-budget-for-the-model-evaluation).
4. Links to all of them from the first screen of the README.

Once you decide, the agent writes the decision into a decision record and drafts the guides
and the glossary for the reviewer.

From #191, and item 28 of #68.

### OA-21 Steps for the workflows on GitHub Actions

GitHub started jobs for this repository again on 2026-12-21, the day it became public
([history](../06-runbooks/after-pushing.md#history-of-runner-availability)). Releases are
still built locally by your decision of 2026-12-13
([RELEASE.md](../04-ops-reference/RELEASE.md)), and the release workflow is disabled. These
steps wait on you:

1. Check the plan and billing: which plan the account is on, which repositories used the
   Actions allowance of September 2026, and whether a spending limit or a payment problem
   is in place. #68 recorded that the audit computed this repository's use at about $4.91
   of $12 before runners stopped on 2026-09-14.
2. Turn on email for failed scheduled runs: Settings, Notifications, Actions. The Security
   scan once failed for seven weeks unanswered.
3. Choose the CI matrix: macOS and Windows on every push, or nightly and on every release.
   #68 recorded that the second cuts about 85% of CI cost.
4. Decide whether a release publishes the container image, and where. It can be built and pushed
   by hand with `scripts/build-image.sh`
   ([RELEASE.md](../04-ops-reference/RELEASE.md#the-container-image)). None has been published, so
   everyone who follows a hosting guide builds it.
5. On the first real run of the release workflow, check that the attestations are created
   with `gh attestation verify`, then move the SBOM attestation from `actions/attest-sbom` to
   `actions/attest`, as [RELEASE.md](../04-ops-reference/RELEASE.md#action-versions) says.
   No runner has executed the workflow with its current action versions.
6. Decide whether the transport count continues from 10. `portal-drift.yml` keeps its count
   of failed weeks in the newest issue labelled `portal-unreachable`, #628, where the transport
   hosts count from 2026-12-28. The count of 10 is in #66. To continue it, set `since` and `runs`
   of the host in the state of #628 as the
   [runbook](../06-runbooks/incident-response.md#upstream-outage) says
   ([OA-22](#oa-22-ask-the-transport-portals-contact-about-the-outage)).

The publish and image jobs of `.github/workflows/release.yml` have never run, so their first
run is also their first test. A dry run with `publish` left off exercises the build without
minting a release.

From #55, items 2, 3, 9 and 11 of #68, and the #68 comment of 2026-12-19 from #438.

### OA-61 Say which release carries the geography program

On 2026-12-29 you said that the version is decided later. Everything is under *Unreleased* in
[`CHANGELOG.md`](../../CHANGELOG.md), and no document names a number.

Two questions are open:

1. **Which release.** Nothing that worked is refused, removed or renamed, so the policy asks for a minor version, the next
   after 1.9.0. A major version is allowed too, if you want the number to mark the new program.
   [The table of every change](COMPATIBILITY.md#everything-the-geography-work-changes-for-a-caller-767) is the basis.
2. **The stricter forms.** Two changes would refuse calls that work today: a radius above 1,000 km, and the name of another
   portal given to a program that serves one. They ship in a major version, or never. Recommended: with the next major
   version, whenever that is.

Write the answer on #767. The agent then cuts the release by [RELEASE.md](../04-ops-reference/RELEASE.md), and publishing it
stays with you, as for the others ([OA-01](#oa-01-publish-versions-100-to-190-the-first-public-releases)).

From #767.

## Run or allow live portal checks

Each item here sends requests to live government portals. The project's tests never do that
by default: live suites are opt-in, behind the `live-tests` feature and `#[ignore]`
([CONTRIBUTING.md](../../CONTRIBUTING.md#running-a-live-suite)), and recording a fixture is
opt-in too ([Recording fixtures](../../CONTRIBUTING.md#recording-fixtures-opt-in)). Each needs
you, or a person you choose, on a network that reaches the portals, or your permission for
the agent to make the requests. Every request is read-only and keeps certificate
verification on.

### OA-22 Ask the transport portal's contact about the outage

`catalogue-data.transport.tn` last answered on 2026-10-05. On 2027-01-01 it gave no answer to a probe
in Tunis either, so it is down and does not only refuse foreign addresses
([REVERIFY-2027-01-01](../07-reference/REVERIFY-2027-01-01.md) § 4). Write to the contact whose address
[KNOWN-LIMITATIONS.md](../04-ops-reference/KNOWN-LIMITATIONS.md#mcp-04-transport--unreachable-since-2026-10-12)
gives, and record the date and the answer.

Until the portal answers, `find_transport_stops` and `find_taxi_lines` fail with `portal_unavailable`,
and the pinned transport resources and figures stay unverified since 2026-10-05. Once it does, the agent
re-verifies the transport tools. `python3 scripts/probe-from-tunisia.py` asks it from Tunis again.

From #66, and item 24 of #68.

### OA-23 Renew two recorded portal fixtures and set what may run on a schedule

The leaf certificate in
[`agridata-chain-2026-08-15.pem`](../../fixtures/tls/agridata-chain-2026-08-15.pem) expired
on 2026-12-26, and the portal had not renewed its certificate on 2027-01-01. The offline verifier uses a fixed
recorded time, so the gate does not fail, but the fixture matches no chain the portal can serve
once it renews.

1. Re-record the agriculture portal's certificate chain once it serves a new one. Keep the old
   file as a labelled historical case if tests still use it.
2. Record what the Interior ministry's portal answers for an unknown slug: on 2026-08-17 it
   redirected to a home page with 58 `/pages/` markers, while the only soft-404 fixture,
   [`interieur-soft-404-2026-08-15.html`](../../crates/tn-html-crawl/fixtures/interieur-soft-404-2026-08-15.html),
   holds 79. The soft-404 test runs on that older page.
3. Decide what may run on a schedule. #277 proposes one TLS handshake per host and one
   reachability probe per plaintext portal, with no load ladder; the rate-tolerance ladder
   stays manual, as the header of
   [`portal-characterisation.yml`](../../.github/workflows/portal-characterisation.yml) says.
4. Set two thresholds: how old the newest characterisation fixture may get, and how close to
   expiry a committed fixture's leaf may come, before a check fails.

With the new recordings, the agent adds a loopback test that follows the redirect and refuses
the page as a soft 404, and the checks that use your thresholds.

From #277.

### OA-24 Survey validators, ranges and update cadence per source

Run a dated, read-only survey of each source and file host: which of `ETag`,
`Last-Modified` and `Content-Length` it sends, whether it accepts a `Range` request and a
conditional request, how the CKAN `metadata_modified` filter and the DCAT export paging
behave, and how often the data changes. Choose how long the cadence is sampled.

The only recorded observation is from 2026-08-17: all seven Environment workbooks reported
one identical `Last-Modified`, read as a deploy stamp. No code sends a conditional request,
so a cache refresh downloads the whole file again.

The result is a dated section in `docs/07-reference/`, one row per source and host, each
marked verified or not reachable, with the command that produced it. It is the evidence the
retrieval-mode and refresh decisions need.

From #200.

### OA-25 Inventory the Tunisian reference registries

Retrieve each candidate reference registry and code list, record its authority, URL, legal
basis and licence as stated, format, last-update signal and retrieval date, and mark any
host that cannot be reached as not established. Candidates in #223: the INS geographic code,
the NAT and CTP classifications, the finance ministry's budget nomenclature, the business
register and tax identifier, the procurement platform and regulator, the official gazette,
postal codes and the organisation and group lists the portals pass through.

The repository owns one reference list, the 24 governorates.
[ADR-0003](../05-architecture/decisions/ADR-0003-multilingual-text-and-tunisian-reference-data.md)
adopts no other registry until this inventory exists.

After the retrieval, two people act: the Data Steward reviews the adopt-or-skip
recommendations, and a qualified lawyer reviews every candidate that involves company or
person identifiers.

From #223.

### OA-26 Record real portal files in Arabic encodings and local workbook layouts

Record a small set of real portal files: a visual-order Arabic PDF, Windows-1256, CP850 and
semicolon CSVs, a TSV, a workbook with a hidden sheet, merged cells, multi-row and year
headers, grouped thousands, percent cells and text-typed numbers. Record each file's source,
date, licence status and what was anonymised.

The workbook and CSV misreadings #269 names, such as merged cells, a hidden first sheet,
year headers, semicolon files and Windows-1256 text, are tested on fixtures built in the
test source ([`layouts.rs`](../../crates/tn-tabular/tests/layouts.rs),
[`delimited.rs`](../../crates/tn-tabular/tests/delimited.rs)). No real portal file of these
shapes is recorded.

Where a source's terms are unclear, a qualified lawyer confirms the file may be
redistributed; otherwise a minimal synthetic stand-in, marked synthetic, takes its place.

With the files, the agent adds one named end-to-end test per file and seeds the fuzz targets
from them ([`seed-corpus.sh`](../../fuzz/seed-corpus.sh)).

From #269.

### OA-27 Record one monthly INS indicator

Record one monthly indicator and its borders from the live statistics portal into
`fixtures/ins`. The monthly fixtures there are hand-built
([fixtures/ins/README.md](../../fixtures/ins/README.md)). If the portal serves no monthly
indicator, the agent can remove the monthly code path.

From #68 (comment of 2026-12-19, from #263).

### OA-28 Measure the climate paging ceiling

You and the Data Steward measure the paging ceiling against the live agriculture portal,
and confirm or change it. `get_climate_observations` reads at most 5 pages of 2,000 rows
for an old window; the figure is stated in the tool description,
[TOOL-REFERENCE.md](../04-ops-reference/TOOL-REFERENCE.md) and the
[agridata specification](../02-server-specs/MCP-02-agridata-tn-2.md), which calls it
provisional. It has not been measured against the portal.

From #68 (comment of 2026-12-19, from #188).

### OA-29 Record current culture and statistics portal fixtures

Record current-version fixtures from the culture portal and the statistics portal, to
replace the hand-built ones; each hand-built fixture says so in its name. The commands are
in [CONTRIBUTING.md](../../CONTRIBUTING.md#recording-fixtures-opt-in).

From #68 (comment of 2026-12-19, from #276).

### OA-30 Record answers for the tools the performance harness cannot measure

Record answers for the tools that have no recorded fixture, so the offline harness can
measure them: the `find_*` tools, the climate tools, `list_organizations`,
`get_resource_schema`, `query_tabular_dataset` and the file readers at tool level.
[PERFORMANCE.md](../04-ops-reference/PERFORMANCE.md#tools-the-harness-cannot-drive) lists each
unmeasured tool and why.

From #68 (comment of 2026-12-19, from #147 and #241).

### OA-31 List the live resources readable only as XLS or PDF

Pass over the live catalogue and list the datasets whose data exists only as legacy XLS or
PDF, which only the parser worker reads. The national catalogue lists 492 XLS and 419 PDF
resources (counted 2026-08-01); the recorded fixtures cannot say which have no other format
([parser-worker.md](../05-architecture/parser-worker.md)).

From #68 (comment of 2026-12-19, from #370).

### OA-45 Run one request to the statistics portal from Tunisia

Abroad, `dataportal.ins.tn` has refused or ignored every request since 2026-12-11. On 2027-01-01 its web
pages answered 200 to a probe in Tunis
([REVERIFY-2027-01-01](../07-reference/REVERIFY-2027-01-01.md) § 1). Its data come by POST, which that probe cannot send, so
whether `tn-ins-mcp` works in Tunisia is not known.

1. Run this on a computer in Tunisia. It prints `Status="Success"` if the portal serves its data there,
   and `Status="IncorrectRequest"` if it does not:

   ```sh
   curl -s -X POST -H 'Content-Type: text/xml; charset=UTF-8' \
     --data '<QueryMessage></QueryMessage>' \
     http://dataportal.ins.tn/WebApi/GetStructure | head -c 200
   ```

2. If it refuses there too, tell INS. The institute's own site linked to the portal and
   to six of its pages on 2026-12-21.

Until the portal answers, `list_ins_cubes`, `describe_ins_cube`, `search` and `fetch` answer
from the catalogue recorded on 2026-08-02 and say so
([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)). Indicator
search and observations fail. When the portal answers again, record the catalogue again as
that record's point 5 describes. Then probe the forms the INS specification lists as
[not verified](../02-server-specs/MCP-03-ins-dataportal-3.md#reconnaissance-forms-this-project-has-not-verified):
quarterly periods, a request sent with no period, the frequency codes and a has-data probe.

From #490, #502 and #504.

### OA-48 Check five sites from a computer in Tunisia

The Central Bank, public procurement, the statistics institute's own site and the sites of the finance and
energy ministries did not answer from abroad on 2027-01-01, where this project is developed. Version 1.9.0 reads
the first three from pages recorded while they still answered, and from short answers of a probe in Tunis. What is not checked:

- One workbook of the 2024 census was opened, population by sector, and none of the 2021 household survey.
- One page of a contract award was compared, and none of an award won by a person or by several firms.
- The assistant chose the right table for all 20 questions about these sites. What it makes of their figures is not known.

1. On a computer in Tunisia, in a clone of the repository at `v1.9.0` or later, run the live checks. None may be skipped:

   ```sh
   cargo test --locked -p tn-publications --features live-tests --test publications_live -- --ignored --nocapture
   ```

2. Or start a session of the agent on that computer and ask for OA-48. It opens ten census workbooks and five
   survey annexes and compares every number with a second reader, compares 50 awards and 50 days of exchange
   rates with their pages, and asks the questions I01 to I20 of
   [`questions.json`](../../tests/assistant-questions/questions.json) again.

3. Optional, on the same computer: open the official gazette at `http://www.iort.gov.tn`, save the texts below and give
   them to the agent. Their titles and dates are in
   [`GEO-RECON-2027-01.md`](../07-reference/GEO-RECON-2027-01.md).

   - The 24 orders of the Interior minister of July 2023 on the limits of sectors. They would show which older delegation
     seven of the new ones were taken from, which is an inference today (#728).
   - The decrees 2016-601 and 2016-602. They would show which sectors a municipality covers (#729).

One more check waits for the agriculture catalogue, whose certificate expired on 2026-12-26: whether its dam file has the same
figures as the dam reports of the agriculture observatory, on ten dates (#590). Until then the user guide names the catalogue for dam levels.

From #590, #594, #596, #597, #600, #602, #603, #728, #729 and #790.

### OA-59 Run the relay and the programs on a machine in Tunisia

On 2027-01-01 you left open who runs the machine. Until one exists, a person abroad cannot read the sites that answer only
inside Tunisia. The programs, the relay and the steps are ready.

1. Choose the machine. [ADR-0039](../05-architecture/decisions/ADR-0039-route-to-tunisian-sites-from-abroad.md) compares
   the two: a rented server in Tunisia, recommended, from about 30 dinars a month; or a computer on your own line there,
   which needs only the outbound tunnel. Before you pay for a year, rent one month and do step 1 of the runbook.
2. Follow [`relay.md`](../06-runbooks/relay.md). It takes a name for the relay, a contact address that every site will see,
   and one token for each person.
3. From abroad, and again on the machine in Tunisia, make the runs of
   [From abroad](../06-runbooks/smoke-tests.md#from-abroad), and give the files to the agent. It compares them and records the
   result in `docs/07-reference/`.
4. Optional: serve the programs from the same machine
   ([how](../04-ops-reference/DEPLOYMENT.md#serve-the-programs-from-a-machine-in-tunisia)), for an assistant that runs in
   a cloud.

If you would rather not run anything, say so. The programs then stay as they are, and the documents say that no relay will
be offered.

From #696, #699, #700 and #702.

### OA-62 Record the Tunisian public sites once, from a connection in Tunisia

On 2027-01-01, 90 Tunisian public sites answered a probe in Tunis and gave no answer abroad. The programs read only
what someone has checked, so none of these sites is a source until its content and its terms are known. One run of a script
from Tunisia collects what the agent needs to decide.

1. On a computer in Tunisia, with Python 3.9 or later, in a clone of this repository:

   ```sh
   python3 scripts/record-tunisian-sites.py scripts/tunisian-sites.txt tunisian-sites
   ```

   It takes about ten minutes. It reads each site's robots file first and obeys it, waits two seconds between two requests to one
   site, signs in nowhere and downloads no data file. If it stops, run the same command again: it goes on where it was.

2. Give the folder `tunisian-sites` to the agent. Do not commit it.

The list has 83 sites. The other seven of the 90 are three catalogues the programs already read and four addresses
that their rules close to us. The agent then writes one dated row for each site in
[`GEO-RECON-2027-01.md`](../07-reference/GEO-RECON-2027-01.md): restricted, nothing geographic, or a candidate with its layer
counted and its terms quoted. It opens one issue for each candidate.

The machine of OA-59 can do this too, and repeat it later.

From #688.

## Ask a person with the right skill or machine

### OA-32 Security Owner signs off the threat model and the data-handling page

The person you name as Security Owner reads and signs off the
[threat model](THREAT-MODEL.md#sign-off), which is marked "awaiting sign-off" until then,
and reviews the [data-handling page](../04-ops-reference/DATA-HANDLING.md). Both were written
by an agent on 2026-12-19.

The same review sets a recommended maximum log retention. The data-handling page leaves it
to you and sets none.

Once done, the reviewer's role, date and outcome go in each page's review record.

From #68 (comment of 2026-12-19, from #225 and #226).

### OA-33 Run a tabletop exercise of the incident runbook with people

Run the incident runbook as a tabletop exercise with you and an operator. Only a desk
exercise by an agent is recorded, with its gaps and no measured containment time
([incident-response.md](../06-runbooks/incident-response.md#tabletop-record-a-leaked-token-2026-12-19)).

Once done, record the date, who took part and the gaps found in the runbook.

From #68 (comment of 2026-12-19, from #227).

### OA-34 Data Steward reviews three reference documents

The Data Steward, and for one document the Technical Lead, review three documents and record
each review in the document:

| Document | What is reviewed | Who |
|---|---|---|
| [TOOL-REFERENCE.md](../04-ops-reference/TOOL-REFERENCE.md) | The per-tool split between interface-owned and source-owned fields | Data Steward |
| [value-conventions.md](../07-reference/value-conventions.md) | The normalised companions beside verbatim values; the unit and scale statements | Data Steward and Technical Lead |
| [crosswalk.md](../07-reference/crosswalk.md) | Its two entries and the table of codes; the recorded reviewer is the agent acting under your delegation | A person |

From #68 (comments of 2026-12-19, from #203, #233 and #359).

### OA-35 Run real assistants against a built server and record each run

Run each supported client product once against a built server and record the dated run in
[CLIENT-VERIFICATION.md](../07-reference/CLIENT-VERIFICATION.md). One product has been run:
on 2026-12-21 the agent ran Claude Code on the build machine with
`scripts/assistant-session.sh`, the servers kept off the network, and the row is in the log.
No desktop assistant, no hosted connector and no other product has been run by anyone.

1. Run each remaining client the page has a section for: Claude Desktop (including the Linux beta),
   Cursor, a generic stdio client and a hosted connector, each with its example under
   [`examples/`](../../examples/). #68 also names VS Code and ChatGPT. Confirm the
   configuration and log paths on current client versions while you do.
2. Install one MCP Bundle in Claude Desktop on a Linux x86-64 machine and call a tool. No
   assistant has installed one ([BUNDLES.md](../04-ops-reference/BUNDLES.md)).
3. Connect `tn-opendata-mcp` to an assistant that supports MCP Apps and call
   `read_tabular_resource`. No assistant has shown the table preview, and no phone, narrow
   window or screen reader was tried ([TABLE-PREVIEW.md](../04-ops-reference/TABLE-PREVIEW.md)).
4. With two servers installed together, note whether the client shows each server's
   `search` and `fetch` as separate tools. Claude Code did (2026-12-21).
5. Set how old a run may be before it counts as stale. The page's section
   [How old a row may be](../07-reference/CLIENT-VERIFICATION.md#how-old-a-row-may-be) waits
   for that number of days.

A row is added only for a run that happened, signed by the person who ran it, with no token,
header value or private path in the transcript.

The client table in [COMPATIBILITY.md](COMPATIBILITY.md#clients) says "Tested." for Claude
Code, and may say it for each client that gains a row.

From item 29 of #68, and its comments of 2026-12-19 from #175, #439 and #445.

### OA-36 Run the parser-worker tests on macOS and Windows

Run the worker tests on a Mac and on a Windows machine. The worker that parses legacy XLS
and PDF files in a separate process ran on Linux only, and its macOS and Windows memory
readers are unverified ([parser-worker.md](../05-architecture/parser-worker.md)).

```sh
cargo test -p tn-ckan-server --test worker_isolation
cargo test -p tn-opendata-mcp --test worker_mode
```

Once run, record the system, date and result in parser-worker.md.

From #68 (comment of 2026-12-19, from #369).

### OA-37 Run a nightly fuzzing session

Run the fuzz targets with a nightly Rust toolchain for longer than the two runs on record; the
commands are in [`fuzz/README.md`](../../fuzz/README.md). The first, on 2026-12-20,
gave nine targets 120 seconds each on a busy machine; the second, on 2026-12-28, gave the workbook, XLS
and PDF targets ten minutes each. Neither found a crash. Every gate replays the seed
corpus on the stable toolchain, which is not fuzzing.

Once run, add the duration and any crash found to the run record in `fuzz/README.md`.

From #68 (comment of 2026-12-19, from #304).

### OA-38 Optional: review the CPU-time and memory budgets

Review the CPU-time and peak-memory budgets in
[`budgets.json`](../../tests/conformance/perf/budgets.json). They were set under your
delegation from values measured on a shared machine. #68 marks this step optional.

From #68 (comment of 2026-12-19, from #241).

### OA-60 Have the French and the Arabic of the website read

The home, why, sources, examples and install pages exist in English, French and Arabic. The agent wrote all three, and no
native reader has checked the French or the Arabic. The facts are the same in each: one list of sources and one set of
recorded answers feed them all.

1. Read, or have a native speaker read, the five pages in French and in Arabic, above all the new parts: "Ask about a place"
   on the home page, the three answers at the end of the examples page, and the 52 international sources.
2. Send the agent what to change, or edit `docs/site/source/content.py` and `docs/site/source/sources.toml`
   ([how](../../CONTRIBUTING.md#the-website)).
3. Write on #779 who read which language, and when.

From #779 and #780. It can be the same person as in [OA-19](#oa-19-choose-the-guides-languages-and-appoint-an-arabic-reviewer).

### OA-41 Optional: supply icons for the servers and their tools

Supply the artwork, and the licence it may be used under, if you want icons. The servers send
no icon for themselves or for a tool, so a client that shows icons shows its own default.
Nothing else waits on this.

From #451, item 93-7.

## Pay for a model evaluation

### OA-39 Choose models and a budget for the model evaluation

Choose which models and clients the evaluation runs against, and how much it may spend, and
supply the model API key as a credential of the environment, never in the repository.

The evaluation would measure, per task, whether a model picks the right tool, copies
identifiers correctly and reads caveats, and how many calls, tool-result tokens and seconds
the task takes. No such evaluation exists. #176 keeps it opt-in and outside the gate,
because it calls a paid model API.

Model output varies between runs, so results are reported as rates over repeated runs.

Once you choose, the agent records the choice in the repository and the first run writes a
dated results file naming the model, the client and the commit.

From #176.

## Get an account or a key for a geographic source

The research for the geographic component found sources whose publisher gives the data only
to a reader who is signed in. You asked on 2027-01-01 for them to be listed here and taken up
later. The agent opens no account and holds no key, so each item waits on you.

None of them blocks the geographic plan. Where an open copy of the same data exists, the plan
reads that copy and says it is a copy. Where none exists, the source is left out. An account
of yours opens a source for you alone: every other user needs their own. A key reaches a
program through its environment and is never written in the repository.

Each item says what was asked without an account and on which day. No download behind a
sign-in was tried. The terms named are the publisher's own pages, as your source registry
gives them.

One more layer, of hospitals and clinics, sits on the map account of an association and
answered on 2027-01-01 that the account's subscription is cancelled. No account of yours
would open it, so it has no item.

### OA-49 Optional: open a Copernicus Data Space account

Copernicus Data Space publishes the original Sentinel-1, Sentinel-2, Sentinel-3 and
Sentinel-5P products. Its catalogue answered without an account on 2027-01-01. Its
documentation says that a download asks for one. Terms:
<https://dataspace.copernicus.eu/terms-and-conditions>.

Today the plan reads the same scenes from open copies on public storage.

Once you have the account, tell the agent. It opens an issue for reading the publisher's own
files as an option a user turns on with their own account.

From #693.

### OA-50 Optional: open a Google Earth Engine account

Dynamic World, a near-real-time land cover product made from Sentinel-2 scenes, is reachable
only through Google Earth Engine. Asked for it without an account on 2027-01-01, Earth Engine
answered 401. It asks for an account and a project, and has service terms of its own beside
the data's licence, CC BY 4.0:
<https://developers.google.com/earth-engine/datasets/catalog/GOOGLE_DYNAMICWORLD_V1>.

Today the plan reads a different land cover product, one map a year, from open storage. It
is never labelled Dynamic World.

Once you have the account, tell the agent. Whether a program may call Earth Engine for a
user is a decision of its own: it is a hosted service, and the component must not depend
on one.

From #693.

### OA-51 Optional: open a NASA Earthdata login

The water-mass product of NASA's Jet Propulsion Laboratory, from the GRACE and GRACE-FO
satellites, is given to readers with an Earthdata login, by your registry. Its host did not
answer the development network on 2027-01-01, so this was not tried. Product page:
<https://podaac.jpl.nasa.gov/dataset/TELLUS_GRAC-GRFO_MASCON_GRID_RL06.3_V4>.

Today the plan reads NASA Goddard's own solution from the same satellites, one open file.

Once you have the login, tell the agent. It compares the two products over Tunisia before
anything is built for the second.

From #693.

### OA-52 Optional: open a JAXA account

JAXA gives its own files of AW3D30, its 30 metre elevation model, to registered readers. Its
dataset page was read on 2027-01-01:
<https://eolp.jaxa.jp/research/ALOS_Global_DSM_dataset.html>. Your registry notes that
JAXA's terms for research data are not a Creative Commons licence. Read them before any
reuse.

Today the plan reads the same tiles from an open copy on public storage.

Once you have the account and have read the terms, tell the agent whether they allow the
use you intend.

From #693.

### OA-53 Optional: get an OpenTopography API key

OpenTopography's API cuts an area out of several world elevation models. Asked without a key
on 2027-01-01, it answered 401 and named the key. By your registry, its terms forbid sharing
a key and placing one in a service for other people, so a key of yours serves you alone:
<https://opentopography.org/developers>.

Today the plan does not use this API. It reads elevation from open files.

Once you have a key, keep it in your own environment. Nothing is built for it unless you ask.

From #693.

### OA-54 Optional: get a Global Fishing Watch token, and settle its licence first

Global Fishing Watch publishes fishing activity at sea. Its API answered 401 without a token
on 2027-01-01. By your registry, its data is under CC BY-NC 4.0, which allows non-commercial
use only: <https://globalfishingwatch.org/dataset-and-code-fishing-activity/>.

Today the source is left out.

Decide first whether this project's use is non-commercial, or ask Global Fishing Watch in
writing for a licence that covers it. Then get the token and tell the agent.

From #693.

### OA-55 Optional: get an OpenAQ API key

OpenAQ gathers air quality measurements from many providers. Its API answered 401 without a
key on 2027-01-01. By your registry, each provider sets its own terms:
<https://docs.openaq.org/about/terms>.

Today the source is left out. Its open archive answered without a key, and the research did
not establish that it holds a Tunisian station.

Once you have a key, tell the agent. It lists the Tunisian stations, and the provider and
terms of each, before anything is built.

From #693.

### OA-56 Ask the city of Sousse to make two map layers public again

The city of Sousse publishes its map layers on ArcGIS Online. Ten of them are open and in
the plan. Two others ask for a sign-in:

- the sector limits of 2020 (`URB_Limite_Secteurs`), public on 2026-12-29 and closed on
  2027-01-01;
- the urban growth layers (`04_Evolution_et_étalement_urbains`), closed on 2026-12-29, though
  public maps of the city draw them.

The layers are the city's, so the request goes to the city: ask whether the two can be
public again.

Once the city answers, tell the agent. It asks for the layers again and records the date.

From #693.

## Decisions already taken for you

On 2026-12-13 you delegated a set of decisions to the agent; it recorded them in
[ADR-0001 to ADR-0013](../05-architecture/decisions/README.md), and you can reverse any of
them. Two records were added on 2026-12-19 on the same terms:
[ADR-0014](../05-architecture/decisions/ADR-0014-table-preview-page-for-mcp-apps.md), the
table preview page you asked for, and
[ADR-0015](../05-architecture/decisions/ADR-0015-multi-identifier-operations-and-per-call-caps.md),
which keeps the tool surface as it is: no tool gains a list of identifiers, and every cap on
the requests one call makes is stated and tested (#113). ADR-0015 leaves the caps open to
you, and says so.

On 2027-01-01 you approved the plan for geographic sources and asked for it to be carried out
without waiting for you. Where the plan left a choice to you, the agent took the one it
recommended and wrote it down. You can reverse any of these:

| Record | What was chosen |
|---|---|
| [ADR-0030](../05-architecture/decisions/ADR-0030-geographic-questions.md) | Which geographic questions are answered; a caller's position is in no log line |
| [ADR-0031](../05-architecture/decisions/ADR-0031-administrative-levels-and-editions.md) | The census of 2024 is the list of units, and answers say so |
| [ADR-0033](../05-architecture/decisions/ADR-0033-geography-crates-program-and-tools.md) | A program of its own for geography, and its tools |
| [ADR-0036](../05-architecture/decisions/ADR-0036-what-a-geographic-answer-computes.md) | Two values of one physical quantity may be compared. This loosens the rule that no difference between two sources is computed, for geographic answers only |
| [ADR-0037](../05-architecture/decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md) | What a robots file closes; your exception for the three catalogues; plain HTTP on four conditions |
| [ADR-0038](../05-architecture/decisions/ADR-0038-boundaries-of-delegations.md) | The World Bank's outlines, until a Tunisian body publishes its own |
| [ADR-0039](../05-architecture/decisions/ADR-0039-route-to-tunisian-sites-from-abroad.md) | A relay in Tunisia, off unless a user sets it, and dated copies of a few files. Who runs the machine is yours to decide (OA-59) |
| [ADR-0040](../05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md) | The culture catalogue is read by the pages its robots file leaves open, so your exception now covers two catalogues |

The earlier decisions, and work done since, settled these items of #68, which therefore do not
appear above:

| #68 item | Where it was settled |
|---|---|
| 1, the repository's visibility | Public since 2026-12-21, by your change (this was OA-02). What it unlocks on the account's plan, by #68: artifact attestations, rulesets and required checks, and free standard runners |
| 5, CODEOWNERS | `CODEOWNERS` names you since 2026-12-11 |
| 8, the version number | The first public release is 1.0.0, dated 2026-12-21. The versions cut before it carry the numbers 0.1.0 to 0.17.0 and were never published ([ADR-0016](../05-architecture/decisions/ADR-0016-project-name-and-release-numbering.md), #317, #451, #483) |
| 13 and 14, parser isolation and legacy formats | [ADR-0009](../05-architecture/decisions/ADR-0009-handling-untrusted-portal-content.md): a worker process for legacy XLS and PDF (#369); both formats stay on |
| 15, the per-call deadline | [ADR-0012](../05-architecture/decisions/ADR-0012-performance-objectives-and-benchmarking.md): 600 seconds; the size half is OA-12 |
| 16, public mode | [ADR-0007](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md): not accepted for any deployment |
| 17, 18 and 19, binaries and hosting | [ADR-0001](../05-architecture/decisions/ADR-0001-product-boundary-and-operating-modes.md): single-portal binaries stay, no aggregated server, no public hosted endpoint |
| 20, OAuth 2.1 | [ADR-0021](../05-architecture/decisions/ADR-0021-oauth-resource-server-mode.md): a mode the operator turns on, which checks the tokens of an authorization server you choose and issues none (this was OA-20, #57, #544) |
| 21, structured predicates | [ADR-0005](../05-architecture/decisions/ADR-0005-query-and-analytical-execution-model.md): the SQL refusal covers compiled SQL |
| 22, CKAN metadata caching | The unused presets were deleted; nothing is cached |
| 23, protocol policy | [ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md): no floor; moving a refusal between error classes is a major change |
| 26, new sources | ADR-0001: the seven built sources are the version 1 scope. Since 2026-12-27, by your decision, any public source that passes five tests ([ADR-0024](../05-architecture/decisions/ADR-0024-which-public-sources-are-admitted.md)); this settled OA-46, the energy ministry's own site |
| 27, dates in answers | Every figure and pinned map carries its date |
| 30, other conventions | The MSRV is 1.89, pull requests are the workflow, the fuzz crate exists, and the drift footer is gone |
| 30, the name of the repository contract | Renamed [`CLAUDE.md`](../../CLAUDE.md) on 2026-12-20, so that Claude Code loads it by itself (this was OA-17); renaming it back undoes it |
| 12, the changelog's form | Since 2026-12-21 [`CHANGELOG.md`](../../CHANGELOG.md) gives each change one line under its kind, and there is no separate history document (this was OA-16, #456). The longer text is in the file's history, `git show 9c06582:CHANGELOG.md`; putting it back, with the earlier rule in `CONTRIBUTING.md`, undoes it |

## How to record that an item is done

Tell the agent, or edit this page yourself: remove the item, and add a dated line to
[`CHANGELOG.md`](../../CHANGELOG.md) that names its id and what was done. Keep the ids of
the remaining items unchanged, so that links and closed issues still point at the right one.
