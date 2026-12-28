//! Legacy XLS and PDF files read in a worker process (#369, ADR-0009 decision 2).
//!
//! # Why
//!
//! calamine and lopdf with pdf-extract run on portal bytes, and the in-process guards in this
//! crate are estimates of what they will allocate. A thread cannot be killed and a failed
//! allocation aborts the whole process, so a file the guards misjudge can take every caller of
//! a remote server down (CR-007, CR-010). Only a separate process contains that.
//!
//! # How
//!
//! The server runs its own executable again with the hidden argument [`WORKER_ARG`]. The
//! binaries call [`run_worker_if_requested`] before anything else; in worker mode the process
//! reads one request from standard input (a length-prefixed JSON header, then the file's
//! bytes), parses, writes one JSON answer to standard output and exits. The parent
//! ([`parse_sheet_isolated`], [`extract_pdf_pages_isolated`], [`extract_placed_text_isolated`])
//! feeds the child, collects its answer and kills it when
//!
//! - it runs past [`RUN_LIMIT`], two seconds inside the 30-second run limit of
//!   `tn_mcp_common::blocking`, so the kill, not the abandoned thread, ends the parse and the
//!   parsing slot comes back at once;
//! - its resident memory passes [`MEMORY_CEILING_BYTES`], read by polling the operating system
//!   every [`POLL_INTERVAL`]; or
//! - it answers with more than the output cap, or dies without an answer (an aborted
//!   allocation).
//!
//! Each of these fails the call with `budget_exceeded`, and the server keeps serving.
//!
//! No `unsafe` code and no new crate: the memory reader is `/proc/<pid>/status` on Linux, `ps`
//! on macOS and `tasklist` on Windows. XLSX, CSV and the XML and HTML parsers stay in-process.
//!
//! # What is not promised
//!
//! The ceiling is polled, not enforced by the kernel: an allocation that grows faster than one
//! poll can overshoot it before the kill. On Linux the high-water mark is read, so the
//! overshoot is seen, not missed; the in-process guards still bound what a file may ask for. The
//! macOS and Windows readers were written against their documented output and not run in the
//! repository's checks. When a platform gives no reading, the time limit and the output cap
//! still apply and a warning is logged once.
//!
//! A server that never calls [`enable_worker_isolation`] (a test, a library user) parses
//! in-process exactly as before.

