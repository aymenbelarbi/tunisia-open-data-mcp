//! The website says what the product does (#779, #780, #781).
//!
//! `docs/site/source/build.py` writes every page from one list of sources and from the programs'
//! own files. These tests hold the committed pages to that list, and the list to the programs.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tn_conformance::root;
use tn_http::HostAllowlist;
use tn_mcp_common::terms::register;
use toml::{Table, Value};

const LIST: &str = "docs/site/source/sources.toml";
const HOME: [&str; 3] = ["", "fr/", "ar/"];

fn build(options: &[&Path]) -> Output {
    Command::new("python3")
        .arg("docs/site/source/build.py")
        .args(options)
        .current_dir(root())
        .output()
        .expect("python3 runs")
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn list() -> String {
    std::fs::read_to_string(root().join(LIST)).expect("the list of sources")
}

fn sources(list: &str) -> Vec<Value> {
    let list: Table = list.parse().expect("toml");
    list["source"].as_array().expect("sources").clone()
}

fn word<'a>(source: &'a Value, key: &str) -> &'a str {
    source
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("no `{key}` in {source}"))
}

/// The pages that another list of sources gives, in a folder of the build.
fn preview(name: &str, list: &str) -> Result<PathBuf, String> {
    let dir = root().join("target/tmp/website").join(name);
    std::fs::create_dir_all(&dir).expect("a folder");
    let file = dir.join("sources.toml");
    std::fs::write(&file, list).expect("the list is written");
    let out = build(&[
        Path::new("--sources"),
        &file,
        Path::new("--preview"),
        &dir.join("site"),
    ]);
    if out.status.success() {
        Ok(dir.join("site/tunisia-open-data-mcp"))
    } else {
        Err(said(&out))
    }
}

fn page(site: &Path, address: &str) -> String {
    std::fs::read_to_string(site.join(address).join("index.html")).expect("a page")
}

/// How many of the page's lines begin with `open`.
fn count(page: &str, open: &str) -> usize {
    page.matches(open).count()
}

#[test]
fn every_committed_page_is_what_the_build_writes() {
    let out = build(&[Path::new("--check")]);
    assert!(
        out.status.success(),
        "{}\nRun `python3 docs/site/source/build.py` and commit the pages.",
        said(&out)
    );
}

#[test]
fn one_more_tunisian_source_reaches_the_home_page_with_no_other_edit() {
    let list = list();
    let site = preview("as-it-is", &list).expect("the site is built");
    let more = format!(
        "{list}\n[[source]]\nkey = \"example\"\nauthority = \"national\"\nfamily = \"bodies\"\n\
         register = \"onagri\"\nhost = \"example.tn\"\nurl = \"https://example.tn\"\nmark = \"EX\"\n\
         reach = \"all\"\nprog = \"tn-geo-mcp\"\nchecked = 2027-01-02\n\
         name = {{ en = \"Example body\", fr = \"Organisme exemple\", ar = \"هيئة مثال\" }}\n\
         about = {{ en = \"Examples\", fr = \"Exemples\", ar = \"أمثلة\" }}\n\
         what = {{ en = \"Examples\", fr = \"Exemples\", ar = \"أمثلة\" }}\n\
         n = {{ en = \"1 file\", fr = \"1 fichier\", ar = \"1\" }}\n\
         d = {{ en = \"2 January 2027\", fr = \"2 janvier 2027\", ar = \"2 جانفي 2027\" }}\n"
    );
    let after = preview("one-more", &more).expect("the site is built");
    let national = sources(&list)
        .iter()
        .filter(|source| word(source, "authority") == "national")
        .count();
    for (address, name) in HOME
        .into_iter()
        .zip(["Example body", "Organisme exemple", "هيئة مثال"])
    {
        let (old, new) = (page(&site, address), page(&after, address));
        assert_eq!(count(&old, "<li class=\"add\">"), national, "/{address}");
        assert_eq!(count(&new, "<li class=\"add\">"), national + 1);
        assert!(!old.contains(name));
        // The newest stands last, just before the line for the international sources.
        let (at, last) = (new.find(name), new.find("<li class=\"add more\">"));
        assert!(at.is_some() && at < last, "/{address}");
        let older = new.rfind("<li class=\"add\">");
        assert!(older < at, "/{address}: {name} is not the last of the list");
        assert!(new.contains(&(national + 1).to_string()));
    }
}

#[test]
fn each_part_of_the_sources_page_holds_what_the_list_gives_it() {
    let list = sources(&list());
    let site = preview("parts", &self::list()).expect("the site is built");
    let with_a_row = list.iter().filter(|s| s.get("family").is_some()).count();
    let with_a_card = list.iter().filter(|s| s.get("theme").is_some()).count();
    assert_eq!(with_a_row + with_a_card, list.len());
    for home in HOME {
        let page = page(&site, &format!("{home}sources/"));
        assert_eq!(count(&page, "<li class=\"portal src\""), with_a_row);
        let (_, places) = page
            .split_once("id=\"places\"")
            .expect("the part on places");
        let (places, _) = places.split_once("id=\"subjects\"").expect("its end");
        assert_eq!(count(places, "<h4"), with_a_card, "/{home}");
        for source in &list {
            let id = format!("id=\"{}\"", word(source, "key"));
            assert_eq!(count(&page, &id), 1, "/{home}sources/ has {id}");
        }
    }
}

/// What the page lists is read from the two files that hold every admitted source: a source that
/// is in neither, or is left out, stops the build. So no other source can come onto the page.
#[test]
fn a_source_that_the_programs_do_not_know_stops_the_build() {
    let list = list();
    let unknown = list.replacen(
        "register = \"etap\"",
        "register = \"not-in-the-register\"",
        1,
    );
    assert_ne!(unknown, list);
    let refused = preview("unknown", &unknown).expect_err("no such entry");
    assert!(refused.contains("not-in-the-register"), "{refused}");

    let entry = "catalogue = [\"tn-hydrocarbon-titles\"]\n";
    assert_eq!(list.matches(entry).count(), 1);
    let refused = preview("left-out", &list.replace(entry, "")).expect_err("one is missing");
    assert!(refused.contains("tn-hydrocarbon-titles"), "{refused}");
}

/// A row leads to an address that a program may ask, or to the publisher's site whose terms the
/// register quotes. The second is for a publisher whose interface has no page for a reader.
#[test]
fn every_address_on_the_sources_page_is_one_that_the_programs_know() {
    let lists = [
        HostAllowlist::portal_family(),
        HostAllowlist::publishers(),
        HostAllowlist::geographic(),
    ];
    let catalogue: BTreeSet<&str> = tn_geo::catalog::sources()
        .iter()
        .map(|source| source.address.as_str())
        .collect();
    let mut wrong = Vec::new();
    for source in sources(&list()) {
        // A card takes its address from the catalogue.
        let Some(address) = source.get("url").and_then(Value::as_str) else {
            continue;
        };
        let host = url::Url::parse(address).expect("an address");
        let host = host.host_str().expect("a host");
        let listed = lists.iter().any(|list| list.permits(host));
        let terms = source
            .get("register")
            .and_then(Value::as_str)
            .and_then(|id| {
                let page = register().entry(id)?.terms_page_url.as_deref()?;
                Some(page.starts_with(address))
            });
        if !listed && !catalogue.contains(address) && terms != Some(true) {
            wrong.push(format!("{}: {address}", word(&source, "key")));
        }
    }
    assert!(wrong.is_empty(), "known to no program: {wrong:#?}");
}
