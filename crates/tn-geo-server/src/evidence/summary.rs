//! The text of an answer, written from its fields and from nothing else.
//!
//! The order is always the same: the answer, what else was found, what it was compared with, how
//! sure it is, and what limits it.

use super::answer::{Agreement, Comparison, ComparisonResult, GeographicEvidence};
use super::findings::{Finding, PositionKind};
use super::plan::{PlaceKind, Role};

/// A number as it is read: without an empty fraction, and with commas from ten thousand on.
pub(super) fn number(value: f64) -> String {
    let plain = format!("{value}");
    let (sign, digits) = plain
        .strip_prefix('-')
        .map_or(("", plain.as_str()), |digits| ("-", digits));
    let (whole, fraction) = digits
        .split_once('.')
        .map_or((digits, String::new()), |(whole, rest)| {
            (whole, format!(".{rest}"))
        });
    if whole.len() < 5 {
        return plain;
    }
    let mut grouped = String::new();
    for (n, digit) in whole.chars().enumerate() {
        if n > 0 && (whole.len() - n) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{sign}{grouped}{fraction}")
}

/// A unit as it stands after a number. A number without a unit has none.
pub(super) fn unit(unit: &str) -> &'static str {
    // The units of the table of indicators. A test reads the table. One is a number alone.
    match unit {
        "m" => " m",
        "mm" => " mm",
        "cm" => " cm",
        "%" => "%",
        "m/year" => " m a year",
        "kg/ha" => " kg/ha",
        "nT" => " nT",
        "people" => " people",
        "pH" => " (pH)",
        _ => "",
    }
}

/// What a finding says, without its date and where it is from.
fn said(finding: &Finding) -> String {
    if !finding.has_value() {
        return "no value".to_owned();
    }
    let name = finding.name.as_ref().or(finding.name_ar.as_ref());
    if let Some(value) = finding.value {
        let value = format!(
            "{}{}",
            number(value),
            finding.unit.as_deref().map_or("", unit)
        );
        let value = name.map_or_else(|| value.clone(), |name| format!("{name}, {value}"));
        return match finding.distance_km {
            Some(km) => format!("{value}, {} km away", number(km)),
            None => value,
        };
    }
    if let Some(class) = &finding.class {
        return class.clone();
    }
    if let Some(count) = finding.count {
        #[allow(clippy::cast_precision_loss)]
        let written = number(count as f64);
        let counted = phrase(finding);
        let counted = match counted.strip_prefix("records") {
            Some(rest) if count == 1 => format!("record{rest}"),
            _ => counted,
        };
        return format!("{written} {counted}");
    }
    let name = name.cloned().unwrap_or_else(|| {
        // A zone without a name has its kind.
        finding
            .details
            .iter()
            .flatten()
            .find_map(|(detail, value)| Some(format!("{} {}", words(detail), value.as_str()?)))
            .unwrap_or_else(|| "one without a name".to_owned())
    });
    match finding.distance_km {
        Some(0.0) => format!("{name}, which holds the point"),
        Some(km) => format!("{name}, {} km away", number(km)),
        None => name,
    }
}

/// What a finding says of itself, to stand inside a sentence.
fn phrase(finding: &Finding) -> String {
    let text = finding.interpretation.trim_end_matches('.');
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(letters).collect()
    })
}

/// The name of an indicator in a sentence.
fn words(id: &str) -> String {
    id.replace('_', " ")
}

fn place(evidence: &GeographicEvidence) -> String {
    let area = &evidence.area_of_interest;
    match (area.kind, &area.unit, area.latitude, area.longitude) {
        (PlaceKind::Unit, Some(unit), ..) => format!("{} ({})", unit.name_fr, unit.code),
        (PlaceKind::Point, _, Some(latitude), Some(longitude)) => {
            format!("{latitude} N, {longitude} E")
        }
        _ => "Tunisia".to_owned(),
    }
}

