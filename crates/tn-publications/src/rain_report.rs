//! The table of a full rainfall report of the agriculture observatory (#587).
//!
//! `docs/02-server-specs/MCP-13-onagri-nat-tn-13.md` states the rules. A line over the figures
//! numbers the 13 columns and says how five of them are reckoned from the others. Those five prove
//! the reading of the rest. The averages of a group of stations and of a region are the
//! observatory's own, and some of them are wrong: one that lies outside what its stations have is
//! not given.

use std::collections::{BTreeMap, BTreeSet};

use tn_mcp_common::fold;
use tn_tabular::pdf_table::{Columns, PageLine, PrintedNumber, is_difference, is_share, lines};
use tn_tabular::{PlacedPages, PlacedText};

use super::issues::{arabic_names, name, year};
use super::layouts::Table;
use super::report_table::{Month, Refused, Tables, Why, middle};
use super::table::{
    Gap, GapReason, LeftOut, LeftOutRow, LeftOutValue, Note, Series, SeriesColumn, SeriesRow,
    Status,
};

/// The pages of a report: a full one has two.
pub const RAIN_PAGES: std::ops::RangeInclusive<u32> = 1..=4;

/// The two tables, that of the regions first: it is short and has the whole country.
pub(crate) const TABLES: &[Table] = &[
    Table {
        id: REGIONS,
        title: "المقارنة بالمعدل و السنة الفلاحية المنقضية حسب الجهات الطبيعية",
        title_en: "Rain of the day, the month and the season by region, beside the usual rain",
        words: "north south centre west east country national north-west north-east nord sud ouest est \
                pays national régions الشمال الجنوب الوسط الغربي الشرقي كامل البلاد",
        unit: UNIT,
        note: Some(NOTE),
        layouts: &[],
    },
    Table {
        id: STATIONS,
        title: "كميات الأمطار ببعض المحطات الفرعية",
        title_en: "Rain of the day, the month and the season at each station, beside the usual rain",
        words: "stations dams jendouba tabarka beja kef siliana tunis ariana manouba arous nabeul \
                hammamet zaghouan bizerte kairouan kasserine sidi bouzid sousse monastir mahdia sfax \
                kerkennah gafsa tozeur nefta kebili douz gabes medenine djerba tataouine المحطات سد \
                جندوبة باجة الكاف سليانة تونس أريانة منوبة نابل زغوان بنزرت القيروان القصرين سوسة \
                المنستير المهدية صفاقس قرقنة قفصة توزر قبلي قابس مدنين جربة تطاوين",
        unit: UNIT,
        note: Some(NOTE),
        layouts: &[],
    },
];

const REGIONS: &str = "regions";
const STATIONS: &str = "stations";
const UNIT: &str = "millimetres; the columns with % in percent";
const NOTE: &str = "`usual` is the average for the same days, and the report does not say over which \
     years. The season is the farming year, from 1 September. A line `المعدل` is the average the \
     observatory gives for the stations named after it. Stations are named in Arabic, as the \
     report names them. A place that is not here may still have a station that rain was not \
     reported from.";

/// How far apart two baselines of one row may lie, in points.
const APART: f64 = 3.0;

/// The line that numbers the columns, from the left. It stands over each table and is the same in
/// all the reports read, of 2014 to 2026.
const NUMBERED: [&str; COLUMNS] = [
    "100*(12/5)=13",
    "12",
    "100*(9/5)=11",
    "8-2=10",
    "9",
    "8",
    "100*(6/5)=7",
    "6",
    "5",
    "100*(3/2)=4",
    "3",
    "2",
    "1",
];

const COLUMNS: usize = 13;

/// A column by its printed number, from 1.
type Number = usize;

/// The columns' headings, and their names in an answer.
const NAMES: [(&str, &str); COLUMNS] = [
    ("أمطار اليوم", "day"),
    ("أمطار الشهر الى اليوم", "month"),
    ("المعدل", "month usual"),
    ("النسبة (%)", "month % of usual"),
    ("أمطار الفترة الى اليوم", "season"),
    ("المعدل إلى اليوم", "season usual"),
    ("النسبة (%)", "season % of usual"),
    ("أمطار الشهر إلى اليوم، الموسم الفارط", "month last season"),
    (
        "أمطار الفترة إلى اليوم، الموسم الفارط",
        "season last season",
    ),
    ("الفارق الشهري إيجابي أو سلبي (-)", "month less last season"),
    ("النسبة (%)", "season % of last season"),
    ("المعدل السنوي", "year usual"),
    ("النسبة %", "season % of year"),
];

