//! Each site's robots rules, as they were read from inside Tunisia.
//!
//! The rules are written down here, not fetched on each start: the relay then asks for nothing
//! it was not told to ask for, and a change of a site's rules is a change someone reads. To
//! read them again, see `docs/06-runbooks/relay.md`.
//!
//! The rules kept are those for every robot (`User-agent: *`). No site names this project.
//! They are applied as RFC 9309 says: the longest pattern that matches decides, and an
//! allowing one wins a tie. `*` stands for any text and a final `$` for the end.

/// What a site said to robots, and when.
#[derive(Debug, Clone, Copy)]
pub struct Recorded {
    /// The site.
    pub host: &'static str,
    /// The day its robots file was asked for, from Tunis.
    pub read_on: &'static str,
    /// What came back.
    pub answer: &'static str,
    /// Its `Allow` and `Disallow` lines for every robot, in order. Empty when it has none.
    pub rules: &'static str,
    /// The beginnings of paths that are read although a rule closes them, by the owner's
    /// decision recorded in ADR-0037.
    pub read_anyway: &'static [&'static str],
}

/// The catalogues whose data is their API, which their robots files close. Reading it stays,
/// by the owner's decision of 2027-01-01 (ADR-0037), until another way is found.
const API: &[&str] = &["/api/"];

const NO_FILE: &str = "no robots file (404)";

