//! The identifier `search` hands out and `fetch` takes back.
//!
//! # The failure this exists to prevent
//!
//! `fetch` takes one opaque string. If that string were a bare name, the
//! bundled `tn-opendata-mcp` — which fronts four CKAN portals at once — would
//! have to guess which portal it named. A wrong guess does not fail: it returns
//! a real document that is the wrong document, which is the worst shape a
//! defect can take because it looks exactly like success.
//!
//! **That is not hypothetical here.** The slug
//! `station-climatique-station-mahdia-gda-bir-ben-kemla-sous-serre-dggree-2024-mahdia-fieldclimate`
//! exists on `data-gov-tn` **and** on `agridata`, with different UUIDs and
//! different `datastore_active` — verified in this repository's own recorded
//! fixtures, because the national catalog harvests the sector portals. Two real
//! documents, one name, and they differ in what can be read from them.
//!
//! So the portal is *in* the identifier, put there by the search that produced
//! it — a fact about which HTTP response the row came from, never an inference.
//!
//! # The grammar
//!
//! ```text
//! id     = portal ":" kind ":" key
//! portal = "data-gov-tn" / "agridata" / "transport" / "openculture" / "hdx"
//!        / "environnement" / "interieur" / "ins" / "finances"
//!        / "energiemines" / "onagri" / "bct" / "marchespublics"
//!        / "eurostat" / "comtrade" / "watchwater"
//! kind   = "dataset" / "resource" / "sheet" / "cube" / "area"
//! key    = 1*( ALPHA / DIGIT / "-" / "_" )      ; never ":", "/", "%" or space
//! ```
//!
//! **Exactly three segments, always.** Every kind takes a single-part key, so
//! the parser never has to work out how many colons belong to the key — a
//! question with no safe default. An earlier draft had five-part INS element
//! ids and two-part spreadsheet row ids; both were dropped, and dropping them
//! removed the whole class of arity confusion along with two corpora that are
//! expensive to build (a row id requires all seven environment workbooks
//! parsed; an element id requires a 2.3 MB dimension download).
//!
//! # CKAN keys are UUIDs and never slugs
//!
//! `catalog::checked_dataset_id` accepts either, because `package_show` does.
//! Identifiers here accept only the UUID, and the fixture above is the reason:
//! a slug plus a wrong portal resolves to a real, wrong document, while a UUID
//! plus a wrong portal returns nothing at all. Given a choice between a silent
//! wrong answer and a loud absence, this takes the absence.
//!
//! The cost is real and worth stating: `data-gov-tn:dataset:377ed8c5-…` tells a
//! reader nothing, where the slug would have described itself. The readable
//! form is exactly the form that resolves wrongly.
//!
//! # What a caller must never do
//!
//! Construct one. Ids are copied from a `search` result, and the tool
//! descriptions say so. There is deliberately no fallback for an id that does
//! not parse — no retrying the other kind, no trying a sibling portal, no fuzzy
//! match. Each of those converts an honest "not found" into the wrong-document
//! failure this module exists to prevent.
//!
//! # It cannot become a cache key by accident
//!
//! `tn_mcp_security::validate::cache_key` rejects `:` outright, so passing a
//! whole id where a key belongs is a compile-time-shaped mistake that fails
//! loudly at runtime rather than quietly writing a second cache entry. Keys are
//! built from the *parsed* [`DocumentId::key`], never from the string.

use std::fmt;

use crate::{ToolErrorKind, ToolFailure};

/// The separator. One character, chosen because no key alphabet admits it.
const SEPARATOR: char = ':';

/// What kind of thing an identifier names.
///
/// Few on purpose. `resource` earns its place because a CKAN dataset id and a
/// CKAN resource id are both hyphenated UUIDs — indistinguishable by shape — so
/// without it a `fetch` would have to guess which endpoint to call, and a
/// cross-kind retry would resolve a resource id to its parent dataset and
/// report success.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocumentKind {
    /// A CKAN or interior-ministry dataset: its metadata and resource list.
    Dataset,
    /// One CKAN resource: the file itself, read.
    Resource,
    /// One environment-ministry agency's inventory workbook, or one of the finance ministry's.
    Sheet,
    /// One INS statistical cube.
    Cube,
    /// One governorate, delegation or sector of the census list, by the INS's code.
    Area,
}