/// The columns that are reckoned from two others.
const RECKONED: [(Number, Number, Number); 5] =
    [(4, 2, 3), (7, 5, 6), (10, 2, 8), (11, 5, 9), (13, 5, 12)];

/// The one that is a difference and not a share.
const DIFFERENCE: Number = 10;

/// The columns an average is held against its stations in. Those of one season come from one sheet
/// of the observatory and are judged together.
const MEASURED: [&[Number]; 7] = [&[1], &[2], &[3], &[5], &[6], &[8, 9], &[12]];

/// What stands after each group of stations.
const AVERAGE: &str = "المعدل";

/// The groups of stations, in the reports' order. No title names them. `سيدي بوبكر` and `قصر غيلان` stand
/// in the older reports only, and since December 2026 `جربة` stands for `جربة حومة السوق`.
const GROUPS: [&[&str]; 21] = [
    &[
        "جندوبة",
        "بوسالم",
        "غار الدماء",
        "عين دراهم",
        "طبرقة",
        "سد بوهرتمة",
    ],
    &[
        "باجة",
        "مجاز الباب",
        "نفزة",
        "سد سيدي سالم",
        "تبرسق",
        "تيبار",
    ],
    &[
        "الكاف",
        "سد ملاق",
        "ساقية سيدي يوسف",
        "قلعة سنان",
        "القصور",
        "السرس",
        "تاجروين",
    ],
    &[
        "سليانة",
        "بوعرادة",
        "الكريب",
        "الروحية",
        "سعدية برقو",
        "سد الأخماس",
        "مكثر",
    ],
    &[
        "تونس قرطاج",
        "تونس المنوبية",
        "أريانة",
        "سيدي ثابت",
        "قلعة الأندلس",
        "منوبة",
        "برج العامري",
        "البطان",
        "بن عروس",
        "برج السدرية",
        "الخليدية",
    ],
    &[
        "نابل",
        "قليبية",
        "قربة",
        "منزل بوزلفة",
        "قرمبالية",
        "الهوارية",
        "الحمامات",
    ],
    &[
        "زغوان",
        "الفحص",
        "سد بئر مشارقة",
        "صواف",
        "سيدي بوبكر",
        "الجبيبنة النظور",
    ],
    &[
        "بنزرت سيدي أحمد",
        "تينجة",
        "راس الجبل",
        "العالية",
        "ماطر",
        "جومين",
        "سجنان",
    ],
    &[
        "القيروان",
        "حفوز",
        "سد نبهانة",
        "الوسلاتية",
        "السبيخة",
        "سيدي عمر بوحجلة",
        "سد سيدي سعد",
    ],
    &[
        "القصرين",
        "فريانة",
        "فوسانة",
        "خنقة الزازية",
        "سبيبة",
        "سبيطلة",
        "تالة",
    ],
    &[
        "سيدي بوزيد",
        "سيدي علي بن عون",
        "بير الحفي",
        "المكناسي",
        "الرقاب",
        "جلمة",
        "المزونة",
    ],
    &["سوسة", "النفيضة", "مساكن", "سيدي بوعلي", "الكندار"],
    &["المنستير", "المكنين", "طبلبة", "جمال"],
    &["المهدية", "الشابة", "السواسي", "الجم"],
    &[
        "صفاقس",
        "عقارب",
        "بير علي بن خليفة",
        "الغريبة",
        "قرقنة",
        "منزل شاكر",
        "الحنشة",
    ],
    &[
        "قفصة",
        "القطار",
        "السند",
        "المنلوي",
        "الرديف",
        "سيدي يعيش",
        "أم العرائس",
    ],
    &["توزر", "تمغزة", "دقاش", "نفطة"],
    &["قبلي", "قصر غيلان", "الفوار", "دوز"],
    &["قابس", "الحامة", "المطوية", "مطماطة"],
    &[
        "مدنين",
        "بني خداش",
        "بن قردان",
        "جرجيس",
        "جربة حومة السوق",
        "جربة",
    ],
    &["تطاوين", "غمراسن", "رمادة"],
];

