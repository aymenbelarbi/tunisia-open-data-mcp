//! The search language, answered from a held list instead of by the portal.
//!
//! Every clause this product composes goes through here (`groups:"…"`, `res_format:"…"`,
//! `text:(a OR b)`), and so does whatever a caller types, so what the portal's own search
//! understands is understood here: words, `"a phrase"`, `field:value`, `field:(…)`, `AND`,
//! `OR`, `NOT`, `-word`, a trailing `*`, parentheses. What is not (a range, a fuzzy word, a
//! boost) is refused by name rather than read as something else.
//!
//! Two differences from the portal, both in the caller's favour: accents never matter in free
//! text, and a plural `s` or `x` does not either.

use serde_json::Value;
use tn_mcp_common::fold;

use crate::models::Package;

/// How deep parentheses may nest. A query is text from outside, and reading it recurses.
const DEEPEST: usize = 24;

/// A parsed query.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Query {
    /// `*:*`, or no query at all.
    Everything,
    /// One word, phrase or field value.
    Term(Term),
    /// All of them.
    All(Vec<Query>),
    /// Any of them.
    Any(Vec<Query>),
    /// None of it.
    Not(Box<Query>),
    /// At least this many of them: how the portal reads plain words.
    Most(Vec<Query>, usize),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Term {
    field: String,
    text: String,
    prefix: bool,
}

/// How well a dataset answers a query: nothing when it does not.
type Score = Option<u32>;

impl Query {
    /// Read a query. The error says, for a caller, what cannot be read.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let tokens = tokens(text)?;
        if tokens.is_empty() {
            return Ok(Self::Everything);
        }
        let strict = tokens.iter().any(|token| !matches!(token, Token::Word(_)));
        let mut reader = Reader {
            tokens: tokens.into_iter().peekable(),
            depth: 0,
        };
        let query = reader.either("text", strict)?;
        if reader.tokens.next().is_some() {
            return Err("a parenthesis is closed that was never opened".to_owned());
        }
        Ok(query)
    }

    /// Whether `package` answers the query, and how well.
    pub(crate) fn score(&self, package: &Package) -> Score {
        match self {
            Self::Everything => Some(0),
            Self::Term(term) => term.score(package),
            Self::All(parts) => parts.iter().try_fold(0, |sum: u32, part| {
                Some(sum.saturating_add(part.score(package)?))
            }),
            Self::Any(parts) => parts.iter().filter_map(|part| part.score(package)).max(),
            Self::Not(part) => part.score(package).is_none().then_some(0),
            Self::Most(parts, least) => {
                let met: Vec<u32> = parts.iter().filter_map(|p| p.score(package)).collect();
                (met.len() >= *least).then(|| met.iter().sum())
            }
        }
    }
}

impl Term {
    fn score(&self, package: &Package) -> Score {
        if self.text == "*" {
            return (!values(package, &self.field).is_empty()).then_some(0);
        }
        if exact(&self.field) {
            return values(package, &self.field)
                .iter()
                .any(|value| *value == self.text || (self.prefix && value.starts_with(&self.text)))
                .then_some(0);
        }
        let wanted = words(&self.text);
        if wanted.is_empty() {
            return Some(0);
        }
        let met = |field: &str| {
            values(package, field)
                .iter()
                .any(|value| holds(&words(value), &wanted, self.prefix))
        };
        if self.field != "text" {
            return met(&self.field).then_some(1);
        }
        // The portal's own order of importance: the title, then its labels, then the rest.
        [(4, TITLES), (2, LABELS), (1, BODIES)]
            .into_iter()
            .find(|(_, fields)| fields.iter().any(|field| met(field)))
            .map(|(weight, _)| weight)
    }
}

const TITLES: &[&str] = &["title", "title_ar", "name"];
const LABELS: &[&str] = &["tags", "groups", "group_titles"];
const BODIES: &[&str] = &[
    "notes",
    "notes_ar",
    "organization",
    "organization_title",
    "res_name",
    "res_description",
];

