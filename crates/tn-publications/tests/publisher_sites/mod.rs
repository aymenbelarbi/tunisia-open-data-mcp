//! A local copy of the publishers' sites, from recorded pages and files.

#![allow(dead_code, unreachable_pub)]

use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tn_mcp_common::ToolFailure;
use tn_publications::{PublicationsMcpServer, Publisher, PublisherClient};

pub const DECEMBER_2025: &str = "/sites/default/files/2026-02/R%C3%A9sultats%20provisoires%20de\
%20l%27ex%C3%A9cution%20du%20Budget%20%C3%A0%20fin%20D%C3%A9cembre%202025.pdf";

/// The path of a page of the ministry's list of documents, counted from 0.
pub fn list(number: usize) -> String {
    let first = "/fr/telechargement?field_secteur_et_domaines_target_id=75";
    match number {
        0 => first.to_owned(),
        _ => format!("{first}&page={number}"),
    }
}

pub const SYNTHESE: &str =
    "/fr/les-indicateurs/synthese-des-resultats-des-finances-publiques-budget-de-letat";
pub const RESSOURCES: &str = "/fr/les-indicateurs/ressources";
pub const DEPENSES: &str = "/fr/les-indicateurs/depenses";
pub const USER: &str = "/sites/default/files/users/user93/";

/// The energy ministry's page of reports, and its newest report.
pub const ENERGY_PAGE: &str = "/fr/tc/publications/";
pub const OCTOBER_2026: &str =
    "/fileadmin/docs-u1/Conjoncture_%C3%A9nerg%C3%A9tique__octobre_2026.pdf";

/// Three of its yearly balances.
pub const BALANCE_2025: &str = "/fileadmin/docs-u1/Bilan_National_de_l_Energie_2025.pdf";
pub const BALANCE_2021: &str =
    "/fileadmin/docs-u1/Bilan_National_de_l_Energie_2021___V_10-2023_.pdf";
pub const BALANCE_2010: &str = "/fileadmin/docs-u1/Bilan_National_de_2010.pdf";

/// A page of the observatory's list of wholesale prices, counted from 1 as the site does.
pub fn prices_list(number: usize) -> String {
    format!("/Marche-de-gros-bir-el-kasaa/fr/62?limit=100&page={number}")
}

/// Its newest file, and two that a page links.
pub const JULY_2026: &str = "/uploads/1785832234_ae8a0db03f6b114c96cc.html";
pub const JULY_2025: &str = "/uploads/rapp-7_2025.html";
pub const OCTOBER_2024: &str = "/uploads/mercurial/rapp_10_2024.html";

/// A recording of the finance ministry.
pub fn recorded(name: &str) -> Vec<u8> {
    recorded_of("finances", name)
}