/// The regions, with the groups of stations that each takes: the first four, the next four.
const REGION_ROWS: [(&str, &str, std::ops::Range<usize>); 7] = [
    ("الشمال الغربي", "North-West", 0..4),
    ("الشمال الشرقي", "North-East", 4..8),
    ("الوسط الغربي", "Centre-West", 8..11),
    ("الوسط الشرقي", "Centre-East", 11..15),
    ("الجنوب الغربي", "South-West", 15..18),
    ("الجنوب الشرقي", "South-East", 18..21),
    ("كامل البلاد", "Whole country", 0..21),
];

type Cells = [Option<PrintedNumber>; COLUMNS];

/// A figure that is printed and not given: its row and column, and why.
type Doubts = BTreeMap<(usize, Number), String>;

/// A line of figures.
struct Line {
    page: u32,
    label: String,
    cells: Cells,
}

impl Line {
    fn cell(&self, column: Number) -> Option<&PrintedNumber> {
        self.cells.get(column.checked_sub(1)?)?.as_ref()
    }

    fn value(&self, column: Number) -> Option<f64> {
        self.cell(column)?.value
    }
}

/// What stands in the file.
#[derive(Default)]
struct Report {
    /// The stations and averages.
    lines: Vec<Line>,
    /// The lines of `lines` that each average is for, and its own.
    groups: Vec<(std::ops::Range<usize>, usize)>,
    regions: Vec<Line>,
    left_out: Vec<LeftOutRow>,
    /// Whether a line says what the star is.
    starred: bool,
}

/// Read the report that is named by a day.
#[must_use]
pub fn read_rain_report(placed: &PlacedPages, month: Month, day: u8) -> Tables {
    let read = report(placed, month, day).and_then(|(report, covered)| {
        let stations = stations(&report, covered)?;
        let regions = regions(&report, covered)?;
        Ok((stations, regions))
    });
    match read {
        Ok((stations, regions)) => Tables::from([(STATIONS, Ok(stations)), (REGIONS, Ok(regions))]),
        Err(why) => [STATIONS, REGIONS]
            .into_iter()
            .map(|id| {
                let refused = Refused {
                    page: None,
                    why: why.clone(),
                };
                (id, Err(refused))
            })
            .collect(),
    }
}

fn unknown(what: impl Into<String>) -> Why {
    Why::UnknownLayout(what.into())
}

fn report(placed: &PlacedPages, month: Month, day: u8) -> Result<(Report, Day), Why> {
    let pages: Vec<(u32, Vec<PageLine>)> = placed
        .pages
        .iter()
        .map(|page| (page.number, lines(page, APART)))
        .collect();
    let institute = letters("للمعهد الوطني");
    let mut report = Report::default();
    let mut columns: Option<Columns> = None;
    // Where the group that is being read begins.
    let mut from = 0;
    for (number, page) in &pages {
        for line in page {
            // A head at the foot of a page is that of the lines on the next.
            if let Some(head) = numbered(line)? {
                columns = Some(head);
                continue;
            }
            report.starred |= line
                .words
                .iter()
                .any(|word| letters(&in_reading_order(&word.text)).contains(&institute));
            let Some(columns) = &columns else { continue };
            let Some(read) = figures(line, columns, *number) else {
                continue;
            };
            let read = match read {
                Ok(read) => read,
                Err(left_out) => {
                    report.left_out.push(left_out);
                    continue;
                }
            };
            from = report.take(read, from);
        }
    }
    if columns.is_none() {
        return Err(Why::AnotherDocument(
            "it is a list of the last 24 hours, with the stations where rain fell and no table"
                .to_owned(),
        ));
    }
    report.complete(from)?;
    let covered = covered(&pages)?;
    let own = covered.next();
    let title = Day { month, day };
    if title != covered && title != own {
        return Err(unknown(format!(
            "it has the rain to {covered}, and its title says {title}"
        )));
    }
    Ok((report, covered))
}