/// Fields the portal matches whole, letter for letter.
fn exact(field: &str) -> bool {
    !matches!(
        field,
        "text"
            | "title"
            | "title_ar"
            | "notes"
            | "notes_ar"
            | "name"
            | "res_name"
            | "res_description"
            | "organization_title"
            | "group_titles"
    )
}

/// What a dataset holds under a field of the portal's search. Empty for a field this
/// catalogue's records do not carry, which then matches nothing, as it did on the portal.
pub(crate) fn values<'a>(package: &'a Package, field: &str) -> Vec<&'a str> {
    let files = || package.resources.iter();
    let of = |value: &'a Option<String>| value.as_deref().into_iter().collect::<Vec<_>>();
    match field {
        "id" => vec![&package.id],
        "name" => vec![&package.name],
        "title" => vec![&package.title],
        "title_ar" => of(&package.title_ar),
        "notes" => of(&package.notes),
        "notes_ar" => of(&package.notes_ar),
        "groups" => package.groups.iter().map(|g| g.name.as_str()).collect(),
        "group_titles" => package
            .groups
            .iter()
            .filter_map(|g| g.title.as_deref())
            .collect(),
        "tags" => package.tags.iter().map(|t| t.name.as_str()).collect(),
        "organization" => package
            .organization
            .iter()
            .map(|o| o.name.as_str())
            .collect(),
        "organization_title" => package
            .organization
            .iter()
            .filter_map(|o| o.title.as_deref())
            .collect(),
        "res_format" => files().filter_map(|r| r.format.as_deref()).collect(),
        "res_name" => files().filter_map(|r| r.name.as_deref()).collect(),
        "res_description" => files().filter_map(|r| r.description.as_deref()).collect(),
        "temporal_frequency" => of(&package.temporal_frequency),
        "spatial_geoName" => of(&package.spatial_geo_name),
        "spatial_geoLevel" => of(&package.spatial_geo_level),
        other => package
            .extra
            .get(other)
            .and_then(Value::as_str)
            .into_iter()
            .collect(),
    }
}

/// The words of a text, without case, accent or plural.
pub(super) fn words(text: &str) -> Vec<String> {
    fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            let plural = word.len() > 3 && word.is_ascii() && word.ends_with(['s', 'x']);
            let end = word.len() - usize::from(plural);
            word.get(..end).unwrap_or(word).to_owned()
        })
        .collect()
}

/// Whether `text` holds the words of `wanted` one after the other.
pub(super) fn holds(text: &[String], wanted: &[String], prefix: bool) -> bool {
    text.windows(wanted.len()).any(|window| {
        window
            .iter()
            .zip(wanted)
            .enumerate()
            .all(|(at, (have, want))| {
                have == want
                    || (prefix && at + 1 == wanted.len() && have.starts_with(want.as_str()))
            })
    })
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Word(String),
    Phrase(String),
    Field(String),
    Open,
    Close,
    And,
    Or,
    Not,
}

fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let mut found = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            _ if c.is_whitespace() => {}
            '(' => found.push(Token::Open),
            ')' => found.push(Token::Close),
            '"' => {
                let mut phrase = String::new();
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => phrase.extend(chars.next()),
                        Some(other) => phrase.push(other),
                        None => return Err("a quotation mark is never closed".to_owned()),
                    }
                }
                found.push(Token::Phrase(phrase));
            }
            '[' | ']' | '{' | '}' | '^' | '~' => return Err(not_read(c)),
            // A dash between spaces is punctuation: `Tunis - Sfax`.
            '-' | '!' if chars.peek().is_none_or(|next| next.is_whitespace()) => {}
            '-' | '!' => found.push(Token::Not),
            // Every word not marked otherwise is already required.
            '+' => {}
            _ => {
                let mut word = String::from(c);
                let mut field = false;
                while let Some(&next) = chars.peek() {
                    match next {
                        ':' => {
                            chars.next();
                            field = true;
                            break;
                        }
                        '^' | '~' | '[' | '{' => return Err(not_read(next)),
                        '\\' => {
                            chars.next();
                            word.extend(chars.next());
                        }
                        '"' | '(' | ')' => break,
                        _ if next.is_whitespace() => break,
                        _ => {
                            word.push(next);
                            chars.next();
                        }
                    }
                }
                found.push(match word.as_str() {
                    _ if field => Token::Field(word),
                    "AND" | "&&" => Token::And,
                    "OR" | "||" => Token::Or,
                    "NOT" => Token::Not,
                    _ => Token::Word(word),
                });
            }
        }
    }
    Ok(found)
}

