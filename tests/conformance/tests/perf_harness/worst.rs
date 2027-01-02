//! The heaviest legal call per tool: CPU time and peak memory (#241).
//!
//! "Legal" means a call the tool accepts: a file at the edge of `IngestLimits` (and under the
//! 32 MiB download cap), the widest window, the most indicators a call may name. Each case
//! runs in a **child process** of this test binary so its peak resident memory is its own and
//! not what an earlier case left behind: the parent starts the child with `PERF_CASE=<id>`,
//! the child builds its input (not measured), runs the call, and prints one `PERF_RESULT`
//! line. CPU time is user plus system time of the whole child process over the call.
//!
//! The parser cases call `tn_tabular` directly: the download path of `read_tabular_resource`
//! and `read_pdf_resource` is allowed only to the portals' own hosts and cannot be pointed at
//! a loopback socket, and the cost of those tools is the parse. The server cases drive the
//! real tool over the stdio pipe, at its widest arguments.

use std::io::Write as _;
use std::time::Instant;

use serde_json::{Value, json};

use crate::cases::{self, Family, Step};
use crate::portal::Portal;
use crate::probe::{self, MemoryWindow};
use crate::run::{self, Transport};

/// One case: an id, the tool it stands for and what the call is.
pub(crate) struct Case {
    pub(crate) id: &'static str,
    pub(crate) tool: &'static str,
    pub(crate) call: &'static str,
    /// An input at the edge of the limits, too slow in a debug build for the default run.
    pub(crate) edge: bool,
}

pub(crate) const CASES: &[Case] = &[
    Case {
        id: "csv-at-the-cell-cap",
        tool: "read_tabular_resource",
        call: "CSV, 100,000 rows by 49 columns (4.9 million cells, 29 MB), parsed with the default limits",
        edge: true,
    },
    Case {
        id: "xlsx-at-the-row-cap",
        tool: "read_tabular_resource",
        call: "XLSX, 100,000 rows by 10 numeric columns, one sheet",
        edge: true,
    },
    Case {
        id: "xlsx-largest-recorded",
        tool: "read_environment_inventory",
        call: "the recorded ANGED inventory workbook (23 KB), parsed",
        edge: false,
    },
    Case {
        id: "xls-far-cell-refused",
        tool: "read_tabular_resource",
        call: "the recorded hostile XLS whose one cell is a long way from the origin: refused before expansion",
        edge: false,
    },
    Case {
        id: "pdf-200-pages",
        tool: "read_pdf_resource",
        call: "PDF, 200 pages of text built in memory, from page 1 with the default window",
        edge: false,
    },
    Case {
        id: "tool-search_tunisian_open_data",
        tool: "search_tunisian_open_data",
        call: "the widest window (limit 50) over a 50-row recorded-shape answer",
        edge: false,
    },
    Case {
        id: "tool-get_dataset_metadata",
        tool: "get_dataset_metadata",
        call: "the recorded package record",
        edge: false,
    },
    Case {
        id: "tool-list_themes",
        tool: "list_themes",
        call: "the recorded group list",
        edge: false,
    },
    Case {
        id: "tool-search-ckan",
        tool: "search",
        call: "generic search over the recorded catalogue answer",
        edge: false,
    },
    Case {
        id: "tool-list_portals",
        tool: "list_portals",
        call: "the portal registry, no request",
        edge: false,
    },
    Case {
        id: "tool-list_ins_cubes",
        tool: "list_ins_cubes",
        call: "the recorded 78-cube catalogue",
        edge: false,
    },
    Case {
        id: "tool-describe_ins_cube",
        tool: "describe_ins_cube",
        call: "C_NSO, the cube with the most dimensions",
        edge: false,
    },
    Case {
        id: "tool-search_ins_indicators",
        tool: "search_ins_indicators",
        call: "a query scanning the largest recorded dimension (236 KB of XML)",
        edge: false,
    },
    Case {
        id: "tool-get_ins_observations",
        tool: "get_ins_observations",
        call: "20 indicators, the most a call may name, no region filter",
        edge: false,
    },
    Case {
        id: "tool-search-ins",
        tool: "search",
        call: "generic search over the recorded catalogue",
        edge: false,
    },
    Case {
        id: "tool-list_environment_inventories",
        tool: "list_environment_inventories",
        call: "the recorded ministry page",
        edge: false,
    },
    Case {
        id: "tool-read_environment_inventory",
        tool: "read_environment_inventory",
        call: "ANGED, the widest window",
        edge: false,
    },
    Case {
        id: "tool-search-environment",
        tool: "search",
        call: "generic search over the recorded page",
        edge: false,
    },
    Case {
        id: "tool-search_interior_datasets",
        tool: "search_interior_datasets",
        call: "the recorded listing, the widest window",
        edge: false,
    },
    Case {
        id: "tool-get_interior_dataset",
        tool: "get_interior_dataset",
        call: "the largest recorded detail page",
        edge: false,
    },
    Case {
        id: "tool-get_administrative_divisions",
        tool: "get_administrative_divisions",
        call: "all governorates with delegation names (four pages, 392 KB)",
        edge: false,
    },
    Case {
        id: "tool-search-interior",
        tool: "search",
        call: "generic search over the recorded listing",
        edge: false,
    },
    Case {
        id: "tool-list_publications",
        tool: "list_publications",
        call: "the server's own list",
        edge: false,
    },
    Case {
        id: "tool-read_publication_table",
        tool: "read_publication_table",
        call: "the recorded tax-revenue workbook (66 KB), every year",
        edge: false,
    },
    Case {
        id: "tool-search-publications",
        tool: "search",
        call: "generic search over the server's own list",
        edge: false,
    },
    Case {
        id: "tool-find_administrative_areas",
        tool: "find_administrative_areas",
        call: "the longest page of sectors that one page may hold",
        edge: false,
    },
    Case {
        id: "tool-find_containing_areas",
        tool: "find_containing_areas",
        call: "a point in the capital, against every outline",
        edge: false,
    },
    Case {
        id: "tool-find_geographic_features",
        tool: "find_geographic_features",
        call: "the schools near a point: 6,104 records of the copy and the map of a city",
        edge: false,
    },
    Case {
        id: "tool-read_grid_values",
        tool: "read_grid_values",
        call: "people in a cell, from a site that sends the whole file of 24 MB and no part of it",
        edge: false,
    },
    Case {
        id: "tool-find_geographic_sources",
        tool: "find_geographic_sources",
        call: "the first source of each indicator of the largest theme",
        edge: false,
    },
    Case {
        id: "tool-get_geographic_evidence",
        tool: "get_geographic_evidence",
        call: "the people of a unit beside the people of a cell, which is the same file of 24 MB",
        edge: false,
    },
];

