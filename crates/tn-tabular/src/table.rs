//! The parsed table and its cells.

use serde::{Deserialize, Serialize};

/// One cell value.
///
/// Deliberately not a bare `String`: the whole point of parsing a spreadsheet rather than
/// serving a download link is that callers get typed values back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Cell {
    /// Empty cell.
    Null,
    /// Whole number.
    Integer(i64),
    /// Real number.
    Float(f64),
    /// Boolean.
    Boolean(bool),
    /// Text, including anything that looked numeric but did not parse cleanly.
    Text(String),
}

impl Cell {
    /// Render for display, with `Null` becoming an empty string.
    #[must_use]
    pub fn as_display(&self) -> String {
        match self {
            Self::Null => String::new(),
            Self::Integer(i) => i.to_string(),
            Self::Float(f) => f.to_string(),
            Self::Boolean(b) => b.to_string(),
            Self::Text(s) => s.clone(),
        }
    }

    /// Numeric value, parsing from text where necessary.
    ///
    /// This matters more than it looks: agridata types **every** value in its climate
    /// tables as `text`, including readings like `30.5`, so a caller that trusted the
    /// declared type would get strings where it expected numbers.
    #[must_use]
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Integer(i) => Some(*i as f64),
            Self::Float(f) => Some(*f),
            Self::Text(s) => match read_number(s) {
                NumberRead::Number { value, .. } => Some(value),
                NumberRead::Ambiguous | NumberRead::NotNumber => None,
            },
            Self::Null | Self::Boolean(_) => None,
        }
    }

    /// Whether the cell is text that reads as a number in more than one way, such as
    /// `1,234`: one thousand two hundred and thirty-four, or one and 234 thousandths.
    /// [`Self::as_f64`] returns nothing for it; the text is kept as published.
    #[must_use]
    pub fn is_ambiguous_number(&self) -> bool {
        matches!(self, Self::Text(s) if read_number(s) == NumberRead::Ambiguous)
    }

    /// Whether the cell holds nothing.
    #[must_use]
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null) || matches!(self, Self::Text(s) if s.trim().is_empty())
    }
}

/// A number written with spaces between its thousands: `1 234`, `12 345,5`.
///
/// Space, no-break space (U+00A0) and narrow no-break space (U+202F) all occur in French
/// and Arabic-locale exports. The groups must be the shape of thousands, one to three
/// digits and then groups of exactly three, so `2020 2021` is not read as one number.
/// `None` when the text has no such separator or is not shaped like that.
fn strip_thousands(text: &str) -> Option<String> {
    const SEPARATORS: [char; 3] = [' ', '\u{a0}', '\u{202f}'];
    if !text.contains(SEPARATORS) {
        return None;
    }
    let (integer, rest) = match text.find([',', '.']) {
        Some(at) => text.split_at(at),
        None => (text, ""),
    };
    let unsigned = integer.strip_prefix(['-', '+']).unwrap_or(integer);
    let mut groups = unsigned.split(SEPARATORS);
    let first = groups.next()?;
    if first.is_empty() || first.len() > 3 || !first.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut digits = first.to_owned();
    for group in groups {
        if group.len() != 3 || !group.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.push_str(group);
    }
    let sign = &integer[..integer.len() - unsigned.len()];
    Some(format!("{sign}{digits}{rest}"))
}

/// How a piece of text reads as a number under the one grammar this crate uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum NumberRead {
    /// A number. `whole` is true when it was written with no decimal separator and fits an
    /// `i64`, so a column of these is an integer column.
    Number {
        /// The value.
        value: f64,
        /// Written without a decimal separator, and exactly representable as an integer.
        whole: bool,
    },
    /// Digits and separators that can be read two ways (`1,234`, `1.234,5`, `1,234,567`).
    /// Not resolved here: the text stays text and the caller is told.
    Ambiguous,
    /// Not a number: other characters, an exponent, `NaN`, `inf`, a code with a leading
    /// zero such as `01`.
    NotNumber,
}