/// Every site the relay reads.
pub const RECORDED: &[Recorded] = &[
    Recorded {
        host: "catalog.agridata.tn",
        read_on: "2027-01-01",
        answer: "a robots file (200)",
        rules: "
            Disallow: /dataset/rate/
            Disallow: /revision/
            Disallow: /dataset/*/history
            Disallow: /api/
        ",
        read_anyway: API,
    },
    Recorded {
        host: "catalog.data.gov.tn",
        read_on: "2027-01-01",
        answer: "a robots file (200)",
        rules: "
            Disallow: /*?
            Disallow: /dataset/changes/
            Disallow: /fr/dataset/changes/
            Disallow: /ar/dataset/changes/
            Disallow: /api/
            Disallow: /_tracking
            Disallow: /user/
            Disallow: /fr/user/
            Disallow: /ar/user/
        ",
        read_anyway: API,
    },
    Recorded {
        host: "dataportal.ins.tn",
        read_on: "2027-01-01",
        answer: "no robots file (302 to a page of the site)",
        rules: "",
        read_anyway: &[],
    },
    Recorded {
        host: "openculture.gov.tn",
        read_on: "2027-01-01",
        answer: "a robots file (200)",
        rules: OPENCULTURE,
        read_anyway: &[],
    },
    Recorded {
        host: "www.energiemines.gov.tn",
        read_on: "2027-01-01",
        answer: NO_FILE,
        rules: "",
        read_anyway: &[],
    },
    Recorded {
        host: "www.environnement.gov.tn",
        read_on: "2027-01-02",
        answer: NO_FILE,
        rules: "",
        read_anyway: &[],
    },
    Recorded {
        host: "www.finances.gov.tn",
        read_on: "2027-01-01",
        answer: "a robots file (200)",
        rules: "
            Allow: /core/*.css$
            Allow: /core/*.css?
            Allow: /core/*.js$
            Allow: /core/*.js?
            Allow: /core/*.avif
            Allow: /core/*.gif
            Allow: /core/*.jpg
            Allow: /core/*.jpeg
            Allow: /core/*.png
            Allow: /core/*.svg
            Allow: /core/*.webp
            Allow: /profiles/*.css$
            Allow: /profiles/*.css?
            Allow: /profiles/*.js$
            Allow: /profiles/*.js?
            Allow: /profiles/*.avif
            Allow: /profiles/*.gif
            Allow: /profiles/*.jpg
            Allow: /profiles/*.jpeg
            Allow: /profiles/*.png
            Allow: /profiles/*.svg
            Allow: /profiles/*.webp
            Disallow: /core/
            Disallow: /profiles/
            Disallow: /README.md
            Disallow: /composer/Metapackage/README.txt
            Disallow: /composer/Plugin/ProjectMessage/README.md
            Disallow: /composer/Plugin/Scaffold/README.md
            Disallow: /composer/Plugin/VendorHardening/README.txt
            Disallow: /composer/Template/README.txt
            Disallow: /modules/README.txt
            Disallow: /sites/README.txt
            Disallow: /themes/README.txt
            Disallow: /admin/
            Disallow: /comment/reply/
            Disallow: /filter/tips
            Disallow: /node/add/
            Disallow: /search/
            Disallow: /search?
            Disallow: /user/register
            Disallow: /user/password
            Disallow: /user/login
            Disallow: /user/logout
            Disallow: /media/oembed
            Disallow: /*/media/oembed
            Disallow: /index.php/admin/
            Disallow: /index.php/comment/reply/
            Disallow: /index.php/filter/tips
            Disallow: /index.php/node/add/
            Disallow: /index.php/search/
            Disallow: /index.php/search?
            Disallow: /index.php/user/password
            Disallow: /index.php/user/register
            Disallow: /index.php/user/login
            Disallow: /index.php/user/logout
            Disallow: /index.php/media/oembed
            Disallow: /index.php/*/media/oembed
        ",
        read_anyway: &[],
    },
    Recorded {
        host: "www.ins.tn",
        read_on: "2027-01-02",
        answer: "a robots file (200)",
        rules: "
            Allow: /core/*.css$
            Allow: /core/*.css?
            Allow: /core/*.js$
            Allow: /core/*.js?
            Allow: /core/*.gif
            Allow: /core/*.jpg
            Allow: /core/*.jpeg
            Allow: /core/*.png
            Allow: /core/*.svg
            Allow: /profiles/*.css$
            Allow: /profiles/*.css?
            Allow: /profiles/*.js$
            Allow: /profiles/*.js?
            Allow: /profiles/*.gif
            Allow: /profiles/*.jpg
            Allow: /profiles/*.jpeg
            Allow: /profiles/*.png
            Allow: /profiles/*.svg
            Disallow: /core/
            Disallow: /profiles/
            Disallow: /README.txt
            Disallow: /web.config
            Disallow: /admin/
            Disallow: /comment/reply/
            Disallow: /filter/tips
            Disallow: /node/add/
            Disallow: /search/
            Disallow: /user/register/
            Disallow: /user/password/
            Disallow: /user/login/
            Disallow: /user/logout/
            Disallow: /index.php/admin/
            Disallow: /index.php/comment/reply/
            Disallow: /index.php/filter/tips
            Disallow: /index.php/node/add/
            Disallow: /index.php/search/
            Disallow: /index.php/user/password/
            Disallow: /index.php/user/register/
            Disallow: /index.php/user/login/
            Disallow: /index.php/user/logout/
        ",
        read_anyway: &[],
    },
    Recorded {
        host: "www.marchespublics.gov.tn",
        read_on: "2027-01-02",
        answer: "a robots file that closes nothing (200)",
        rules: "",
        read_anyway: &[],
    },
    Recorded {
        host: "www.onagri.nat.tn",
        read_on: "2027-01-01",
        answer: "no robots file (200 with the site's first page)",
        rules: "",
        read_anyway: &[],
    },
    Recorded {
        host: "www.openculture.gov.tn",
        read_on: "2027-01-02",
        answer: "a robots file (200)",
        rules: OPENCULTURE,
        read_anyway: &[],
    },
    Recorded {
        host: "www.watchwater.tn",
        read_on: "2027-01-02",
        answer: NO_FILE,
        rules: "",
        read_anyway: &[],
    },
];

/// The culture portal answers with one file at both of its names.
const OPENCULTURE: &str = "
    Disallow: /dataset?*
    Disallow: /dataset/rate/
    Disallow: /rating/
    Disallow: /revision/
    Disallow: /dataset/*/history
    Disallow: /api/
    Disallow: /fr/dataset?*
    Disallow: /en/dataset?*
    Disallow: /ar/dataset?*
    Disallow: /*/dataset/*/history
";

/// The rules of one site, ready to be asked.
#[derive(Debug, Clone, Default)]
pub struct Rules {
    /// Whether the pattern allows, and the pattern.
    lines: Vec<(bool, String)>,
    read_anyway: Vec<String>,
}

impl Rules {
    /// The rules recorded for `host`, or `None` when its robots file was never read, which
    /// means that the relay does not read it.
    #[must_use]
    pub fn of(host: &str) -> Option<Self> {
        let recorded = RECORDED.iter().find(|site| site.host == host)?;
        Some(Self::read(recorded.rules, recorded.read_anyway))
    }

    /// Read `Allow` and `Disallow` lines. Any other line says nothing here, and neither does a
    /// `Disallow` without a path, which closes nothing.
    #[must_use]
    pub fn read(text: &str, read_anyway: &[&str]) -> Self {
        let lines = text
            .lines()
            .filter_map(|line| {
                let (name, path) = line.trim().split_once(':')?;
                let allows = match name.trim().to_ascii_lowercase().as_str() {
                    "allow" => true,
                    "disallow" => false,
                    _ => return None,
                };
                let path = path.trim();
                (!path.is_empty()).then(|| (allows, path.to_owned()))
            })
            .collect();
        Self {
            lines,
            read_anyway: read_anyway.iter().map(|path| (*path).to_owned()).collect(),
        }
    }

    /// Whether `target`, a path and its query as they are sent, may be read.
    #[must_use]
    pub fn permit(&self, target: &str) -> bool {
        if self
            .read_anyway
            .iter()
            .any(|path| target.starts_with(path.as_str()))
        {
            return true;
        }
        self.lines
            .iter()
            .filter(|(_, pattern)| matches(pattern, target))
            // The longest decides; of two equally long, the one that allows.
            .max_by_key(|(allows, pattern)| (pattern.len(), *allows))
            .is_none_or(|(allows, _)| *allows)
    }
}

/// Whether `target` begins as `pattern` says.
fn matches(pattern: &str, target: &str) -> bool {
    let (pattern, to_the_end) = pattern
        .strip_suffix('$')
        .map_or((pattern, false), |pattern| (pattern, true));
    let mut pieces = pattern.split('*');
    let Some(mut rest) = pieces.next().and_then(|first| target.strip_prefix(first)) else {
        return false;
    };
    let pieces: Vec<&str> = pieces.collect();
    let Some((last, middle)) = pieces.split_last() else {
        return !to_the_end || rest.is_empty();
    };
    // Each piece at its first place leaves the most text for those after it.
    for piece in middle {
        let Some((_, after)) = rest.split_once(piece) else {
            return false;
        };
        rest = after;
    }
    if to_the_end {
        rest.ends_with(last)
    } else {
        rest.contains(last)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// The relay asks no site whose robots file nobody has read, and keeps no rules for a
    /// site it does not ask.
    #[test]
    fn every_site_has_its_rules_and_every_rule_its_site() {
        let recorded: Vec<&str> = RECORDED.iter().map(|site| site.host).collect();
        assert_eq!(recorded, tn_http::relay::relayed_hosts());
        for site in RECORDED {
            assert!(site.read_on.starts_with("2027-"), "{}", site.host);
            assert_eq!(
                site.answer.starts_with("a robots file (200)"),
                !site.rules.is_empty(),
                "{}",
                site.host
            );
        }
    }

    #[test]
    fn what_the_programs_read_is_open_and_what_the_sites_close_is_not() {
        for (host, target, open) in [
            ("www.ins.tn", "/sites/default/files-ftp3/files/a.xlsx", true),
            ("www.ins.tn", "/publication?page=2", true),
            ("www.ins.tn", "/search/node?keys=a", false),
            ("www.ins.tn", "/core/misc/drupal.js?v=1", true),
            ("www.ins.tn", "/core/install.php", false),
            ("www.finances.gov.tn", "/fr/les-indicateurs/budget", true),
            ("www.finances.gov.tn", "/search?keys=a", false),
            ("www.finances.gov.tn", "/fr/media/oembed?url=a", false),
            (
                "catalog.data.gov.tn",
                "/api/3/action/package_search?q=eau",
                true,
            ),
            (
                "catalog.data.gov.tn",
                "/fr/dataset/a/resource/b/download/c.csv",
                true,
            ),
            ("catalog.data.gov.tn", "/fr/dataset?q=eau", false),
            ("catalog.data.gov.tn", "/user/edit", false),
            ("catalog.agridata.tn", "/dataset/barrages/history", false),
            (
                "www.openculture.gov.tn",
                "/fr/dataset/musees/history",
                false,
            ),
            ("www.openculture.gov.tn", "/api/3/action/status_show", false),
            ("www.openculture.gov.tn", "/catalog.jsonld?page=1", true),
            (
                "www.openculture.gov.tn",
                "/datastore/dump/a?format=json&limit=1",
                true,
            ),
            ("www.marchespublics.gov.tn", "/anything", true),
            ("dataportal.ins.tn", "/WebApi/GetData", true),
        ] {
            assert_eq!(
                Rules::of(host).unwrap().permit(target),
                open,
                "{host}{target}"
            );
        }
        assert!(Rules::of("www.bct.gov.tn").is_none());
    }

    /// The examples of RFC 9309, section 2.2.3 and 5.
    #[test]
    fn patterns_match_as_the_standard_says() {
        for (pattern, target, matched) in [
            ("/", "/a", true),
            ("/a", "/a/b", true),
            ("/a", "/b/a", false),
            ("/*.gif", "/images/a.gif", true),
            ("/*.gif$", "/images/a.gif?size=1", false),
            ("/*.gif$", "/images/a.gif.gif", true),
            (
                "/path/file-with-a-*.html",
                "/path/file-with-a-star.html",
                true,
            ),
            ("/a$", "/a", true),
            ("/a$", "/ab", false),
            ("/a*b*c", "/a1b2b3c", true),
            ("/a*b*c$", "/a1b2c3", false),
            ("/*", "/", true),
            ("/a*", "/a", true),
        ] {
            assert_eq!(matches(pattern, target), matched, "{pattern} on {target}");
        }
        let rules = Rules::read("Allow: /p\nDisallow: /\nDisallow:\nCrawl-delay: 10", &[]);
        assert!(rules.permit("/page") && !rules.permit("/other"));
        let tie = Rules::read("Disallow: /a\nAllow: /a", &[]);
        assert!(tie.permit("/a"));
        assert!(Rules::default().permit("/anything"));
    }
}