pub(crate) fn xlsx(rows: usize, columns: usize) -> Vec<u8> {
    use std::io::Write as _;
    let mut out = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut file = |name: &str, body: &[u8]| {
            zip.start_file(name, options).expect("start");
            zip.write_all(body).expect("write");
        };
        file("[Content_Types].xml", br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#);
        file("_rels/.rels", br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#);
        file("xl/workbook.xml", br#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Feuil1" sheetId="1" r:id="rId1"/></sheets></workbook>"#);
        file("xl/_rels/workbook.xml.rels", br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#);
        let mut sheet = String::from(
            r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
        );
        for r in 1..=rows {
            sheet.push_str(&format!("<row r=\"{r}\">"));
            for c in 0..columns {
                let letter = char::from(b'A' + u8::try_from(c % 26).unwrap_or(0));
                let reference = if c < 26 {
                    format!("{letter}{r}")
                } else {
                    format!("A{letter}{r}")
                };
                sheet.push_str(&format!(
                    "<c r=\"{reference}\"><v>{}</v></c>",
                    (r * 7 + c) % 100_000
                ));
            }
            sheet.push_str("</row>");
        }
        sheet.push_str("</sheetData></worksheet>");
        file("xl/worksheets/sheet1.xml", sheet.as_bytes());
        zip.finish().expect("finish");
    }
    out
}

pub(crate) fn csv(rows: usize, columns: usize) -> Vec<u8> {
    let mut out = String::new();
    for c in 0..columns {
        if c > 0 {
            out.push(',');
        }
        out.push_str(&format!("c{c}"));
    }
    out.push('\n');
    for r in 0..rows {
        for c in 0..columns {
            if c > 0 {
                out.push(',');
            }
            out.push_str(&((r * 7 + c) % 100_000).to_string());
        }
        out.push('\n');
    }
    out.into_bytes()
}

/// A text PDF of `pages` pages, one content stream each, built by hand.
pub(crate) fn pdf(pages: usize) -> Vec<u8> {
    let mut objects: Vec<String> = Vec::new();
    let kids: String = (0..pages).map(|i| format!("{} 0 R ", 4 + 2 * i)).collect();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".to_owned());
    objects.push(format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>"));
    objects.push(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
    );
    for i in 0..pages {
        let text = format!(
            "BT /F1 11 Tf 40 700 Td (Page {i}. Rapport de test: les chiffres de cette page sont fictifs et servent a mesurer le cout de la lecture. {}) Tj ET",
            "Le texte se repete pour remplir la page. ".repeat(40)
        );
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {} 0 R /Resources << /Font << /F1 3 0 R >> >> >>",
            5 + 2 * i
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{text}\nendstream",
            text.len()
        ));
    }
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (n, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", n + 1));
    }
    let xref = out.len();
    out.push_str(&format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len() + 1
    ));
    for offset in offsets {
        out.push_str(&format!("{offset:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    ));
    out.into_bytes()
}

/// Run the parser on `input`, returning its wall time in milliseconds.
fn parse_timed(
    input: Vec<u8>,
    work: impl FnOnce(&[u8]) -> Result<(), String> + Send + 'static,
) -> (f64, Result<(), String>) {
    let started = Instant::now();
    let outcome = work(&input);
    (started.elapsed().as_secs_f64() * 1000.0, outcome)
}

/// What a case reports.
struct Outcome {
    input_bytes: usize,
    parse_ms: Option<f64>,
    note: String,
}

async fn execute(id: &str) -> Outcome {
    use tn_tabular::{IngestLimits, TabularFormat};
    match id {
        "csv-at-the-cell-cap"
        | "xlsx-at-the-row-cap"
        | "xlsx-largest-recorded"
        | "xls-far-cell-refused"
        | "pdf-200-pages" => {
            let (input, kind) = match id {
                "csv-at-the-cell-cap" => (csv(100_000, 49), "csv"),
                "xlsx-at-the-row-cap" => (xlsx(100_000, 10), "xlsx"),
                "xlsx-largest-recorded" => {
                    (cases::bytes("fixtures/xlsx/inventaire_ANGED.xlsx"), "xlsx")
                }
                "xls-far-cell-refused" => (
                    cases::bytes("crates/tn-tabular/fixtures/far-cell.xls"),
                    "xls",
                ),
                _ => (pdf(200), "pdf"),
            };
            let input_bytes = input.len();
            // The measured window opens after the input exists.
            let window = MemoryWindow::start();
            let before = probe::cpu_ticks();
            let (parse_ms, outcome) = tokio::task::spawn_blocking(move || {
                parse_timed(input, move |bytes| match kind {
                    "csv" => tn_tabular::parse_sheet(
                        bytes,
                        TabularFormat::Csv,
                        &IngestLimits::default(),
                        None,
                    )
                    .map(|t| assert!(t.row_count() > 1_000, "rows read"))
                    .map_err(|e| e.to_string()),
                    "xlsx" => tn_tabular::parse_sheet(
                        bytes,
                        TabularFormat::Xlsx,
                        &IngestLimits::default(),
                        None,
                    )
                    .map(|t| assert!(t.row_count() > 10, "rows read"))
                    .map_err(|e| e.to_string()),
                    "xls" => tn_tabular::parse_sheet(
                        bytes,
                        TabularFormat::Xls,
                        &IngestLimits::default(),
                        None,
                    )
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                    _ => tn_tabular::extract_pdf_pages(bytes, &IngestLimits::default(), 1)
                        .map(|t| assert!(t.pages_parsed > 0, "pages read"))
                        .map_err(|e| e.to_string()),
                })
            })
            .await
            .expect("the parse thread finishes");
            let after = probe::cpu_ticks();
            let refused = kind == "xls";
            assert_eq!(
                outcome.is_err(),
                refused,
                "{id}: unexpected outcome {outcome:?}"
            );
            record(before.zip(after).map(|(b, a)| a - b), window.growth_kib());
            Outcome {
                input_bytes,
                parse_ms: Some(parse_ms),
                note: outcome.err().unwrap_or_default(),
            }
        }
        tool => {
            let (family, step) = server_case(tool);
            let portal = Portal::start(handler_for(id, family));
            let address = portal.address.clone();
            run::with_server!(family, address, make => {
                let connection = run::connect(make, Transport::Stdio, Transport::Stdio.revision()).await;
                let window = MemoryWindow::start();
                let before = probe::cpu_ticks();
                let cost = run::call(&connection.client, &portal, &step).await;
                let after = probe::cpu_ticks();
                assert!(!cost.is_error, "{id}: the call was refused: {}", cost.result);
                record(before.zip(after).map(|(b, a)| a - b), window.growth_kib());
                connection.close().await;
                Outcome {
                    input_bytes: usize::try_from(portal.counts().bytes_down).unwrap_or(usize::MAX),
                    parse_ms: None,
                    note: String::new(),
                }
            })
        }
    }
}

/// CPU ticks and peak growth of the case that just ran.
static MEASURE: std::sync::Mutex<(Option<u64>, Option<u64>)> = std::sync::Mutex::new((None, None));

fn record(ticks: Option<u64>, growth: Option<u64>) {
    if let Ok(mut slot) = MEASURE.lock() {
        *slot = (ticks, growth);
    }
}

fn handler_for(id: &str, family: Family) -> crate::portal::Handler {
    if id == "tool-search_tunisian_open_data" {
        // The recorded answer holds one row; the widest window is 50, so the recorded row is
        // repeated 50 times. The row's own bytes are the recorded ones.
        let mut body: Value = serde_json::from_slice(&cases::bytes(
            "fixtures/ckan/data-gov-tn/package_search_rows1.json",
        ))
        .expect("recorded answer");
        if let Some(results) = body
            .pointer_mut("/result/results")
            .and_then(Value::as_array_mut)
            && let Some(first) = results.first().cloned()
        {
            *results = (0..50).map(|_| first.clone()).collect();
        }
        let bytes = serde_json::to_vec(&body).expect("renders");
        return std::sync::Arc::new(move |line, _| {
            if line.contains("package_search") {
                (200, "application/json", bytes.clone())
            } else {
                (404, "text/plain", Vec::new())
            }
        });
    }
    cases::handler(family)
}

/// The family and the widest arguments of a server case.
fn server_case(case: &str) -> (Family, Step) {
    let (family, tool, args): (Family, &str, Value) = match case {
        "tool-search_tunisian_open_data" => (
            Family::Ckan,
            "search_tunisian_open_data",
            json!({"query": "climat", "limit": 50}),
        ),
        "tool-search-ckan" => (Family::Ckan, "search", json!({"query": "climat"})),
        "tool-search-ins" => (Family::Ins, "search", json!({"query": "population"})),
        "tool-search-environment" => (Family::Environment, "search", json!({"query": "ANGED"})),
        "tool-search-interior" => (Family::Interior, "search", json!({"query": "eau"})),
        "tool-search-publications" => (Family::Publications, "search", json!({"query": "dette"})),
        "tool-find_administrative_areas" => (
            Family::Geography,
            "find_administrative_areas",
            json!({"level": "sector", "limit": 200}),
        ),
        "tool-find_containing_areas" => (
            Family::Geography,
            "find_containing_areas",
            json!({"latitude": 36.8, "longitude": 10.18}),
        ),
        "tool-find_geographic_features" => (
            Family::Geography,
            "find_geographic_features",
            json!({
                "category": "school",
                "near_latitude": 35.8256,
                "near_longitude": 10.6084,
                "limit": 200
            }),
        ),
        "tool-read_grid_values" => (
            Family::Geography,
            "read_grid_values",
            json!({"layer": "population-2021", "latitude": 36.806, "longitude": 10.181}),
        ),
        "tool-find_geographic_sources" => (
            Family::Geography,
            "find_geographic_sources",
            json!({"theme": "land_and_plants", "latitude": 36.806, "longitude": 10.181}),
        ),
        "tool-get_geographic_evidence" => (
            Family::Geography,
            "get_geographic_evidence",
            json!({
                "indicator": "population",
                "latitude": 36.806,
                "longitude": 10.181,
                "corroborate": "always"
            }),
        ),
        "tool-read_publication_table" => (
            Family::Publications,
            "read_publication_table",
            json!({"publication": "finances/tax-revenue", "first_year": 1986, "limit": 60}),
        ),
        "tool-get_ins_observations" => {
            // The first 20 elements of the recorded indicator dimension that carry a unit:
            // leaves, which are the ones a series is asked of.
            let xml =
                String::from_utf8(cases::bytes("fixtures/ins/dimension_indicators_sample.xml"))
                    .expect("utf-8");
            let keys: Vec<String> = xml
                .split("<Element KEY=\"")
                .skip(1)
                .filter(|chunk| chunk.contains("UNIT=\"") && !chunk.contains("UNIT=\"\""))
                .filter_map(|chunk| chunk.split('"').next().map(str::to_owned))
                .take(20)
                .collect();
            assert_eq!(
                keys.len(),
                20,
                "the recorded dimension has enough indicators"
            );
            (
                Family::Ins,
                "get_ins_observations",
                json!({"indicators": keys}),
            )
        }
        "tool-read_environment_inventory" => (
            Family::Environment,
            "read_environment_inventory",
            json!({"agency": "ANGED", "limit": 200}),
        ),
        "tool-search_interior_datasets" => (
            Family::Interior,
            "search_interior_datasets",
            json!({"limit": 100}),
        ),
        "tool-get_administrative_divisions" => (
            Family::Interior,
            "get_administrative_divisions",
            json!({"include_delegation_names": true}),
        ),
        other => {
            let tool = other.strip_prefix("tool-").expect("a server case");
            let (family, step) = cases::tool_cases()
                .into_iter()
                .find(|(_, s)| s.tool == tool)
                .unwrap_or_else(|| panic!("no recorded case for {tool}"));
            return (family, step);
        }
    };
    (
        family,
        Step {
            tool: Box::leak(tool.to_owned().into_boxed_str()),
            args,
        },
    )
}

/// The child: run `PERF_CASE`, print one `PERF_RESULT` line.
pub(crate) async fn child() {
    let Ok(id) = std::env::var("PERF_CASE") else {
        return;
    };
    let runs: usize = std::env::var("PERF_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let mut cpu_ticks = 0_u64;
    let mut cpu_known = true;
    let mut peak = 0_u64;
    let mut last = None;
    for _ in 0..runs.max(1) {
        let outcome = execute(&id).await;
        let (ticks, growth) = MEASURE.lock().map_or((None, None), |slot| *slot);
        match ticks {
            Some(t) => cpu_ticks += t,
            None => cpu_known = false,
        }
        peak = peak.max(growth.unwrap_or(0));
        last = Some(outcome);
    }
    let outcome = last.expect("one run");
    let case = CASES.iter().find(|c| c.id == id).expect("a known case");
    let line = json!({
        "id": id,
        "tool": case.tool,
        "call": case.call,
        "input_bytes": outcome.input_bytes,
        "cpu_ms": cpu_known.then(|| crate::measure::round2(probe::ticks_to_ms(cpu_ticks) / runs.max(1) as f64)),
        "peak_rss_growth_kib": peak,
        "parse_ms": outcome.parse_ms.map(crate::measure::round2),
        "note": outcome.note,
    });
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "PERF_RESULT {line}");
}

/// Run every case, each in its own process. `runs` runs per case inside the child.
pub(crate) fn run_all(runs: usize, edge: bool) -> Vec<Value> {
    let exe = std::env::current_exe().expect("the test binary");
    CASES
        .iter()
        .filter(|case| case.edge == edge)
        .map(|case| {
            let output = std::process::Command::new(&exe)
                .args([
                    "worst_case_child",
                    "--exact",
                    "--ignored",
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env("PERF_CASE", case.id)
                .env("PERF_RUNS", runs.to_string())
                .output()
                .expect("start the child");
            let stdout = String::from_utf8_lossy(&output.stdout);
            let line = stdout
                .lines()
                .find_map(|l| l.split_once("PERF_RESULT ").map(|(_, rest)| rest))
                .unwrap_or_else(|| {
                    panic!(
                        "case {} printed no result\nstdout:\n{stdout}\nstderr:\n{}",
                        case.id,
                        String::from_utf8_lossy(&output.stderr)
                    )
                });
            serde_json::from_str(line).expect("a result line")
        })
        .collect()
}
