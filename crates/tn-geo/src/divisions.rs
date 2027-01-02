//! The governorates, delegations and sectors of Tunisia: codes, names, parents and dates.
//!
//! The rows come from two files under `data/`. `divisions.tsv` is the census of 2024 as the
//! statistics institute published it. `divisions-notes.tsv` holds what that workbook does not
//! say: the decree behind each delegation created since 2012, what its area was taken from, the
//! full name of a delegation the workbook cuts short, and how another publisher spells a name. A
//! published name is never replaced; a full name or a spelling stands beside it.
//!
//! The level of a unit is the length of its code, and its parent is the code without its last
//! two digits: `315451` is a sector of the delegation `3154` in the governorate `31`.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use tn_mcp_common::{governorate_by_ins_code, governorates, place_key};

use crate::recorded::{Recorded, rows};

/// The census table.
const TABLE: &str = include_str!("../data/divisions.tsv");
/// Decrees, full names and other publishers' spellings.
const NOTES: &str = include_str!("../data/divisions-notes.tsv");
/// The boundary layer's spellings of the delegations' names.
const SPELLINGS: &str = include_str!("../data/boundary-names.tsv");

/// The edition of the table, in the words an answer uses.
pub const EDITION: &str = "2024 census";

/// The older edition the table can speak of: the list in force at the end of 2012.
pub const OLDER_EDITION: &str = "2012 list (264 delegations)";

/// A level of the administrative division.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// `ولاية`: 24 of them.
    Governorate,
    /// `معتمدية`: a part of a governorate.
    Delegation,
    /// `عمادة`: a part of a delegation, the smallest unit.
    Sector,
}

impl Level {
    /// The level in English, as tools write it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Governorate => "governorate",
            Self::Delegation => "delegation",
            Self::Sector => "sector",
        }
    }

    /// The level of a code: two, four or six digits.
    #[must_use]
    pub fn of_code(code: &str) -> Option<Self> {
        if !code.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        match code.len() {
            2 => Some(Self::Governorate),
            4 => Some(Self::Delegation),
            6 => Some(Self::Sector),
            _ => None,
        }
    }
}

/// What shows that a delegation's area was taken from another: no creating decree says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// An order of the interior minister lists the sectors of both.
    OrderRead,
    /// The title of such an order names both; its text was not read.
    OrderTitle,
    /// The sectors of the new one were listed under the older one in 2012.
    ListsCompared,
}

impl Link {
    /// The evidence in words.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OrderRead => "a later order on sectors lists both delegations",
            Self::OrderTitle => "the title of a later order on sectors names both delegations",
            Self::ListsCompared => "its sectors were listed under that delegation in 2012",
        }
    }
}

/// How a delegation that is not on the 2012 list came about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Creation {
    /// The decree's number, `2020-367`.
    pub decree: &'static str,
    /// The day it was signed, `YYYY-MM-DD`.
    pub date: &'static str,
    /// Its issue and page of the official gazette.
    pub gazette: &'static str,
    /// The codes of the delegations its area was taken from. An inference, never the decree's
    /// own statement: see [`Self::link`].
    pub taken_from: Vec<&'static str>,
    /// What the inference rests on.
    pub link: Link,
}

/// A governorate, a delegation or a sector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Division {
    /// The institute's code: two, four or six digits.
    pub code: &'static str,
    /// Its level.
    pub level: Level,
    /// The French name as the census workbook writes it.
    pub french: &'static str,
    /// The Arabic name as the census workbook writes it.
    pub arabic: &'static str,
    /// The whole French name, where the workbook cuts it.
    pub full_french: Option<&'static str>,
    /// The whole Arabic name, where the workbook cuts it.
    pub full_arabic: Option<&'static str>,
    /// Residents counted by the census of 2024.
    pub population: u64,
    /// The number of the district, for a governorate (decree 2023-589).
    pub district: Option<&'static str>,
    /// The decree that created it, for a delegation that is not on the 2012 list.
    pub created: Option<Creation>,
    /// The keys of its published and full names ([`place_key`]), made once because a lookup
    /// compares them all.
    names: Vec<String>,
    /// The keys of other recorded spellings of its name.
    spellings: Vec<String>,
}

