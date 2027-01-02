//! A bound a tool's input schema publishes is a bound the server enforces (#538).
//!
//! A validation keyword tells a client that a value outside it is invalid. So for every
//! keyword of every argument of every program, the tool is called with a value just outside
//! it, and has to refuse with `invalid_arguments`. A count (`limit`, `pages`) is the
//! exception: the server brings it into range and says so, so its schema publishes no bound
//! and its description says what happens. Those are called outside the range the description
//! states, and have to answer with the note.
//!
//! [`violations`] knows the keywords it can break. Any other keyword has to be listed in
//! [`NOT_A_BOUND`] with the reason, so a new one that nobody proved fails here.
//!
//! No portal is contacted: a refusal is asked of servers whose portal is a closed loopback
//! port, and an answer comes from the cases of the output-schema tests.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::{Map, Value, json};
use tn_ckan_server::{CkanMcpServer, PortalId, PortalRegistry};
use tn_conformance::json_schema::range_in_words;

use crate::cases::Step;
use crate::common::{self, Client};
use crate::output_schema_rest::an_answered_case;
use crate::run::{self, Transport};

/// The keywords of an input schema's root. `required` and `additionalProperties` are broken
/// below, `properties` is walked, and the other two state nothing a value can be outside.
const ROOT: &[&str] = &[
    "$schema",
    "additionalProperties",
    "properties",
    "required",
    "type",
];

/// An argument no tool declares.
const UNDECLARED: &str = "no_such_argument";

/// Keywords that are not broken here, and why.
const NOT_A_BOUND: &[(&str, &str)] = &[
    ("description", "prose"),
    ("title", "prose"),
    ("default", "says what an absent argument means"),
    ("items", "walked into"),
    ("additionalProperties", "walked into on an argument"),
    (
        "type",
        "a value of another type is refused as the arguments are read: \
         `rmcps_deserialisation_refusal_is_reshaped_and_nothing_else_is`",
    ),
];

/// The arguments whose note is proved in `tn-ckan-server`, because the tool downloads a file
/// only from a portal's own host. Its test reads the same list from `BROUGHT_INTO_RANGE_HERE`.
const PROVED_IN_THE_SERVER_CRATE: &[(&str, &str)] = &[
    ("read_pdf_resource", "pages"),
    ("read_tabular_resource", "limit"),
];

/// A closed port on the loopback interface.
const NOWHERE: &str = "127.0.0.1:9";

/// The ten programs, none able to reach a portal.
async fn programs() -> Vec<(&'static str, Client)> {
    let version = Transport::Stdio.revision();
    let clients: BTreeMap<_, _> = [
        PortalId::DataGovTn,
        PortalId::Agridata,
        PortalId::Transport,
        PortalId::Openculture,
    ]
    .into_iter()
    .map(|portal| (portal, common::unreachable_client()))
    .collect();
    let bundle = CkanMcpServer::new(
        "tn-opendata-mcp",
        Arc::new(PortalRegistry::from_clients(clients)),
    );
    let mut all = vec![(
        "tn-opendata-mcp",
        common::connect(bundle, version.clone()).await,
    )];
    for (name, portal) in common::BINARIES {
        let server = common::single_portal_server(name, portal);
        all.push((name, common::connect(server, version.clone()).await));
    }
    let ins = run::ins_server(NOWHERE);
    all.push(("tn-ins-mcp", common::connect(ins, version.clone()).await));
    let environment = run::environment_server(NOWHERE);
    all.push((
        "tn-environnement-mcp",
        common::connect(environment, version.clone()).await,
    ));
    let interior = run::interior_server(NOWHERE);
    all.push((
        "tn-interieur-mcp",
        common::connect(interior, version.clone()).await,
    ));
    let publications = run::publications_server(NOWHERE);
    all.push((
        "tn-publications-mcp",
        common::connect(publications, version.clone()).await,
    ));
    let geo = tn_geo_server::GeoMcpServer::new();
    all.push(("tn-geo-mcp", common::connect(geo, version).await));
    all
}

