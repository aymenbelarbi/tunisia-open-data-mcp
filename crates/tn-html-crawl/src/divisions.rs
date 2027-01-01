//! Tunisia's administrative hierarchy, assembled from four interior-portal datasets.
//!
//! # Why this is a module and not a `SELECT`
//!
//! The portal publishes the same hierarchy four times, and the copies disagree.
//! Joining them is the whole job, and the join is where the honesty lives:
//!
//! | Slug | States |
//! |---|---|
//! | [`DELEGATIONS_LISTED`] | each governorate's delegations **by name**, and a count |
//! | [`DELEGATIONS_COUNTED`] | each governorate's delegation **count** |
//! | [`IMADAS_COUNTED`] | each governorate's *imada* (sector) count |
//! | [`CAPITALS`] | each governorate capital's latitude and longitude |
//!
//! The two delegation datasets do not agree. Measured 2026-08-17:
//!
//! - [`DELEGATIONS_LISTED`] sums to **264**, and is internally consistent — its
//!   prose column really does name 264 delegations.
//! - [`DELEGATIONS_COUNTED`] sums to **274**.
//! - The divergence is not spread thinly. It is **eight governorates**, always
//!   in the same direction: Gafsa +2, Kairouan +2, Gabès +1, Kébili +1, Kef +1,
//!   Sidi Bouzid +1, Tataouine +1, Tozeur +1.
//!
//! A third dataset breaks the tie and is not joined in here: the *Arabic* page
//! of `secteurs-territoriaux-par-gouvernorat-et-delegation` carries one row per
//! delegation and has **274** of them. Its French page is a placeholder, so its
//! columns are Arabic — `get_interior_dataset` reads it and labels it (#63), and
//! this module stays four datasets in one language. See the note on
//! [`Divisions`].
//!
//! # So this returns both figures, and never picks one
//!
//! A `get_administrative_divisions` that returned "264 delegations" would be
//! 4% wrong against the portal's own other dataset, silently. Every count here
//! carries the slug that stated it, and every disagreement is enumerated in
//! [`Divisions::disagreements`] rather than averaged, resolved or hidden.
//!
//! That constraint came from the data. The tool was originally refused on the
//! grounds that the subset was "two datasets, and neither was sampled"; it is
//! six to eight, and sampling them is what turned up the disagreement that now
//! shapes the return type. Issue #60.
//!
//! # Columns are found by name, never by position
//!
//! Four datasets, four different header tuples, none of them normalised — the
//! property this crate's [`DataTable`](crate::interieur::DataTable) doc records
//! for the catalogue as a whole. A header this module cannot find is a
//! [`CrawlError::ShapeChanged`], not a column read from the wrong index.

//! # Exactly 24 rows, and an extra row is refused
//!
//! Observed in the recorded pages (2026-08-17): each of the four datasets'
//! main table holds exactly 24 governorate rows, and no totals or summary row
//! sits inside it. The ministry prints a total, when it prints one, in a
//! separate one-row table beside the data (`published_totals` on
//! `get_interior_dataset`). No live page was fetched for this note.
//!
//! The rule is **exactly 24 rows**; any other count is a
//! [`CrawlError::ShapeChanged`] naming the source and, for an extra row, the
//! first row past the 24th. The alternative, resolving each name through the
//! known governorate keys, would accept a row named "Total" only if it were
//! not a key, and would then have to decide whether an unknown name is noise
//! or a new governorate. Counting is the cautious rule: it fails on both. Its
//! cost is that the day the portal legitimately gains a governorate the tool
//! stops with a typed error naming the row until `GOVERNORATES` is changed,
//! rather than answering with a number nobody has checked.

use std::collections::BTreeMap;

use tn_geo::reading::{Published, Reading, read_pair};

use crate::error::CrawlError;
use crate::interieur::{DataTable, DatasetDetail};

/// Delegations per governorate, **by name**, with a per-governorate count.
///
/// Sums to 264 and names 264. Type `Cartographies`.
pub const DELEGATIONS_LISTED: &str = "delegations-par-gouvernorats-de-la-republique";

/// Delegation counts per governorate. Sums to 274.
pub const DELEGATIONS_COUNTED: &str = "nombre-de-delegations-par-gouvernorat";

/// *Imada* (territorial sector) counts per governorate. Sums to 2,084.
pub const IMADAS_COUNTED: &str = "nombre-de-secteurs-par-gouvernorat";

/// Governorate capitals with coordinates. 24 rows, `Cartographies`.
pub const CAPITALS: &str =
    "coordonnees-des-chefs-lieux-des-gouvernorats-de-la-republique-tunisienne";

/// The four slugs this module reads, in the order [`assemble`] takes them.
pub const SOURCES: [&str; 4] = [
    DELEGATIONS_LISTED,
    DELEGATIONS_COUNTED,
    IMADAS_COUNTED,
    CAPITALS,
];

/// Governorates the republic has, and every source is expected to carry.
///
/// A source that carries fewer has lost rows to a markup change, which is the
/// failure [`CrawlError::ShapeChanged`] exists for — an administrative division
/// tool that quietly returns 19 governorates is worse than one that errors.
pub const GOVERNORATES: usize = 24;

/// One governorate, as every dataset that mentions it describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Governorate {
    /// The name as the spine source spells it — [`DELEGATIONS_COUNTED`]
    /// whenever it answered.
    ///
    /// One spelling had to be chosen for the key, and that is the dataset that
    /// carries every governorate exactly once. The other spellings are in
    /// [`Self::also_spelled`], because a caller matching on a name needs to
    /// know the portal is not consistent about them.
    ///
    /// When `DELEGATIONS_COUNTED` does not answer the spine falls back — see
    /// [`Sources`] — and the spelling here is then whichever source did. That
    /// changes presentation, not identity: matching still goes through
    /// `key_of`, which folds accents, the definite article and the one
    /// published misspelling alike.
    pub name: String,
    /// Every other spelling the four sources use, deduplicated and sorted.
    ///
    /// Non-empty for at least four governorates: `Béja`/`Beja`, `Gabès`/`Gabes`,
    /// `Kef`/`ElKef`, `Kébili`/`Kebili`.
    pub also_spelled: Vec<String>,
    /// Delegations named by [`DELEGATIONS_LISTED`].
    pub delegation_names: Vec<String>,
    /// The count [`DELEGATIONS_LISTED`] states for this governorate.
    pub delegations_listed: Option<u32>,
    /// The count [`DELEGATIONS_COUNTED`] states for this governorate.
    pub delegations_counted: Option<u32>,
    /// The *imada* count [`IMADAS_COUNTED`] states for this governorate.
    pub imadas: Option<u32>,
    /// The capital's coordinates, if [`CAPITALS`] carries this governorate.
    pub capital: Option<Capital>,
}

/// A governorate capital, as [`CAPITALS`] publishes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Capital {
    /// The place name, verbatim.
    pub name: String,
    /// Degrees north, as published.
    pub latitude: f64,
    /// Degrees east, as published.
    pub longitude: f64,
}

/// Two sources stating different figures for the same thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disagreement {
    /// What is being counted, and where.
    pub subject: String,
    /// Each figure with the slug that states it, in [`SOURCES`] order.
    pub figures: Vec<(&'static str, u32)>,
}

/// Totals, each labelled with what produced it.
///
/// Every figure is optional because every *source* is optional — see
/// [`Sources`]. `None` means the dataset that states this figure did not
/// answer; it is never a zero. A total of 0 delegations and an absent
/// delegations dataset are the same number to a model and opposite facts, which
/// is the confusion this crate exists to refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    /// Governorates found. 24.
    pub governorates: usize,
    /// Sum of [`DELEGATIONS_LISTED`]'s counts. 264.
    pub delegations_listed: Option<u32>,
    /// Delegation names actually printed by [`DELEGATIONS_LISTED`]. 264 —
    /// equal to the line above, which is what makes that dataset self-consistent
    /// rather than merely smaller.
    pub delegation_names: Option<usize>,
    /// Sum of [`DELEGATIONS_COUNTED`]'s counts. 274.
    pub delegations_counted: Option<u32>,
    /// Sum of [`IMADAS_COUNTED`]'s counts. 2,084.
    pub imadas: Option<u32>,
}

