//! How the layout of a table in a monthly report is written down: its heading, its rows and its
//! sums (ADR-0026).
//!
//! Which tables there are is said for each report, in [`super::bulletin_layouts`] and
//! [`super::energy_layouts`].

use super::report_table::says;

/// A table of a monthly report.
#[derive(Debug)]
pub(crate) struct Table {
    /// What a caller passes as `table`.
    pub id: &'static str,
    /// The heading, for a refusal and for the list.
    pub title: &'static str,
    /// What it is, in English.
    pub title_en: &'static str,
    /// French, Arabic and English words a question may use, beside those of the titles.
    pub words: &'static str,
    pub unit: &'static str,
    /// What must be known to read its figures, when the page does not say it.
    pub note: Option<&'static str>,
    /// The forms it has had, the present one first.
    pub layouts: &'static [Layout],
}

/// One form of a table.
#[derive(Debug)]
pub(crate) struct Layout {
    /// Words that stand over the table. Empty when the page has no heading.
    pub heading: &'static str,
    /// The rows, from the top.
    pub rows: &'static [Row],
    /// Each total with its parts, by key. A part with a minus is taken away. One with a
    /// question mark is counted in some years and not in others.
    pub sums: &'static [(&'static str, &'static [&'static str])],
    /// Words that begin what stands under the table.
    pub ends: &'static [&'static str],
}

/// One row.
#[derive(Debug)]
pub(crate) struct Row {
    pub key: &'static str,
    pub label: &'static str,
    pub marks: &'static [&'static str],
    /// Words that tell another row with the same marks.
    pub unless: &'static [&'static str],
    pub unit: Unit,
    pub of: Of,
    /// Whether a page without it is another table.
    pub required: bool,
    /// Whether a report can leave it out though it is not nothing. Its totals are then not
    /// held against the other parts.
    pub left_out: bool,
}

/// What a row belongs to.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Of {
    Nothing,
    /// It is a part of this row.
    Row(&'static str),
    /// It is `part` in percent of `whole`.
    Share {
        part: &'static str,
        whole: &'static str,
    },
}

/// The unit of a row.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Unit {
    /// The table's.
    Table,
    /// Thousand tonnes of oil equivalent, in a table in tonnes.
    Ktep,
    PercentOfGdp,
    PercentOfDebt,
}

impl Unit {
    pub(crate) const fn is_share(self) -> bool {
        !matches!(self, Self::Table | Self::Ktep)
    }

    pub(crate) const fn name(self) -> Option<&'static str> {
        match self {
            Self::Table => None,
            Self::Ktep => Some("ktep"),
            Self::PercentOfGdp => Some("% of GDP"),
            Self::PercentOfDebt => Some("% of the outstanding debt"),
        }
    }
}

/// A row every page has.
pub(crate) const fn row(
    key: &'static str,
    label: &'static str,
    marks: &'static [&'static str],
) -> Row {
    Row {
        key,
        label,
        marks,
        unless: &[],
        unit: Unit::Table,
        of: Of::Nothing,
        required: true,
        left_out: false,
    }
}

impl Row {
    /// Whether a label names this row.
    pub(crate) fn is_named(&self, label: &str) -> bool {
        self.marks.iter().any(|mark| says(label, mark))
            && !self.unless.iter().any(|other| says(label, other))
    }

    pub(crate) const fn of(mut self, key: &'static str) -> Self {
        self.of = Of::Row(key);
        self
    }

    /// A row that some pages leave empty or do not have.
    pub(crate) const fn maybe(mut self) -> Self {
        self.required = false;
        self
    }

    /// A row that a report can leave out though it is not nothing.
    pub(crate) const fn at_times(mut self) -> Self {
        self.required = false;
        self.left_out = true;
        self
    }

    pub(crate) const fn unless(mut self, words: &'static [&'static str]) -> Self {
        self.unless = words;
        self
    }

    /// In thousand tonnes of oil equivalent, whatever the table is in.
    pub(crate) const fn in_ktep(mut self) -> Self {
        self.unit = Unit::Ktep;
        self
    }

    /// A share of GDP. The page does not give the GDP, so it is not checked.
    pub(crate) const fn of_gdp(mut self) -> Self {
        self.unit = Unit::PercentOfGdp;
        self.required = false;
        self
    }

    pub(crate) const fn share(mut self, part: &'static str, whole: &'static str) -> Self {
        self.unit = Unit::PercentOfDebt;
        self.of = Of::Share { part, whole };
        self.required = false;
        self
    }
}