/// For each keyword of an argument's schema, a value for the argument just outside it.
/// A keyword this cannot break and [`NOT_A_BOUND`] does not list is an error in `unproved`.
fn violations(schema: &Value, unproved: &mut Vec<String>) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    let node = schema.as_object().expect("a schema is an object");
    let integer = schema["type"] == "integer"
        || schema["type"]
            .as_array()
            .is_some_and(|types| types.iter().any(|t| t == "integer"));
    let past = |bound: &Value, step: i32| -> Value {
        let exact = bound
            .as_i64()
            .map(i128::from)
            .or_else(|| bound.as_u64().map(i128::from));
        match (integer, exact) {
            (true, Some(n)) => match (
                i64::try_from(n + i128::from(step)),
                u64::try_from(n + i128::from(step)),
            ) {
                (Ok(n), _) => json!(n),
                (_, Ok(n)) => json!(n),
                // Past every integer JSON readers hold exactly.
                _ => json!((n + i128::from(step)) as f64),
            },
            _ => json!(bound.as_f64().expect("a numeric bound") + f64::from(step)),
        }
    };
    let count =
        |value: &Value| usize::try_from(value.as_u64().expect("a size")).expect("a size in memory");
    for (keyword, bound) in node {
        let bad = match keyword.as_str() {
            "minimum" => vec![past(bound, -1)],
            "maximum" => vec![past(bound, 1)],
            "exclusiveMinimum" | "exclusiveMaximum" => vec![bound.clone()],
            "maxLength" => vec![json!("x".repeat(count(bound) + 1))],
            "maxItems" => vec![json!(vec!["x"; count(bound) + 1])],
            "maxProperties" => {
                let many: Map<String, Value> = (0..=count(bound))
                    .map(|n| (format!("k{n}"), json!("x")))
                    .collect();
                vec![Value::Object(many)]
            }
            "enum" | "pattern" => vec![json!("~ not one of these ~")],
            "items" => violations(bound, unproved)
                .into_iter()
                .map(|(_, inner)| json!([inner]))
                .collect(),
            "additionalProperties" if bound.is_object() => violations(bound, unproved)
                .into_iter()
                .map(|(_, inner)| json!({ "k": inner }))
                .collect(),
            _ => {
                if !NOT_A_BOUND.iter().any(|(listed, _)| listed == keyword) {
                    unproved.push(keyword.clone());
                }
                Vec::new()
            }
        };
        out.extend(bad.into_iter().map(|value| (keyword.clone(), value)));
    }
    out
}

/// Arguments the tool accepts, so that a refusal is about the one value a test changes.
fn accepted_arguments(program: &str, tool: &rmcp::model::Tool) -> Map<String, Value> {
    let schema = &tool.input_schema;
    schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|name| {
            let value = match name {
                "publication"
                    if ["list_publication_issues", "read_publication_text"]
                        .contains(&tool.name.as_ref()) =>
                {
                    json!("finances/monthly-budget")
                }
                "indicators" => json!(["27523489"]),
                "indicator" => json!("population"),
                "resource_id" => json!("11111111-1111-4111-8111-111111111111"),
                // An id of a source the program reads: another's is refused for that.
                "id" if program == "tn-ins-mcp" => json!("ins:cube:C_NSO"),
                "id" if program == "tn-interieur-mcp" => json!("interieur:dataset:eau"),
                "id" if program == "tn-environnement-mcp" => json!("environnement:sheet:anged"),
                "id" if program == "tn-publications-mcp" => json!("finances:sheet:borrowing"),
                "publication" if tool.name == "get_foreign_trade" => json!("ins/trade"),
                "publication" if tool.name == "search_public_procurement" => {
                    json!("marchespublics/tenders")
                }
                "publication" => json!("finances/borrowing"),
                "id" if program == "tn-geo-mcp" => json!("ins:area:34"),
                "latitude" => json!(36.8),
                "longitude" => json!(10.18),
                "category" if program == "tn-geo-mcp" => json!("library"),
                "layer" if program == "tn-geo-mcp" => json!("aquifer-ras-jebel"),
                "product" => json!("150920"),
                "flow" => json!("from_tunisia"),
                "year" => json!(2026),
                "id" => {
                    let portal = common::BINARIES
                        .iter()
                        .find(|(name, _)| *name == program)
                        .map_or("data-gov-tn", |(_, portal)| portal.as_str());
                    json!(format!(
                        "{portal}:dataset:22222222-2222-4222-8222-222222222222"
                    ))
                }
                "cube" => json!("C_NSO"),
                "agency" => json!("ANGED"),
                _ => json!("climat"),
            };
            (name.to_owned(), value)
        })
        // One of `query` and `parent`, and one of `indicator` and `theme`, is required, which the
        // schema cannot say.
        .chain(
            (tool.name == "search_ins_indicators")
                .then(|| ("query".to_owned(), json!("population"))),
        )
        .chain(
            (tool.name == "find_geographic_sources")
                .then(|| ("indicator".to_owned(), json!("population"))),
        )
        .collect()
}