impl Report {
    /// Put a line where it belongs, and say where the group being read begins.
    fn take(&mut self, mut line: Line, from: usize) -> usize {
        let star = if line.label.contains('*') { " *" } else { "" };
        if let Some((arabic, english, _)) = REGION_ROWS
            .iter()
            .find(|(arabic, ..)| is_named(&line.label, arabic))
        {
            line.label = format!("{arabic} / {english}");
            self.regions.push(line);
            return from;
        }
        if is_named(&line.label, AVERAGE) {
            let mut stations = Vec::new();
            for station in self.lines.get(from..).unwrap_or_default() {
                stations.push(station.label.trim_end_matches(" *"));
            }
            line.label = format!("{AVERAGE}: {}", stations.join("، "));
            self.groups.push((from..self.lines.len(), self.lines.len()));
            self.lines.push(line);
            return self.lines.len();
        }
        let group = GROUPS.get(self.groups.len()).copied().unwrap_or_default();
        match group.iter().find(|name| is_named(&line.label, name)) {
            Some(name) => {
                line.label = format!("{name}{star}");
                self.lines.push(line);
            }
            None => self.left_out.push(LeftOutRow {
                label: line.label,
                why: "no station of this name is known at this place of the report".to_owned(),
            }),
        }
        from
    }

    /// Refuse a report in which a tenth of the lines are missing or unknown.
    fn complete(&self, from: usize) -> Result<(), Why> {
        let names = |rows: &[LeftOutRow]| -> String {
            let named: Vec<&str> = rows.iter().take(5).map(|row| row.label.as_str()).collect();
            named.join(", ")
        };
        if self.groups.len() != GROUPS.len() || from != self.lines.len() {
            return Err(unknown(format!(
                "it has {} groups of stations and not {}; lines that are not known: {}",
                self.groups.len(),
                GROUPS.len(),
                names(&self.left_out)
            )));
        }
        let expected: usize = GROUPS.iter().map(|group| group.len() + 1).sum();
        let missing = expected.saturating_sub(self.lines.len());
        if (missing.max(self.left_out.len())) * 10 > expected {
            return Err(unknown(format!(
                "{missing} of its {expected} lines are not found; not known are {}",
                names(&self.left_out)
            )));
        }
        let regions = REGION_ROWS.map(|(arabic, english, _)| format!("{arabic} / {english}"));
        if !self.regions.iter().map(|line| &line.label).eq(&regions) {
            let read: Vec<&str> = self
                .regions
                .iter()
                .map(|line| line.label.as_str())
                .collect();
            return Err(unknown(format!("its regions are {}", read.join(", "))));
        }
        Ok(())
    }
}

// ------------------------------------------------------------------ a line

/// The columns, when this line numbers them.
fn numbered(line: &PageLine) -> Result<Option<Columns>, Why> {
    let texts: Vec<&str> = line.words.iter().map(|word| word.text.trim()).collect();
    if !texts.iter().any(|text| text.contains("=13")) {
        return Ok(None);
    }
    if texts != NUMBERED {
        return Err(unknown(format!(
            "the columns are numbered `{}`, and not `{}`",
            texts.join(" "),
            NUMBERED.join(" ")
        )));
    }
    let middles: Vec<f64> = line.words.iter().map(middle).collect();
    Columns::around(&middles)
        .map(Some)
        .ok_or_else(|| unknown("the numbers of the columns stand over one another"))
}