pub fn recorded_of(publisher: &str, name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/publications")
        .join(publisher)
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The publishers' pages and files, and every path that was asked for.
#[derive(Clone)]
pub struct Site {
    pub files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    pub asked: Arc<Mutex<Vec<String>>>,
    pub addr: std::net::SocketAddr,
}

impl Site {
    pub fn start() -> Self {
        let mut files = HashMap::new();
        for (path, name) in [
            (SYNTHESE.to_owned(), "page-synthese-2026-12-28.html"),
            (RESSOURCES.to_owned(), "page-ressources-2026-12-28.html"),
            (DEPENSES.to_owned(), "page-depenses-2026-12-28.html"),
            (
                format!("{USER}indicateurs%20des%20fin%20pub%20LF2026.xls"),
                "indicateurs-2026-09-01.xls",
            ),
            (
                format!("{USER}S%C3%A9rie%20Recettes_fiscales_fr.xls"),
                "recettes-fiscales-2026-07-31.xls",
            ),
            (
                format!("{USER}S%C3%A9rie%20Recettes_non_fiscales.xls"),
                "recettes-non-fiscales-2026-07-31.xls",
            ),
            (
                format!("{USER}S%C3%A9rie%20ressources_emprunts_fr.xls"),
                "emprunts-2026-07-31.xls",
            ),
            (
                format!("{USER}S%C3%A9rie%20repartition_economique_des_depenses_fr_LF2026.xls"),
                "depenses-2026-08-04.xls",
            ),
            (
                format!("{USER}S%C3%A9rie%20service%20de%20la%20dette%20publique.xls"),
                "service-dette-2026-07-31.xls",
            ),
        ] {
            files.insert(path, recorded(name));
        }
        for number in [0, 1, 2, 18] {
            files.insert(
                list(number),
                recorded(&format!("list-2026-12-28-page-{number}.html")),
            );
        }
        files.insert(DECEMBER_2025.to_owned(), recorded("bulletin-2025-12.pdf"));
        for (path, name) in [
            (ENERGY_PAGE, "page-publications-2026-12-28.html"),
            (OCTOBER_2026, "conjoncture-2026-10.pdf"),
            (BALANCE_2025, "bilan-2025.pdf"),
            (BALANCE_2021, "bilan-2021.pdf"),
            (BALANCE_2010, "bilan-2010.pdf"),
        ] {
            files.insert(path.to_owned(), recorded_of("energiemines", name));
        }
        for (path, name) in [
            (prices_list(1).as_str(), "prix-2026-12-28-page-1.html"),
            (prices_list(2).as_str(), "prix-2026-12-28-page-2.html"),
            ("/post/fr/54816", "prix-page-2024-10.html"),
            ("/post/fr/54807", "prix-page-2025-07.html"),
            ("/post/fr/54818", "prix-page-2024-08.html"),
            (JULY_2026, "bir-el-kassaa-2026-07.html"),
            (OCTOBER_2024, "bir-el-kassaa-2024-10.html"),
            // Another month than its page says, on purpose.
            (JULY_2025, "bir-el-kassaa-2026-04.html"),
        ] {
            files.insert(path.to_owned(), recorded_of("onagri", name));
        }
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let site = Self {
            files: Arc::new(Mutex::new(files)),
            asked: Arc::default(),
            addr: listener.local_addr().expect("addr"),
        };
        let serving = site.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut buf = [0_u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
                serving.asked.lock().unwrap().push(path.clone());
                let body = serving.files.lock().unwrap().get(&path).cloned();
                // A whole answer, for a status of its own.
                if let Some(whole) = body.as_ref().filter(|b| b.starts_with(b"HTTP/1.1 ")) {
                    let _ = stream.write_all(whole);
                    continue;
                }
                let (line, kind, body) = match body {
                    Some(b) if path.contains(".xls") => ("200 OK", "application/vnd.ms-excel", b),
                    Some(b) if path.ends_with(".pdf") => ("200 OK", "application/pdf", b),
                    Some(b) => ("200 OK", "text/html; charset=utf-8", b),
                    None => ("503 Service Unavailable", "text/plain", b"down".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 {line}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
                     Connection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        site
    }

    pub fn client(&self, publisher: Publisher) -> PublisherClient {
        let http = tn_http::PortalClient::with_profile(
            tn_http::TlsProfile::PlaintextHttp,
            tn_http::HostAllowlist::from_hosts([self.addr.to_string()]),
            tn_http::PortalClientConfig {
                retry: tn_http::RetryPolicy::none(),
                refuse_plaintext: false,
                requests_per_second: 1_000,
                burst: 1_000,
                ..tn_http::PortalClientConfig::default()
            },
        )
        .expect("client");
        let base = url::Url::parse(&format!("http://{}/", self.addr)).expect("url");
        PublisherClient::over(publisher, http, base)
    }

    pub fn server(&self) -> PublicationsMcpServer {
        PublicationsMcpServer::over(Publisher::ALL.map(|publisher| self.client(publisher)))
    }

    pub fn asked(&self) -> usize {
        self.asked.lock().unwrap().len()
    }

    pub fn put(&self, path: &str, body: Vec<u8>) {
        self.files.lock().unwrap().insert(path.to_owned(), body);
    }

    pub fn go_dark(&self) {
        self.files.lock().unwrap().clear();
    }
}

/// The most requests `tool` may cause, from the table every server is held to.
pub fn ceiling(tool: &str) -> usize {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/conformance/golden/request-ceilings.txt");
    let line = format!("tn-publications-mcp {tool} single-entity ");
    std::fs::read_to_string(path)
        .expect("the golden table")
        .lines()
        .find_map(|l| l.strip_prefix(&line)?.split(' ').next()?.parse().ok())
        .unwrap_or_else(|| panic!("no ceiling for {tool}"))
}

/// Everything a failure tells the model, as one text.
pub fn said(failure: &ToolFailure) -> String {
    format!(
        "{} {}",
        failure.message(),
        failure.suggestion().unwrap_or_default()
    )
}