impl Division {
    /// The code of the unit it is part of.
    #[must_use]
    pub fn parent(&self) -> Option<&'static str> {
        self.code
            .get(..self.code.len().checked_sub(2)?)
            .filter(|c| !c.is_empty())
    }

    /// The code of its governorate, which is its own for a governorate.
    #[must_use]
    pub fn governorate(&self) -> &'static str {
        self.code.get(..2).unwrap_or(self.code)
    }

    /// The ISO 3166-2 code of a governorate, such as `TN-61`. Its digits are not the
    /// institute's for 17 of the 24.
    #[must_use]
    pub fn iso_code(&self) -> Option<&'static str> {
        governorate_by_ins_code(self.code).map(|g| g.iso_code)
    }

    /// The French name to show: the whole one where the workbook cuts it.
    #[must_use]
    pub fn french_name(&self) -> &'static str {
        self.full_french.unwrap_or(self.french)
    }

    /// The Arabic name to show: the whole one where the workbook cuts it.
    #[must_use]
    pub fn arabic_name(&self) -> &'static str {
        self.full_arabic.unwrap_or(self.arabic)
    }

    /// Whether the unit is `code`, or inside it.
    #[must_use]
    pub fn is_within(&self, code: &str) -> bool {
        self.code.starts_with(code)
    }
}

/// How a name or a code was matched. The vocabulary is the one the governorates use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The input is the unit's code, the institute's or that of ISO 3166-2.
    Code,
    /// The input is its French or Arabic name, in any case and with or without accents.
    Name,
    /// The input is another recorded spelling of its name.
    Alias,
    /// Every word of the input is a word of its name.
    Words,
}

impl Kind {
    /// The kind as tools write it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Code => "code",
            Self::Name => "name",
            Self::Alias => "alias",
            Self::Words => "words",
        }
    }
}

/// The units that carry a name, all matched the same way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// How they matched.
    pub kind: Kind,
    /// The units, governorates first and then by code. More than one means the input does not
    /// say which is meant.
    pub divisions: Vec<&'static Division>,
}

/// Every unit, in the order of its code: a governorate, then each of its delegations followed by
/// that delegation's sectors.
#[must_use]
pub fn divisions() -> &'static [Division] {
    static ROWS: OnceLock<Vec<Division>> = OnceLock::new();
    ROWS.get_or_init(load)
}

/// What the census table states about itself. Always there in a build that passed its tests.
#[must_use]
pub fn source() -> Option<&'static Recorded> {
    static HEAD: OnceLock<Option<Recorded>> = OnceLock::new();
    HEAD.get_or_init(|| Recorded::read(TABLE).ok()).as_ref()
}

/// The unit with this code.
#[must_use]
pub fn division(code: &str) -> Option<&'static Division> {
    let all = divisions();
    let at = all.binary_search_by(|d| d.code.cmp(code)).ok()?;
    all.get(at)
}

/// The units of `level` inside the unit `within`, or in the whole country.
pub fn inside(within: Option<&str>, level: Level) -> impl Iterator<Item = &'static Division> {
    let within = within.unwrap_or_default().to_owned();
    divisions()
        .iter()
        .filter(move |d| d.level == level && d.is_within(&within))
}

/// The delegations of a governorate that are not on the 2012 list: the ones a map or a table
/// of that list does not know.
pub fn newer_delegations(governorate: &str) -> impl Iterator<Item = &'static Division> {
    inside(Some(governorate), Level::Delegation).filter(|d| d.created.is_some())
}