/// A line with a name and figures; `None` for any other. A line whose figures have no sure place is
/// left out.
fn figures(line: &PageLine, columns: &Columns, page: u32) -> Option<Result<Line, LeftOutRow>> {
    let (inside, beside): (Vec<&PlacedText>, Vec<&PlacedText>) = line
        .words
        .iter()
        .partition(|word| columns.column_of(word).is_some());
    let numbers = inside
        .iter()
        .filter(|word| PrintedNumber::read(word).is_some());
    if numbers.count() < 2 {
        return None;
    }
    // The name stands on the right, its first word outermost. A long one comes close to the figures.
    let edge = inside
        .iter()
        .map(|word| middle(word))
        .fold(f64::NEG_INFINITY, f64::max);
    let label: Vec<String> = beside
        .iter()
        .rev()
        .filter(|word| middle(word) > edge)
        .map(|word| in_reading_order(&word.text))
        .collect();
    let label = label.join(" ");
    if letters(&label).is_empty() {
        // The averages of a group without stations: `0` and `0,0`.
        return None;
    }
    let left_out = |why: String| {
        Some(Err(LeftOutRow {
            label: label.clone(),
            why,
        }))
    };
    let mut read = match columns.cells(line) {
        Ok(read) => read,
        Err(fault) => return left_out(fault.to_string()),
    };
    // The first column stands on the right.
    read.reverse();
    let Ok(cells) = Cells::try_from(read) else {
        return left_out("it does not have the columns of the head".to_owned());
    };
    for ((cell, (_, name)), number) in cells.iter().zip(NAMES).zip(1..) {
        let share = number != DIFFERENCE && RECKONED.iter().any(|(column, ..)| *column == number);
        if let Some(cell) = cell
            && cell.value.is_some()
            && cell.percent != share
        {
            return left_out(format!("`{}` is no figure of `{name}`", cell.text));
        }
    }
    Some(Ok(Line { page, label, cells }))
}

/// Arabic text as it is read. The page gives it as it is drawn, its last letter first.
fn in_reading_order(text: &str) -> String {
    if !text.chars().any(|c| c.is_alphabetic()) {
        return text.trim().to_owned();
    }
    text.trim().chars().rev().collect()
}

/// The letters of a name but `ي`, for which the fonts of the older reports have a mark.
fn letters(name: &str) -> String {
    fold(name)
        .chars()
        .filter(|c| c.is_alphabetic() && *c != 'ي')
        .collect()
}

/// Whether a label is this name. The fonts of the older reports write `ل`, `م` or `ك` where they
/// draw `ق`: `المصور` for `القصور`.
fn is_named(label: &str, name: &str) -> bool {
    let (drawn, name) = (letters(label), letters(name));
    drawn.chars().count() == name.chars().count()
        && drawn
            .chars()
            .zip(name.chars())
            .all(|(drawn, letter)| drawn == letter || letter == 'ق')
}

// ------------------------------------------------------------------ the day

/// A day of a year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Day {
    month: Month,
    day: u8,
}

impl Day {
    fn next(self) -> Self {
        if self.day < days_of(self.month) {
            return Self {
                day: self.day + 1,
                ..self
            };
        }
        Self {
            month: self.month.after(),
            day: 1,
        }
    }

    /// The same day a year before.
    fn a_year_before(self) -> Self {
        let month = Month {
            year: self.month.year - 1,
            ..self.month
        };
        Self {
            month,
            day: self.day.min(days_of(month)),
        }
    }

    /// The first day of the season it is in.
    fn season(self) -> Month {
        let Month { year, month } = self.month;
        Month {
            year: if month < 9 { year - 1 } else { year },
            month: 9,
        }
    }
}

impl std::fmt::Display for Day {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Month { year, month } = self.month;
        write!(f, "{} {} {year}", self.day, name(month))
    }
}

const fn days_of(Month { year, month }: Month) -> u8 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The last day of the figures: `الوضعية الوقتية للأمطار الى غاية 24 ديسمبر 2026`.
fn covered(pages: &[(u32, Vec<PageLine>)]) -> Result<Day, Why> {
    let said = |line: &PageLine| {
        let words = || {
            line.words
                .iter()
                .flat_map(|word| word.text.split_whitespace())
        };
        let read = |word: &str| in_reading_order(word);
        words()
            .any(|word| is_named(&read(word), "غاية"))
            .then_some(())?;
        let month = words().find_map(|word| {
            let word = read(word);
            let month = arabic_names().position(|month| is_named(&word, month))?;
            u8::try_from(month + 1).ok()
        })?;
        let day = words().find_map(|word| word.parse::<u8>().ok())?;
        let year = words().find_map(year)?;
        let month = Month { year, month };
        (1..=days_of(month))
            .contains(&day)
            .then_some(Day { month, day })
    };
    pages
        .iter()
        .flat_map(|(_, lines)| lines)
        .find_map(said)
        .ok_or_else(|| unknown("it does not say to which day the rain is counted"))
}