use std::io::{Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tn_mcp_common::blocking::PARSE_DEADLINE;
use tn_mcp_common::{ToolErrorKind, ToolFailure};

use crate::error::TabularError;
use crate::format::TabularFormat;
use crate::limits::IngestLimits;
use crate::pdf::{PdfError, PdfText};
use crate::pdf_placed::PlacedPages;
use crate::table::{SheetGrid, TabularTable};

/// The hidden first argument that turns a server executable into a parse worker.
pub const WORKER_ARG: &str = "--tn-parse-worker";

/// How long a worker may run before the parent kills it.
///
/// Two seconds inside [`PARSE_DEADLINE`]: the deadline abandons a parse that is still running,
/// and an abandoned parse keeps its slot, so the kill has to come first.
pub const RUN_LIMIT: Duration = Duration::from_secs(PARSE_DEADLINE.as_secs() - 2);

/// How often the parent looks at the worker's memory.
pub const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// The most resident memory a worker may use before the parent kills it.
///
/// Set from the measurement in `docs/05-architecture/parser-worker.md` (#370).
pub const MEMORY_CEILING_BYTES: u64 = 512 << 20;

/// The most output a worker may write, as a multiple of the text budget
/// ([`IngestLimits::max_uncompressed_bytes`]); JSON escapes and the cell wrappers cost the rest.
const OUTPUT_FACTOR: u64 = 2;

static WORKER: OnceLock<(PathBuf, Supervision)> = OnceLock::new();

/// Read parses of legacy XLS and PDF files in worker processes from now on.
///
/// Called by each server binary, after [`run_worker_if_requested`]. The worker is the running
/// executable. When its path cannot be found the parses stay in-process, and a warning says so.
pub fn enable_worker_isolation() {
    match std::env::current_exe() {
        Ok(exe) => enable_worker_isolation_with(exe, Supervision::standard()),
        Err(error) => tracing::warn!(
            %error,
            "the running executable's path is unknown: legacy XLS and PDF files are parsed in \
             this process, not in a worker"
        ),
    }
}

/// [`enable_worker_isolation`] with the executable and the limits chosen by the caller: for
/// the measurement and the tests, which run workers under tighter limits than a server does.
/// The first call wins.
pub fn enable_worker_isolation_with(exe: PathBuf, supervision: Supervision) {
    let _ = WORKER.set((exe, supervision));
}

/// Whether [`enable_worker_isolation`] found an executable to run.
#[must_use]
pub fn worker_isolation_enabled() -> bool {
    WORKER.get().is_some()
}

/// What the parent sends first: the job and its bounds.
#[derive(Serialize, Deserialize)]
struct Request {
    job: Job,
    limits: IngestLimits,
}

/// What to parse.
#[derive(Serialize, Deserialize)]
enum Job {
    /// A workbook, as a table.
    Table {
        format: TabularFormat,
        sheet: Option<String>,
    },
    /// A workbook's sheet, as cells in their places.
    Grid {
        format: TabularFormat,
        sheet: Option<String>,
    },
    /// A PDF, as text from `first_page`.
    Pdf { first_page: usize },
    /// Pages of a PDF, as pieces of text with their place.
    Placed { pages: Vec<u32> },
}

/// What the worker answers.
#[derive(Serialize, Deserialize)]
enum Answer {
    Table(Box<TabularTable>),
    Grid(Box<SheetGrid>),
    Pdf(PdfText),
    Placed(PlacedPages),
    /// A property of the file, already put in the words the model reads.
    Refused {
        /// A budget refusal rather than an unreadable file.
        budget: bool,
        message: String,
        suggestion: Option<String>,
    },
}

/// If this process was started as a parse worker, be one and say so.
///
/// Call it first in `main`. Returns `true` when the process was a worker and is done; the
/// caller returns at once.
#[must_use]
pub fn run_worker_if_requested() -> bool {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new(WORKER_ARG)) {
        return false;
    }
    if let Err(error) = worker() {
        // stderr is the parent's `/dev/null`; the exit status is what it reads.
        eprintln!("parse worker failed: {error}");
        std::process::exit(2);
    }
    true
}

/// The worker's whole life: one request in, one answer out.
fn worker() -> std::io::Result<()> {
    let mut input = Vec::new();
    std::io::stdin().lock().read_to_end(&mut input)?;
    let mut out = std::io::stdout().lock();
    out.write_all(&answer_request(&input))?;
    out.flush()
}

/// Answer one request as the worker does: the bytes it would write to standard output.
///
/// Public for programs that stand in for the worker in tests and measurements; a server
/// never calls it.
#[must_use]
pub fn answer_request(input: &[u8]) -> Vec<u8> {
    serde_json::to_vec(&answer(input)).unwrap_or_default()
}

/// The request's header, then the file's bytes.
fn split(input: &[u8]) -> Option<(Request, &[u8])> {
    let (len, rest) = input.split_first_chunk::<4>()?;
    let len = usize::try_from(u32::from_le_bytes(*len)).ok()?;
    let header = rest.get(..len)?;
    let payload = rest.get(len..)?;
    Some((serde_json::from_slice(header).ok()?, payload))
}

fn answer(input: &[u8]) -> Answer {
    let Some((request, payload)) = split(input) else {
        return Answer::Refused {
            budget: false,
            message: "the parse worker was given a request it could not read".to_owned(),
            suggestion: None,
        };
    };
    perform(request, payload)
}