fn not_read(c: char) -> String {
    format!(
        "`{c}` cannot be read here: use words, \"a phrase\", field:value, AND, OR, NOT, \
         parentheses and a trailing *"
    )
}

struct Reader {
    tokens: std::iter::Peekable<std::vec::IntoIter<Token>>,
    depth: usize,
}

impl Reader {
    /// `a OR b`, each side being [`Self::every`].
    fn either(&mut self, field: &str, strict: bool) -> Result<Query, String> {
        let mut parts = vec![self.every(field, strict)?];
        while self.tokens.next_if_eq(&Token::Or).is_some() {
            parts.push(self.every(field, strict)?);
        }
        Ok(single(parts, Query::Any))
    }

    /// `a b`, `a AND b`: everything up to an `OR`, a closing parenthesis or the end.
    fn every(&mut self, field: &str, strict: bool) -> Result<Query, String> {
        let mut parts = Vec::new();
        loop {
            while self.tokens.next_if_eq(&Token::And).is_some() {}
            match self.tokens.peek() {
                None | Some(Token::Or | Token::Close) => break,
                Some(_) => parts.push(self.one(field)?),
            }
        }
        if parts.is_empty() {
            return Err("a word is missing beside an operator or inside parentheses".to_owned());
        }
        if strict {
            return Ok(single(parts, Query::All));
        }
        // Plain words as the portal reads them (`2<-1 5<80%`): one or two are both required,
        // one of three to five may be missing, and four fifths of more than five must be there.
        let least = match parts.len() {
            few @ 0..=2 => few,
            some @ 3..=5 => some - 1,
            many => many * 4 / 5,
        };
        Ok(single(parts, |parts| Query::Most(parts, least)))
    }

    fn deeper(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err("the query nests too deeply".to_owned());
        }
        Ok(())
    }

    fn one(&mut self, field: &str) -> Result<Query, String> {
        match self.tokens.next() {
            Some(Token::Not) => {
                self.deeper()?;
                let inner = self.one(field)?;
                self.depth -= 1;
                Ok(Query::Not(Box::new(inner)))
            }
            Some(Token::Open) => {
                self.deeper()?;
                let inner = self.either(field, true)?;
                if self.tokens.next_if_eq(&Token::Close).is_none() {
                    return Err("a parenthesis is never closed".to_owned());
                }
                self.depth -= 1;
                Ok(inner)
            }
            Some(Token::Field(name)) => match self.tokens.peek() {
                Some(Token::Word(any)) if name == "*" && any == "*" => {
                    self.tokens.next();
                    Ok(Query::Everything)
                }
                Some(Token::Word(_) | Token::Phrase(_) | Token::Open) => self.one(&name),
                _ => Err(format!("a value is missing after `{name}:`")),
            },
            Some(Token::Word(word)) => {
                let prefix = word.len() > 1 && word.ends_with('*');
                let text = if prefix {
                    word.trim_end_matches('*').to_owned()
                } else {
                    word
                };
                Ok(Query::Term(Term {
                    field: field.to_owned(),
                    text,
                    prefix,
                }))
            }
            Some(Token::Phrase(text)) => Ok(Query::Term(Term {
                field: field.to_owned(),
                text,
                prefix: false,
            })),
            _ => Err("a word is missing beside an operator".to_owned()),
        }
    }
}