fn columns(covered: Day) -> Vec<SeriesColumn> {
    let before = covered.a_year_before();
    let day = |to: Day| format!("{} {}", to.day, name(to.month.month));
    let of_the_month = |to: Day| match to.day {
        1 => day(to),
        last => format!("1-{last} {}", name(to.month.month)),
    };
    let of_the_season = |to: Day| {
        let first = to.season();
        match (first.year == to.month.year, to.month.month, to.day) {
            (true, 9, _) => of_the_month(to),
            (true, ..) => format!("1 September-{}", day(to)),
            _ => format!("1 September {}-{}", first.year, day(to)),
        }
    };
    NAMES
        .into_iter()
        .zip(1..)
        .map(|((label, named), number)| {
            let (of, months) = match number {
                1 => (covered, Some(day(covered))),
                2..=4 | 10 => (covered, Some(of_the_month(covered))),
                8 => (before, Some(of_the_month(before))),
                9 => (before, Some(of_the_season(before))),
                12 => (covered, None),
                _ => (covered, Some(of_the_season(covered))),
            };
            SeriesColumn {
                label: label.to_owned(),
                name: Some(named.to_owned()),
                year: of.month.year,
                months,
                status: Status::Result,
                at: number.to_string(),
            }
        })
        .collect()
}

// ------------------------------------------------------------------ the checks

/// The figures that disagree with those beside them. A share that fails goes, and so does each of
/// its two parts that nothing else confirms: another share, or the average of its group.
fn disagreements(lines: &[Line], confirmed: &BTreeSet<(usize, Number)>) -> Doubts {
    let mut doubts = Doubts::new();
    for (at, line) in lines.iter().enumerate() {
        let holds = |(result, one, other): (Number, Number, Number)| {
            let (one, other) = (line.cell(one)?, line.cell(other)?);
            let result_cell = line.cell(result)?;
            if result == DIFFERENCE {
                is_difference(one, other, result_cell)
            } else {
                is_share(one, other, result_cell)
            }
        };
        let judged: Vec<((Number, Number, Number), Option<bool>)> = RECKONED
            .into_iter()
            .map(|reckoned| (reckoned, holds(reckoned)))
            .collect();
        let sure = |column: Number| {
            confirmed.contains(&(at, column))
                || judged.iter().any(|((_, one, other), held)| {
                    *held == Some(true) && (*one == column || *other == column)
                })
        };
        for ((result, one, other), held) in &judged {
            if *held != Some(false) {
                continue;
            }
            let sign = if *result == DIFFERENCE {
                "minus"
            } else {
                "as a share of"
            };
            let why = format!("column {result} is not column {one} {sign} column {other}");
            for column in [*one, *other].into_iter().filter(|column| !sure(*column)) {
                doubts.entry((at, column)).or_insert_with(|| why.clone());
            }
            doubts.entry((at, *result)).or_insert(why);
        }
    }
    doubts
}

/// Refuse a table that disagrees with itself in more than one figure in ten.
fn judge(lines: &[Line], doubts: &Doubts) -> Result<(), Why> {
    let printed: usize = lines
        .iter()
        .flat_map(|line| &line.cells)
        .filter(|cell| cell.as_ref().is_some_and(|cell| cell.value.is_some()))
        .count();
    if doubts.len() * 10 <= printed {
        return Ok(());
    }
    let mut which: Vec<String> = Vec::new();
    for ((at, column), why) in doubts {
        let label = lines.get(*at).map_or("", |line| line.label.as_str());
        let named = NAMES.get(column - 1).map_or("", |(_, name)| *name);
        which.push(format!("{label}, `{named}`: {why}"));
        if which.len() == 8 {
            break;
        }
    }
    Err(Why::FailedChecks(which))
}

/// Whether a printed average can be one of these values.
fn can_be_average(printed: f64, values: &[f64], weighted: bool) -> bool {
    let least = values.iter().copied().fold(f64::INFINITY, f64::min);
    let most = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if values.is_empty() {
        return true;
    }
    // Where an average was left empty, `0,0` is printed. A region weighs its stations, so a little
    // rain at one of them can be none.
    let some = if weighted { 1.0 } else { 0.1 };
    let empty = printed == 0.0 && mean(values) >= some;
    !empty && (least - HALF..=most + HALF).contains(&printed)
}