/// The kind and message of a tool error, or `None` for an answer.
async fn refusal(
    client: &Client,
    tool: &'static str,
    args: &Map<String, Value>,
) -> Option<(String, String)> {
    let step = Step {
        tool,
        args: Value::Object(args.clone()),
    };
    let result = client
        .call_tool(run::request(&step))
        .await
        .unwrap_or_else(|e| panic!("{tool} was not answered: {e}"));
    tn_mcp_common::failure_payload(&result).map(|fields| {
        let field = |name: &str| fields[name].as_str().unwrap_or_default().to_owned();
        (field("error"), field("message"))
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_published_bound_is_enforced() {
    let mut wrong = Vec::new();
    let mut proved: BTreeMap<String, usize> = BTreeMap::new();
    for (program, client) in programs().await {
        for tool in client.list_all_tools().await.expect("tools/list") {
            // The name outlives the loop: a step names its tool for the whole program.
            let name: &'static str = Box::leak(tool.name.to_string().into_boxed_str());
            let accepted = accepted_arguments(program, &tool);
            if let Some((kind, message)) = refusal(&client, name, &accepted).await
                && kind == "invalid_arguments"
            {
                wrong.push(format!("{program} {name} refuses {accepted:?}: {message}"));
            }
            wrong.extend(
                tool.input_schema
                    .keys()
                    .filter(|keyword| !ROOT.contains(&keyword.as_str()))
                    .map(|keyword| {
                        format!("{program} {name} publishes `{keyword}`, which nothing here proves")
                    }),
            );
            // The root's two bounds: no argument it does not declare, none required left out.
            let mut broken = Vec::new();
            if tool.input_schema.get("additionalProperties") == Some(&json!(false)) {
                let mut args = accepted.clone();
                args.insert(UNDECLARED.to_owned(), json!(1));
                broken.push(("additionalProperties", UNDECLARED.to_owned(), args));
            }
            for required in tool
                .input_schema
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                let mut args = accepted.clone();
                args.remove(required);
                broken.push(("required", required.to_owned(), args));
            }
            for (keyword, argument, args) in broken {
                match refusal(&client, name, &args).await {
                    Some((kind, message))
                        if kind == "invalid_arguments" && message.contains(&argument) =>
                    {
                        *proved.entry(keyword.to_owned()).or_default() += 1;
                    }
                    other => wrong.push(format!(
                        "{program} {name} {keyword} `{argument}`: got {other:?}"
                    )),
                }
            }
            let Some(properties) = tool
                .input_schema
                .get("properties")
                .and_then(Value::as_object)
            else {
                continue;
            };
            for (argument, schema) in properties {
                let mut unproved = Vec::new();
                for (keyword, value) in violations(schema, &mut unproved) {
                    let label = format!("{program} {name} `{argument}` {keyword}");
                    let mut args = accepted.clone();
                    args.insert(argument.clone(), value.clone());
                    let sent = value
                        .as_str()
                        .map_or_else(|| value.to_string(), str::to_owned);
                    match refusal(&client, name, &args).await {
                        Some((kind, message))
                            if kind == "invalid_arguments"
                                && (message.contains(&format!("`{argument}`"))
                                    || message.contains(&sent)) =>
                        {
                            *proved.entry(keyword).or_default() += 1;
                        }
                        other => wrong.push(format!("{label}: sent {sent}, got {other:?}")),
                    }
                }
                wrong.extend(unproved.into_iter().map(|keyword| {
                    format!(
                        "{program} {name} `{argument}` publishes `{keyword}`, which nothing here \
                         proves: break it in `violations` or list it with its reason"
                    )
                }));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "a published bound the server does not enforce:\n  {}",
        wrong.join("\n  ")
    );
    for keyword in [
        "minimum",
        "maximum",
        "maxLength",
        "maxItems",
        "maxProperties",
        "enum",
        "pattern",
        "additionalProperties",
        "required",
    ] {
        assert!(
            proved.contains_key(keyword),
            "no `{keyword}` was tried: {proved:?}"
        );
    }
}

/// Every note a result carries, wherever it carries it.
fn notes(result: &Value) -> Vec<String> {
    [
        result.pointer("/structuredContent/warnings"),
        result
            .get("_meta")
            .and_then(|meta| meta.get(tn_mcp_common::NOTES_META_KEY)),
    ]
    .into_iter()
    .flatten()
    .filter_map(Value::as_array)
    .flatten()
    .filter_map(Value::as_str)
    .map(str::to_owned)
    .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_count_outside_its_range_is_answered_with_a_note() {
    // One entry per tool and argument: the programs that serve a tool serve one schema for it.
    let mut stated: BTreeMap<(String, String), (i64, i64)> = BTreeMap::new();
    for (program, client) in programs().await {
        for tool in client.list_all_tools().await.expect("tools/list") {
            let properties = tool
                .input_schema
                .get("properties")
                .and_then(Value::as_object);
            for (argument, schema) in properties.into_iter().flatten() {
                let Some(range) = range_in_words(schema) else {
                    continue;
                };
                for bound in ["minimum", "maximum"] {
                    assert!(
                        schema.get(bound).is_none(),
                        "{program} {} `{argument}` publishes a `{bound}` it does not enforce",
                        tool.name
                    );
                }
                let earlier = stated.insert((tool.name.to_string(), argument.clone()), range);
                assert!(
                    earlier.is_none_or(|earlier| earlier == range),
                    "{program} states another range for {} `{argument}`",
                    tool.name
                );
            }
        }
    }
    let elsewhere: BTreeSet<(String, String)> = PROVED_IN_THE_SERVER_CRATE
        .iter()
        .map(|(tool, argument)| ((*tool).to_owned(), (*argument).to_owned()))
        .collect();
    assert_eq!(elsewhere, brought_into_range_in_the_server_crate());
    assert!(elsewhere.iter().all(|key| stated.contains_key(key)));
    assert!(stated.len() >= 14, "only {} counts found", stated.len());

    let mut wrong = Vec::new();
    for ((tool, argument), (lowest, highest)) in &stated {
        if elsewhere.contains(&(tool.clone(), argument.clone())) {
            continue;
        }
        for (sent, used) in [(highest + 1, highest), (lowest - 1, lowest)] {
            let result = an_answered_case(tool, argument, json!(sent)).await;
            let said = notes(&result);
            let as_expected = result.get("isError") != Some(&json!(true))
                && said.iter().any(|note| {
                    note.contains(&format!("`{argument}` was {sent}"))
                        && note.contains(&format!("so {used} was used"))
                });
            if !as_expected {
                wrong.push(format!(
                    "{tool} `{argument}` {sent}: notes {said:?} in {result}"
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "a count outside its range was not answered with a note:\n  {}",
        wrong.join("\n  ")
    );
}

/// The pairs of `BROUGHT_INTO_RANGE_HERE` in `tn-ckan-server`'s module, whose own test fails
/// unless it proves exactly those.
fn brought_into_range_in_the_server_crate() -> BTreeSet<(String, String)> {
    let path = "crates/tn-ckan-server/src/server/output_schema.rs";
    let module =
        std::fs::read_to_string(crate::root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let list = module
        .split_once("const BROUGHT_INTO_RANGE_HERE: &[(&str, &str)] = &[")
        .and_then(|(_, rest)| rest.split_once("];"))
        .map(|(list, _)| list)
        .expect("the BROUGHT_INTO_RANGE_HERE list");
    let words: Vec<String> = list
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    words
        .chunks_exact(2)
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect()
}
