# The parse worker: legacy XLS and PDF in a process of their own

This document answers three questions for a contributor: why legacy XLS files and PDFs are
parsed in a separate process, how that process is limited, and what the measurements say
about the limits. The memory ceiling is set from the measurement below (#370).

Status: implemented (#369). Decision:
[ADR-0009](decisions/ADR-0009-handling-untrusted-portal-content.md), decision 2.

![The server process starts its own executable in worker mode, sends one request on its standard input and reads one JSON answer from its standard output. If the worker runs too long, holds too much memory, writes too much or dies without an answer, the server kills it and the call fails with budget_exceeded.](../assets/diagrams/parse-worker.svg)

## Why two formats run in a worker

A legacy XLS workbook and a PDF are read by calamine, lopdf and pdf-extract. The guards in
`crates/tn-tabular` model what those parsers will allocate, but a model is an estimate, a
thread cannot be killed, and a failed allocation aborts the whole process. So the same
executable runs again in a hidden worker mode (`crates/tn-tabular/src/isolation.rs`) and
parses these two formats there.

XLSX, CSV, TSV, the statistics XML and the HTML pages stay in-process. Their cost is
measured below and bounded by the in-process guards.

## How a call runs

![A sequence. The program starts its own executable in worker mode and sends the request and the file's bytes. The worker parses while the program looks at its memory every ten milliseconds. If it finishes, it writes one JSON answer, a table, a text or a refusal, and ends. If it passes 28 seconds, 512 MiB or the output limit, or dies, the program kills it and the call fails with budget_exceeded.](../assets/diagrams/parse-worker-sequence.svg)

| Step | Where |
|---|---|
| The program calls `run_worker_if_requested` before anything else and `enable_worker_isolation` after it | the start of every program; the five CKAN ones through `tn_ckan_server::run_binary` |
| It starts `<its own executable> --tn-parse-worker` and writes one request: a length-prefixed JSON header with the format, the sheet or first page and the limits, then the file's bytes | the child's standard input |
| The child answers with one JSON value: the table, the page text, or a refusal in the words the model reads | its standard output |

The parent kills the child, and the call fails with `budget_exceeded`, when it runs past 28 seconds, when its resident
memory passes 512 MiB, when it writes more than twice the text budget, or when it dies without an answer. The run limit is
two seconds inside the 30-second parse deadline of `tn_mcp_common::off_the_workers`, so the kill comes before an
abandonment, and the slot is freed when the closure returns.

A refusal by the guards (a file past the text budget, a PDF with no text layer) reaches the caller with the same kind,
message and suggestion as an in-process parse. A server that never calls `enable_worker_isolation` (a test, a library
user) parses in-process.

## What the worker needs and does not promise

| Platform | How memory is read, every 10 ms |
|---|---|
| Linux | `/proc/<pid>/status`, the kernel's high-water mark, so a spike between two polls is still seen |
| macOS | `ps -o rss=`, written from the tool's documentation and not exercised by the repository's checks |
| Windows | `tasklist`, the same |
| Another, with no reading | the time limit and the output cap still apply, and a warning is logged |

The ceiling is polled, not enforced by the kernel, so an allocation that outruns one poll can overshoot before the kill;
the in-process guards still bound what a file may ask for. The implementation has no `unsafe` code and no new crate.
ADR-0009's fallback (both formats off by default) applies only if the worker proves unworkable on a platform. Operators see
a second short-lived process of the same name while a legacy XLS or a PDF is read.

## Measurement (#370)

The inputs are recorded fixtures and files generated in the tests; no portal was contacted.
The build is a debug build on Linux with 4 cores, measured on 2026-12-19. Memory is the
worker's peak resident size; times include starting the process. A worker that finishes
within one poll (10 ms) is never read, and the test prints its peak as 0 MiB; the small
peaks of the three fastest refusals below were read on slower runs.

Reproduce the measurements with these two commands:

```sh
cargo test -p tn-ckan-server --test worker_isolation -- --nocapture
cargo test -p tn-ins-client --test xml_cost -- --nocapture
```

The generators are in `crates/tn-tabular/tests/common/` and the cases are in
`crates/tn-ckan-server/tests/worker_isolation.rs` and
`crates/tn-ins-client/tests/xml_cost.rs`.

Start-up cost: a worker at rest holds about 7 MiB resident, and starting one and parsing the
779-byte PDF fixture took about 15 ms on average over 20 runs. That is the price of every
legacy XLS or PDF read, on top of a download of at least a few hundred milliseconds.

| Input (in a worker) | File bytes | Outcome | Peak MiB | Seconds |
|---|---|---|---|---|
| XLS, one 32,767-character string named by 80,000 cells (the CR-007 shape) | 1,167,360 | refused, text past the budget | 12 | 0.03 |
| XLS, 8,000-character string, 60,000 cells (480 MB of text) | 864,256 | refused, text past the budget | 11 | 0.03 |
| XLS, 8,000-character string, 5,000 cells (40 MB of text) | 94,208 | read, 38 MiB of JSON | 125 | 0.95 |
| XLS, 8,000-character string, 11,000 cells (88 MB of text, the most the budget lets through) | 176,128 | read, 83 MiB of JSON | 263 | 2.22 |
| PDF, one page of 300,000 drawing operations (about 190 MB parsed), no text | 9,210 | refused, no text layer | 175 | 0.95 |
| PDF, a font map of 20,000 characters per code and 100,000 glyphs (the CR-010 shape) | 80,839 | refused, font map destination | 10 | 0.02 |

The statistics XML stays in the server process. Each case below runs in a process of its
own, and the peak includes the body held in memory:

| Input | Body bytes | Outcome | Peak MiB | Seconds |
|---|---|---|---|---|
| 32 levels of nesting, the deepest accepted | 1,199 | read, 32 elements | 2 | 0.00 |
| 100,000 levels of nesting (the CR-006 shape) | 3,600,047 | refused at the depth cap | 7 | 0.00 |
| 100,000 flat elements, the most accepted | 2,700,047 | read | 34 | 1.06 |
| Flat elements to the 32 MiB response cap | 33,554,459 | refused at the element cap | 66 | 0.87 |

Every file of the CR-006, CR-007 and CR-010 shapes ends as a refusal in under 300 MiB, in a
worker or in-process. The files the guards let through peak at 263 MiB (XLS) and 175 MiB
(PDF page) at the extremes the guards admit; the PDF specification, the largest real
document measured on 2026-12-07 (22 MB), took 268 MB to parse
(`crates/tn-tabular/src/limits.rs`).

Twenty-nine monthly energy reports, from September 2017 to October 2026, were read on 2026-12-28
with their pictures overwritten (#558). They are 1.2 to 5 MB each and hold 33 to 1,090 pictures.
Each took under half a second and at most 50 MB in a release build. Before, 14 were refused.

The reader that keeps the place of each number (`extract_placed_text`, #568) uses the same worker, the
same checks and the same limits. On 2026-12-28 it read every page of 115 reports of the three
publishers of files: 40 rainfall reports, 34 energy reports and 41 documents of the budget page. The
longest time was 1.1 seconds, the highest memory 102 MB, in a release build. Three pages could not be
read, each in another file, and the other pages of those files were. One call reads at most 40 pages.

## The ceiling

![Peak memory of the parse worker in MiB, on a scale that ends at the ceiling of 512. Files that hide huge text or fonts are refused at 10 to 12. An old workbook with 40 MB of text takes 125. A PDF page with 300,000 drawing operations takes 175. The largest old workbook that the guards let through takes 263, about half of the ceiling.](../assets/diagrams/worker-peaks.svg)

The ceiling is **512 MiB** (`MEMORY_CEILING_BYTES`). That is about twice the worst
guard-passing XLS measured here (263 MiB) and the real 22 MB specification (268 MB), so no
file the guards accept is killed. It is also half of the parsed-bytes budget
(`IngestLimits::max_parsed_bytes`, 1 GiB), which ADR-0009 sets as the most it may be. A file
the guards model above 512 MiB but accept is killed and fails with `budget_exceeded`; no
real document measured came near it.

Reconsider if a real portal file is refused for memory: raise the constant towards the 1 GiB
budget and record the file.

The run limit and the ceiling are values in `isolation.rs`; the tests run workers under
tighter limits through `enable_worker_isolation_with`.

## Resources published only as XLS or PDF

The national catalogue lists 492 XLS and 419 PDF resources (counted 2026-08-01)
([`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md)); they are files
this worker serves, beside those that `tn-publications-mcp` reads from publishers' own sites. Which of the
catalogue's resources exist in no other format was not counted.