/// Half of the last digit of an amount, and what the arithmetic of doubles adds.
const HALF: f64 = 0.051;

#[allow(clippy::cast_precision_loss)]
fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len().max(1) as f64
}

/// What is wrong with the averages of a table.
struct Averages {
    doubts: Doubts,
    /// The columns whose averages are all left out, with how many of them cannot be right.
    columns: BTreeMap<Number, usize>,
}

/// Hold each average against its stations. `averages` are the lines of a table with the values that
/// each column of its stations has.
///
/// Two wrong averages in a column say that the column was not brought up to date, so all of
/// its averages go: the others cannot be told from right ones.
fn averages(
    averages: &[(usize, &Line)],
    of: impl Fn(usize, Number) -> Vec<f64>,
    weighted: bool,
) -> Averages {
    let mut wrong = Averages {
        doubts: Doubts::new(),
        columns: BTreeMap::new(),
    };
    for block in MEASURED {
        let mut found: Vec<(usize, Number, String)> = Vec::new();
        for (place, (at, line)) in averages.iter().enumerate() {
            for column in block {
                let Some(printed) = line.value(*column) else {
                    continue;
                };
                let values = of(place, *column);
                if !can_be_average(printed, &values, weighted) {
                    let why = format!("the average of its stations is {:.1}", mean(&values));
                    found.push((*at, *column, why));
                }
            }
        }
        if found.len() >= 2 {
            for column in block.iter().flat_map(|column| with_reckoned(*column)) {
                wrong.columns.insert(column, found.len());
            }
            continue;
        }
        for (at, column, why) in found {
            for reckoned in with_reckoned(column) {
                let why = if reckoned == column {
                    why.clone()
                } else {
                    format!("it is reckoned from column {column}, which is left out")
                };
                wrong.doubts.entry((at, reckoned)).or_insert(why);
            }
        }
    }
    wrong
}

/// A column and those reckoned from it.
fn with_reckoned(column: Number) -> impl Iterator<Item = Number> {
    let reckoned = RECKONED
        .into_iter()
        .filter(move |(_, one, other)| *one == column || *other == column)
        .map(|(result, ..)| result);
    std::iter::once(column).chain(reckoned)
}

// ------------------------------------------------------------------ the answers

fn stations(report: &Report, covered: Day) -> Result<Series, Why> {
    let lines = &report.lines;
    let values = |of: &std::ops::Range<usize>, column: Number| -> Vec<f64> {
        let stations = lines.get(of.clone()).unwrap_or_default();
        stations
            .iter()
            .filter_map(|line| line.value(column))
            .collect()
    };
    // An average that is that of its stations confirms each of them.
    let mut confirmed = BTreeSet::new();
    for (of, at) in &report.groups {
        for column in MEASURED.into_iter().flatten() {
            let printed = lines.get(*at).and_then(|line| line.value(*column));
            if printed.is_some_and(|printed| (printed - mean(&values(of, *column))).abs() < 0.1) {
                confirmed.extend(of.clone().chain([*at]).map(|line| (line, *column)));
            }
        }
    }
    let mut doubts = disagreements(lines, &confirmed);
    judge(lines, &doubts)?;
    let own: Vec<(usize, &Line)> = report
        .groups
        .iter()
        .filter_map(|(_, at)| Some((*at, lines.get(*at)?)))
        .collect();
    let wrong = averages(
        &own,
        |place, column| {
            let group = report.groups.get(place);
            group.map_or_else(Vec::new, |(of, _)| values(of, column))
        },
        false,
    );
    doubts.extend(wrong.doubts);
    let whole: BTreeSet<usize> = own.iter().map(|(at, _)| *at).collect();
    let mut notes = Vec::new();
    if report.starred {
        notes.push(Note {
            mark: "*".to_owned(),
            text: "محطة تابعة للمعهد الوطني للرصد الجوي / a station of the National Institute of \
                   Meteorology"
                .to_owned(),
            cells: Vec::new(),
        });
    }
    notes.extend(note(
        &wrong.columns,
        "averages",
        "averages of the groups",
        GROUPS.len(),
    ));
    Ok(series(
        lines,
        covered,
        &doubts,
        |at, column| whole.contains(&at) && wrong.columns.contains_key(&column),
        notes,
        report.left_out.clone(),
    ))
}

