//! A page to ask of every publisher of files, for the weekly check of their certificates.
//!
//! Kept apart from that check so that `tests/publisher_pages.rs` holds the list to the allowlist
//! in the ordinary test run. Held only by the check itself, a publisher added without a page went
//! unseen until the next weekly run (2027-01-02).

/// One page each: the address, and words the page must hold.
pub(crate) const PAGES: &[(&str, &str, &str)] = &[
    (
        "www.finances.gov.tn",
        "/fr/les-indicateurs/ressources",
        "Recettes_fiscales",
    ),
    (
        "www.energiemines.gov.tn",
        "/fr/tc/publications/",
        "Conjoncture",
    ),
    (
        "www.onagri.nat.tn",
        "/Marche-de-gros-bir-el-kasaa/fr/62?limit=100&page=1",
        "Mercuriale",
    ),
    (
        "www.bct.gov.tn",
        "/bct/siteprod/tableau_statistique_q.jsp?params=PL203130",
        "Cours quotidiens",
    ),
    (
        "www.marchespublics.gov.tn",
        "/fr/appels-doffres",
        "Appels d",
    ),
    (
        "www.ins.tn",
        "/sites/default/files-ftp3/files/commerce_exterieur/data/annee.csv",
        "2026",
    ),
    (
        "ec.europa.eu",
        "/eurostat/api/comext/dissemination/statistics/1.0/data/DS-045409?freq=M&reporter=ES&partner=TN&product=1509&flow=1&indicators=VALUE_IN_EUROS&time=2026-01",
        "Tunisia",
    ),
    (
        "comtradeapi.un.org",
        "/files/v1/app/reference/Reporters.json",
        "Spain",
    ),
    (
        "www.watchwater.tn",
        "/fr/blog/publications/?page=1",
        "news-item",
    ),
];