fn perform(request: Request, payload: &[u8]) -> Answer {
    // A parser that panics on a hostile file is a property of the file, as in
    // `tn_mcp_common::blocking`.
    catch_unwind(AssertUnwindSafe(|| match request.job {
        Job::Table { format, sheet } => {
            match crate::parse_sheet(payload, format, &request.limits, sheet.as_deref()) {
                Ok(table) => Answer::Table(Box::new(table)),
                Err(error) => table_refusal(error),
            }
        }
        Job::Grid { format, sheet } => {
            match crate::read_grid(payload, format, &request.limits, sheet.as_deref()) {
                Ok(grid) => Answer::Grid(Box::new(grid)),
                Err(error) => table_refusal(error),
            }
        }
        Job::Pdf { first_page } => {
            match crate::pdf::extract_pages(payload, &request.limits, first_page) {
                Ok(text) => Answer::Pdf(text),
                Err(error) => pdf_refusal(&error),
            }
        }
        Job::Placed { pages } => {
            match crate::extract_placed_text(payload, &request.limits, &pages) {
                Ok(placed) => Answer::Placed(placed),
                Err(error) => pdf_refusal(&error),
            }
        }
    }))
    .unwrap_or_else(|_| Answer::Refused {
        budget: false,
        message: "the parser failed on this file".to_owned(),
        suggestion: None,
    })
}

fn table_refusal(error: TabularError) -> Answer {
    let failure = ToolFailure::from(error);
    Answer::Refused {
        budget: failure.kind() == ToolErrorKind::BudgetExceeded,
        message: failure.message().to_owned(),
        suggestion: failure.suggestion().map(str::to_owned),
    }
}

fn pdf_refusal(error: &PdfError) -> Answer {
    Answer::Refused {
        budget: matches!(error, PdfError::DecompressionBomb { .. }),
        message: error.to_string(),
        suggestion: None,
    }
}

fn refusal_failure(budget: bool, message: String, suggestion: Option<String>) -> ToolFailure {
    let kind = if budget {
        ToolErrorKind::BudgetExceeded
    } else {
        ToolErrorKind::UnsupportedResource
    };
    let failure = ToolFailure::new(kind, message);
    match suggestion {
        Some(suggestion) => failure.suggesting(suggestion),
        None => failure,
    }
}

/// Parse a workbook as [`crate::parse_sheet`] does, in a worker when the format is legacy XLS
/// and isolation is on.
///
/// Blocking: call it inside `tn_mcp_common::off_the_workers`, which holds the parsing slot.
///
/// # Errors
///
/// The parse's own refusals as a [`ToolFailure`], and `budget_exceeded` when the worker was
/// killed or died.
pub fn parse_sheet_isolated(
    bytes: &[u8],
    format: TabularFormat,
    limits: &IngestLimits,
    sheet: Option<&str>,
) -> Result<TabularTable, ToolFailure> {
    let Some((exe, supervision)) = WORKER.get().filter(|_| format == TabularFormat::Xls) else {
        return crate::parse_sheet(bytes, format, limits, sheet).map_err(ToolFailure::from);
    };
    let job = Job::Table {
        format,
        sheet: sheet.map(str::to_owned),
    };
    match ask(
        exe,
        supervision,
        job,
        limits,
        bytes,
        "reading the spreadsheet",
    )? {
        Answer::Table(table) => Ok(*table),
        other => Err(unexpected(&other)),
    }
}

/// Read a sheet's cells in place as [`crate::read_grid`] does, in a worker when the format is
/// legacy XLS and isolation is on.
///
/// Blocking: call it inside `tn_mcp_common::off_the_workers`, which holds the parsing slot.
///
/// # Errors
///
/// As [`parse_sheet_isolated`].
pub fn read_grid_isolated(
    bytes: &[u8],
    format: TabularFormat,
    limits: &IngestLimits,
    sheet: Option<&str>,
) -> Result<SheetGrid, ToolFailure> {
    let Some((exe, supervision)) = WORKER.get().filter(|_| format == TabularFormat::Xls) else {
        return crate::read_grid(bytes, format, limits, sheet).map_err(ToolFailure::from);
    };
    let job = Job::Grid {
        format,
        sheet: sheet.map(str::to_owned),
    };
    match ask(
        exe,
        supervision,
        job,
        limits,
        bytes,
        "reading the spreadsheet",
    )? {
        Answer::Grid(grid) => Ok(*grid),
        other => Err(unexpected(&other)),
    }
}