/// The four pages [`assemble`] joins, each present or not.
///
/// # Why a struct, and why optional
///
/// **Optional** because [`Governorate`] has modelled every count as
/// [`Option`] since it was written — the type says a source can be absent —
/// while `assemble` took all four unconditionally and the server `?`'d on each
/// fetch. One retired dataset therefore turned three published ones into a
/// `NotFound`, and the four `Option`s in the row type could never be anything
/// but `Some`. This is the half of that design that was missing.
///
/// **A struct** rather than four positional arguments, because four values of
/// one type in a row means a swap type-checks. That was already true, and it
/// gets worse once they are optional: a swap used to surface as a missing
/// column, and would now quietly attribute one dataset's figures to another.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sources<'a> {
    /// [`DELEGATIONS_LISTED`].
    pub listed: Option<&'a DatasetDetail>,
    /// [`DELEGATIONS_COUNTED`].
    pub counted: Option<&'a DatasetDetail>,
    /// [`IMADAS_COUNTED`].
    pub imadas: Option<&'a DatasetDetail>,
    /// [`CAPITALS`].
    pub capitals: Option<&'a DatasetDetail>,
}

/// The hierarchy, with its disagreements intact.
///
/// # What this does not contain, and why
///
/// **Imadas by name.** They exist — `secteurs-territoriaux-par-gouvernorat-et-delegation`
/// lists 2,085 of them across 274 delegation rows — but only on the portal's
/// **Arabic** page, whose column names are Arabic. `get_interior_dataset` reads
/// that page and labels it (#63); this tool does not fold it in, because a
/// governorate row whose delegation names are French and whose imada names are
/// Arabic would be one result in two languages with nothing saying which is
/// which.
///
/// **Municipalities.** `annuaire-des-municipalites` (262 rows) and
/// `liste-des-arrondissements-municipaux-octobre-2014` (140 rows) are likewise
/// Arabic-only in content, though their French pages do carry the tables.
///
/// Both are reachable through `get_interior_dataset` on those slugs, and
/// [`Divisions::deeper_levels`] names them so a caller is told where the rest of
/// the hierarchy is rather than left to conclude it does not exist.
#[derive(Debug, Clone, PartialEq)]
pub struct Divisions {
    /// The 24 governorates, in the spine source's order.
    pub governorates: Vec<Governorate>,
    /// Totals, per source.
    pub totals: Totals,
    /// Every per-governorate figure two sources disagree on.
    ///
    /// Empty when fewer than both delegation datasets answered — an empty list
    /// then means *"not compared"*, not *"they agree"*, which is why
    /// [`Self::read`] travels with it.
    pub disagreements: Vec<Disagreement>,
    /// The slugs that answered **and joined**, in [`SOURCES`] order.
    ///
    /// Anything in [`SOURCES`] and not here contributed nothing, and every
    /// figure it would have stated is [`None`] above rather than zero. A source
    /// can be absent from this list for two different reasons — it did not
    /// answer, or it answered and matched no governorate — which
    /// [`Self::joined`] tells apart.
    pub read: Vec<&'static str>,
    /// How many of the governorates each source contributed a figure to.
    ///
    /// All four entries are always present, in [`SOURCES`] order, so a zero
    /// here is a source that answered and joined to nothing — a spelling change
    /// this module could not follow. That is worth reporting rather than
    /// summing to zero.
    pub joined: Vec<(&'static str, usize)>,
    /// The source the governorate set, their order and their `name` came from.
    ///
    /// [`DELEGATIONS_COUNTED`] whenever it answered; see [`Sources`] for the
    /// fallback order. Provenance should cite this rather than the first
    /// element of [`Self::read`], which is in [`SOURCES`] order and is
    /// therefore the *listing* dataset on the ordinary path.
    pub spine: &'static str,
}

impl Divisions {
    /// Governorates whose parsed delegation names do not number what
    /// [`DELEGATIONS_LISTED`] states for them: `(name, stated, parsed)`.
    ///
    /// Empty when that dataset did not answer, since nothing was parsed to compare. A
    /// mismatch means the prose column was split wrongly (a separator this module does not
    /// know, or a name this module cut in two) or the portal's own figures disagree with its
    /// prose; either way the names for that governorate are not to be trusted as a list
    /// (#279).
    #[must_use]
    pub fn name_count_mismatches(&self) -> Vec<(String, u32, usize)> {
        self.governorates
            .iter()
            .filter_map(|row| {
                let stated = row.delegations_listed?;
                (usize::try_from(stated).ok()? != row.delegation_names.len())
                    .then(|| (row.name.clone(), stated, row.delegation_names.len()))
            })
            .collect()
    }

    /// Slugs holding the levels below the governorate, and what each holds.
    ///
    /// Returned to callers so "this tool did not give me imada names" is
    /// answered by the tool rather than by a guess.
    #[must_use]
    pub fn deeper_levels() -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "secteurs-territoriaux-par-gouvernorat-et-delegation",
                "imadas by delegation — 2,085 names across 274 delegation rows on 2026-08-17. Published only \
                 in Arabic; `get_interior_dataset` reads it and says so, and its column names \
                 come back in Arabic",
            ),
            (
                "annuaire-des-municipalites",
                "every municipality with address, telephone and fax — 262 rows on 2026-08-17, in Arabic",
            ),
            (
                "liste-des-arrondissements-municipaux-octobre-2014",
                "municipal arrondissements — 140 rows on 2026-08-17, in Arabic, October 2014",
            ),
            (
                "evolution-du-nombre-de-communes",
                "communes and circonscriptions per year, 2008-2012 — note its 264, read on \
                 2026-08-17, counts communes, not delegations",
            ),
        ]
    }
}