impl DocumentKind {
    /// The wire token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dataset => "dataset",
            Self::Resource => "resource",
            Self::Sheet => "sheet",
            Self::Cube => "cube",
            Self::Area => "area",
        }
    }

    fn parse(token: &str) -> Option<Self> {
        match token {
            "dataset" => Some(Self::Dataset),
            "resource" => Some(Self::Resource),
            "sheet" => Some(Self::Sheet),
            "cube" => Some(Self::Cube),
            "area" => Some(Self::Area),
            _ => None,
        }
    }
}

impl fmt::Display for DocumentKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A parsed identifier: which portal, what kind of thing, and its key.
///
/// The fields are the only route to a lookup. Nothing downstream should read
/// the original string — see the module note on cache keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentId {
    portal: String,
    kind: DocumentKind,
    key: String,
}

impl DocumentId {
    /// Build one from parts a server already trusts.
    ///
    /// Used by `search` when it emits a hit, where the portal is known because
    /// it is the portal that answered. Not a parser — see [`Self::parse`].
    ///
    /// # Errors
    ///
    /// [`ToolFailure`] if `key` is empty or contains a character the grammar
    /// does not admit. That would be a server building an id it could not read
    /// back, which is worth catching where it is written rather than where a
    /// caller returns it.
    pub fn new(portal: &str, kind: DocumentKind, key: &str) -> Result<Self, ToolFailure> {
        check_key(key)?;
        Ok(Self {
            portal: portal.to_owned(),
            kind,
            key: key.to_owned(),
        })
    }

    /// Parse one a caller sent back.
    ///
    /// The portal token is *not* resolved here — this crate does not know what
    /// portals exist. The caller matches [`Self::portal`] against the set its
    /// own process actually fronts, which is the check that makes one
    /// implementation correct for both the bundled and the single-portal
    /// binaries.
    ///
    /// # Errors
    ///
    /// [`ToolErrorKind::InvalidArguments`], with the remedy — copy an id from a
    /// `search` result — in the message, for anything that is not exactly three
    /// non-empty segments with a key in the admitted alphabet.
    pub fn parse(raw: &str) -> Result<Self, ToolFailure> {
        // Trimmed once at the outer edge only: clients paste ids with a
        // trailing newline. Never inside, where trimming would reshape a part
        // into something that resolves.
        let raw = raw.trim();

        let mut segments = raw.splitn(3, SEPARATOR);
        let (Some(portal), Some(kind), Some(key)) =
            (segments.next(), segments.next(), segments.next())
        else {
            return Err(malformed(raw, "expected `portal:kind:key`"));
        };

        if portal.is_empty() {
            return Err(malformed(raw, "the portal segment is empty"));
        }
        let Some(kind) = DocumentKind::parse(kind) else {
            return Err(malformed(
                raw,
                "the second segment is not one of `dataset`, `resource`, `sheet`, `cube` or `area`",
            ));
        };
        // `splitn(3, _)` parks every remaining colon in the last segment, so
        // this is what stops `ins:cube:A:B` quietly becoming the key `A:B`.
        check_key(key)?;

        Ok(Self {
            portal: portal.to_owned(),
            kind,
            key: key.to_owned(),
        })
    }

    /// Which portal this document is on, as the wire token.
    #[must_use]
    pub fn portal(&self) -> &str {
        &self.portal
    }

    /// What kind of thing it is.
    #[must_use]
    pub const fn kind(&self) -> DocumentKind {
        self.kind
    }

    /// The key, ready to be validated by whatever owns that portal's namespace.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// A refusal of an id that parses but that this server could not have issued.
    ///
    /// For `fetch`, whose caller may be a client that can call `search` and `fetch`
    /// and nothing else. Its key is checked by the server that owns the namespace, and
    /// that server's validators were written for its named tools: their remedies send
    /// the model to `get_dataset_metadata` or `search_interior_datasets`, a tool such a
    /// client cannot reach, and on the CKAN side named the wrong kind of id (M11
    /// review). This one points only where `fetch` ids come from.
    #[must_use]
    pub fn not_issued(&self, why: &str) -> ToolFailure {
        ToolFailure::new(
            ToolErrorKind::InvalidArguments,
            format!(
                "`{self}` is not an id this server's `search` issued: {why}. {}",
                crate::discovery::FETCH_TAKES_A_SEARCH_ID
            ),
        )
    }
}

impl fmt::Display for DocumentId {
    /// The canonical rendering.
    ///
    /// `fetch` echoes *this*, not the caller's bytes, so a lookup that ignores
    /// case cannot leave one document wearing two ids in a client's dedupe
    /// table.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{SEPARATOR}{}{SEPARATOR}{}",
            self.portal, self.kind, self.key
        )
    }
}

