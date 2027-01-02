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

/// `2 January 2027`, as the page writes a day, in the form that the README writes.
fn iso_day(said: &str) -> String {
    let months = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let parts: Vec<&str> = said.split(' ').collect();
    let [day, month, year] = parts[..] else {
        panic!("`{said}` is not a day");
    };
    let month = months
        .iter()
        .position(|m| *m == month)
        .unwrap_or_else(|| panic!("`{month}` is not a month"))
        + 1;
    let day: u8 = day.parse().expect("the number of a day");
    format!("{year}-{month:02}-{day:02}")
}

/// The words of a source in English.
fn in_english<'a>(source: &'a Value, key: &str) -> Option<&'a str> {
    source.get(key)?.get("en")?.as_str()
}

/// Whether the programs read a source. One that is found in the catalogue of the geography
/// program is read unless its first entry there is a link.
fn is_read(source: &Value, catalogue: &[Value]) -> bool {
    if let Some(read) = source.get("read").and_then(Value::as_bool) {
        return read;
    }
    let themed = source.get("theme").is_some();
    let entry = source
        .get("catalogue")
        .and_then(|c| c.get(0))
        .and_then(Value::as_str);
    !(themed
        && catalogue
            .iter()
            .any(|e| e["id"].as_str() == entry && word(e, "read") == "link"))
}

/// The README and the website list the same sources, with the same sizes, days and reach.
///
/// The README was once the only list and fell behind: sources came, and it went on saying that
/// there were seven portals. `sources.toml` is the one list now. This holds the README to it.
#[test]
fn the_readme_lists_the_sources_as_the_website_does() {
    let readme = std::fs::read_to_string(root().join("README.md")).expect("README.md");
    let (_, part) = readme
        .split_once("\n## Where the data comes from\n")
        .expect("the part on sources");
    let part = part.split("\n## ").next().unwrap_or(part);
    let (tunisian, international) = part
        .split_once("\n### International sources\n")
        .expect("the two halves");
    let catalogue: Table = std::fs::read_to_string(root().join("crates/tn-geo/data/sources.toml"))
        .expect("the catalogue")
        .parse()
        .expect("toml");
    let catalogue = catalogue["source"].as_array().expect("sources");
    let list = sources(&list());
    let mut missing = Vec::new();

    for source in list.iter().filter(|s| s.get("family").is_some()) {
        let name = in_english(source, "name").expect("a name");
        let half = if word(source, "authority") == "national" {
            tunisian
        } else {
            international
        };
        let Some(row) = half
            .lines()
            .find(|l| l.starts_with(&format!("| [{name}]({})", word(source, "url"))))
        else {
            missing.push(format!("no row `| [{name}]({})`", word(source, "url")));
            continue;
        };
        let what = in_english(source, "what").expect("what it holds");
        if !row.contains(what) {
            missing.push(format!("{name}: does not say `{what}`"));
        }
        if word(source, "authority") != "national" {
            continue;
        }
        if let (Some(size), Some(day)) = (in_english(source, "n"), in_english(source, "d")) {
            let cells = format!("| {size} | {} |", iso_day(day));
            if !row.contains(&cells) {
                missing.push(format!("{name}: no `{cells}`"));
            }
        }
        let reach = match word(source, "reach") {
            "tn" => "| in Tunisia only",
            "all" => "| everywhere",
            "no" => "| not now",
            other => panic!("`{other}` is not a reach"),
        };
        if !row.contains(reach) {
            missing.push(format!("{name}: no `{reach}`"));
        }
    }

    let of = |authority: &str, read: bool| {
        list.iter()
            .filter(|s| word(s, "authority") == authority && is_read(s, catalogue) == read)
            .count()
    };
    let (home_read, home_named) = (of("national", true), of("national", false));
    let (world_read, world_named) = (of("external", true), of("external", false));
    let places = list.iter().filter(|s| s.get("theme").is_some()).count();
    for sentence in [
        format!("{home_read} Tunisian sources and {world_read} international ones"),
        format!(
            "{} Tunisian sources and {} international ones. They read {} of them. The other {} ",
            home_read + home_named,
            world_read + world_named,
            home_read + world_read,
            home_named + world_named
        ),
        format!("The other {places} describe places."),
    ] {
        if !readme.contains(&sentence) {
            missing.push(format!("no sentence `{sentence}`"));
        }
    }

    // The sources on places, counted by subject.
    let subjects = [
        ("limits", "Borders and waters"),
        ("height", "Heights, sea bed and coast"),
        ("cover", "Land cover and vegetation"),
        ("rain", "Rain and water"),
        ("hazard", "Earthquakes, fires and tsunamis"),
        ("ground", "Soil and underground"),
        ("life", "People and species"),
        ("pictures", "Satellite pictures"),
    ];
    let mut counted = 0;
    for (theme, subject) in subjects {
        let of_theme = |read: bool| {
            list.iter()
                .filter(|s| s.get("theme").and_then(Value::as_str) == Some(theme))
                .filter(|s| is_read(s, catalogue) == read)
                .count()
        };
        let (read, named) = (of_theme(true), of_theme(false));
        counted += read + named;
        let cells = format!("| {read} | {named} |");
        if !international
            .lines()
            .any(|l| l.starts_with(&format!("| {subject} |")) && l.ends_with(&cells))
        {
            missing.push(format!("{subject}: no row that ends in `{cells}`"));
        }
    }
    assert_eq!(
        counted, places,
        "a subject of the website is not in this test"
    );
    assert!(
        missing.is_empty(),
        "README.md and {LIST} differ:\n{}",
        missing.join("\n")
    );
}