/// The only part itself, or all of them under `joined`.
fn single(mut parts: Vec<Query>, joined: impl FnOnce(Vec<Query>) -> Query) -> Query {
    match parts.pop() {
        Some(only) if parts.is_empty() => only,
        Some(last) => {
            parts.push(last);
            joined(parts)
        }
        None => Query::Everything,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::Query;
    use crate::models::Package;

    fn festivals() -> Package {
        serde_json::from_value(serde_json::json!({
            "id": "1", "name": "festivals-subventionnes-nabeul",
            "title": "Liste des festivals subventionnés de Nabeul",
            "notes": "Les musées et l'été.",
            "title_ar": "قائمة المهرجانات",
            "organization": {"name": "ministere", "title": "Ministère des affaires culturelles"},
            "groups": [{"name": "budget", "title": "Budget"}],
            "tags": [{"name": "Événements culturels"}, {"name": "2024"}],
            "resources": [{"id": "a", "format": "CSV", "name": "Fichier"}],
        }))
        .unwrap()
    }

    fn answers(query: &str) -> bool {
        Query::parse(query)
            .expect(query)
            .score(&festivals())
            .is_some()
    }

    #[test]
    fn every_clause_the_tools_compose_is_understood() {
        for yes in [
            "groups:\"budget\"",
            "organization:\"ministere\"",
            "tags:\"Événements culturels\"",
            "res_format:\"CSV\"",
            "res_format:\"CSV\" OR res_format:\"csv\"",
            "text:(musees OR musées)",
            "temporal_frequency:\"annual\" OR *:*",
        ] {
            assert!(answers(yes), "{yes}");
        }
        for no in [
            "groups:\"Budget\"",
            "tags:\"événements culturels\"",
            "res_format:\"csv\"",
            "text:(peche OR pêche)",
            "spatial_geoName:(\"Tunis\" OR \"تونس\")",
        ] {
            assert!(!answers(no), "{no}");
        }
    }

    #[test]
    fn plain_words_need_no_accent_and_no_plural() {
        for yes in [
            "festival",
            "Festivals Nabeul",
            "musee",
            "été",
            "المهرجانات",
            "fichier",
            "affaires culturelles",
            // One of three may be missing, as on the portal.
            "festivals nabeul 1987",
        ] {
            assert!(answers(yes), "{yes}");
        }
        for no in ["festivals sfax", "peche", "festivals sfax 1987"] {
            assert!(!answers(no), "{no}");
        }
    }

    #[test]
    fn operators_mean_what_they_say() {
        for (query, expected) in [
            ("festivals AND nabeul", true),
            ("festivals AND sfax AND nabeul", false),
            ("sfax OR nabeul", true),
            ("festivals -nabeul", false),
            ("festivals NOT sfax", true),
            ("\"festivals subventionnés\"", true),
            ("\"subventionnés festivals\"", false),
            ("(sfax OR nabeul) AND title:liste", true),
            ("title:musee", false),
            ("subvent*", true),
            ("title:*", true),
            ("license_id:*", false),
            ("*:*", true),
            ("", true),
            ("festivals - sfax nabeul", true),
            ("liste-des", true),
        ] {
            assert_eq!(answers(query), expected, "{query}");
        }
    }

    #[test]
    fn a_match_in_the_title_ranks_first() {
        let score = |query: &str| Query::parse(query).unwrap().score(&festivals());
        assert!(score("festivals") > score("2024"));
        assert!(score("2024") > score("musees"));
    }

    #[test]
    fn what_cannot_be_read_is_refused_by_name() {
        for (query, word) in [
            ("modified:[2020 TO 2021]", "`[`"),
            ("festival~2", "`~`"),
            ("titre^3", "`^`"),
            ("\"ouvert", "quotation mark"),
            ("(ouvert", "never closed"),
            ("fermé)", "never opened"),
            ("festival OR", "missing"),
            ("title:", "missing after `title:`"),
        ] {
            let said = Query::parse(query).expect_err(query);
            assert!(said.contains(word), "{query}: {said}");
        }
        let deep = format!("{}a{}", "(".repeat(5_000), ")".repeat(5_000));
        assert!(Query::parse(&deep).unwrap_err().contains("too deeply"));
        // A run of `-` recurses too.
        assert!(Query::parse(&"-".repeat(100_000)).is_err());
    }
}