/// The numeric grammar for text cells.
///
/// An optional sign, digits, at most one decimal separator (`.` or `,`), and optionally
/// grouping of thousands with a space, no-break space or narrow no-break space. Nothing
/// else is a number: `NaN`, `inf`, `1E3` and `12%` are text, and so is a string of digits
/// with a leading zero, which is a code (`01`, `007`).
///
/// A lone comma followed by exactly three digits after one to three (`1,234`) is
/// ambiguous between a thousands separator and a decimal comma, and so are numbers that mix
/// or repeat `.` and `,` as separators (`1.234,5`, `1,234,567`). They are [`NumberRead::Ambiguous`].
/// A space-grouped number fixes the reading: `1 234,5` is 1234.5.
pub(crate) fn read_number(text: &str) -> NumberRead {
    let t = text.trim();
    let grouped = strip_thousands(t);
    let spaced = grouped.is_some();
    let t = grouped.as_deref().unwrap_or(t);
    let unsigned = t.strip_prefix(['-', '+']).unwrap_or(t);
    if unsigned.is_empty()
        || !unsigned
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b',' || b == b'.')
        || !unsigned.bytes().any(|b| b.is_ascii_digit())
    {
        return NumberRead::NotNumber;
    }
    let commas = unsigned.bytes().filter(|b| *b == b',').count();
    let dots = unsigned.bytes().filter(|b| *b == b'.').count();
    if (commas > 0 && dots > 0) || commas > 1 || dots > 1 {
        // Several separators: only a thousands shape is worth flagging.
        let mut groups: Vec<&str> = unsigned.split([',', '.']).collect();
        let first = groups.remove(0);
        let last = groups.pop().unwrap_or_default();
        let digits = |g: &str| g.bytes().all(|b| b.is_ascii_digit());
        let mixed = commas > 0 && dots > 0;
        let shaped = (1..=3).contains(&first.len())
            && !first.starts_with('0')
            && digits(first)
            && groups.iter().all(|g| g.len() == 3 && digits(g))
            && digits(last)
            && (last.len() == 3 || (mixed && !last.is_empty()));
        return if shaped && !spaced {
            NumberRead::Ambiguous
        } else {
            NumberRead::NotNumber
        };
    }
    let (integer, fraction) = match unsigned.find([',', '.']) {
        Some(at) => (
            &unsigned[..at],
            Some((&unsigned[at..=at], &unsigned[at + 1..])),
        ),
        None => (unsigned, None),
    };
    if integer.len() > 1 && integer.starts_with('0') {
        return NumberRead::NotNumber;
    }
    if let Some((separator, digits)) = fraction {
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return NumberRead::NotNumber;
        }
        if separator == ","
            && !spaced
            && digits.len() == 3
            && (1..=3).contains(&integer.len())
            && !integer.starts_with('0')
        {
            return NumberRead::Ambiguous;
        }
    } else if integer.is_empty() || !integer.bytes().all(|b| b.is_ascii_digit()) {
        return NumberRead::NotNumber;
    }
    let normalised = t.replace(',', ".");
    match normalised.parse::<f64>() {
        Ok(value) if value.is_finite() => NumberRead::Number {
            value,
            whole: fraction.is_none() && normalised.parse::<i64>().is_ok(),
        },
        _ => NumberRead::NotNumber,
    }
}

/// Inferred column type, from sampling the values actually present.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColumnType {
    /// Every non-empty value parsed as an integer.
    Integer,
    /// Every non-empty value parsed as a number.
    Float,
    /// Every non-empty value parsed as a boolean.
    Boolean,
    /// Mixed or textual.
    Text,
    /// No non-empty values at all.
    Empty,
}

/// A column.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Column {
    /// Name as it appears in the source, used **verbatim**.
    ///
    /// Never reconstructed or tidied: one portal has a field id containing a stray space
    /// (`Nombre_de _emprunteurs`), and callers matching on a "cleaned" name would miss it.
    pub name: String,
    /// Type inferred from the data, not from any declaration.
    pub inferred_type: ColumnType,
}