/// The sources that can be read, and those that answered in a shape this module cannot read.
///
/// One partial-failure rule for both ways a source can fail (#279): a source that did not
/// answer and a source that answered with a changed header, a lost row or a missing table
/// are both **left out**, each named with its reason, and the others still join. A caller
/// that wants the strict behaviour calls [`assemble`] directly, which refuses the whole call
/// on the first unreadable source.
///
/// The second element holds one `(slug, error)` per source set aside, in [`SOURCES`] order.
/// The reason must stay visible to the caller, because a portal redesign that silently
/// dropped a source's figures is the failure this crate exists to refuse.
#[must_use]
pub(crate) fn readable<'a>(sources: Sources<'a>) -> (Sources<'a>, Vec<(&'static str, CrawlError)>) {
    let mut set_aside: Vec<(&'static str, CrawlError)> = Vec::new();
    let mut keep = |slug: &'static str,
                    detail: Option<&'a DatasetDetail>,
                    check: &dyn Fn(&DatasetDetail) -> Result<(), CrawlError>| {
        let detail = detail?;
        match check(detail) {
            Ok(()) => Some(detail),
            Err(error) => {
                set_aside.push((slug, error));
                None
            }
        }
    };
    let listed = keep(DELEGATIONS_LISTED, sources.listed, &|d| {
        listed_delegations(d).map(drop)
    });
    let counted = keep(DELEGATIONS_COUNTED, sources.counted, &|d| {
        counts(d, DELEGATIONS_COUNTED, "Gouvernorat", "Nombre").map(drop)
    });
    let imadas = keep(IMADAS_COUNTED, sources.imadas, &|d| {
        counts(d, IMADAS_COUNTED, "Gouvernorat", "Nombre").map(drop)
    });
    let capitals = keep(CAPITALS, sources.capitals, &|d| capitals_of(d).map(drop));
    (
        Sources {
            listed,
            counted,
            imadas,
            capitals,
        },
        set_aside,
    )
}

/// Join whichever of the four datasets answered into one hierarchy.
///
/// # Errors
///
/// [`CrawlError::ShapeChanged`] if a dataset that *did* answer has no data
/// table, if a column this module needs is not in its header, or if it carries
/// fewer than [`GOVERNORATES`] rows. Each is a markup change rather than a
/// portal that deleted its data, and reporting an incomplete hierarchy as
/// complete is the failure this crate is written to avoid.
///
/// Also [`CrawlError::ShapeChanged`] when **none** of the four answered, which
/// is the only case with no hierarchy to return. Three of four is an answer
/// with a hole in it, and the hole is named.
pub fn assemble(sources: Sources<'_>) -> Result<Divisions, CrawlError> {
    let counted_rows = sources
        .counted
        .map(|d| counts(d, DELEGATIONS_COUNTED, "Gouvernorat", "Nombre"))
        .transpose()?;
    let imada_rows = sources
        .imadas
        .map(|d| counts(d, IMADAS_COUNTED, "Gouvernorat", "Nombre"))
        .transpose()?;
    let listed_rows = sources.listed.map(listed_delegations).transpose()?;
    let capital_rows = sources.capitals.map(capitals_of).transpose()?;

    // **The spine decides which governorates exist, and in what order.**
    //
    // `counted` first because it is one row per governorate, nothing elided,
    // and the only source whose name column is not also carrying prose. The
    // rest are fallbacks in descending order of how well they name a
    // governorate: `listed` names all 24 alongside its prose column, `imadas`
    // is the same two-column shape as `counted`, and `capitals` is last because
    // it is the one source with a **known misspelling** — it writes Tataouine
    // as `Tatouine`, so a hierarchy spined on it carries that spelling in
    // `name`. The join still finds every governorate either way: `key_of` maps
    // the typo, and that is exactly why the fallback is acceptable rather than
    // a reason to refuse.
    let (spine_slug, spine): (&'static str, Vec<String>) = if let Some(rows) = counted_rows.as_ref()
    {
        (
            DELEGATIONS_COUNTED,
            rows.iter().map(|(name, _)| name.clone()).collect(),
        )
    } else if let Some(rows) = listed_rows.as_ref() {
        (
            DELEGATIONS_LISTED,
            rows.iter().map(|(name, _, _)| name.clone()).collect(),
        )
    } else if let Some(rows) = imada_rows.as_ref() {
        (
            IMADAS_COUNTED,
            rows.iter().map(|(name, _)| name.clone()).collect(),
        )
    } else if let Some(rows) = capital_rows.as_ref() {
        (CAPITALS, rows.iter().map(|c| c.name.clone()).collect())
    } else {
        return Err(CrawlError::ShapeChanged {
            describing: "at least one of the four administrative-division datasets",
            selector: SOURCES.join(", "),
            found: 0,
            expected: 1,
        });
    };

    let mut by_key: BTreeMap<String, Governorate> = BTreeMap::new();
    let mut order: Vec<String> = Vec::with_capacity(GOVERNORATES);

    for name in &spine {
        let key = key_of(name);
        // **Two ways the spine can silently collapse, both now refused.**
        //
        // `key_of` keeps only ASCII alphanumerics after folding, so an Arabic
        // governorate name keys to the **empty string**, and so does a bare `-`. Every such row then
        // shares one key: `BTreeMap::insert` overwrites while `order` keeps the
        // duplicate, and the rebuild below hands back N copies of the last one.
        //
        // Measured by doing it: rewriting the 24 name cells of the recorded
        // `nombre-de-delegations-par-gouvernorat` to Arabic makes `assemble`
        // return `Ok` with 24 identical governorates and a delegation total of
        // 168 instead of 274 — no error, no caveat. One edited cell is enough
        // to lose a governorate and double another.
        //
        // This portal really does serve Arabic table content on `/fr/` pages —
        // `annuaire-des-municipalites` is one — so this is not hypothetical, and
        // `enough()` cannot see it because it counts source rows rather than
        // distinct keys.
        if key.is_empty() {
            return Err(CrawlError::ShapeChanged {
                describing: "a governorate name this module can key on",
                selector: format!("{spine_slug} row `{name}`"),
                found: 0,
                expected: 1,
            });
        }
        if by_key.contains_key(&key) {
            return Err(CrawlError::ShapeChanged {
                describing: "distinct governorate names",
                selector: format!("{spine_slug} row `{name}` keys to `{key}`, already taken"),
                found: by_key.len(),
                expected: order.len() + 1,
            });
        }
        order.push(key.clone());
        by_key.insert(
            key,
            Governorate {
                name: name.clone(),
                also_spelled: Vec::new(),
                delegation_names: Vec::new(),
                delegations_listed: None,
                delegations_counted: None,
                imadas: None,
                capital: None,
            },
        );
    }

    let note = |target: &mut Governorate, spelling: &str| {
        if spelling != target.name && !target.also_spelled.iter().any(|s| s == spelling) {
            target.also_spelled.push(spelling.to_owned());
        }
    };

    // Every source merges the same way, the spine included — it contributes its
    // figures here rather than during the rebuild above, so that no branch of
    // the spine choice has to remember to fill one column in.
    for (name, count) in counted_rows.iter().flatten() {
        if let Some(row) = by_key.get_mut(&key_of(name)) {
            row.delegations_counted = Some(*count);
            note(row, name);
        }
    }
    for (name, count) in imada_rows.iter().flatten() {
        if let Some(row) = by_key.get_mut(&key_of(name)) {
            row.imadas = Some(*count);
            note(row, name);
        }
    }
    for (name, count, names) in listed_rows.iter().flatten() {
        if let Some(row) = by_key.get_mut(&key_of(name)) {
            row.delegations_listed = Some(*count);
            row.delegation_names.clone_from(names);
            note(row, name);
        }
    }
    for capital in capital_rows.iter().flatten() {
        if let Some(row) = by_key.get_mut(&key_of(&capital.name)) {
            row.capital = Some(capital.clone());
            note(row, &capital.name);
        }
    }

    let mut governorates: Vec<Governorate> = order
        .iter()
        .filter_map(|key| by_key.get(key).cloned())
        .collect();
    for row in &mut governorates {
        row.also_spelled.sort_unstable();
    }

    let disagreements = governorates
        .iter()
        .filter_map(
            |row| match (row.delegations_listed, row.delegations_counted) {
                (Some(a), Some(b)) if a != b => Some(Disagreement {
                    subject: format!("delegations in {}", row.name),
                    figures: vec![(DELEGATIONS_LISTED, a), (DELEGATIONS_COUNTED, b)],
                }),
                _ => None,
            },
        )
        .collect();

    // **Gated on having contributed, not on having parsed.**
    //
    // A sum over an absent source is `None`, never `0` — that much was always
    // the intent. But gating on `rows.is_some()` gated on the source *parsing*,
    // and a source can parse 24 rows and join to none of them: `key_of` is how
    // these datasets are matched, and the portal already spells six rows
    // differently across the four. Rewriting `nombre-de-secteurs-par-gouvernorat`'s
    // names to a form that keys differently — `Tunis` to `Gouvernorat de Tunis`
    // — makes `assemble` return `Ok` with `imadas: Some(0)`, which is the exact
    // confusion `Totals`'s own doc says it refuses. `enough()` cannot see it
    // either: it counts source rows, never joins.
    //
    // So each total is `Some` only when at least one governorate actually
    // carries a figure from that source, and [`Divisions::joined`] reports how
    // many did.
    let joined_listed = governorates
        .iter()
        .filter(|g| g.delegations_listed.is_some())
        .count();
    let joined_counted = governorates
        .iter()
        .filter(|g| g.delegations_counted.is_some())
        .count();
    let joined_imadas = governorates.iter().filter(|g| g.imadas.is_some()).count();
    let joined_capitals = governorates.iter().filter(|g| g.capital.is_some()).count();

    let totals = Totals {
        governorates: governorates.len(),
        delegations_listed: (joined_listed > 0).then(|| {
            governorates
                .iter()
                .filter_map(|g| g.delegations_listed)
                .sum()
        }),
        delegation_names: (joined_listed > 0)
            .then(|| governorates.iter().map(|g| g.delegation_names.len()).sum()),
        delegations_counted: (joined_counted > 0).then(|| {
            governorates
                .iter()
                .filter_map(|g| g.delegations_counted)
                .sum()
        }),
        imadas: (joined_imadas > 0).then(|| governorates.iter().filter_map(|g| g.imadas).sum()),
    };

    let joined: Vec<(&'static str, usize)> = vec![
        (DELEGATIONS_LISTED, joined_listed),
        (DELEGATIONS_COUNTED, joined_counted),
        (IMADAS_COUNTED, joined_imadas),
        (CAPITALS, joined_capitals),
    ];
    // `read` is what answered **and** contributed. A source that parsed and
    // joined nothing is not a source of this answer, whatever it returned over
    // HTTP.
    let read = joined
        .iter()
        .filter_map(|(slug, n)| (*n > 0).then_some(*slug))
        .collect();

    Ok(Divisions {
        governorates,
        totals,
        disagreements,
        read,
        joined,
        spine: spine_slug,
    })
}

/// Spellings the portal publishes that are typos rather than variants, so that the live test
/// can ask whether the portal still publishes them.
///
/// **One entry.** [`CAPITALS`] spells Tataouine `Tatouine`, missing a letter — the other
/// three datasets spell it correctly. Folding cannot reach that, and no fuzzy match should:
/// an edit-distance join would also happily merge two governorates that genuinely differ by
/// a letter. Since #224 the spelling is an alias of Tataouine in the shared gazetteer
/// (`crates/tn-mcp-common/data/gazetteer-governorates.tsv`), where `key_of` finds it; this
/// list maps nothing. It is public because a fixture cannot retire the alias: the check that
/// the portal still publishes it reads the portal, in `interieur_live.rs`.
pub const PORTAL_TYPOS: [&str; 1] = ["tatouine"];

/// A governorate name reduced to something two datasets can be joined on.
///
/// Accents differ (`Béja`/`Beja`, `Kébili`/`Kebili`) and the definite article
/// comes and goes in two languages (`Kef`, `ElKef`, `Le kef` — all three, in
/// three different datasets). Folding both is what makes the join find 24 of 24
/// rather than 20, and
/// `a_governorate_is_found_under_every_spelling_the_portal_uses` fails if it
/// ever stops doing so: a silent miss here drops a governorate from a national
/// answer, which is worse than an error.
fn key_of(name: &str) -> String {
    // A name the shared gazetteer knows keys as its French name, so a spelling is added
    // there once (#224): `Tatouine` and `Tataouine` are one key.
    if let Some(known) = tn_mcp_common::governorate(name) {
        return ascii_key(known.french);
    }
    ascii_key(name)
}

/// The letters and digits of a folded name, without a leading article.
fn ascii_key(name: &str) -> String {
    let folded = tn_mcp_common::fold(name);
    let bare: String = folded.chars().filter(char::is_ascii_alphanumeric).collect();
    // An article only where something remains after it, so a governorate
    // genuinely named `El...` and nothing more keeps a key.
    let mut key = bare.as_str();
    for article in ["el", "al", "le"] {
        if let Some(rest) = bare.strip_prefix(article)
            && rest.len() >= 3
        {
            key = rest;
            break;
        }
    }
    key.to_owned()
}

/// Does `query` name this governorate?
///
/// Uses the same normalisation as the join, so the promise the tool's schema
/// makes — *matched without accents or the definite article* — is kept by the
/// code that keeps the join honest rather than by a second, weaker rule.
///
/// The server previously matched with `fold(name).contains(fold(query))`, which
/// folds accents and case but **not** the article: `kef` found `ElKef` because
/// `elkef` contains `kef`, while `El Kef` — the spelling on the portal's own
/// coordinates dataset, and a likely first query — found nothing at all.
#[must_use]
pub fn names_governorate(row: &Governorate, query: &str) -> bool {
    let spellings = || std::iter::once(&row.name).chain(row.also_spelled.iter());
    // In any script, spelling or gazetteer code the shared resolver knows: `صفاقس` and
    // `TN-61` name Sfax, which this key — ASCII letters only — reduces to nothing (TOOL-17,
    // #228). Anything it does not name matches no governorate: containment inside a word
    // never counts, so `Tunisie` is not `Tunis` and a delegation is not its governorate.
    let tn_mcp_common::Resolution::Match {
        governorate: asked, ..
    } = tn_mcp_common::resolve_place(query)
    else {
        return false;
    };
    spellings().any(|spelling| tn_mcp_common::governorate(spelling) == Some(asked))
        || spellings().any(|spelling| key_of(spelling) == key_of(asked.french))
}

/// The one data table a division dataset publishes.
fn table<'a>(detail: &'a DatasetDetail, slug: &'static str) -> Result<&'a DataTable, CrawlError> {
    detail.tables.first().ok_or(CrawlError::ShapeChanged {
        describing: "an administrative-division dataset's data table",
        selector: slug.to_owned(),
        found: 0,
        expected: 1,
    })
}

/// The index of the first header cell containing `needle`, case-insensitively.
fn column(
    table: &DataTable,
    slug: &'static str,
    needle: &str,
    describing: &'static str,
) -> Result<usize, CrawlError> {
    let folded = tn_mcp_common::fold(needle);
    table
        .header
        .iter()
        .position(|cell| tn_mcp_common::fold(cell).contains(&folded))
        .ok_or_else(|| CrawlError::ShapeChanged {
            describing,
            selector: format!("{slug} header `{needle}` in {:?}", table.header),
            found: 0,
            expected: 1,
        })
}

/// Rows of `(governorate, count)` from a two-column count table.
fn counts(
    detail: &DatasetDetail,
    slug: &'static str,
    name_column: &str,
    count_column: &str,
) -> Result<Vec<(String, u32)>, CrawlError> {
    let table = table(detail, slug)?;
    let name_at = column(table, slug, name_column, "a governorate-name column")?;
    let count_at = column(table, slug, count_column, "a count column")?;

    let rows: Vec<(String, u32)> = table
        .rows
        .iter()
        .filter_map(|row| {
            let name = row.get(name_at)?.trim();
            let count = tn_mcp_common::number::parse_count(row.get(count_at)?)?;
            (!name.is_empty()).then(|| (name.to_owned(), count))
        })
        .collect();

    enough(rows, slug, |row| row.0.as_str())
}

/// Rows of `(governorate, stated count, delegation names)`.
fn listed_delegations(
    detail: &DatasetDetail,
) -> Result<Vec<(String, u32, Vec<String>)>, CrawlError> {
    let slug = DELEGATIONS_LISTED;
    let table = table(detail, slug)?;
    let name_at = column(table, slug, "Gouvernorat", "a governorate-name column")?;
    let count_at = column(table, slug, "Nbre", "a count column")?;
    let list_at = column(table, slug, "Délégations", "a delegation-name column")?;

    let rows: Vec<(String, u32, Vec<String>)> = table
        .rows
        .iter()
        .filter_map(|row| {
            let name = row.get(name_at)?.trim();
            let count = tn_mcp_common::number::parse_count(row.get(count_at)?)?;
            let names = split_delegations(row.get(list_at)?);
            (!name.is_empty()).then(|| (name.to_owned(), count, names))
        })
        .collect();

    enough(rows, slug, |row| row.0.as_str())
}

/// Split the prose delegation column into names.
///
/// The portal writes them as `A – B – C.` using an en dash, with a full stop at
/// the end. The ASCII hyphen is accepted **only as a separator**, that is when
/// whitespace stands on both sides of it, because **one** of the 24 rows uses it
/// that way (`Ariana Ville - Soukra - Raouède.`) and a split that missed it would
/// report that governorate as having a single very long delegation. A hyphen
/// inside a name (`Sidi Bou-Said`) has no space around it and is kept: cutting it
/// would turn one delegation into two and make the names disagree with the stated
/// count, which the tool now checks and reports (#279). (An earlier version of
/// this comment said five. Counted: one.)
fn split_delegations(cell: &str) -> Vec<String> {
    let chars: Vec<char> = cell.chars().collect();
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    for (at, &c) in chars.iter().enumerate() {
        let spaced = at > 0
            && chars.get(at - 1).is_some_and(|p| p.is_whitespace())
            && chars.get(at + 1).is_some_and(|n| n.is_whitespace());
        if matches!(c, '–' | '—') || (c == '-' && spaced) {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    parts.push(current);
    parts
        .iter()
        .map(|part| part.trim().trim_end_matches('.').trim())
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Capital rows, with coordinates.
fn capitals_of(detail: &DatasetDetail) -> Result<Vec<Capital>, CrawlError> {
    let slug = CAPITALS;
    let table = table(detail, slug)?;
    let name_at = column(table, slug, "Chef-lieu", "a capital-name column")?;
    let lat_at = column(table, slug, "Latitude", "a latitude column")?;
    let lon_at = column(table, slug, "Longitude", "a longitude column")?;

    let rows: Vec<Capital> = table
        .rows
        .iter()
        .filter_map(|row| {
            let name = row.get(name_at)?.trim();
            let cell = |at: usize| row.get(at).map(|text| Published::Text(text.as_str()));
            // Two columns read in the wrong order are no place in Tunisia, so they leave too few
            // rows and the source is refused below.
            let Reading::Place(point) = read_pair(cell(lat_at), cell(lon_at)) else {
                return None;
            };
            Some(Capital {
                name: (!name.is_empty()).then_some(name)?.to_owned(),
                latitude: point.latitude(),
                longitude: point.longitude(),
            })
        })
        .collect();

    enough(rows, slug, |row| row.name.as_str())
}

/// Refuse a source that does not have exactly one row per governorate.
///
/// A source with fewer rows has lost governorates; one with more has gained a
/// row that is not a governorate, such as a totals line folded into the main
/// table, which would otherwise become a 25th governorate and double the
/// delegation total (#295). `name_of` names the first unexpected row.
fn enough<T>(
    rows: Vec<T>,
    slug: &'static str,
    name_of: impl Fn(&T) -> &str,
) -> Result<Vec<T>, CrawlError> {
    if rows.len() < GOVERNORATES {
        return Err(CrawlError::ShapeChanged {
            describing: "governorate rows in an administrative-division dataset",
            selector: slug.to_owned(),
            found: rows.len(),
            expected: GOVERNORATES,
        });
    }
    if let Some(extra) = rows.get(GOVERNORATES) {
        return Err(CrawlError::ShapeChanged {
            describing: "exactly the 24 governorate rows in an administrative-division dataset \
                 (an extra row, such as a totals line, is refused rather than joined as a \
                 25th governorate)",
            selector: format!("{slug} unexpected row `{}`", name_of(extra)),
            found: rows.len(),
            expected: GOVERNORATES,
        });
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;
    use crate::interieur::{InterieurClient, parse_detail};

    const LISTED: &str = include_str!("../fixtures/interieur-delegations-listed-2026-08-17.html");
    const COUNTED: &str = include_str!("../fixtures/interieur-delegations-counted-2026-08-17.html");
    const IMADAS: &str = include_str!("../fixtures/interieur-imadas-counted-2026-08-17.html");
    const CAPS: &str = include_str!("../fixtures/interieur-capitals-2026-08-17.html");

    /// Counts and capital coordinates read through the shared grammar (#314).
    #[test]
    fn counts_and_coordinates_read_through_the_shared_grammar() {
        use tn_mcp_common::number::{parse_count, parse_decimal};
        assert_eq!(parse_count("24"), Some(24));
        assert_eq!(parse_count(" 264 "), Some(264));
        assert_eq!(parse_count("2 640"), Some(2640));
        assert_eq!(parse_count("24,5"), None);
        assert_eq!(parse_decimal("36,8065"), Some(36.8065));
        assert_eq!(parse_decimal("10.1815"), Some(10.1815));
        assert_eq!(parse_decimal("NaN"), None);
    }

    fn recorded() -> [DatasetDetail; 4] {
        let base = InterieurClient::base().expect("base");
        let one = |html: &str, slug: &'static str| parse_detail(html, slug, &base).expect(slug);
        [
            one(LISTED, DELEGATIONS_LISTED),
            one(COUNTED, DELEGATIONS_COUNTED),
            one(IMADAS, IMADAS_COUNTED),
            one(CAPS, CAPITALS),
        ]
    }

    fn all_four(pages: &[DatasetDetail; 4]) -> Sources<'_> {
        let [listed, counted, imadas, capitals] = pages;
        Sources {
            listed: Some(listed),
            counted: Some(counted),
            imadas: Some(imadas),
            capitals: Some(capitals),
        }
    }

    fn built() -> Divisions {
        let pages = recorded();
        assemble(all_four(&pages)).expect("the four recorded pages assemble")
    }

    #[test]
    fn the_hierarchy_has_every_governorate_the_republic_has() {
        let divisions = built();
        assert_eq!(divisions.totals.governorates, GOVERNORATES);
        assert_eq!(divisions.governorates.len(), GOVERNORATES);
    }

    /// #224: on the recorded pages every governorate the join assembled — the odd spellings
    /// included — resolves to its own pair of gazetteer codes, 24 distinct pairs.
    #[test]
    fn every_assembled_governorate_carries_its_gazetteer_codes() {
        let divisions = built();
        let mut seen = std::collections::BTreeSet::new();
        for row in &divisions.governorates {
            let coded = tn_mcp_common::governorate(&row.name)
                .unwrap_or_else(|| panic!("`{}` is in no gazetteer row", row.name));
            assert!(
                seen.insert((coded.ins_code, coded.iso_code)),
                "{}",
                row.name
            );
        }
        assert_eq!(seen.len(), GOVERNORATES);
    }

    /// Every governorate is found by its Arabic name, and only that one (TOOL-17). The
    /// key this module joins on keeps ASCII letters only, so an Arabic query reduced to
    /// nothing and matched no row at all. Without its article, or after `ولاية`, it is
    /// the same name (review CORR-05).
    #[test]
    fn every_governorate_is_found_by_its_arabic_name() {
        let divisions = built();
        for governorate in tn_mcp_common::governorates() {
            let bare = governorate
                .arabic
                .strip_prefix("ال")
                .unwrap_or(governorate.arabic);
            for asked in [
                governorate.arabic.to_owned(),
                bare.to_owned(),
                format!("ولاية {}", governorate.arabic),
            ] {
                let found: Vec<&str> = divisions
                    .governorates
                    .iter()
                    .filter(|row| names_governorate(row, &asked))
                    .map(|row| row.name.as_str())
                    .collect();
                let [only] = found.as_slice() else {
                    panic!("{asked} found {found:?}");
                };
                assert_eq!(
                    tn_mcp_common::governorate(only),
                    Some(governorate),
                    "{asked} found {only}"
                );
            }
        }
    }

    /// The join is the whole module, and accents are how it fails.
    ///
    /// # The counterfactual, measured rather than asserted
    ///
    /// This doc used to read: *"four governorates are spelled differently by
    /// different datasets — `Béja`/`Beja`, `Gabès`/`Gabes`, `Kébili`/`Kebili`,
    /// `Kef`/`ElKef`. A join on the raw string finds 20 of 24 and reports the
    /// other four as having no imada count and no capital."* Most of that is
    /// wrong, and it was wrong in the direction that matters — it named the
    /// wrong datasets, so a reader checking the claim would have looked in the
    /// wrong place:
    ///
    /// | Source | Rows a verbatim join would miss |
    /// |---|---|
    /// | [`IMADAS_COUNTED`] | **none** — it spells every governorate exactly as the spine does |
    /// | [`CAPITALS`] | 2 — `Le kef` and `Tatouine` |
    /// | [`DELEGATIONS_LISTED`] | 4 — `Béja`, `Kef`, `Gabès`, `Kébili` |
    ///
    /// Six misses across two sources, not four across two, and the imada count
    /// — the one the old text put first — is the one source that needs no
    /// folding at all. The counterfactual is now computed here from the same
    /// recorded pages, so the claim fails with the real numbers rather than
    /// being believed.
    #[test]
    fn a_governorate_is_found_under_every_spelling_the_portal_uses() {
        let divisions = built();
        for row in &divisions.governorates {
            assert!(
                row.imadas.is_some(),
                "{} has no imada count, so its name did not join across the two datasets",
                row.name
            );
            assert!(
                row.capital.is_some(),
                "{} has no capital, so its name did not join against the coordinates",
                row.name
            );
            assert!(
                row.delegations_listed.is_some(),
                "{} has no listed delegation count",
                row.name
            );
        }
        let renamed: Vec<&str> = divisions
            .governorates
            .iter()
            .filter(|g| !g.also_spelled.is_empty())
            .map(|g| g.name.as_str())
            .collect();
        assert!(
            renamed.len() >= 4,
            "only {renamed:?} are spelled more than one way; the portal spells at least four \
             differently, so the join has stopped noticing"
        );

        // What a verbatim join would actually miss, per source. Without this
        // the paragraph above is a story about a join nobody runs.
        let pages = recorded();
        let [listed_page, counted_page, imadas_page, capitals_page] = &pages;
        let spine: std::collections::BTreeSet<String> =
            counts(counted_page, DELEGATIONS_COUNTED, "Gouvernorat", "Nombre")
                .expect("the spine parses")
                .into_iter()
                .map(|(name, _)| name)
                .collect();

        let missed = |names: Vec<String>| -> Vec<String> {
            names
                .into_iter()
                .filter(|name| !spine.contains(name))
                .collect()
        };

        let imada_names = missed(
            counts(imadas_page, IMADAS_COUNTED, "Gouvernorat", "Nombre")
                .expect("imadas parse")
                .into_iter()
                .map(|(name, _)| name)
                .collect(),
        );
        let capital_names = missed(
            capitals_of(capitals_page)
                .expect("capitals parse")
                .into_iter()
                .map(|c| c.name)
                .collect(),
        );
        let listed_names = missed(
            listed_delegations(listed_page)
                .expect("the listing parses")
                .into_iter()
                .map(|(name, _, _)| name)
                .collect(),
        );

        assert!(
            imada_names.is_empty(),
            "the imada dataset was measured to spell every governorate as the spine does, so \
             folding buys nothing there; it now misses {imada_names:?}"
        );
        assert_eq!(
            capital_names,
            vec!["Le kef".to_owned(), "Tatouine".to_owned()],
            "the coordinates dataset's two odd spellings are what `key_of`'s article rule and \
             gazetteer alias exist for"
        );
        assert_eq!(
            listed_names,
            vec![
                "Béja".to_owned(),
                "Kef".to_owned(),
                "Gabès".to_owned(),
                "Kébili".to_owned()
            ],
            "the listing dataset's four accented spellings are what folding exists for"
        );
    }

    /// The disagreement that shapes the return type.
    #[test]
    fn the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates() {
        let divisions = built();
        assert_eq!(divisions.totals.delegations_listed, Some(264));
        assert_eq!(divisions.totals.delegations_counted, Some(274));
        assert_eq!(divisions.disagreements.len(), 8);

        let mut spread = 0;
        for disagreement in &divisions.disagreements {
            let [(smaller_slug, smaller), (larger_slug, larger)] = disagreement.figures.as_slice()
            else {
                panic!("{} states other than two figures", disagreement.subject);
            };
            assert_eq!(*smaller_slug, DELEGATIONS_LISTED);
            assert_eq!(*larger_slug, DELEGATIONS_COUNTED);
            assert!(
                larger > smaller,
                "{}: the count dataset is the larger one in every measured case, and a \
                 reversal means the two have swapped roles rather than drifted",
                disagreement.subject
            );
            spread += larger - smaller;
        }
        assert_eq!(
            spread, 10,
            "the per-governorate gaps must account for 274 - 264"
        );
    }

    /// The listing dataset is internally consistent, which is why it is kept.
    ///
    /// It states 264 and names 264. A source that undercounts *and* miscounts
    /// itself would be worth dropping; one that is smaller but coherent is a
    /// second opinion, and the reason both figures are returned.
    #[test]
    fn the_smaller_delegation_dataset_names_exactly_as_many_as_it_counts() {
        let divisions = built();
        assert_eq!(
            divisions.totals.delegation_names.map(|n| n as u32),
            divisions.totals.delegations_listed,
            "the prose column and the count column of {DELEGATIONS_LISTED} have diverged"
        );
    }

    #[test]
    fn every_governorate_has_its_capital() {
        for row in built().governorates {
            let capital = row.capital.expect("a capital");
            let inside = tn_geo::Coordinate::new(tn_geo::Degrees {
                latitude: capital.latitude,
                longitude: capital.longitude,
            })
            .is_ok_and(|point| tn_geo::TUNISIA.contains(point));
            assert!(inside, "{} is outside Tunisia", capital.name);
        }
    }

    #[test]
    fn the_imada_total_is_the_one_the_record_states() {
        assert_eq!(built().totals.imadas, Some(2084));
    }

    /// Every [`PORTAL_TYPOS`] entry is an alias the shared gazetteer resolves, and the recorded
    /// page agrees with it.
    ///
    /// # What this cannot check, and what does
    ///
    /// It reads a recorded fixture. That file will contain `Tatouine` for as long as it
    /// exists, and no change at the portal can make this fail. What it can check is that the
    /// alias is not a no-op, that `key_of` routes the typo to the correct spelling's key, and
    /// that the fixture the offline join is built on still contains the spelling. The portal
    /// question — *is this still a typo anyone publishes?* — is asked live, by
    /// `every_worked_around_misspelling_is_still_one_the_portal_publishes` in
    /// `tests/interieur_live.rs`.
    #[test]
    fn every_portal_typo_is_a_gazetteer_alias_and_matches_the_fixture() {
        let base = InterieurClient::base().expect("base");
        let capitals = parse_detail(CAPS, CAPITALS, &base).expect("the recorded page");
        let published: Vec<String> = capitals_of(&capitals)
            .expect("capitals")
            .iter()
            .map(|c| tn_mcp_common::fold(&c.name).replace(' ', ""))
            .collect();

        for typo in PORTAL_TYPOS {
            let known = tn_mcp_common::governorate(typo)
                .expect("the shared gazetteer carries the portal's typo as an alias");
            assert_ne!(
                tn_mcp_common::fold(known.french).replace(' ', ""),
                typo,
                "an alias that changes nothing"
            );
            assert_eq!(key_of(typo), key_of(known.french), "`{typo}` joins nothing");
            assert!(
                published.iter().any(|name| name.contains(typo)),
                "the recorded capitals page no longer contains `{typo}`, so the fixture and \
                 the alias have drifted apart. This says nothing about what the portal \
                 serves today — the live test does."
            );
        }
    }

    /// Names are split on both dash forms, because the portal uses both.
    #[test]
    fn a_delegation_list_written_with_ascii_hyphens_is_still_split() {
        assert_eq!(
            split_delegations("Ariana Ville - Soukra - Raouède."),
            vec!["Ariana Ville", "Soukra", "Raouède"]
        );
        assert_eq!(
            split_delegations("Kébili Sud – Kébili Nord – Douz nord."),
            vec!["Kébili Sud", "Kébili Nord", "Douz nord"]
        );
    }

    /// #279: a hyphen inside a name is not a separator; one between spaces is.
    #[test]
    fn a_hyphen_inside_a_delegation_name_keeps_the_name_whole() {
        assert_eq!(
            split_delegations("Sidi Bou-Said – La Marsa - Carthage."),
            vec!["Sidi Bou-Said", "La Marsa", "Carthage"]
        );
        assert_eq!(split_delegations("Ben-Arous."), vec!["Ben-Arous"]);
    }

    /// #279: on the recorded page a hyphenated name is kept whole and the counts still agree;
    /// a cell whose separator the splitter cannot see yields a named mismatch instead of a
    /// silently shorter list.
    #[test]
    fn names_that_do_not_number_the_stated_count_are_reported_by_governorate() {
        let base = InterieurClient::base().expect("base");
        let read = |html: &str| {
            let mut pages = recorded();
            pages[0] = parse_detail(html, DELEGATIONS_LISTED, &base).expect("listed");
            assemble(all_four(&pages)).expect("assembles")
        };
        assert!(built().name_count_mismatches().is_empty());

        let hyphenated = read(&LISTED.replace("Sidi Thabet", "Sidi-Thabet"));
        let ariana = hyphenated
            .governorates
            .iter()
            .find(|g| g.name.contains("Ariana"))
            .expect("Ariana");
        assert!(ariana.delegation_names.iter().any(|n| n == "Sidi-Thabet"));
        assert!(hyphenated.name_count_mismatches().is_empty());

        let merged = read(&LISTED.replace("Soukra – Raouède", "Soukra / Raouède"));
        assert_eq!(
            merged.name_count_mismatches(),
            vec![("Ariana".to_owned(), 7, 6)]
        );
    }

    /// A page whose header changed is an error, not a column read by position.
    #[test]
    fn a_renamed_column_is_refused_rather_than_guessed_at() {
        let base = InterieurClient::base().expect("base");
        let mut detail =
            parse_detail(COUNTED, DELEGATIONS_COUNTED, &base).expect("the recorded page");
        let table = detail.tables.first_mut().expect("a data table");
        *table.header.first_mut().expect("a first column") = "Région".to_owned();

        let error = counts(&detail, DELEGATIONS_COUNTED, "Gouvernorat", "Nombre")
            .expect_err("a header without the column must not fall back to position 0");
        assert!(
            format!("{error}").contains("Gouvernorat"),
            "the error must name the column it could not find: {error}"
        );
    }

    /// A name this module cannot key on is refused, not collapsed.
    ///
    /// `key_of` keeps only ASCII alphanumerics after folding, so an Arabic
    /// governorate name keys to the empty string — and before this guard every such row shared that key,
    /// `insert` overwrote, and the rebuild handed back N copies of the last
    /// one. Running it: 24 Arabic names gave 24 identical governorates and a
    /// delegation total of 168 rather than 274, with no error.
    #[test]
    fn a_name_that_cannot_be_keyed_is_refused_rather_than_collapsed() {
        // `تونس` is a governorate the shared gazetteer knows (#224), so it keys; an Arabic
        // word it does not know still keys to nothing, which is the case guarded here.
        assert_eq!(
            key_of("منطقة"),
            "",
            "the premise: unknown Arabic keys to nothing"
        );
        assert_eq!(
            key_of("تونس"),
            "tunis",
            "a known Arabic name keys as its French one"
        );

        let base = InterieurClient::base().expect("base");
        let mut detail =
            parse_detail(COUNTED, DELEGATIONS_COUNTED, &base).expect("the recorded page");
        for row in &mut detail.tables.first_mut().expect("a table").rows {
            if let Some(name) = row.first_mut() {
                *name = "منطقة".to_owned();
            }
        }

        let pages = recorded();
        let error = assemble(Sources {
            counted: Some(&detail),
            ..all_four(&pages)
        })
        .expect_err("24 unkeyable names must not assemble into 24 clones");
        let text = format!("{error}");
        assert!(text.contains("key on"), "{text}");
    }

    /// Two governorates keying the same is a shape change, not a silent merge.
    #[test]
    fn two_rows_that_key_alike_are_refused_rather_than_merged() {
        let base = InterieurClient::base().expect("base");
        let mut detail =
            parse_detail(COUNTED, DELEGATIONS_COUNTED, &base).expect("the recorded page");
        {
            let rows = &mut detail.tables.first_mut().expect("a table").rows;
            let first = rows
                .first()
                .and_then(|r| r.first())
                .cloned()
                .expect("a name");
            if let Some(name) = rows.get_mut(1).and_then(|r| r.first_mut()) {
                *name = first;
            }
        }

        let pages = recorded();
        let error = assemble(Sources {
            counted: Some(&detail),
            ..all_four(&pages)
        })
        .expect_err("a duplicated governorate must not silently become one row");
        assert!(format!("{error}").contains("already taken"), "{error}");
    }

    /// The article is stripped from the *query*, not only from the name.
    #[test]
    fn a_governorate_is_found_under_the_spelling_a_caller_would_type() {
        let divisions = built();
        let kef = divisions
            .governorates
            .iter()
            .find(|g| g.name.to_lowercase().contains("kef"))
            .expect("Kef is a governorate");

        for typed in ["kef", "El Kef", "elkef", "Le Kef", "le kef", "KEF"] {
            assert!(
                names_governorate(kef, typed),
                "`{typed}` should find {} — the schema promises the definite article is \
                 ignored, and `El Kef` is how the portal's own coordinates dataset spells it",
                kef.name
            );
        }
        assert!(
            !names_governorate(kef, "Sfax"),
            "matching must still discriminate"
        );
        assert!(
            !names_governorate(kef, "  "),
            "an all-punctuation query keys to nothing and must not match everything"
        );
    }

    /// #295: a totals row folded into a main table is refused, not joined as a 25th governorate.
    #[test]
    fn an_extra_row_such_as_a_total_is_refused_rather_than_joined() {
        let base = InterieurClient::base().expect("base");
        let mut detail =
            parse_detail(COUNTED, DELEGATIONS_COUNTED, &base).expect("the recorded page");
        let table = detail.tables.first_mut().expect("a data table");
        assert_eq!(
            table.rows.len(),
            GOVERNORATES,
            "the recorded table has 24 rows"
        );
        let mut total = table.rows.first().expect("a row").clone();
        for cell in &mut total {
            *cell = "Total".to_owned();
        }
        if let Some(count) = total.last_mut() {
            *count = "274".to_owned();
        }
        table.rows.push(total);

        let error = counts(&detail, DELEGATIONS_COUNTED, "Gouvernorat", "Nombre")
            .expect_err("25 rows is not 24 governorates");
        let text = format!("{error}");
        assert!(matches!(error, CrawlError::ShapeChanged { .. }), "{text}");
        assert!(text.contains(DELEGATIONS_COUNTED), "{text}");
        assert!(text.contains("Total"), "{text}");
    }

    /// The upper bound is in the shared check, so every source is held to it, not only the counted one.
    #[test]
    #[allow(clippy::indexing_slicing)]
    fn an_extra_row_is_refused_in_the_listed_and_capital_sources_too() {
        let base = InterieurClient::base().expect("base");
        let mut listed = parse_detail(LISTED, DELEGATIONS_LISTED, &base).expect("listed");
        let table = listed.tables.first_mut().expect("a table");
        let mut extra = table.rows.first().expect("a row").clone();
        for cell in &mut extra {
            cell.clear();
        }
        let name_at = table
            .header
            .iter()
            .position(|h| h.contains("Gouvernorat"))
            .expect("name column");
        extra[name_at] = "Total".to_owned();
        let at = table
            .header
            .iter()
            .position(|h| h.contains("Nbre"))
            .expect("count column");
        extra[at] = "274".to_owned();
        let list_at = table
            .header
            .iter()
            .position(|h| h.contains("légations"))
            .expect("list column");
        extra[list_at] = "A - B".to_owned();
        table.rows.push(extra);
        let error = listed_delegations(&listed).expect_err("25 rows");
        assert!(format!("{error}").contains("Total"), "{error}");

        let mut caps = parse_detail(CAPS, CAPITALS, &base).expect("capitals");
        let table = caps.tables.first_mut().expect("a table");
        let mut extra = table.rows.first().expect("a row").clone();
        let name_at = table
            .header
            .iter()
            .position(|h| h.contains("Chef-lieu"))
            .expect("name column");
        extra[name_at] = "Total".to_owned();
        table.rows.push(extra);
        let error = capitals_of(&caps).expect_err("25 rows");
        assert!(format!("{error}").contains("Total"), "{error}");
    }

    /// A source that has lost rows is refused rather than returned short.
    #[test]
    fn a_source_missing_governorates_is_refused_rather_than_returned_short() {
        let base = InterieurClient::base().expect("base");
        let mut detail =
            parse_detail(COUNTED, DELEGATIONS_COUNTED, &base).expect("the recorded page");
        detail
            .tables
            .first_mut()
            .expect("a data table")
            .rows
            .truncate(GOVERNORATES - 1);

        let error = counts(&detail, DELEGATIONS_COUNTED, "Gouvernorat", "Nombre")
            .expect_err("23 governorates is not a national answer");
        assert!(format!("{error}").contains("23"), "{error}");
    }

    /// Three sources of four is an answer, not a `NotFound`.
    ///
    /// Every count on [`Governorate`] has been `Option` since the type was
    /// written, and none of them could ever be `None`: `assemble` took all four
    /// pages unconditionally and the tool `?`'d on each fetch, so one retired
    /// dataset refused a call that three published ones could still answer.
    ///
    /// Each source is dropped in turn, including the spine. What must hold in
    /// every case: 24 governorates, the dropped source's figures `None` rather
    /// than zero, the other three intact, and `read` naming exactly who spoke.
    #[test]
    fn dropping_any_one_source_still_answers_from_the_other_three() {
        let pages = recorded();
        let full = all_four(&pages);

        let without: [(&'static str, Sources<'_>); 4] = [
            (
                DELEGATIONS_LISTED,
                Sources {
                    listed: None,
                    ..full
                },
            ),
            (
                DELEGATIONS_COUNTED,
                Sources {
                    counted: None,
                    ..full
                },
            ),
            (
                IMADAS_COUNTED,
                Sources {
                    imadas: None,
                    ..full
                },
            ),
            (
                CAPITALS,
                Sources {
                    capitals: None,
                    ..full
                },
            ),
        ];

        for (dropped, sources) in without {
            let divisions = assemble(sources).unwrap_or_else(|e| panic!("without {dropped}: {e}"));

            assert_eq!(
                divisions.governorates.len(),
                GOVERNORATES,
                "without {dropped}, the republic still has 24 governorates"
            );
            assert_eq!(
                divisions.read.len(),
                3,
                "without {dropped}, exactly three sources answered: {:?}",
                divisions.read
            );
            assert!(
                !divisions.read.contains(&dropped),
                "{dropped} did not answer and must not be listed as read"
            );

            // The dropped source's figures are absent, and absent is not zero.
            let totals = divisions.totals;
            match dropped {
                DELEGATIONS_LISTED => {
                    assert_eq!(totals.delegations_listed, None);
                    assert_eq!(totals.delegation_names, None);
                    assert_eq!(totals.delegations_counted, Some(274));
                    assert!(
                        divisions.disagreements.is_empty(),
                        "with one delegation dataset there is nothing to disagree with"
                    );
                }
                DELEGATIONS_COUNTED => {
                    assert_eq!(totals.delegations_counted, None);
                    assert_eq!(totals.delegations_listed, Some(264));
                    assert!(divisions.disagreements.is_empty());
                }
                IMADAS_COUNTED => {
                    assert_eq!(totals.imadas, None);
                    assert_eq!(totals.delegations_counted, Some(274));
                    assert_eq!(divisions.disagreements.len(), 8);
                }
                CAPITALS => {
                    assert!(divisions.governorates.iter().all(|g| g.capital.is_none()));
                    assert_eq!(totals.imadas, Some(2084));
                    assert_eq!(divisions.disagreements.len(), 8);
                }
                other => panic!("unhandled source {other}"),
            }
        }
    }

    /// The spine falls back, and the answer is still 24 governorates.
    ///
    /// `CAPITALS` alone is the worst case worth naming: it is the only source
    /// that misspells a governorate, so a hierarchy spined on it says
    /// `Tatouine`. It is still 24 rows keyed the same way, which is the point —
    /// the fallback degrades the spelling, not the identity.
    #[test]
    fn one_source_alone_is_still_twenty_four_governorates() {
        let pages = recorded();
        let [listed, counted, imadas, capitals] = &pages;

        for (slug, sources) in [
            (
                DELEGATIONS_LISTED,
                Sources {
                    listed: Some(listed),
                    ..Sources::default()
                },
            ),
            (
                DELEGATIONS_COUNTED,
                Sources {
                    counted: Some(counted),
                    ..Sources::default()
                },
            ),
            (
                IMADAS_COUNTED,
                Sources {
                    imadas: Some(imadas),
                    ..Sources::default()
                },
            ),
            (
                CAPITALS,
                Sources {
                    capitals: Some(capitals),
                    ..Sources::default()
                },
            ),
        ] {
            let divisions = assemble(sources).unwrap_or_else(|e| panic!("{slug} alone: {e}"));
            assert_eq!(
                divisions.governorates.len(),
                GOVERNORATES,
                "{slug} alone should still name all 24"
            );
            assert_eq!(divisions.read, vec![slug]);
            assert_eq!(divisions.spine, slug, "one source alone is its own spine");
            assert!(
                divisions.disagreements.is_empty(),
                "{slug} alone has nothing to disagree with"
            );

            // The doc on [`Sources`] claims the capitals-only worst case
            // degrades the *spelling*, not the identity: a hierarchy spined on
            // the one source with a published typo says `Tatouine`. Assert it,
            // so the claim is a property rather than a story.
            if slug == CAPITALS {
                assert!(
                    divisions.governorates.iter().any(|g| g.name == "Tatouine"),
                    "the capitals-only spine should carry the portal's own misspelling: {:?}",
                    divisions
                        .governorates
                        .iter()
                        .map(|g| g.name.as_str())
                        .collect::<Vec<_>>()
                );
            }
        }
    }

    /// A source that answers and joins to nothing is absent, not zero.
    ///
    /// `Totals`'s doc promises *"`None` means the dataset that states this
    /// figure did not answer; it is never a zero"* — and the first version
    /// gated each total on the source having **parsed**, never on it having
    /// **contributed**. A source can do the first without the second: `key_of`
    /// is how these four are matched, and the portal already spells six rows
    /// differently across them. One spelling change and `imadas` became
    /// `Some(0)` — a national imada count of zero, served as fact.
    #[test]
    fn a_source_that_joins_to_nothing_is_absent_rather_than_zero() {
        let base = InterieurClient::base().expect("base");
        let mut imadas = parse_detail(IMADAS, IMADAS_COUNTED, &base).expect("the recorded page");
        for row in &mut imadas.tables.first_mut().expect("a table").rows {
            if let Some(name) = row.first_mut() {
                // A spelling this module cannot key to any spine row — not
                // markup damage, just a different way of writing the same name.
                *name = format!("Gouvernorat de {name} (region)");
            }
        }

        let pages = recorded();
        let divisions = assemble(Sources {
            imadas: Some(&imadas),
            ..all_four(&pages)
        })
        .expect("three sources still assemble, and the fourth is simply unmatched");

        assert_eq!(
            divisions.totals.imadas, None,
            "an imada dataset that matched no governorate must not sum to zero"
        );
        assert!(
            !divisions.read.contains(&IMADAS_COUNTED),
            "a source that contributed nothing is not a source of this answer: {:?}",
            divisions.read
        );
        assert_eq!(
            divisions
                .joined
                .iter()
                .find(|(slug, _)| *slug == IMADAS_COUNTED)
                .map(|(_, n)| *n),
            Some(0),
            "`joined` is what tells `did not answer` apart from `answered and matched nothing`"
        );
        // The other three are untouched, so this is a hole rather than a
        // collapse.
        assert_eq!(divisions.totals.delegations_counted, Some(274));
        assert_eq!(divisions.governorates.len(), GOVERNORATES);
    }

    /// Provenance must cite the spine, not the first source in `SOURCES` order.
    #[test]
    fn the_spine_is_the_counted_dataset_whenever_it_answers() {
        let pages = recorded();
        assert_eq!(
            assemble(all_four(&pages)).expect("assembles").spine,
            DELEGATIONS_COUNTED
        );

        // And `read`'s first element is *not* the spine on that path — which is
        // exactly why citing `read.first()` put the 264 listing on a result
        // whose headline is 274.
        let divisions = assemble(all_four(&pages)).expect("assembles");
        assert_eq!(divisions.read.first().copied(), Some(DELEGATIONS_LISTED));
        assert_ne!(divisions.read.first().copied(), Some(divisions.spine));

        let [_, _, _, capitals] = &pages;
        assert_eq!(
            assemble(Sources {
                capitals: Some(capitals),
                ..Sources::default()
            })
            .expect("capitals alone assemble")
            .spine,
            CAPITALS,
            "the spine follows the fallback chain, and provenance follows the spine"
        );
    }

    /// Nothing at all is the one case with no hierarchy to return.
    #[test]
    fn no_source_at_all_is_an_error_rather_than_an_empty_hierarchy() {
        let error = assemble(Sources::default())
            .expect_err("zero governorates must never be returned as an answer");
        let text = format!("{error}");
        for slug in SOURCES {
            assert!(
                text.contains(slug),
                "the refusal must name every dataset it tried: {text}"
            );
        }
    }

    #[test]
    fn the_deeper_levels_are_named_rather_than_left_to_be_inferred() {
        let deeper = Divisions::deeper_levels();
        assert!(
            deeper
                .iter()
                .any(|(slug, _)| *slug == "secteurs-territoriaux-par-gouvernorat-et-delegation"),
            "the imada dataset must be named — it is the level this tool cannot return"
        );
        for (_, what) in deeper {
            assert!(!what.is_empty());
        }
    }
}
