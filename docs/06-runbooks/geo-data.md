# Recorded geographic data

The list of administrative units and the outlines of delegations are files in the repository, compiled into the
programs. This runbook is for the maintainer who rebuilds them, or replaces them with a newer edition. Nothing here
runs in a server: a server never downloads these files.

![A maintainer downloads the published file and runs a program on it. The program checks the file's checksum and its contents. If every check passes, it writes the table, the maintainer compares it with the committed one and opens a pull request, and the next release carries it. If a check fails, the program names it and writes nothing, so the last good table stays.](../assets/diagrams/geo-data-refresh.svg)

## Contents

- [What is recorded](#what-is-recorded)
- [Rebuild a table](#rebuild-a-table)
- [Take a new edition](#take-a-new-edition)
- [When a check fails](#when-a-check-fails)
- [Edit a file that is kept by hand](#edit-a-file-that-is-kept-by-hand)
- [Measure](#measure)

## What is recorded

The files are in `crates/tn-geo/data/`. The head of the two that a program writes names the publisher, address, edition,
terms and checksum of the file they came from.

| File | Holds | Made by |
|---|---|---|
| `divisions.tsv` | the districts, governorates, delegations and sectors of the census of 2024, with French and Arabic names and population | `crates/tn-geo/examples/record_divisions.rs`, from a workbook of the statistics institute |
| `divisions-notes.tsv` | what the workbook leaves out: the decree that created a delegation, where its area came from, full names it cuts short, and how the ministry of education spells names | hand, from the official gazette and a file of schools |
| `boundary-names.tsv` | which World Bank outline belongs to which census code | hand, one pair for each delegation |
| `boundary-differences.tsv` | where a Tunisian public body draws a delegation otherwise than the outlines | hand, from the dated check of the outlines |
| `delegations.tsv` | the outlines of the delegations | `crates/tn-geo/examples/pack_areas.rs`, from a layer of the World Bank |

Why they are recorded and not read on demand:
[ADR-0032](../05-architecture/decisions/ADR-0032-recorded-geographic-data.md). Where they come from, with sizes and
checksums: [`GEO-RECON-2027-01.md`](../07-reference/GEO-RECON-2027-01.md#7-files-behind-the-figures).

## Rebuild a table

1. Download the file to a folder outside the repository. The address is on the `address` line in the head of the
   recorded file. The workbook is on a Tunisian site that often refuses connections from abroad, so download it from
   inside Tunisia. The World Bank's layer answers from anywhere.

2. Check what you have:

   ```sh
   sha256sum path/to/file
   ```

   It must be the `sha256` in the head. Another value means that the publisher changed the file: go to
   [Take a new edition](#take-a-new-edition).

3. Run the program. It reads the local file, makes no request, and writes only when every check passes.

   ```sh
   cargo run -p tn-geo --example record_divisions -- path/to/workbook.xlsx
   cargo run -p tn-geo --example pack_areas -- path/to/layer.geojson
   ```

4. Compare:

   ```sh
   git diff --stat crates/tn-geo/data
   ```

   The same file gives the same bytes, so the output is empty.

## Take a new edition

The Data Steward decides that a new edition replaces the one in use, by a change to
[ADR-0031](../05-architecture/decisions/ADR-0031-administrative-levels-and-editions.md) for the units or to
[ADR-0038](../05-architecture/decisions/ADR-0038-boundaries-of-delegations.md) for the outlines. The answers name the
edition, so the choice is visible to every user.

1. Record the new file in a dated evidence document, with its size, its checksum and its terms.
2. Change `EXPECTED` in the program (the checksum, the counts and, for the workbook, the total population) and the lines
   of its head.
3. Run it, then read the whole difference. A code that disappeared needs a row in `divisions-notes.tsv` that says what
   replaced it. Codes are never reused for another place.
4. For the units, pair any new name in `boundary-names.tsv`. The program refuses a layer whose codes or names are not
   exactly the listed ones.
5. Run the tests of the crate and of its two recording examples:

   ```sh
   cargo test -p tn-geo --all-targets
   ```

6. For the outlines, compare them with the schools and with the city of Sousse, and write a dated page like
   [`GEO-BOUNDARY-CHECK-2027-01-02.md`](../07-reference/GEO-BOUNDARY-CHECK-2027-01-02.md). It has the addresses and the
   commands. Update `boundary-differences.tsv` if a difference appeared or went away.

7. Update the edition in [`DATA-NOTICES.txt`](../../DATA-NOTICES.txt).

8. Put the table, the program and the evidence in one pull request.

## When a check fails

The program prints the check and the rows that fail it, and the committed file stays as it was. That is the fall-back:
the last good table goes on being served, because it is the one in the program.

| The message says | What it means | What to do |
|---|---|---|
| `the file's SHA-256 is …` | It is not the recorded file | Compare its date and title with the head. A new file is a new edition |
| `the sheet has no column …`, `the sheet … cannot be read` | The layout of the workbook changed | Open the workbook, correct the names in the program, and say so in the evidence |
| `… expected` | A unit is missing or new, or the population does not add up | Read the rows. Do not change the expected number to fit |
| `sector … is not inside delegation …` | A code is under the wrong parent | Ask the institute. Keep the old table until it answers |
| `… is not in boundary-names.tsv`, `… is not in the layer` | A delegation of the layer has no pair, or one is gone | Pair it by hand, and say in the pull request how the two names were matched |
| `the service cut the answer short` | The layer was downloaded in part | Download it again |
| `ring …` | An outline crosses itself or leaves the extent of Tunisia | Download it again. If it stays, keep the old file and write to the publisher |

## Edit a file that is kept by hand

Each row of `divisions-notes.tsv` was read in the page it names. To add one, read the decree or the order in the
official gazette, give its number, its date and its page, and say in the last column what the link between the two
delegations rests on. A link that no text states stays an inference, and the answers call it one.

A `spelling` row makes another way to write a name findable. Add one only when a publisher writes it so, name the
publisher, and check that the name means that delegation: by the other language of the same row, or by where its places
lie.

## Measure

The size of the tables decides whether they need an index. After a new edition, run

```sh
cargo run --release -p tn-geo --example measure
```

and update [`PERFORMANCE.md`](../04-ops-reference/PERFORMANCE.md) if a median passed the limit that ADR-0032 sets.