/// How much to trust that the first row was a header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeaderConfidence {
    /// The first row looks like labels and the rows below look like data.
    High,
    /// Ambiguous — the header may actually be data, or vice versa.
    ///
    /// Callers should surface this rather than presenting the table as tidy. Transport's
    /// `taxis-collectifs` resource is the cautionary case: its header row was consumed as a
    /// column name upstream, leaving a field id that is a whole line of text.
    Low,
    /// No header was detected; columns are positional.
    None,
}

impl HeaderConfidence {
    /// The wire name, matching this type's `serde` representation.
    ///
    /// Callers rendered this with `format!("{self:?}").to_lowercase()`, which
    /// agrees with `rename_all = "snake_case"` only because all three variants
    /// happen to be one word. A two-word variant would serialise as
    /// `very_high` and render as `veryhigh`, in the same payload.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Low => "low",
            Self::None => "none",
        }
    }
}

/// What the reader had to decide about a delimited text file, and what it lost (#195).
///
/// A CSV or TSV names neither its separator nor its character set, so the reader guesses
/// both, and a guess the caller cannot see is a confident wrong table. This records each
/// one so a caveat can say it. Cell text is never altered by it: a decimal comma stays a
/// comma in the cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextRead {
    /// The field separator used.
    pub delimiter: char,
    /// The separator was inferred from the first lines, not the one the format implies.
    pub delimiter_inferred: bool,
    /// The character set the bytes were decoded as: `UTF-8`, `windows-1252`,
    /// `windows-1256` or `IBM850`.
    pub encoding: String,
    /// The bytes were not valid UTF-8 and the character set is the reader's guess.
    pub encoding_guessed: bool,
    /// Cells cut at the cell size limit.
    pub cells_cut: usize,
    /// Line breaks inside the longest cell that was cut. A cell that long holding many lines
    /// is what an unbalanced quote makes of the rest of the file.
    pub cut_cell_line_breaks: usize,
}

impl TextRead {
    /// Whether any of it is something the caller must be told.
    #[must_use]
    pub fn needs_caveat(&self) -> bool {
        self.delimiter_inferred || self.encoding_guessed || self.cells_cut > 0
    }
}

/// A parsed table.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabularTable {
    /// Column definitions.
    pub columns: Vec<Column>,
    /// Rows, each the same length as `columns`.
    pub rows: Vec<Vec<Cell>>,
    /// Whether the row cap truncated the result.
    ///
    /// **Never** present a truncated table as complete.
    pub truncated: bool,
    /// Whether the column cap dropped columns the source actually had.
    ///
    /// Separate from [`Self::truncated`] because they are different losses and a caller
    /// can suffer either without the other. Rows are cut off the bottom, which a reader
    /// expects and can page past; columns vanish from the *shape* of the answer, and a
    /// model asked "what fields does this dataset have" is given a complete-looking list
    /// that is not the list.
    ///
    /// This existed nowhere until 2026-08-20. Both read paths carried
    /// `.take(limits.max_columns)` and nothing recorded that the take had taken
    /// anything.
    pub dropped_columns: bool,
    /// How much to trust the header.
    pub header_confidence: HeaderConfidence,
    /// Sheet the data came from, for workbooks.
    pub sheet_name: Option<String>,
    /// Every sheet the workbook has, in order, the one read included. Empty for a file
    /// without sheets.
    ///
    /// Until 2026-12-11 the first sheet with rows was read and the other names were
    /// dropped, so a workbook with one sheet per year came back as one year and nothing
    /// said there were others (TOOL-05).
    #[serde(default)]
    pub sheet_names: Vec<String>,
    /// Sheets the workbook marks hidden or very hidden, in order. They are listed in
    /// [`Self::sheet_names`] too. A default read passes over them for a visible sheet.
    #[serde(default)]
    pub hidden_sheets: Vec<String>,
    /// The sheet read is one the workbook hides: it was named, or it holds the only data.
    #[serde(default)]
    pub sheet_hidden: bool,
    /// Sheets a default read tried first and could not open, so passed over. A sheet named
    /// by the caller that cannot be opened is an error instead.
    #[serde(default)]
    pub unreadable_sheets: Vec<String>,
    /// Merged regions of more than one cell in the sheet read. The value of a merged region
    /// sits in its top-left cell only: the cells it covers read empty here, and are not
    /// filled in, so a label merged over three rows labels one of them.
    #[serde(default)]
    pub merged_regions: usize,
    /// How a CSV or TSV was read: separator, character set and cut cells. `None` for a
    /// workbook.
    #[serde(default)]
    pub text_read: Option<TextRead>,
    /// Text cells that read as a number in more than one way (`1,234`). They are returned as
    /// published, as text, and a column holding one is not typed as numbers.
    #[serde(default)]
    pub ambiguous_numbers: usize,
    /// Workbook date cells whose serial number is outside the range a date can have. They are
    /// returned as `#INVALID_DATE:<serial>` text, never as a plausible date.
    #[serde(default)]
    pub invalid_dates: usize,
    /// Text cells of a workbook cut at the cell size limit. The rest of their text is not in
    /// the result. For a CSV the same count is in [`TextRead::cells_cut`].
    #[serde(default)]
    pub workbook_cells_cut: usize,
}

