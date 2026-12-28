//! From pieces of text with their place to the rows and columns of a table (#568, ADR-0026).
//!
//! This is the part every table shares. It knows no publication: which page, which title, how many
//! columns and which rows a table has are pinned by the adapter that reads it. It gives
//!
//! 1. [`lines()`]: the pieces that stand on one line, from left to right, with a number that was
//!    drawn in parts put together again;
//! 2. [`Columns`]: where the columns stand, learned from the rows that have a number in each, and
//!    which column a number belongs to. An empty cell stays empty;
//! 3. the checks a printed table allows ([`adds_up`], [`is_share`], [`is_difference`],
//!    [`is_growth`]), within what rounding allows.
//!
//! Nothing here guesses. Digits that are not one well-formed number are a text, two numbers in one
//! column are a fault, and a check that cannot be made says so with `None`.
//!
//! The rules are those measured on 102 reports in `docs/07-reference/RECON-2026-12-27.md` § 6.

use crate::pdf_placed::{PlacedPage, PlacedText};

/// The pieces of a page that share a baseline.
#[derive(Debug, Clone, PartialEq)]
pub struct PageLine {
    /// The baseline, in points from the bottom of the page.
    pub up: f64,
    /// The pieces, from left to right.
    pub words: Vec<PlacedText>,
}

/// How many blanks inside one piece separate two.
const WIDE_GAP: usize = 3;

/// The most points between `1` and `191` when they are one number.
const THOUSANDS_GAP: f64 = 4.5;

/// The most points between a number and its `%`.
const PERCENT_GAP: f64 = 6.0;

/// The most points between a minus and its number.
const SIGN_GAP: f64 = 2.5;

/// The lines of a page, from the top down.
///
/// Two pieces are on one line when their baselines lie less than `apart` points from each other:
/// 2.6 for the bulletins and the energy reports, 3 for the rainfall reports.
#[must_use]
pub fn lines(page: &PlacedPage, apart: f64) -> Vec<PageLine> {
    let mut pieces: Vec<PlacedText> = page.pieces.iter().flat_map(split_at_wide_gaps).collect();
    pieces.sort_by(|a, b| b.up.total_cmp(&a.up));
    let mut lines: Vec<PageLine> = Vec::new();
    for piece in pieces {
        match lines
            .last_mut()
            .filter(|line| (line.up - piece.up).abs() < apart)
        {
            Some(line) => line.words.push(piece),
            None => lines.push(PageLine {
                up: piece.up,
                words: vec![piece],
            }),
        }
    }
    for line in &mut lines {
        line.words.sort_by(|a, b| a.left.total_cmp(&b.left));
        line.words = joined(std::mem::take(&mut line.words));
    }
    lines
}

/// A piece with a wide gap inside is a label and a number that were drawn in one go.
fn split_at_wide_gaps(piece: &PlacedText) -> Vec<PlacedText> {
    let count = piece.text.chars().count().max(1);
    #[allow(clippy::cast_precision_loss)]
    let width = (piece.right - piece.left) / count as f64;
    #[allow(clippy::cast_precision_loss)]
    let place = |index: usize| piece.left + width * index as f64;

    let mut parts = Vec::new();
    let mut text = String::new();
    let mut blanks = 0;
    let mut start = 0;
    let mut finish = |text: &mut String, start: usize, end: usize| {
        if !text.is_empty() {
            parts.push(PlacedText {
                text: std::mem::take(text),
                left: place(start),
                right: if end == count {
                    piece.right
                } else {
                    place(end)
                },
                up: piece.up,
            });
        }
    };
    for (index, c) in piece.text.chars().enumerate() {
        if c.is_whitespace() {
            blanks += 1;
            continue;
        }
        if blanks >= WIDE_GAP {
            finish(&mut text, start, index - blanks);
        }
        if text.is_empty() {
            start = index;
        } else {
            text.extend(piece.text.chars().skip(index - blanks).take(blanks));
        }
        blanks = 0;
        text.push(c);
    }
    finish(&mut text, start, count - blanks);
    parts
}