/// The units a code or a name stands for, in French or Arabic.
///
/// Tried in this order, and the first that finds anything is the answer: a code, a published
/// name, another recorded spelling, and last a name that holds every word of the input.
/// Nothing is fuzzy and nothing is picked: two units of one name are both returned. `within`
/// (the code of a governorate or a delegation) and `level` narrow the search first.
#[must_use]
pub fn resolve(input: &str, within: Option<&str>, level: Option<Level>) -> Option<Found> {
    let scope = || {
        divisions().iter().filter(move |d| {
            within.is_none_or(|code| d.is_within(code)) && level.is_none_or(|l| d.level == l)
        })
    };
    let found = |kind: Kind, matches: &dyn Fn(&Division) -> bool| {
        let mut divisions: Vec<&'static Division> = scope().filter(|d| matches(d)).collect();
        divisions.sort_by_key(|d| (d.level, d.code));
        (!divisions.is_empty()).then_some(Found { kind, divisions })
    };

    let code = tn_mcp_common::fold(input);
    if Level::of_code(&code).is_some() {
        return found(Kind::Code, &|d| d.code == code);
    }
    if let Some(iso) = governorates()
        .iter()
        .find(|g| g.iso_code.eq_ignore_ascii_case(input.trim()))
    {
        return found(Kind::Code, &|d| d.code == iso.ins_code);
    }
    let wanted = place_key(input);
    if wanted.is_empty() {
        return None;
    }
    if let Some(hit) = found(Kind::Name, &|d| d.names.contains(&wanted)) {
        return Some(hit);
    }
    if let Some(hit) = found(Kind::Alias, &|d| d.spellings.contains(&wanted)) {
        return Some(hit);
    }
    let asked = words(input);
    found(Kind::Words, &|d| {
        [d.french_name(), d.arabic_name()].iter().any(|name| {
            let have = words(name);
            asked.iter().all(|word| have.contains(word))
        })
    })
    .filter(|_| !asked.is_empty())
}

/// The folded words of a name. A word keeps no article: `الكاف` is `كاف`, as in [`place_key`].
fn words(name: &str) -> BTreeSet<String> {
    tn_mcp_common::fold(name)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(place_key)
        .collect()
}

fn load() -> Vec<Division> {
    let mut all: Vec<Division> = rows(TABLE).filter_map(|(_, line)| row(line)).collect();
    let at = |all: &[Division], code: &str| all.binary_search_by(|d| d.code.cmp(code)).ok();
    for (_, line) in rows(NOTES) {
        let cells: Vec<&'static str> = line.split('\t').collect();
        match *cells.as_slice() {
            ["created", code, decree, date, gazette, from, link] => {
                let link = match link {
                    "order" => Link::OrderRead,
                    "title" => Link::OrderTitle,
                    _ => Link::ListsCompared,
                };
                if let Some(unit) = at(&all, code).and_then(|i| all.get_mut(i)) {
                    unit.created = Some(Creation {
                        decree,
                        date,
                        gazette,
                        taken_from: from.split(';').collect(),
                        link,
                    });
                }
            }
            ["name", code, language, name, _source] => {
                if let Some(unit) = at(&all, code).and_then(|i| all.get_mut(i)) {
                    unit.names.push(place_key(name));
                    if language == "ar" {
                        unit.full_arabic = Some(name);
                    } else {
                        unit.full_french = Some(name);
                    }
                }
            }
            ["spelling", code, _language, name, _source] => {
                if let Some(unit) = at(&all, code).and_then(|i| all.get_mut(i)) {
                    unit.spellings.push(place_key(name));
                }
            }
            _ => {}
        }
    }
    for (_, line) in rows(SPELLINGS) {
        let mut cells = line.split('\t').skip(1);
        if let (Some(name), Some(code)) = (cells.next(), cells.next())
            && let Some(unit) = at(&all, code).and_then(|i| all.get_mut(i))
        {
            unit.spellings.push(place_key(name));
        }
    }
    all
}

fn row(line: &'static str) -> Option<Division> {
    let mut cells = line.split('\t');
    let (code, french, arabic) = (cells.next()?, cells.next()?, cells.next()?);
    let population = cells.next()?.parse().ok()?;
    let district = cells.next().filter(|d| !d.is_empty());
    let spellings = governorate_by_ins_code(code)
        .map(|g| g.names().map(place_key).collect())
        .unwrap_or_default();
    Some(Division {
        code,
        level: Level::of_code(code)?,
        french,
        arabic,
        full_french: None,
        full_arabic: None,
        population,
        district,
        created: None,
        names: vec![place_key(french), place_key(arabic)],
        spellings,
    })
}
