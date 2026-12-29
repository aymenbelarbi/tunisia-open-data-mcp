# Fuzzing the parsers that read portal bytes

This page tells a contributor what the fuzz targets cover, how to run them and what counts as
a finding. Every file and page this family reads comes from a government portal it does not
control, and `docs/01-program/SECURITY-MODEL.md` classifies the portals as untrusted. The
audit of 2026-11-27 found two inputs that aborted the server by hand: a 1.5 KB XLSX and a
1 MB PDF. A fuzzer running under a memory limit would have found both (SEC-20, CODE-12).
The targets below look for the next such inputs.

| Target | What it runs | Seeded from |
|---|---|---|
| `tabular_xlsx` | `tn_tabular::parse` as XLSX | `fixtures/xlsx/`, and the audit's two XLSX reproductions in `fuzz/seeds/tabular_xlsx/` |
| `tabular_xls` | `tn_tabular::parse` as XLS | `crates/tn-tabular/fixtures/far-cell.xls` |
| `tabular_csv` | `tn_tabular::parse` as CSV | `fixtures/csv/` |
| `tabular_tsv` | `tn_tabular::parse` as TSV | `fixtures/tsv/` |
| `tabular_delimited` | the separator and character-set detection and the delimited reader: the same bytes read as CSV and as TSV (#382) | `fixtures/csv/`, `fixtures/tsv/`, and semicolon, tab, pipe, Windows-1256 and IBM850 input in `fuzz/seeds/tabular_delimited/` |
| `tabular_sheet` | `tn_tabular::parse_sheet` on an XLSX, asking for a named sheet (the first byte picks the name) | `fixtures/xlsx/` |
| `pdf_text` | `tn_tabular::extract_pdf_text`: the `pdf_guard` scan, lopdf and pdf-extract | `fuzz/seeds/pdf_text/`: a French and Arabic text PDF, the panic, a 16 MiB flate bomb, a form that draws itself, two pages with pictures of which one is a picture in name only (#558) |
| `pdf_table` | `tn_tabular::extract_placed_text`, then the lines, columns and checks of `pdf_table` (#568) | as `pdf_text`, and the recorded pages of the three publishers of files in `fixtures/publications/` |
| `ins_xml` | the INS portal's `parse_structure`, `parse_dimension_elements` (then walked and searched), `parse_series` and `parse_borders` | `fixtures/ins/`, and hostile seeds in `fuzz/seeds/ins_xml/`: a dimension, a series, a borders reply and a catalogue each nested 2,000 deep (#258), 4,000 sibling `Set` elements, a 64 KiB attribute value and a 64 KiB padded prolog comment (#260) |
| `interieur_html` | the interior ministry's `parse_listing` and `parse_detail` | `crates/tn-html-crawl/fixtures/` |
| `finances_workbook` | `tn_tabular::read_grid` on an XLS, then the rules that find the years, the units and the labels (#572) | `fixtures/publications/finances/` |
| `finances_bulletin` | `read_bulletin` on the words of the recorded bulletin of December 2025, or `read_rain_report` on those of the rainfall report of 25 December 2026, moved, changed, exchanged or removed by the input, and `read_list` when the input starts with `<` (#577) | the recorded pages of the ministry's list |
| `html_table` | `tn_html_crawl::read_tables` on every table of a page, then that no two cells of a row share a column (#569), and the wholesale prices of July 2026 (#589) | the recorded price files, lists and pages of the observatory, and in `fuzz/seeds/html_table/` a small table with every kind of span |

## What counts as a finding

![An input that makes a target abort is a finding: a stack overflow, a failed allocation, memory past the limit or a run past the timeout. A panic inside this repository's code is a finding too. A panic inside a dependency is not a finding, because the servers already contain those and turn one into a tool error.](../docs/assets/diagrams/fuzz-finding.svg)

An **abort**: a stack overflow, a failed allocation, memory past the limit, an input that
runs past the timeout. Those end the server's process from any thread, and nothing in it
can catch them.

A **panic inside a dependency** is not a finding. The servers already contain those:
`tn_mcp_common::off_the_workers` turns one into a tool error, and the PDF reader catches its
own. So `fuzz/src/lib.rs`, through `contained`, catches them here too, as production does.

A **panic inside this repository's code** is a finding. The lints deny `panic`, `unwrap` and
indexing there, so one that reaches the hook is a bug. `contained` aborts on it.

## Running it

Fuzzing needs a nightly toolchain and cargo-fuzz. The repository's `rust-toolchain.toml`
selects 1.94 even inside this directory, so name the nightly on the command:

```bash
rustup toolchain install nightly-2026-12-07 --profile minimal
cargo install cargo-fuzz --version 0.13.2 --locked
./fuzz/seed-corpus.sh
cd fuzz
ASAN_OPTIONS=quarantine_size_mb=32 \
  cargo +nightly-2026-12-07 fuzz run pdf_text corpus/pdf_text -- -max_total_time=600 -rss_limit_mb=512 -timeout=60
```

Two settings keep the memory limit from tripping on nothing:

- `ASAN_OPTIONS=quarantine_size_mb=32`: cargo-fuzz builds with AddressSanitizer, which keeps
  freed memory in a 256 MB quarantine. Resident memory then climbs across inputs whatever the
  code does. One pass over the PDF corpus peaked at 574 MB with the default and 86 MB at
  zero, while no single input passed 74 MB. 32 MB keeps use-after-free detection for the
  dependencies that use `unsafe`.
- The limits are the shipped ones divided by eight (`limits()` in `fuzz/src/lib.rs`). A byte
  budget lets a legitimate input cost several times itself, so at the shipped 256 MB budget
  the 512 MB ceiling would flag inputs the servers are meant to accept. At an eighth,
  crossing it means an input cost about sixteen times the budget.

`.github/workflows/fuzz.yml` runs every target for ten minutes each Sunday, with the same
nightly and the same limits. A crash is uploaded as the run's artifact. To reproduce one,
use `cargo +nightly-2026-12-07 fuzz run <target> <artifact>`.

## Run record

A first run was made on 2026-12-20, at commit `7e36132`, with `nightly-2026-12-07`
(rustc 1.102.0-nightly d25cb0721) and cargo-fuzz 0.13.2. Each of the nine targets ran for
120 seconds from the seed corpus, with `-rss_limit_mb=512 -timeout=60` and
`ASAN_OPTIONS=quarantine_size_mb=32`. No target crashed, timed out or passed the memory
limit, and no artifact was written.

| Target | Runs | Coverage points (`cov`) |
|---|---|---|
| `ins_xml` | 13,408 | 2,742 |
| `interieur_html` | 714 | 4,877 |
| `pdf_text` | 6,717 | 8,340 |
| `tabular_csv` | 11,209 | 1,525 |
| `tabular_delimited` | 46,216 | 1,984 |
| `tabular_sheet` | 710,439 | 1,253 |
| `tabular_tsv` | 624,371 | 2,020 |
| `tabular_xls` | 37,659 | 3,129 |
| `tabular_xlsx` | 414,243 | 4,828 |

Two minutes a target is a fifth of the weekly job's ten minutes, the machine was building and
testing other work at the same time, and `interieur_html` reached only 714 runs. A run this
short can find a shallow crash and says little about a deep one.

A second run was made on 2026-12-28, before the budget tables of `tn-publications-mcp` were offered to
anyone (#572). The parsers were those of commit `7cd1c4e`, with the same nightly, cargo-fuzz and limits,
for ten minutes a target. No target crashed, timed out or passed the memory limit.

| Target | Runs | Coverage points (`cov`) | Peak memory, MB |
|---|---|---|---|
| `finances_workbook` | 221,045 | 4,985 | 294 |
| `tabular_xls` | 113,773 | 4,429 | 293 |
| `pdf_text` | 15,907 | 9,553 | 369 |

A third run was made the same day, after the reader stopped unpacking the pictures of a report (#558),
on `pdf_text` alone, with the same nightly, cargo-fuzz and limits. It started from the seeds, among them
the new `pictures.pdf`, and from one rainfall and one energy report. In ten minutes it made 6,136 runs and
reached 10,696 coverage points, with a peak of 496 MB, about half of it the inputs it had kept in
memory. No input crashed the reader, timed out or passed the memory limit.

A fourth run was made the same day on `pdf_table`, the target that places the text of a page and reads its
rows, columns and checks (#568), with the same nightly, cargo-fuzz and limits. In ten minutes it made
8,472 runs and reached 10,531 coverage points, with a peak of 409 MB. No input crashed the reader, timed
out or passed the memory limit.

A fifth run was made the same day on `finances_bulletin`, the target that changes the words of a recorded
bulletin before its seven tables are read (#577), with the same nightly and cargo-fuzz, `-rss_limit_mb=512`,
`-timeout=20` and `-max_len=8192`. It started from four pages of the ministry's list and six files of
random changes. In ten minutes it made 15,341 runs and reached 7,402 coverage points, with a peak of
326 MB. No input crashed the reader, timed out or passed the memory limit.

A sixth run was made the same day on `pdf_text`, after the reader began to put Arabic in the order it is
read and to mark words without letters (#570), with the same nightly, cargo-fuzz and limits. It started from
the seeds and the three rainfall lists in `fixtures/publications/onagri`. In ten minutes it made 7,112 runs
and reached 11,936 coverage points, with a peak of 413 MB. No input crashed the reader, timed out or passed
the memory limit.

A seventh run was made the same day on `html_table`, the target that gives each cell of an HTML table its column
and reads the wholesale prices (#569, #589), with the same nightly and cargo-fuzz, `-rss_limit_mb=512`,
`-timeout=20` and `-max_len=131072`. In seven minutes it made 6,376 runs and reached 5,199 coverage points,
with a peak of 266 MB. No input crashed the reader, timed out or passed the memory limit.

An eighth run was made on 2026-12-28 on `finances_bulletin`, after it began to change the words of a full rainfall report too
(#587), with the same nightly and cargo-fuzz, `-rss_limit_mb=512`, `-timeout=20` and `-max_len=8192`. It started from four pages of the
ministry's list and twelve files of random changes. In ten minutes it made 12,050 runs and reached 15,137 coverage points, with
a peak of 222 MB. No input crashed the reader, timed out or passed the memory limit.

The weekly job in `.github/workflows/fuzz.yml` has not yet produced a result. Record its
first result here, with an issue number for each crash or timeout it finds. Every gate also
replays the INS seeds on stable (`crates/tn-ins-client/tests/seed_replay.rs`), which runs
every seed and every cut of it through the four parsers without a panic. That replay is not
fuzzing, and it finds nothing a new input would.

## The seeds

The files in `fuzz/seeds/` are the audit's reproductions, so every run starts from inputs
known to have aborted the server. The PDFs were written by the builders in
`crates/tn-tabular/tests/common/mod.rs`, the same ones `pdf_hostile.rs` uses. The two XLSX
files are the A1-plus-one-far-cell workbook from `crates/tn-tabular/tests/ingest.rs`: one with
the far cell at `XFD1048576`, one at `SR100000`. Everything else comes from the recorded
portal files already in the repository, copied by `fuzz/seed-corpus.sh`. `fuzz/corpus/` is what
libFuzzer grows and is not committed.