/// Put together what is one number: `1` and `191`, `5923` and `%`, `-` and `79,6`.
fn joined(words: Vec<PlacedText>) -> Vec<PlacedText> {
    let mut out: Vec<PlacedText> = Vec::with_capacity(words.len());
    for word in words {
        if let Some(last) = out.last_mut() {
            let gap = word.left - last.right;
            let between = if gap < THOUSANDS_GAP && opens(&last.text) && continues(&word.text) {
                Some(" ")
            } else if (gap < PERCENT_GAP && word.text == "%" && ends_in_digit(&last.text))
                || (gap < SIGN_GAP && is_minus(&last.text) && begins_with_digit(&word.text))
            {
                Some("")
            } else {
                None
            };
            if let Some(between) = between {
                last.text.push_str(between);
                last.text.push_str(&word.text);
                last.right = word.right;
                continue;
            }
        }
        out.push(word);
    }
    out
}

fn is_minus(text: &str) -> bool {
    matches!(text, "-" | "\u{2212}")
}

fn begins_with_digit(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit())
}

fn ends_in_digit(text: &str) -> bool {
    text.ends_with(|c: char| c.is_ascii_digit())
}

/// Whether a text can be the first digits of a number that goes on: `1`, `-35`, `1 191`.
fn opens(text: &str) -> bool {
    let digits = text.strip_prefix(['-', '\u{2212}']).unwrap_or(text);
    let mut groups = digits.split(is_blank);
    groups
        .next()
        .is_some_and(|first| (1..=3).contains(&first.len()) && all_digits(first))
        && groups.all(|group| group.len() == 3 && all_digits(group))
}

/// Whether a text can be the rest of a number: `191`, `191,5`, `191 004`, `191,5 %`.
fn continues(text: &str) -> bool {
    text.split([',', '.', '%']).next().is_some_and(|whole| {
        whole
            .trim_end_matches(is_blank)
            .split(is_blank)
            .all(|group| group.len() == 3 && all_digits(group))
    }) && parse(text).is_some()
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// The blanks a French number is grouped with.
fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\u{202f}')
}

/// A number as a page prints it.
#[derive(Debug, Clone, PartialEq)]
pub struct PrintedNumber {
    /// As printed.
    pub text: String,
    /// Its value. `None` for a dash and for a workbook's error, such as `#DIV/0!`: they fill
    /// their cell and give no figure.
    pub value: Option<f64>,
    /// One unit of its last digit: 0.1 for `14 390,0`.
    pub unit: f64,
    /// Whether it is followed by `%`.
    pub percent: bool,
    /// Whether it stands in parentheses. The value does not say it: here they mean a part of the
    /// figure above, not a loss.
    pub in_parentheses: bool,
    /// Its left edge.
    pub left: f64,
    /// Its right edge.
    pub right: f64,
}

impl PrintedNumber {
    /// The number a piece is, or `None` when it is anything else.
    ///
    /// Digits are grouped by three or not at all. `9639 7525` is two numbers whose columns
    /// touch, not one of 96 million, so it is none.
    #[must_use]
    pub fn read(piece: &PlacedText) -> Option<Self> {
        let text = piece.text.trim();
        let inner = text.strip_prefix('(').and_then(|t| t.strip_suffix(')'));
        let parsed = parse(inner.unwrap_or(text).trim())?;
        Some(Self {
            text: piece.text.clone(),
            value: parsed.value,
            unit: parsed.unit,
            percent: parsed.percent,
            in_parentheses: inner.is_some(),
            left: piece.left,
            right: piece.right,
        })
    }

    /// The least and the most the figure can have been before it was rounded.
    fn range(&self) -> Option<(f64, f64)> {
        let value = self.value?;
        let half = self.unit / 2.0;
        Some((value - half, value + half))
    }
}

struct Parsed {
    value: Option<f64>,
    unit: f64,
    percent: bool,
}

fn parse(text: &str) -> Option<Parsed> {
    let nothing = Parsed {
        value: None,
        unit: 1.0,
        percent: false,
    };
    if text.starts_with('#') {
        return ["#DIV/0!", "#REF!", "#VALEUR!", "#N/A", "#NOM?", "#NOMBRE!"]
            .contains(&text)
            .then_some(nothing);
    }
    if !text.is_empty()
        && text
            .chars()
            .all(|c| "-\u{2212}\u{2013}\u{2014}\u{640}_".contains(c))
    {
        return Some(nothing);
    }
    let (body, percent) = match text.strip_suffix('%') {
        Some(body) => (body.trim_end_matches(is_blank), true),
        None => (text, false),
    };
    let (body, negative) = match body.strip_prefix(['-', '\u{2212}']) {
        Some(body) => (body.trim_start_matches(is_blank), true),
        None => (body.strip_prefix('+').unwrap_or(body), false),
    };
    let (whole, decimals) = match body.split_once([',', '.']) {
        Some((whole, decimals)) => (whole, Some(decimals)),
        None => (body, None),
    };
    if !(all_digits(whole) || (whole.contains(is_blank) && opens(whole))) {
        return None;
    }
    let decimals = match decimals {
        Some(decimals) if all_digits(decimals) => decimals,
        Some(_) => return None,
        None => "",
    };
    let mut plain: String = whole.chars().filter(char::is_ascii_digit).collect();
    // Longer than any figure these reports print, and than a double holds exactly.
    if plain.len() + decimals.len() > 15 {
        return None;
    }
    plain.push('.');
    plain.push_str(decimals);
    let value: f64 = plain.trim_end_matches('.').parse().ok()?;
    let places = i32::try_from(decimals.len()).ok()?;
    Some(Parsed {
        value: Some(if negative { -value } else { value }),
        unit: 10_f64.powi(-places),
        percent,
    })
}