/// Extract PDF text as [`crate::pdf::extract_pages`] does, in a worker when isolation is on.
///
/// `file_at` names where the file itself can be had, for the failure's suggestion. Blocking:
/// call it inside `tn_mcp_common::off_the_workers`.
///
/// # Errors
///
/// As [`parse_sheet_isolated`].
pub fn extract_pdf_pages_isolated(
    bytes: &[u8],
    limits: &IngestLimits,
    first_page: usize,
    file_at: &str,
) -> Result<PdfText, ToolFailure> {
    match ask_about_pdf(Job::Pdf { first_page }, bytes, limits, file_at)? {
        Answer::Pdf(text) => Ok(text),
        other => Err(unexpected(&other)),
    }
}

/// Read pages of a PDF as [`crate::extract_placed_text`] does, in a worker when isolation is on.
///
/// Blocking, and `file_at` as for [`extract_pdf_pages_isolated`].
///
/// # Errors
///
/// As [`parse_sheet_isolated`].
pub fn extract_placed_text_isolated(
    bytes: &[u8],
    limits: &IngestLimits,
    pages: &[u32],
    file_at: &str,
) -> Result<PlacedPages, ToolFailure> {
    let job = Job::Placed {
        pages: pages.to_vec(),
    };
    match ask_about_pdf(job, bytes, limits, file_at)? {
        Answer::Placed(placed) => Ok(placed),
        other => Err(unexpected(&other)),
    }
}

/// The answer to a PDF job, from a worker or, without isolation, from this process. A failure
/// says where the file is.
fn ask_about_pdf(
    job: Job,
    bytes: &[u8],
    limits: &IngestLimits,
    file_at: &str,
) -> Result<Answer, ToolFailure> {
    let answered = match WORKER.get() {
        Some((exe, supervision)) => ask(exe, supervision, job, limits, bytes, "reading the PDF"),
        None => {
            let request = Request {
                job,
                limits: limits.clone(),
            };
            match perform(request, bytes) {
                Answer::Refused {
                    budget,
                    message,
                    suggestion,
                } => Err(refusal_failure(budget, message, suggestion)),
                answer => Ok(answer),
            }
        }
    };
    answered.map_err(|failure| match failure.suggestion() {
        Some(_) => failure,
        None => ToolFailure::new(failure.kind(), failure.message())
            .suggesting(format!("The file itself is at {file_at}.")),
    })
}

fn unexpected(_: &Answer) -> ToolFailure {
    ToolFailure::internal("the parse worker answered a different job than it was given")
}

/// The limits a worker runs under.
#[derive(Debug, Clone, Copy)]
pub struct Supervision {
    /// Killed after this long.
    pub run_limit: Duration,
    /// Killed when its resident memory passes this.
    pub memory_ceiling: u64,
}

impl Supervision {
    /// [`RUN_LIMIT`] and [`MEMORY_CEILING_BYTES`].
    #[must_use]
    pub const fn standard() -> Self {
        Self {
            run_limit: RUN_LIMIT,
            memory_ceiling: MEMORY_CEILING_BYTES,
        }
    }
}

/// How one run of a worker went.
#[derive(Debug)]
pub struct Observed {
    /// What the worker wrote, or why it was stopped.
    pub result: Result<Vec<u8>, Stopped>,
    /// The most resident memory seen while it ran, in bytes; 0 when the system gave no reading.
    pub peak_memory: u64,
    /// How long it ran.
    pub elapsed: Duration,
}

/// Why a worker did not answer.
#[derive(Debug)]
pub enum Stopped {
    /// The worker could not be started.
    Start(String),
    /// Killed at the run limit.
    TimedOut,
    /// Killed past the memory ceiling, with the reading that did it.
    OverMemory(u64),
    /// Killed for writing more than the output cap.
    OutputTooLarge,
    /// Ended without an answer: an aborted allocation, a stack overflow, a crash.
    Died(String),
}

fn ask(
    exe: &Path,
    supervision: &Supervision,
    job: Job,
    limits: &IngestLimits,
    bytes: &[u8],
    what: &str,
) -> Result<Answer, ToolFailure> {
    let cap = limits.max_uncompressed_bytes.saturating_mul(OUTPUT_FACTOR);
    let request = Request {
        job,
        limits: limits.clone(),
    };
    let observed = run_worker(exe, supervision, &request, bytes, cap);
    let out = stop_failure(observed.result, what, supervision)?;
    let answer = serde_json::from_slice::<Answer>(&out).map_err(|error| {
        tracing::warn!(%error, "the parse worker's answer did not read");
        ToolFailure::internal("the parse worker's answer could not be read")
    })?;
    match answer {
        Answer::Refused {
            budget,
            message,
            suggestion,
        } => Err(refusal_failure(budget, message, suggestion)),
        other => Ok(other),
    }
}