fn regions(report: &Report, covered: Day) -> Result<Series, Why> {
    let lines = &report.regions;
    let doubts = disagreements(lines, &BTreeSet::new());
    judge(lines, &doubts)?;
    let own: Vec<(usize, &Line)> = lines.iter().enumerate().collect();
    let wrong = averages(
        &own,
        |place, column| {
            let Some((_, _, groups)) = REGION_ROWS.get(place) else {
                return Vec::new();
            };
            let groups = report.groups.get(groups.clone()).unwrap_or_default();
            groups
                .iter()
                .flat_map(|(of, _)| report.lines.get(of.clone()).unwrap_or_default())
                .filter_map(|line| line.value(column))
                .collect()
        },
        true,
    );
    let mut all = doubts;
    all.extend(wrong.doubts);
    let notes = note(
        &wrong.columns,
        "last season",
        "figures of the regions",
        REGION_ROWS.len(),
    );
    Ok(series(
        lines,
        covered,
        &all,
        |_, column| wrong.columns.contains_key(&column),
        notes.into_iter().collect(),
        Vec::new(),
    ))
}

/// What is said once of the columns whose averages are left out.
fn note(columns: &BTreeMap<Number, usize>, mark: &str, what: &str, of: usize) -> Option<Note> {
    let count = columns.values().max()?;
    let numbers: Vec<Number> = columns.keys().copied().collect();
    let (first, last) = (numbers.first()?, numbers.last()?);
    let which = if last - first + 1 == numbers.len() {
        format!("{first} to {last}")
    } else {
        let numbers: Vec<String> = numbers.iter().map(Number::to_string).collect();
        numbers.join(", ")
    };
    Some(Note {
        mark: mark.to_owned(),
        text: format!(
            "the {what} in columns {which} are left out: {count} of the figures printed for {of} \
             lines lie outside what any of their stations had, so the observatory had not \
             brought them up to date"
        ),
        cells: Vec::new(),
    })
}

fn series(
    lines: &[Line],
    covered: Day,
    doubts: &Doubts,
    gone: impl Fn(usize, Number) -> bool,
    notes: Vec<Note>,
    left_out: Vec<LeftOutRow>,
) -> Series {
    let columns = columns(covered);
    let key = |column: Number| {
        columns
            .get(column - 1)
            .map_or_else(String::new, SeriesColumn::key)
    };
    let pages: BTreeSet<u32> = lines.iter().map(|line| line.page).collect();
    let sheet = match (pages.first(), pages.last()) {
        (Some(first), Some(last)) if first != last => format!("pages {first}-{last}"),
        (first, _) => format!("page {}", first.unwrap_or(&1)),
    };
    let mut gaps = Vec::new();
    let mut rows = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let mut values = Vec::with_capacity(COLUMNS);
        for (cell, column) in line.cells.iter().zip(1..) {
            let lost = gone(at, column) || doubts.contains_key(&(at, column));
            if let Some(cell) = cell
                && cell.text.starts_with('#')
                && !lost
            {
                gaps.push(Gap {
                    at: format!("{column}:{}", at + 1),
                    reason: GapReason::SourceError,
                });
            }
            values.push(cell.as_ref().filter(|_| !lost).and_then(|cell| cell.value));
        }
        rows.push(SeriesRow {
            number: None,
            label: line.label.clone(),
            at: at + 1,
            unit: None,
            of: None,
            values,
            printed: None,
        });
    }
    let values = doubts
        .iter()
        .filter(|((at, column), _)| !gone(*at, *column))
        .filter_map(|((at, column), why)| {
            let line = lines.get(*at)?;
            Some(LeftOutValue {
                label: line.label.clone(),
                column: key(*column),
                printed: line.cell(*column)?.text.clone(),
                why: why.clone(),
            })
        })
        .collect();
    Series {
        sheet,
        unit: Some(UNIT.to_owned()),
        columns,
        rows,
        notes,
        gaps,
        left_out: LeftOut {
            rows: left_out,
            values,
            ..LeftOut::default()
        },
    }
}