/// Where the columns of a table stand.
#[derive(Debug, Clone, PartialEq)]
pub struct Columns {
    /// The left border of the first column, then the right border of each.
    borders: Vec<f64>,
}

/// Why a row's numbers have no sure place.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RowFault {
    /// Two numbers stand in one column.
    #[error("two numbers, `{first}` and `{second}`, stand in column {}", .column + 1)]
    TwoInOneColumn {
        /// The column, from 0.
        column: usize,
        /// The one on the left.
        first: String,
        /// The one on the right.
        second: String,
    },
    /// Something that is not a number stands in a column.
    #[error("`{text}`, in column {}, is not a number", .column + 1)]
    NotANumber {
        /// The column, from 0.
        column: usize,
        /// What stands there.
        text: String,
    },
}

impl Columns {
    /// Learn the columns from the rows that have a number in each.
    ///
    /// `within` are the borders of the part of the page that holds figures, so that the number
    /// of a row (`1.1`) is not taken for one. A row counts when it has exactly `count` numbers
    /// there. The columns are the medians of their middles, and a border lies halfway between
    /// two. `None` when fewer than `complete` rows count, or when two columns would share a
    /// place.
    #[must_use]
    pub fn of_complete_rows(
        lines: &[PageLine],
        within: (f64, f64),
        count: usize,
        complete: usize,
    ) -> Option<Self> {
        let rows: Vec<Vec<f64>> = lines
            .iter()
            .map(|line| {
                line.words
                    .iter()
                    .filter(|word| within.0 <= middle(word) && middle(word) < within.1)
                    .filter(|word| PrintedNumber::read(word).is_some())
                    .map(middle)
                    .collect::<Vec<f64>>()
            })
            .filter(|row| row.len() == count)
            .collect();
        if rows.len() < complete.max(1) {
            return None;
        }
        let middles: Vec<f64> = (0..count)
            .filter_map(|column| median(rows.iter().filter_map(|row| row.get(column).copied())))
            .collect();
        Self::around(&middles)
    }

    /// The columns whose middles are these, from left to right. `None` for fewer than two, and
    /// when they are not in order.
    #[must_use]
    pub fn around(middles: &[f64]) -> Option<Self> {
        let inner: Vec<f64> = middles
            .windows(2)
            .map(|pair| match pair {
                [a, b] if b - a > 1.0 => Some(f64::midpoint(*a, *b)),
                _ => None,
            })
            .collect::<Option<_>>()?;
        let (first, last) = (middles.first()?, middles.last()?);
        let (left, right) = (inner.first()?, inner.last()?);
        let mut borders = vec![2.0 * first - left];
        borders.extend(&inner);
        borders.push(2.0 * last - right);
        Some(Self { borders })
    }

    /// How many there are.
    #[must_use]
    pub fn count(&self) -> usize {
        self.borders.len().saturating_sub(1)
    }

    /// The column a piece stands in, from 0; `None` outside all of them.
    #[must_use]
    pub fn column_of(&self, piece: &PlacedText) -> Option<usize> {
        let place = middle(piece);
        self.borders
            .windows(2)
            .position(|pair| matches!(pair, [left, right] if *left <= place && place < *right))
    }