fn stop_failure(
    result: Result<Vec<u8>, Stopped>,
    what: &str,
    supervision: &Supervision,
) -> Result<Vec<u8>, ToolFailure> {
    let download = "This file is too costly to read here; give the user its download URL instead.";
    let budget = |message: String| {
        ToolFailure::new(ToolErrorKind::BudgetExceeded, message).suggesting(download)
    };
    match result {
        Ok(out) => Ok(out),
        Err(Stopped::Start(error)) => Err(ToolFailure::internal(format!(
            "{what} needs a parse worker process and it could not be started: {error}"
        ))),
        Err(Stopped::TimedOut) => Err(budget(format!(
            "{what} took longer than {} s and its worker process was stopped",
            supervision.run_limit.as_secs()
        ))),
        Err(Stopped::OverMemory(rss)) => Err(budget(format!(
            "{what} used {} MiB of memory, more than the {} MiB allowed, and its worker \
             process was stopped",
            rss >> 20,
            supervision.memory_ceiling >> 20
        ))),
        Err(Stopped::OutputTooLarge) => Err(budget(format!(
            "{what} produced more text than the budget allows and its worker process was stopped"
        ))),
        Err(Stopped::Died(how)) => Err(budget(format!(
            "{what} ended its worker process without an answer ({how}); a file that makes \
             the parser run out of memory does this"
        ))),
    }
}

/// Run `exe` as a worker on one request and supervise it.
///
/// The process-level half of this module, public so the measurement program and the tests can
/// drive a worker directly. `output_cap` bounds what the worker may write.
#[must_use]
pub fn run_worker_bytes(
    exe: &Path,
    supervision: &Supervision,
    request_json: &[u8],
    payload: &[u8],
    output_cap: u64,
) -> Observed {
    let mut head = Vec::with_capacity(request_json.len() + 4);
    let len = u32::try_from(request_json.len()).unwrap_or(u32::MAX);
    head.extend_from_slice(&len.to_le_bytes());
    head.extend_from_slice(request_json);
    supervise(exe, supervision, &head, payload, output_cap)
}

fn run_worker(
    exe: &Path,
    supervision: &Supervision,
    request: &Request,
    payload: &[u8],
    output_cap: u64,
) -> Observed {
    match serde_json::to_vec(request) {
        Ok(json) => run_worker_bytes(exe, supervision, &json, payload, output_cap),
        Err(error) => Observed {
            result: Err(Stopped::Start(error.to_string())),
            peak_memory: 0,
            elapsed: Duration::ZERO,
        },
    }
}

/// A request for a legacy workbook, as the bytes [`run_worker_bytes`] takes; for the
/// measurement program.
#[must_use]
pub fn table_request_json(limits: &IngestLimits) -> Vec<u8> {
    serde_json::to_vec(&Request {
        job: Job::Table {
            format: TabularFormat::Xls,
            sheet: None,
        },
        limits: limits.clone(),
    })
    .unwrap_or_default()
}

/// A request for a PDF's text from page 1; for the measurement program.
#[must_use]
pub fn pdf_request_json(limits: &IngestLimits) -> Vec<u8> {
    serde_json::to_vec(&Request {
        job: Job::Pdf { first_page: 1 },
        limits: limits.clone(),
    })
    .unwrap_or_default()
}