/// The findings of one indicator and one source, as one or two sentences.
fn told(findings: &[&Finding]) -> String {
    let Some(first) = findings.first() else {
        return String::new();
    };
    // One date for all stands with the name, and several stand with the values.
    let one_date = findings
        .iter()
        .all(|finding| finding.observation_date == first.observation_date);
    let in_brackets =
        |date: Option<&String>| date.map(|date| format!(" ({date})")).unwrap_or_default();
    let said = |finding: &Finding| {
        let date = if one_date {
            String::new()
        } else {
            in_brackets(finding.observation_date.as_ref())
        };
        format!("{}{date}", said(finding))
    };
    let mut text = words(&first.indicator);
    if one_date {
        text.push_str(&in_brackets(first.observation_date.as_ref()));
    }
    text.push_str(": ");

    let all = |is: fn(&Finding) -> bool| findings.iter().all(|finding| is(finding));
    if let Some(reason) = first
        .no_value_reason
        .filter(|_| all(|finding| !finding.has_value()))
    {
        text.push_str(&format!("no value. {}", super::findings::why(reason)));
    } else if first.count.is_some() {
        let (counts, rest): (Vec<&Finding>, Vec<&Finding>) =
            findings.iter().partition(|finding| finding.count.is_some());
        let counts: Vec<String> = counts.into_iter().map(said).collect();
        text.push_str(&format!("{}.", counts.join("; ")));
        let (values, places): (Vec<&Finding>, Vec<&Finding>) = rest
            .into_iter()
            .partition(|finding| finding.value.is_some());
        for value in values {
            text.push_str(&format!(
                " {}: {}.",
                value.interpretation.trim_end_matches('.'),
                said(value)
            ));
        }
        if !places.is_empty() {
            let places: Vec<String> = places.into_iter().map(said).collect();
            text.push_str(&format!(" Given here: {}.", places.join("; ")));
        }
    } else if all(|finding| finding.value.is_none() && finding.class.is_none()) {
        // A unit is nothing without what the point has to do with it.
        let units: Vec<String> = findings
            .iter()
            .map(|finding| format!("{}: {}", said(finding), phrase(finding)))
            .collect();
        text.push_str(&format!("{}.", units.join("; ")));
    } else {
        let values: Vec<String> = findings.iter().map(|finding| said(finding)).collect();
        text.push_str(&format!(
            "{}. {}; {}.",
            values.join("; "),
            first.interpretation.trim_end_matches('.'),
            first.spatial_support
        ));
    }
    text
}

/// The findings of a role, grouped by source and indicator, in their order.
fn groups(evidence: &GeographicEvidence, role: Role) -> Vec<Vec<&Finding>> {
    let mut groups: Vec<Vec<&Finding>> = Vec::new();
    for finding in evidence.findings.iter().filter(|f| f.role == role) {
        match groups.last_mut() {
            Some(group)
                if group.first().is_some_and(|first| {
                    first.dataset_id == finding.dataset_id && first.indicator == finding.indicator
                }) =>
            {
                group.push(finding);
            }
            _ => groups.push(vec![finding]),
        }
    }
    groups
}

/// Who published what a group of findings says.
fn from(evidence: &GeographicEvidence, group: &[&Finding]) -> String {
    group
        .first()
        .and_then(|first| {
            evidence
                .sources
                .iter()
                .find(|source| source.dataset_id == first.dataset_id)
        })
        .map(|source| format!(" From {} (`{}`).", source.publisher, source.dataset_id))
        .unwrap_or_default()
}

/// For a source beside the answer that was made from the same data: that it says nothing for or
/// against it.
fn no_check(evidence: &GeographicEvidence, group: &[&Finding]) -> &'static str {
    let source = |finding: &Finding| {
        evidence
            .sources
            .iter()
            .find(|source| source.dataset_id == finding.dataset_id)
    };
    let first = evidence.findings.first().and_then(source);
    let this = group.first().and_then(|finding| source(finding));
    match (first, this) {
        (Some(first), Some(this))
            if this.independent == Some(false) && this.source_id != first.source_id =>
        {
            " It was made from the same data as the answer, so it is no check of it."
        }
        _ => "",
    }
}