/// The start of the text a workbook date cell with an impossible serial number is read as.
pub(crate) const INVALID_DATE_MARK: &str = "#INVALID_DATE:";

impl TabularTable {
    /// Number of rows returned, which may be fewer than the file holds if `truncated`.
    #[must_use]
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Column names in order.
    pub fn column_names(&self) -> impl Iterator<Item = &str> {
        self.columns.iter().map(|c| c.name.as_str())
    }

    /// Index of a column by exact name.
    #[must_use]
    pub fn column_index(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|c| c.name == name)
    }

    /// About how many bytes this table holds in memory: every cell, row and column name,
    /// inline and on the heap.
    ///
    /// For a cache's byte budget (CODE-15). An estimate, not an accounting — allocator
    /// overhead is not counted — but it grows with what the table really holds, which a
    /// count of tables did not: one table can hold five million cells. It walks every
    /// cell, so it is not for a hot path.
    #[must_use]
    pub fn approximate_bytes(&self) -> usize {
        use std::mem::size_of;

        let rows = self.rows.iter().fold(0_usize, |total, row| {
            let text = row.iter().fold(0_usize, |sum, cell| match cell {
                Cell::Text(text) => sum.saturating_add(text.capacity()),
                _ => sum,
            });
            total
                .saturating_add(row.capacity().saturating_mul(size_of::<Cell>()))
                .saturating_add(text)
        });
        let columns = self.columns.iter().fold(0_usize, |total, column| {
            total.saturating_add(column.name.capacity())
        });
        size_of::<Self>()
            .saturating_add(self.rows.capacity().saturating_mul(size_of::<Vec<Cell>>()))
            .saturating_add(rows)
            .saturating_add(self.columns.capacity().saturating_mul(size_of::<Column>()))
            .saturating_add(columns)
            .saturating_add(self.sheet_name.as_ref().map_or(0, String::capacity))
    }

    /// Whether the caller should treat this result as provisional.
    ///
    /// True when rows or columns were cut by a cap, the header is uncertain, or any other
    /// loss recorded on the table applies. In each case the table is not a faithful
    /// representation of the file.
    #[must_use]
    pub fn needs_caveat(&self) -> bool {
        self.truncated
            || self.dropped_columns
            || self.header_confidence != HeaderConfidence::High
            || self.sheet_hidden
            || !self.unreadable_sheets.is_empty()
            || self.merged_regions > 0
            || self.ambiguous_numbers > 0
            || self.invalid_dates > 0
            || self.workbook_cells_cut > 0
            || self.text_read.as_ref().is_some_and(TextRead::needs_caveat)
    }
}