/// Every key alphabet in this family, as one rule.
fn check_key(key: &str) -> Result<(), ToolFailure> {
    if key.is_empty() {
        return Err(malformed(key, "the key segment is empty"));
    }
    if let Some(bad) = key
        .chars()
        .find(|c| !(c.is_ascii_alphanumeric() || *c == '-' || *c == '_'))
    {
        return Err(malformed(
            key,
            &format!("the key contains `{bad}`, which no identifier here admits"),
        ));
    }
    Ok(())
}

/// A refusal, with the remedy **in the message**.
///
/// Written when [`ToolErrorKind::InvalidArguments`] was still a protocol error
/// and `suggesting` was dropped on its way out, which is why the remedy went
/// into the message. It is a tool error now (MCP-06) and a suggestion would
/// arrive, but the message is kept whole: it is the field every client shows,
/// and the one sentence a caller needs belongs in it either way.
fn malformed(value: &str, reason: &str) -> ToolFailure {
    ToolFailure::new(
        ToolErrorKind::InvalidArguments,
        format!(
            "`{value}` is not a document id: {reason}. {}",
            crate::discovery::FETCH_TAKES_A_SEARCH_ID
        ),
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn a_well_formed_id_round_trips_through_its_own_rendering() {
        for raw in [
            "data-gov-tn:dataset:377ed8c5-e356-4690-a03d-6973463a9205",
            "agridata:resource:e5206f41-d451-4603-a776-9faee9d1e5d8",
            "environnement:sheet:ANGED",
            "interieur:dataset:rapport-annuel-sur-l-acces-a-l-information",
            "ins:cube:C_NSO",
        ] {
            let parsed = DocumentId::parse(raw).expect(raw);
            assert_eq!(parsed.to_string(), raw, "rendering changed {raw}");
            assert_eq!(
                DocumentId::parse(&parsed.to_string()).expect("re-parses"),
                parsed,
                "parsing its own rendering gave something else"
            );
        }
    }

    /// The two documents that made the portal segment mandatory.
    ///
    /// Both rows are from this repository's recorded fixtures: one slug, two
    /// portals, two UUIDs, and different `datastore_active`. The portal segment
    /// is what keeps them apart, and it must be part of the identity rather
    /// than something the parser could shrug off.
    #[test]
    fn the_same_key_on_two_portals_is_two_different_documents() {
        let national =
            DocumentId::parse("data-gov-tn:dataset:377ed8c5-e356-4690-a03d-6973463a9205")
                .expect("parses");
        let sector = DocumentId::parse("agridata:dataset:e5206f41-d451-4603-a776-9faee9d1e5d8")
            .expect("parses");

        assert_ne!(national, sector);
        assert_ne!(national.portal(), sector.portal());

        // And the same key under two portals stays two ids, which is the case a
        // bare-name identifier could not have expressed at all.
        let a = DocumentId::parse("data-gov-tn:dataset:same-key").expect("parses");
        let b = DocumentId::parse("agridata:dataset:same-key").expect("parses");
        assert_ne!(a, b, "the portal is part of the identity, not a hint");
        assert_eq!(a.key(), b.key());
    }

    /// A key may not smuggle a separator, however it is arranged.
    ///
    /// `splitn(3, ':')` puts every leftover colon in the final segment, so
    /// without this check `ins:cube:A:B` parses happily with the key `A:B` and
    /// then fails somewhere far away — or worse, succeeds against something.
    #[test]
    fn a_fourth_segment_is_refused_rather_than_folded_into_the_key() {
        let failure = DocumentId::parse("ins:cube:C_NSO:RDS_DICT:27523489").expect_err("refused");
        assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
        assert!(
            failure.message().contains('`'),
            "the message should quote what was sent: {}",
            failure.message()
        );
    }

    #[test]
    fn everything_that_is_not_the_grammar_is_refused() {
        for (raw, why) in [
            ("", "empty"),
            ("dataset", "one segment"),
            ("data-gov-tn:dataset", "two segments"),
            (":dataset:key", "no portal"),
            ("data-gov-tn::key", "no kind"),
            ("data-gov-tn:dataset:", "no key"),
            ("data-gov-tn:widget:key", "unknown kind"),
            ("data-gov-tn:dataset:key/with/slash", "slash in the key"),
            ("data-gov-tn:dataset:key with space", "space in the key"),
            ("data-gov-tn:dataset:key%2Fencoded", "percent in the key"),
            // A URL, which is what a model reaches for when it invents an id
            // rather than copying one. It fails at the portal token — the
            // earliest and least confusable place — rather than deeper in.
            ("https://www.data.gov.tn/fr/dataset/foo", "a URL"),
            ("http://host:8080/x", "a URL with a port"),
        ] {
            let failure = DocumentId::parse(raw).expect_err(why);
            assert_eq!(
                failure.kind(),
                ToolErrorKind::InvalidArguments,
                "{why}: `{raw}` should be a caller error"
            );
            assert!(
                failure.message().contains("copied exactly"),
                "{why}: the remedy must be in the *message*, the one field every \
                 client shows. Message was: {}",
                failure.message()
            );
        }
    }

    /// A pasted id keeps its meaning; a pasted newline does not change it.
    #[test]
    fn surrounding_whitespace_is_forgiven_and_interior_whitespace_is_not() {
        let parsed = DocumentId::parse("  ins:cube:C_NSO\n").expect("trimmed at the edges");
        assert_eq!(parsed.key(), "C_NSO");

        DocumentId::parse("ins:cube:C NSO")
            .expect_err("a space inside the key is not trimmed away");
    }

    /// `new` refuses to build what `parse` would refuse to read.
    ///
    /// The asymmetric failure — a server emitting ids its own `fetch` cannot
    /// take — is the one no caller could report usefully, because from outside
    /// it looks like the id was mistyped.
    #[test]
    fn a_server_cannot_emit_an_id_it_could_not_read_back() {
        DocumentId::new("environnement", DocumentKind::Sheet, "AN:GED")
            .expect_err("a colon in a scraped key must be caught where it is built");
        DocumentId::new("environnement", DocumentKind::Sheet, "")
            .expect_err("an empty key is not an identifier");

        let good = DocumentId::new("environnement", DocumentKind::Sheet, "ANGED").expect("builds");
        assert_eq!(
            DocumentId::parse(&good.to_string()).expect("parses"),
            good,
            "anything `new` accepts, `parse` must accept"
        );
    }

    /// Every kind's token survives a round trip through the wire form.
    #[test]
    fn the_four_kinds_are_the_four_kinds() {
        for kind in [
            DocumentKind::Dataset,
            DocumentKind::Resource,
            DocumentKind::Sheet,
            DocumentKind::Cube,
        ] {
            let id = DocumentId::new("p", kind, "k").expect("builds");
            assert_eq!(
                DocumentId::parse(&id.to_string()).expect("parses").kind(),
                kind
            );
        }
        assert!(
            DocumentKind::parse("row").is_none() && DocumentKind::parse("element").is_none(),
            "row and element were deliberately dropped; see the module note"
        );
    }

    /// The remedy survives all the way to what a client is actually sent.
    ///
    /// The trap this pinned: `ToolFailure::suggesting` was dropped for every
    /// protocol error, and `InvalidArguments` was one, so a refusal built the
    /// obvious way read in the source like guidance and told the caller
    /// nothing. It is a tool error now (MCP-06), and the assertion is still
    /// made against `into_tool_response`, which is the wire, rather than
    /// against the struct.
    #[test]
    fn the_remedy_reaches_the_caller_and_not_just_the_struct() {
        let failure = DocumentId::parse("not-an-id").expect_err("refused");
        let response = failure
            .into_tool_response()
            .expect("a refused id is the model's to fix, so it is a tool error");

        let rmcp::model::CallToolResponse::Complete(result) = response else {
            panic!("a tool error is a complete result")
        };
        assert_eq!(result.is_error, Some(true));
        let text = result
            .content
            .iter()
            .find_map(|c| c.as_text().map(|t| t.text.clone()))
            .unwrap_or_default();
        assert!(
            text.contains("copied exactly"),
            "the caller is told the id is wrong and not how to get a right one: {text}"
        );
    }

    /// The separator is one the cache-key validator refuses.
    ///
    /// Not decoration: it means an id passed whole where a key belongs fails
    /// loudly instead of quietly creating a second cache entry that nothing
    /// ever reads.
    #[test]
    fn an_id_can_never_be_used_as_a_cache_key_by_accident() {
        let id = DocumentId::parse("data-gov-tn:dataset:377ed8c5-e356-4690-a03d-6973463a9205")
            .expect("parses");
        assert!(
            crate::cache_key(&id.to_string()).is_err(),
            "the whole id was accepted as a cache key, so the separator no longer protects it"
        );
        assert!(
            crate::cache_key(id.key()).is_ok(),
            "the parsed key is what a cache key is built from"
        );
    }
}