    /// The number of each column on a line, `None` where nothing is printed.
    ///
    /// # Errors
    ///
    /// [`RowFault`] when a column holds two numbers, or something that is not one.
    pub fn cells(&self, line: &PageLine) -> Result<Vec<Option<PrintedNumber>>, RowFault> {
        let mut cells: Vec<Option<PrintedNumber>> = vec![None; self.count()];
        for word in &line.words {
            let Some(column) = self.column_of(word) else {
                continue;
            };
            let Some(cell) = cells.get_mut(column) else {
                continue;
            };
            let Some(number) = PrintedNumber::read(word) else {
                return Err(RowFault::NotANumber {
                    column,
                    text: word.text.clone(),
                });
            };
            if let Some(first) = cell {
                return Err(RowFault::TwoInOneColumn {
                    column,
                    first: first.text.clone(),
                    second: number.text,
                });
            }
            *cell = Some(number);
        }
        Ok(cells)
    }
}

fn middle(piece: &PlacedText) -> f64 {
    f64::midpoint(piece.left, piece.right)
}

fn median(values: impl Iterator<Item = f64>) -> Option<f64> {
    let mut values: Vec<f64> = values.collect();
    values.sort_by(f64::total_cmp);
    let half = values.len() / 2;
    if values.len() % 2 == 1 {
        return values.get(half).copied();
    }
    Some(f64::midpoint(
        *values.get(half.checked_sub(1)?)?,
        *values.get(half)?,
    ))
}

/// What the arithmetic of doubles can add to a sum of printed figures.
const SLACK: f64 = 1e-6;

/// Whether a printed total is the sum of its printed parts, each of them rounded.
///
/// `None` when one of them has no value.
#[must_use]
pub fn adds_up(total: &PrintedNumber, parts: &[&PrintedNumber]) -> Option<bool> {
    let (mut low, mut high) = (0.0, 0.0);
    for part in parts {
        let (least, most) = part.range()?;
        low += least;
        high += most;
    }
    let (least, most) = total.range()?;
    Some(least <= high + SLACK && low - SLACK <= most)
}

/// Whether `difference` is what `one` has more than `other`.
#[must_use]
pub fn is_difference(
    one: &PrintedNumber,
    other: &PrintedNumber,
    difference: &PrintedNumber,
) -> Option<bool> {
    adds_up(one, &[other, difference])
}

/// Whether `share` is `part` in percent of `whole`.
///
/// One unit of the share's last digit is allowed, because the energy ministry cuts a figure
/// instead of rounding it. `None` when one has no value or there is nothing to divide by.
#[must_use]
pub fn is_share(
    part: &PrintedNumber,
    whole: &PrintedNumber,
    share: &PrintedNumber,
) -> Option<bool> {
    let quotient = divided(part.range()?, whole.range()?)?;
    agrees(share, (100.0 * quotient.0, 100.0 * quotient.1))
}

/// Whether `rate` is the growth from `before` to `now`, in percent a year over `years`.
///
/// A deficit that goes from 2 to 3 billion has grown by 50%, as the reports print it. One unit of
/// the rate's last digit is allowed, as in [`is_share`]. `None` when one has no value, when there
/// is nothing to compare with, and for a yearly rate between figures of different signs, which
/// does not exist.
#[must_use]
pub fn is_growth(
    now: &PrintedNumber,
    before: &PrintedNumber,
    years: u32,
    rate: &PrintedNumber,
) -> Option<bool> {
    let quotient = divided(now.range()?, before.range()?)?;
    let yearly = |quotient: f64| -> Option<f64> {
        if years == 1 {
            return Some(quotient);
        }
        (quotient >= 0.0).then(|| quotient.powf(1.0 / f64::from(years)))
    };
    let low = 100.0 * (yearly(quotient.0.max(if years == 1 { f64::MIN } else { 0.0 }))? - 1.0);
    let high = 100.0 * (yearly(quotient.1)? - 1.0);
    agrees(rate, (low, high))
}

/// The least and the most a quotient of two rounded figures can be. `None` when the divisor may
/// be zero.
fn divided(one: (f64, f64), other: (f64, f64)) -> Option<(f64, f64)> {
    if other.0 <= 0.0 && other.1 >= 0.0 {
        return None;
    }
    let all = [
        one.0 / other.0,
        one.0 / other.1,
        one.1 / other.0,
        one.1 / other.1,
    ];
    Some((
        all.iter().copied().fold(f64::INFINITY, f64::min),
        all.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    ))
}

/// Whether a printed percentage lies in a range, give or take one unit of its last digit.
fn agrees(printed: &PrintedNumber, range: (f64, f64)) -> Option<bool> {
    let value = printed.value?;
    Some(range.0 - printed.unit - SLACK <= value && value <= range.1 + printed.unit + SLACK)
}