/// Infer a column's type from its values.
pub(crate) fn infer_column_type(values: impl Iterator<Item = Cell>) -> ColumnType {
    let mut seen = false;
    let mut all_int = true;
    let mut all_num = true;
    let mut all_bool = true;

    for cell in values {
        if cell.is_null() {
            continue;
        }
        seen = true;
        match &cell {
            Cell::Integer(_) => {
                all_bool = false;
            }
            Cell::Float(_) => {
                all_int = false;
                all_bool = false;
            }
            Cell::Boolean(_) => {
                all_int = false;
                all_num = false;
            }
            Cell::Text(s) => {
                let t = s.trim();
                let as_bool = matches!(
                    t.to_ascii_lowercase().as_str(),
                    "true" | "false" | "vrai" | "faux"
                );
                if !as_bool {
                    all_bool = false;
                }
                match read_number(t) {
                    NumberRead::Number { whole: true, .. } => {}
                    NumberRead::Number { .. } => all_int = false,
                    NumberRead::Ambiguous | NumberRead::NotNumber => {
                        all_int = false;
                        all_num = false;
                    }
                }
            }
            Cell::Null => {}
        }
    }

    if !seen {
        ColumnType::Empty
    } else if all_bool {
        ColumnType::Boolean
    } else if all_int {
        ColumnType::Integer
    } else if all_num {
        ColumnType::Float
    } else {
        ColumnType::Text
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    /// A table of `rows` rows, each of `width` text cells of `cell` bytes.
    fn table(rows: usize, width: usize, cell: usize) -> TabularTable {
        TabularTable {
            columns: (0..width)
                .map(|i| Column {
                    name: format!("column {i}"),
                    inferred_type: ColumnType::Text,
                })
                .collect(),
            rows: (0..rows)
                .map(|_| (0..width).map(|_| Cell::Text("x".repeat(cell))).collect())
                .collect(),
            truncated: false,
            dropped_columns: false,
            header_confidence: HeaderConfidence::High,
            sheet_name: None,
            sheet_names: Vec::new(),
            hidden_sheets: Vec::new(),
            sheet_hidden: false,
            unreadable_sheets: Vec::new(),
            merged_regions: 0,
            text_read: None,
            ambiguous_numbers: 0,
            invalid_dates: 0,
            workbook_cells_cut: 0,
        }
    }

    #[test]
    fn a_tables_weight_grows_with_what_it_holds() {
        // CODE-15: a cache's byte budget weighs tables with this, so it has to see the
        // text in the cells, not only how many cells there are.
        let small = table(10, 4, 10).approximate_bytes();
        let more_rows = table(1_000, 4, 10).approximate_bytes();
        let longer_text = table(10, 4, 1_000).approximate_bytes();
        let text_bytes = 10 * 4 * 1_000;

        assert!(more_rows > small * 50, "{small} -> {more_rows}");
        assert!(longer_text >= text_bytes, "{longer_text} < {text_bytes}");
        // An estimate, but not a wild one: the inline cells and row vectors are all the
        // overhead there is.
        assert!(longer_text < text_bytes * 2, "{longer_text}");
    }

    #[test]
    fn text_that_looks_numeric_still_reads_as_a_number() {
        // The agridata case: every reading typed as text upstream.
        assert_eq!(Cell::Text("30.5".into()).as_f64(), Some(30.5));
        assert_eq!(Cell::Text(" 6.0 ".into()).as_f64(), Some(6.0));
        // French decimal comma.
        assert_eq!(Cell::Text("1,5".into()).as_f64(), Some(1.5));
        assert_eq!(Cell::Text("not a number".into()).as_f64(), None);
    }

    /// One row per text: its documented outcome. `Some(n)` is a number, `None` is text,
    /// and the flag says whether that text carries the ambiguity caveat.
    #[test]
    fn the_numeric_grammar_has_one_documented_outcome_per_shape() {
        let cases: &[(&str, Option<f64>, bool)] = &[
            ("30.5", Some(30.5), false),
            ("12,5", Some(12.5), false),
            ("-0,5", Some(-0.5), false),
            ("4 069 681", Some(4_069_681.0), false),
            ("4\u{a0}069\u{a0}681", Some(4_069_681.0), false),
            ("4\u{202f}069\u{202f}681", Some(4_069_681.0), false),
            // A space group fixes the comma as the decimal separator.
            ("1 234,5", Some(1234.5), false),
            // Never 1.234.
            ("1,234", None, true),
            ("1,234,567", None, true),
            ("1.234,5", None, true),
            ("1,234.5", None, true),
            ("NaN", None, false),
            ("inf", None, false),
            ("-inf", None, false),
            ("1E3", None, false),
            ("1e3", None, false),
            ("01", None, false),
            ("007", None, false),
            ("0", Some(0.0), false),
            ("0,123", Some(0.123), false),
            ("12%", None, false),
            ("12.05.2020", None, false),
            ("2020 2021", None, false),
            ("", None, false),
        ];
        for (text, number, ambiguous) in cases {
            let cell = Cell::Text((*text).to_owned());
            assert_eq!(cell.as_f64(), *number, "{text:?}");
            assert_eq!(cell.is_ambiguous_number(), *ambiguous, "{text:?}");
        }
    }

    #[test]
    fn a_column_of_codes_or_ambiguous_numbers_is_not_typed_as_numbers() {
        let col =
            |values: &[&str]| infer_column_type(values.iter().map(|v| Cell::Text((*v).to_owned())));
        assert_eq!(col(&["01", "02"]), ColumnType::Text);
        assert_eq!(col(&["NaN", "inf"]), ColumnType::Text);
        assert_eq!(col(&["1E3", "2E3"]), ColumnType::Text);
        assert_eq!(col(&["1,234", "5"]), ColumnType::Text);
        assert_eq!(col(&["4 069 681", "12"]), ColumnType::Integer);
        assert_eq!(col(&["1 234,5", "12"]), ColumnType::Float);
    }

    #[test]
    fn blank_text_counts_as_null() {
        assert!(Cell::Null.is_null());
        assert!(Cell::Text("   ".into()).is_null());
        assert!(!Cell::Text("0".into()).is_null());
    }

    #[test]
    fn column_types_are_inferred_from_data_not_declarations() {
        let ints = vec![Cell::Text("1".into()), Cell::Text("2".into()), Cell::Null];
        assert_eq!(infer_column_type(ints.into_iter()), ColumnType::Integer);

        let floats = vec![Cell::Text("1.5".into()), Cell::Integer(2)];
        assert_eq!(infer_column_type(floats.into_iter()), ColumnType::Float);

        let mixed = vec![Cell::Text("1".into()), Cell::Text("abc".into())];
        assert_eq!(infer_column_type(mixed.into_iter()), ColumnType::Text);

        let nothing = vec![Cell::Null, Cell::Text("  ".into())];
        assert_eq!(infer_column_type(nothing.into_iter()), ColumnType::Empty);
    }

    #[test]
    fn a_truncated_or_uncertain_table_demands_a_caveat() {
        let mut t = TabularTable {
            columns: vec![],
            rows: vec![],
            truncated: false,
            dropped_columns: false,
            header_confidence: HeaderConfidence::High,
            sheet_name: None,
            sheet_names: Vec::new(),
            hidden_sheets: Vec::new(),
            sheet_hidden: false,
            unreadable_sheets: Vec::new(),
            merged_regions: 0,
            text_read: None,
            ambiguous_numbers: 0,
            invalid_dates: 0,
            workbook_cells_cut: 0,
        };
        assert!(!t.needs_caveat());

        t.truncated = true;
        assert!(t.needs_caveat());

        t.truncated = false;
        t.header_confidence = HeaderConfidence::Low;
        assert!(t.needs_caveat());
    }

    /// Columns cut by the column cap are a loss the caller must be told about, like rows
    /// cut by the row cap. `needs_caveat` left them out until 2026-12-19, so a caller that
    /// used it as the one check presented a table missing columns as the whole table (#268).
    #[test]
    fn a_table_that_lost_columns_demands_a_caveat() {
        let mut t = table(2, 3, 4);
        assert!(!t.needs_caveat(), "complete, high-confidence, untruncated");

        t.dropped_columns = true;
        assert!(
            t.needs_caveat(),
            "the column cap dropped columns the source had, and nothing else is wrong"
        );
    }
}
