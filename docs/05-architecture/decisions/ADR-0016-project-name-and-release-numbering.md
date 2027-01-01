# ADR-0016: Project name and release numbering for the public launch

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-21 |
| Decided | 2026-12-21. The repository owner decided the name, the repository name, and that the current code is version 1.0.0 dated that day with every earlier version numbered below it. The AI agent working on this repository, as Technical Lead, decided the number each earlier version takes and which identifiers keep the old name, on the owner's instruction of the same day to decide them; the owner can reverse it |
| Decision owner | Product Owner |
| Questions | None from the audit of 2026-12-12 |
| Decision issue | [#482](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/482) Rename the project and the repository; [#483](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/483) Renumber the version history |

![Versions 0.1.0 to 0.6.0 keep their numbers. The versions once called 1.0.0 to 1.10.0 become 0.7.0 to 0.17.0, in the same order. Version 1.0.0 is then the first one published. No number names two versions, and the order of the numbers is the order of the dates.](../../assets/diagrams/adr-0016-numbers.svg)

## Context and problem

Until 2026-12-21 the project had no name of its own. It was called `tn-gov-data-mcp`, after its repository.

Its versions ran in two series. 0.1.0 to 0.6.0 were cut between 2026-08-03 and 2026-09-03. 1.0.0 to 1.10.0 were cut between 2026-12-18 and 2026-12-21: twelve versions in four days, one of them the fix release 1.5.1. None of the eighteen was published. No tag and no release page exists for any of them, and nothing went to a package registry. The versions from 1.0.0 on were built by `scripts/release-local.sh` and the files handed to the owner.

A reader who meets "1.10.0" takes it for the tenth feature release of software that has been in use since 1.0.0. That is not what happened: the twelve versions record one run of work toward a first public release.

The owner's release brief of 2026-12-21 names the project Tunisia Open Data MCP and the repository `tunisia-open-data-mcp`, and makes the current code the official 1.0.0, dated that day.

Two questions follow. Which number does each existing version take? And which identifiers carry the old name and change with it, and which stay?

## Decision drivers

- One numbering. A reader must never have to ask which "1.4.0" is meant.
- History stays. Commits, change notes and build records are kept as they are; only identifiers change.
- An identifier that a client or a script keys on is a contract. Renaming it has to buy something.
- Nothing was published, so nothing has to be withdrawn.

## Options considered

| Option | What it means | Taken |
|---|---|---|
| A. Continue the 0.x series that exists | 0.1.0 to 0.6.0 keep their numbers. 1.0.0 to 1.10.0 become 0.7.0 to 0.17.0, in order. The step each version took is kept: 1.5.1 was a fix release on 1.5.0 and becomes 0.12.1 on 0.12.0. No identifier ever names two versions. A commit message of August that says v0.4.0 stays right. The order of the numbers is the order of the dates. The cost is a series that reaches 0.17.0 | **yes** |
| B. Restart from 0.0.1 | Either all eighteen versions become 0.0.1 to 0.0.18, or the six early ones become 0.0.1 to 0.0.6 and the twelve later ones 0.1.0 to 0.11.0. In the second form, 0.1.0 to 0.6.0 would each name two different versions: the one cut in August or September, which commit messages and the changelog of that time call by that number, and a different one cut in December. That is the confusion the renumbering exists to end. The first form avoids it and flattens the history: a feature release and a fix release can no longer be told apart | no |
| C. Keep 1.x and launch as 2.0.0 | The brief rules it out: the launch is 1.0.0 | no |

## Decision

### 1. The name

The project is **Tunisia Open Data MCP**. Its repository is `aymenbelarbi/tunisia-open-data-mcp`.

### 2. The numbers

| Version | Numbered until 2026-12-21 | Date | Commit |
|---|---|---|---|
| 0.1.0 | 0.1.0 | 2026-08-03 | `04f592a47233fa121bcf617bd1394e8727e81074` |
| 0.2.0 | 0.2.0 | 2026-08-06 | `1f526841a40ba0de71e5f236b61fe080a2cb0a8b` |
| 0.3.0 | 0.3.0 | 2026-08-06 | `71f24298f9b30af9e049ba7e4021d42855d89971` |
| 0.4.0 | 0.4.0 | 2026-08-16 | `9acdef4b8eff7baec5a0ec1aaa749e6b120a86f1` |
| 0.5.0 | 0.5.0 | 2026-08-20 | `c234756dbda7076e665a36c57180fbd43ec2fa0c` |
| 0.6.0 | 0.6.0 | 2026-09-03 | `81b00fff3cfe39023f7d44167bc3e08269301940` |
| 0.7.0 | 1.0.0 | 2026-12-18 | `ac4f1d1e6ac824eac4dd6d741d9540847d46a48f` |
| 0.8.0 | 1.1.0 | 2026-12-19 | `e935ed58be4c0df8d18bfed5d0a9100a587c3297` |
| 0.9.0 | 1.2.0 | 2026-12-19 | `dbcc89e4a8d9518af9b3caaddae2a65d9fa815c4` |
| 0.10.0 | 1.3.0 | 2026-12-19 | `83d650a8948a32243f99cdc1c5c31cc76a6676db` |
| 0.11.0 | 1.4.0 | 2026-12-19 | `aa6b6b7c7e44c6e1382c032193a89a8414ca9d0d` |
| 0.12.0 | 1.5.0 | 2026-12-19 | `a2af6f6890f420bd9378471c6d514cbb58a3dc98` |
| 0.12.1 | 1.5.1 | 2026-12-19 | `cf834faefb350008d31a2b4a7580c8a0e1cf1640` |
| 0.13.0 | 1.6.0 | 2026-12-19 | `0ae38dafa0842286d342f3649cc94f6811642b89` |
| 0.14.0 | 1.7.0 | 2026-12-19 | `d977e2eb62b64c433ce59dda90500a10dcfe100c` |
| 0.15.0 | 1.8.0 | 2026-12-20 | `8584764f4393182dc7d5d83ed48a2b376c4c27b1` |
| 0.16.0 | 1.9.0 | 2026-12-21 | `f099b61d63dddaee1aba4294f551a453779f9ec4` |
| 0.17.0 | 1.10.0 | 2026-12-21 | `1fae5ae4f0ecd1e82dbc1a06ab20183d2dc6e77d` |
| 1.0.0 | (new) | 2026-12-21 | `bf4a9fffd30457e2c4f47c9ccda3487f0c4b3db1` |
| 1.1.0 | (new) | 2026-12-22 | `7df34127adddb89912fda22413280b80c5b8aac6` |
| 1.2.0 | (new) | 2026-12-22 | `21d1048f2908d3e59864f3cdc4f2728c977c9a2e` |
| 1.2.1 | (new) | 2026-12-22 | `3adf3fd7a7cfbcfe2d0c2e5c7256ebf8d7261527` |
| 1.3.0 | (new) | 2026-12-22 | `76596cec1c5c6b1dbee3831eeaab68a3da8a8bd2` |
| 1.4.0 | (new) | 2026-12-23 | `3fb534796f9ed60a036be05d8710fa91944cb1bd` |
| 1.5.0 | (new) | 2026-12-28 | `a95cf60a193963fe3663052edc4fbea01da0c26c` |
| 1.6.0 | (new) | 2026-12-28 | `cb58dc4bbc4cfc49136c1ed8b00a13356a223b17` |
| 1.7.0 | (new) | 2026-12-28 | `a65d1cbca63a4345c6da00a545061e135ceaa67d` |
| 1.9.0 | (new) | 2027-01-01 | `6a2db98f942063a2c36bfa83494e0b7e9e5017e3` |

The date is the date of the version's changelog heading. The commit is the one the version was cut at; from 0.7.0 on it is also the commit `scripts/release-local.sh` built. The machine-readable copy of this table is [`release-history.txt`](../../../tests/conformance/golden/release-history.txt), and a test holds the changelog headings and this table to it.

Version 1.1.0 was cut on 2026-12-22, after this record was accepted, and never carried another number. Until 2026-12-21 the number 1.1.0 named the version now numbered 0.8.0. Version 1.2.0 was cut the same day, the same way; until 2026-12-21 the number 1.2.0 named the version now numbered 0.9.0. Version 1.2.1 was cut the same day; no earlier version carried that number. Version 1.3.0 was cut the same day; until 2026-12-21 the number 1.3.0 named the version now numbered 0.10.0. Version 1.4.0 was cut on 2026-12-23; until 2026-12-21 the number 1.4.0 named the version now numbered 0.11.0. Version 1.5.0 was cut on 2026-12-28; until 2026-12-21 the number 1.5.0 named the version now numbered 0.12.0. Version 1.6.0 was cut the same day; until 2026-12-21 the number 1.6.0 named the version now numbered 0.13.0. Version 1.7.0 was cut the same day; until 2026-12-21 the number 1.7.0 named the version now numbered 0.14.0. Version 1.9.0 was cut on 2027-01-01, and no 1.8.0 was: the owner asked for all remaining work in one version of that number. Until 2026-12-21 the numbers 1.8.0 and 1.9.0 named the versions now numbered 0.15.0 and 0.16.0.

Every commit of the table is an ancestor of `main`: GitHub's comparison of each with `main` on 2026-12-21 reported it behind by no commit. A clone made with a limited depth does not hold the older ones until it fetches the full history.

### 3. Version 1.0.0

1.0.0 is the code of 0.17.0 with the new name, this numbering, documents brought in line with the code, and the portals checked again on 2026-12-21, with the dataset counts the programs return brought to that date. No tool, argument or result field differs from 0.17.0.

The compatibility rules of [`COMPATIBILITY.md`](../../01-program/COMPATIBILITY.md) have been checked on every change since 0.7.0. 0.11.0 and 0.12.0 each tightened a behaviour in a minor version, on the recorded ground that nothing had been published; the renumbering puts both where semantic versioning allows such a change, below 1.0.0. 1.0.0 is the first published version, and the first the rules are promised for without that exception.

### 4. What takes the new name

| What | Until 2026-12-21 | From 1.0.0 |
|---|---|---|
| Project name in documents, package metadata, bundle manifests and release notes | `tn-gov-data-mcp` | Tunisia Open Data MCP |
| Repository address in links, commands and metadata, and each server's `websiteUrl` | `github.com/aymenbelarbi/tn-gov-data-mcp` | `github.com/aymenbelarbi/tunisia-open-data-mcp` |
| Release archives | `tn-gov-data-mcp-<version>-<target>.tar.gz` | `tunisia-open-data-mcp-<version>-<target>.tar.gz` |
| Top component of the software bill of materials | `tn-gov-data-mcp` | `tunisia-open-data-mcp` |
| Container image, when one is built | `ghcr.io/aymenbelarbi/tn-gov-data-mcp` | `ghcr.io/aymenbelarbi/tunisia-open-data-mcp` |
| `User-Agent` the programs send to a portal | `tn-gov-data-mcp/<version>` | `tunisia-open-data-mcp/<version>` |
| Directory of the drift baseline under the state directory | `tn-gov-data-mcp/` | `tunisia-open-data-mcp/` |

### 5. What keeps its identifier

| What | Identifier | Why it stays |
|---|---|---|
| Programs and crates | `tn-opendata-mcp`, `tn-ins-mcp`, `tn-ckan-client` and the others | A user's assistant configuration names the program. `tn` is Tunisia's country code and the prefix is a repository rule |
| Environment variables | `TN_MCP_TRANSPORT`, `TN_MCP_TOKEN` and the others | A deployment sets them |
| Tools, arguments and result fields | all of them | The tool contract |
| Keys in a result's `_meta` | `tn-gov-data/error`, `tn-gov-data/notes` | A client reads the failure object by this key. Deprecated since 1.4.0 (#539): `io.github.aymenbelarbi/error` and `io.github.aymenbelarbi/notes` carry the same values, and the old keys leave in the next major version |
| Address of the table preview | `ui://tn-gov-data/table-preview.html` | A host fetches the page by this address, and the page names itself to the host |
| Name the table preview gives its host | `tn-gov-data table preview` | It goes with the address above, so a host that logs the page sees one name for it |
| Package name of the preview's browser check | `tn-gov-data-widget-check`, in `scripts/widget-check/` | A private development package that is never published; nothing reads its name |
| Names in the MCP Registry files | `io.github.aymenbelarbi/<program>` | The namespace is the owner's account and the rest is the program name |
| Server titles | "Tunisia open data", "Tunisia statistics (INS)" and the others | Each describes one server, and none carried the old name |

### 6. Dated records

A record of a run quotes what existed on its day. Where such a record names a file that was built, or shows a program's output, the old project name and the old version number stay as they were written: `tn-gov-data-mcp-1.9.0-x86_64-unknown-linux-musl.tar.gz` was the name of a file, and no file was ever called by the new name with that content. The heading of the record gives the version in the new numbering.

The same holds outside the tree. Commit subjects, pull request titles and issue text written before 2026-12-21 keep the old numbers, because changing them would rewrite history. The table above is the key to them.

### 7. Tags

Each version gets one annotated tag, `v<version>` in the new numbering, on the commit of the table. No tag is created under a number of the old 1.x series. A release page is published for 1.0.0 only: the earlier versions were never published and their files are not uploaded.

## Consequences and trade-offs

- A reader of an old commit, pull request or issue needs the table to read its version number.
- The archives built before 2026-12-21 carry the old name in their file names, and their programs report the old version. They were handed to the owner, never published, and are not rebuilt.
- A drift baseline that a development build wrote under the old directory is not read. The first run of 1.0.0 writes a new one.
- A portal operator sees a new `User-Agent` from 1.0.0 on.
- The owner renamed the repository on GitHub on 2026-12-21, so a link written with the new address resolves. A link written with the old address keeps working through GitHub's redirect.
- The contract check finds the previous release's commit in `release-history.txt` when no tag names it.
- The prefix `tn-gov-data/` stays in two wire identifiers after the name it came from is gone.

## Review this decision when

Reconsider if:

- a second product is published from this repository under another name;
- a client is found to show the `tn-gov-data/` prefix to people, in which case the next major version can rename it with a migration note;
- the repository moves to another account, which changes every address and the registry namespace.

## Related work

- [#485](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/485): version 1.0.0.
- [`CHANGELOG.md`](../../../CHANGELOG.md), section "How the versions were renumbered".
- [`docs/06-runbooks/release-local.md`](../../06-runbooks/release-local.md): the build record of each version from 0.7.0 on.