/// The text of an answer. Its own `summary` is not read.
pub(super) fn of(evidence: &GeographicEvidence) -> String {
    let mut paragraphs = Vec::new();
    let answers = groups(evidence, Role::Primary);
    let mut first = format!("{}. ", place(evidence));
    if answers.is_empty() {
        first.push_str(&format!(
            "No value was found for {}.",
            words(&evidence.query.indicator)
        ));
    }
    for group in &answers {
        first.push_str(&told(group));
        first.push_str(&from(evidence, group));
        let is_elsewhere = group.iter().any(|finding| {
            finding.address.is_some()
                && finding
                    .geometry
                    .is_some_and(|at| at.point_kind == PositionKind::Representative)
        });
        if is_elsewhere && let Some(at) = group.first().and_then(|finding| finding.geometry) {
            first.push_str(&format!(" Read at {} N, {} E.", at.latitude, at.longitude));
        }
    }
    paragraphs.push(first);

    let seconds = groups(evidence, Role::Corroborating);
    if !seconds.is_empty() {
        let lines: Vec<String> = seconds
            .iter()
            .map(|group| format!("Second source, {}{}", told(group), from(evidence, group)))
            .collect();
        paragraphs.push(lines.join(" "));
    }
    let beside = groups(evidence, Role::Contextual);
    if !beside.is_empty() {
        let lines: Vec<String> = beside
            .iter()
            .map(|group| {
                format!(
                    "- {}{}{}",
                    told(group),
                    from(evidence, group),
                    no_check(evidence, group)
                )
            })
            .collect();
        paragraphs.push(format!("Beside it:\n{}", lines.join("\n")));
    }
    paragraphs.push(compared(evidence));
    paragraphs.push(sure(evidence));
    // What the source that answers cannot tell comes first.
    let limits: Vec<String> = evidence
        .sources
        .iter()
        .filter(|source| source.role == Role::Primary)
        .flat_map(|source| &source.limitations)
        .chain(&evidence.limitations)
        .cloned()
        .collect();
    for (title, sentences) in [("Missing", &evidence.gaps), ("Limits", &limits)] {
        if !sentences.is_empty() {
            paragraphs.push(format!("{title}: {}", sentences.join(" ")));
        }
    }
    paragraphs.retain(|paragraph| !paragraph.is_empty());
    paragraphs.join("\n\n")
}

fn compared(evidence: &GeographicEvidence) -> String {
    let validation = &evidence.validation;
    match validation.cross_source_agreement {
        Agreement::SingleSource => cannot(
            validation
                .comparisons
                .iter()
                .find(|pair| pair.result == ComparisonResult::NotComparable),
        ),
        Agreement::Agree => {
            let pairs: Vec<String> = validation
                .comparisons
                .iter()
                .filter(|pair| pair.independent == Some(true))
                .filter_map(|pair| {
                    let unit = pair.unit.as_deref().map_or("", unit);
                    Some(format!(
                        "`{}` and `{}` agree: they are {}{unit} apart, and up to {}{unit} counts as \
                         agreement.",
                        pair.first,
                        pair.second,
                        number(pair.difference?),
                        number(pair.tolerance?)
                    ))
                })
                .collect();
            pairs.join(" ")
        }
        Agreement::Differ => validation.discrepancies.join(" "),
        Agreement::NotComparable => cannot(
            validation
                .comparisons
                .iter()
                .find(|pair| pair.independent == Some(true)),
        ),
    }
}

/// Why two values stand side by side and are not compared.
fn cannot(pair: Option<&Comparison>) -> String {
    pair.map(|pair| {
        format!(
            "`{}` and `{}` cannot be compared. {}",
            pair.first,
            pair.second,
            pair.reasons.join(" ")
        )
    })
    .unwrap_or_default()
}

/// The word of the answer and the rule of the finding that gave it.
fn sure(evidence: &GeographicEvidence) -> String {
    let word = match evidence.overall_confidence {
        super::findings::Confidence::High => "high",
        super::findings::Confidence::Medium => "medium",
        super::findings::Confidence::Low => "low",
    };
    let rule = evidence
        .findings
        .iter()
        .filter(|finding| finding.role == Role::Primary && finding.has_value())
        .find(|finding| finding.confidence == evidence.overall_confidence)
        .or_else(|| {
            evidence
                .findings
                .iter()
                .find(|finding| finding.role == Role::Primary)
        })
        .map_or("There is no value.", |finding| {
            finding.confidence_rule.as_str()
        });
    format!("Confidence: {word}. {rule}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_unit_of_the_table_of_indicators_is_written_out() {
        for indicator in tn_geo::indicator::indicators() {
            if let Some(of) = indicator.unit.as_deref() {
                assert_eq!(unit(of).is_empty(), of == "1", "{}: {of}", indicator.id);
            }
        }
    }
}