fn supervise(
    exe: &Path,
    supervision: &Supervision,
    head: &[u8],
    payload: &[u8],
    output_cap: u64,
) -> Observed {
    let started = Instant::now();
    let spawned = Command::new(exe)
        .arg(WORKER_ARG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            return Observed {
                result: Err(Stopped::Start(error.to_string())),
                peak_memory: 0,
                elapsed: started.elapsed(),
            };
        }
    };
    let (Some(mut stdin), Some(mut stdout)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Observed {
            result: Err(Stopped::Start("no pipes to the worker".to_owned())),
            peak_memory: 0,
            elapsed: started.elapsed(),
        };
    };
    let too_much = AtomicBool::new(false);
    let pid = child.id();
    std::thread::scope(|scope| {
        // Both pipes are fed and drained on threads of their own: the worker reads everything
        // before it answers, and a full pipe in either direction would stop both sides.
        scope.spawn(move || {
            let _ = stdin
                .write_all(head)
                .and_then(|()| stdin.write_all(payload));
        });
        let reader = scope.spawn(|| {
            let mut out = Vec::new();
            let mut chunk = vec![0_u8; 64 * 1024];
            loop {
                match stdout.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        out.extend_from_slice(chunk.get(..n).unwrap_or_default());
                        if out.len() as u64 > output_cap {
                            too_much.store(true, Ordering::Release);
                            break;
                        }
                    }
                }
            }
            out
        });

        let mut peak = 0_u64;
        let mut unreadable_warned = false;
        let verdict: Result<ExitStatus, Stopped> = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => {}
                Err(error) => break Err(Stopped::Died(error.to_string())),
            }
            if started.elapsed() >= supervision.run_limit {
                break Err(Stopped::TimedOut);
            }
            if too_much.load(Ordering::Acquire) {
                break Err(Stopped::OutputTooLarge);
            }
            match resident_bytes(pid) {
                Some(rss) => {
                    peak = peak.max(rss);
                    if rss > supervision.memory_ceiling {
                        break Err(Stopped::OverMemory(rss));
                    }
                }
                None if !unreadable_warned && started.elapsed() > Duration::from_secs(1) => {
                    unreadable_warned = true;
                    tracing::warn!(
                        pid,
                        "the worker's memory could not be read: only the time limit applies"
                    );
                }
                None => {}
            }
            std::thread::sleep(POLL_INTERVAL);
        };
        if verdict.is_err() {
            let _ = child.kill();
        }
        let status = child.wait();
        let out = reader.join().unwrap_or_default();
        let result = match verdict {
            Err(stopped) => Err(stopped),
            Ok(_) if too_much.load(Ordering::Acquire) => Err(Stopped::OutputTooLarge),
            Ok(exit) if exit.success() && !out.is_empty() => Ok(out),
            Ok(exit) => Err(Stopped::Died(describe(status.as_ref().unwrap_or(&exit)))),
        };
        Observed {
            result,
            peak_memory: peak,
            elapsed: started.elapsed(),
        }
    })
}

fn describe(status: &ExitStatus) -> String {
    status
        .code()
        .map_or_else(|| format!("{status}"), |code| format!("exit status {code}"))
}

/// The worker's resident memory in bytes, or `None` when the system gives no reading.
///
/// Linux: the high-water mark, so a spike between two polls is still seen.
#[cfg(target_os = "linux")]
fn resident_bytes(pid: u32) -> Option<u64> {
    // Until the child has run `exec` it is a copy of this process, and its memory reading is
    // this process's: a server that once held a large table would be killing its own worker.
    // After `exec` the command line names the worker argument.
    let command = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    if !command
        .split(|byte| *byte == 0)
        .any(|word| word == WORKER_ARG.as_bytes())
    {
        return None;
    }
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let kib = |key: &str| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|digits| digits.parse::<u64>().ok())
    };
    kib("VmHWM:").or_else(|| kib("VmRSS:")).map(|k| k * 1024)
}

/// macOS: `ps -o rss=` prints the resident size in KiB.
#[cfg(target_os = "macos")]
fn resident_bytes(pid: u32) -> Option<u64> {
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<u64>()
        .ok()
        .map(|k| k * 1024)
}

/// Windows: `tasklist` prints the working set as `12,345 K`; the digits are read and the unit
/// is KiB whatever the language.
#[cfg(windows)]
fn resident_bytes(pid: u32) -> Option<u64> {
    let out = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let memory = text.trim().rsplit("\",\"").next()?;
    let digits: String = memory.chars().filter(char::is_ascii_digit).collect();
    digits.parse::<u64>().ok().map(|k| k * 1024)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn resident_bytes(_pid: u32) -> Option<u64> {
    None
}
