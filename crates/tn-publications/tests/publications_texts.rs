//! Finance laws, half-yearly reports and debt brochures as text, against a local copy of the
//! finance ministry's site (#578).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod publisher_sites;

use lopdf::dictionary;
use publisher_sites::{Site, ceiling, recorded, said};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_mcp_common::{Caveat, ResultEnvelope, ToolErrorKind, ToolFailure};
use tn_publications::{
    Entry, HowOften, Kind, ListIssuesArgs, PublicationFetchArgs, PublicationIssues,
    PublicationSearchArgs, PublicationText, PublicationsMcpServer, ReadTableArgs, ReadTextArgs,
    issues_of,
};

const LAWS: &str = "finances/finance-laws";
const REPORTS: &str = "finances/budget-reports";
const BROCHURES: &str = "finances/debt-brochures";
const LAW_2027: &str = "/sites/default/files/2026-12/LF2027_compressed.pdf";

/// A page of one of the ministry's lists, counted from 0.
fn list(theme: u8, number: usize) -> String {
    let first = format!("/fr/telechargement?field_secteur_et_domaines_target_id={theme}");
    match number {
        0 => first,
        _ => format!("{first}&page={number}"),
    }
}

/// The ministry's site with the recorded pages of its lists of laws and of debt documents. Of the
/// eleven pages of laws, three are recorded; the others stand here with other documents.
fn site() -> Site {
    let site = Site::start();
    for number in 0..11 {
        let page = match number {
            0 | 3 | 10 => recorded(&format!("laws-2026-12-28-page-{number}.html")),
            _ => {
                let entries: String = (0..10)
                    .map(|n| entry("Budget Citoyen 2015", &format!("/files/{number}-{n}.pdf")))
                    .collect();
                let last = "<li class=\"pager__item\"><a href=\"?page=10\">Fin</a></li>";
                format!("<ul>{entries}{last}</ul>").into_bytes()
            }
        };
        site.put(&list(80, number), page);
    }
    site.put(&list(76, 0), recorded("debt-2026-12-28-page-0.html"));
    site.put(LAW_2027, recorded("loi-2027-pages-1-4.pdf"));
    site
}

fn entry(title: &str, file: &str) -> String {
    format!(
        "<li><div class=\"wrpDocList\"><div class=\"ttr\">{title}</div>\
         <a href=\"{file}\">T</a></div></li>"
    )
}

/// A list of one page with these documents.
fn alone(site: &Site, theme: u8, documents: &[(&str, &str)]) {
    let entries: String = documents
        .iter()
        .map(|(title, file)| entry(title, file))
        .collect();
    site.put(&list(theme, 0), format!("<ul>{entries}</ul>").into_bytes());
}

fn args(publication: &str, issue: Option<&str>) -> ReadTextArgs {
    ReadTextArgs {
        publication: publication.to_owned(),
        issue: issue.map(str::to_owned),
        find: None,
        from_page: None,
        pages: None,
    }
}

fn finding(words: &str) -> ReadTextArgs {
    ReadTextArgs {
        find: Some(words.to_owned()),
        ..args(LAWS, Some("2027"))
    }
}

async fn read(
    server: &PublicationsMcpServer,
    args: ReadTextArgs,
) -> Result<ResultEnvelope<PublicationText>, ToolFailure> {
    server
        .read_publication_text(Parameters(args))
        .await
        .map(|Json(envelope)| envelope)
}

async fn listed(
    server: &PublicationsMcpServer,
    publication: &str,
    year: Option<u16>,
    limit: Option<u32>,
) -> PublicationIssues {
    server
        .list_publication_issues(Parameters(ListIssuesArgs {
            publication: publication.to_owned(),
            year,
            limit,
            offset: None,
        }))
        .await
        .expect("listed")
        .0
        .data
}

fn single_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Ten lines of page 4 of the finance law of 2027, typed from an image of the page.
const TYPED: [&str; 10] = [
    "2- دعم الاندماج الاقتصادي للفئات الضعيفة ومحدودة الدخل",
    "مساندة الفئات محدودة الدخل",
    "الفصل 18 ـ يحدث خط تمويل بمبلغ 20 مليون دينار على موارد الصندوق الوطني للتشغيل لفائدة الفئات \
     الضعيفة ومحدودة الدخل",
    "يخصص لإسناد قروض دون فائدة لا تتجاوز 10 آلاف دينار للقرض الواحد لتمويل أنشطة في كافة المجالات \
     الاقتصادية وذلك خلال الفترة",
    "الممتدة من 1 جانفي 2027 إلى 31 ديسمبر 2027 ويتم تسديدها على مدة أقصاها 6 سنوات منها سنة إمهال",
    "كما يواصل المنتفعون ببرنامج الأمان الاجتماعي ممن تحصلوا على قروض في إطار هذا الخط التمتع \
     بالامتيازات التي يمنحها البرنامج",
    "لمدة سنتين من تاريخ إحداث المشروع ودخوله طور النشاط.",
    "يعهد التصرف في خط التمويل المذكور إلى البنك التونسي للتضامن بمقتضى اتفاقية تبرم للغرض مع \
     الوزارة المكلفة بالمالية والوزارة",
    "تعزيز الاندماج الاقتصادي والاجتماعي للأشخاص ذوي الإعاقة",
    "تمويل المؤسسات الاقتصادية بالجهات الأقل تنمية",
];

#[tokio::test]
async fn the_law_of_2027_reads_as_it_is_printed() {
    let site = site();
    let answer = read(
        &site.server(),
        ReadTextArgs {
            from_page: Some(4),
            ..args(LAWS, Some("2027"))
        },
    )
    .await
    .expect("read");
    let law = &answer.data;
    assert_eq!((law.issue.issue.as_str(), law.total_pages), ("2027", 4));
    assert_eq!((law.returned, law.next_page), (1, None));
    assert_eq!(law.pages[0].number, 4);
    let page = single_spaces(&law.pages[0].text);
    for line in TYPED {
        assert!(page.contains(line), "`{line}` is not in\n{page}");
    }
    let source = answer.source.url.as_deref().unwrap();
    assert!(source.ends_with("LF2027_compressed.pdf#page=4"), "{source}");
    assert!(
        answer
            .caveats
            .iter()
            .any(|c| matches!(c, Caveat::TransformedText { .. })),
        "{:?}",
        answer.caveats
    );
}

/// One question, one call, two requests; the next pages ask for nothing.
#[tokio::test]
async fn the_pages_of_the_newest_law_follow_each_other() {
    let site = site();
    let server = site.server();
    let first = read(&server, args(LAWS, None)).await.expect("read").data;
    assert_eq!(first.issue.issue, "2027");
    assert_eq!(
        (
            first.issue.period_start.as_str(),
            first.issue.period_end.as_str()
        ),
        ("2027-01-01", "2027-12-31")
    );
    let numbers: Vec<u32> = first.pages.iter().map(|page| page.number).collect();
    assert_eq!((numbers, first.next_page), (vec![1, 2, 3], Some(4)));
    assert!(first.pages[0].text.contains("قانون عدد 22 لسنة 2026"));
    assert_eq!(site.asked(), 2, "the list and the file");
    assert!(2 <= ceiling("read_publication_text"));

    let next = ReadTextArgs {
        from_page: first.next_page,
        ..args(LAWS, None)
    };
    assert_eq!(read(&server, next).await.unwrap().data.returned, 1);
    let past = ReadTextArgs {
        from_page: Some(5),
        ..args(LAWS, None)
    };
    let failure = read(&server, past).await.unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
    assert!(said(&failure).contains("has 4 pages"), "{failure:?}");
    assert_eq!(site.asked(), 2);
}

/// Every title of the three lists, with the issue a Python program reads in it.
#[test]
fn every_title_has_the_issue_the_second_reader_gives() {
    let titles = String::from_utf8(recorded("../second-reader-documents.tsv")).unwrap();
    let (mut read, mut named) = (0, 0);
    for line in titles.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split('\t').collect();
        let kind = match fields[0] {
            "law" => Kind::FinanceLaw,
            "report" => Kind::HalfYearReport,
            "brochure" => Kind::DebtBrochure,
            other => panic!("{other}"),
        };
        let issues = issues_of(
            kind,
            &[Entry {
                title: fields[1].to_owned(),
                url: url::Url::parse("https://www.finances.gov.tn/a.pdf").unwrap(),
            }],
        );
        let found = issues.first().map_or_else(Default::default, |issue| {
            (
                issue.id.clone(),
                issue.period.start()[..7].to_owned(),
                issue.period.end()[..7].to_owned(),
            )
        });
        let expected = (
            fields[2].to_owned(),
            fields[3].to_owned(),
            fields[4].to_owned(),
        );
        assert_eq!(found, expected, "{}", fields[1]);
        read += 1;
        named += usize::from(!fields[2].is_empty());
    }
    assert_eq!((read, named), (261, 135));
}

/// The drafts, reports and circulars of the same list are other documents.
#[tokio::test]
async fn a_year_lists_its_law_and_the_one_that_amends_it() {
    let site = site();
    let server = site.server();
    let newest = listed(&server, LAWS, None, None).await;
    let ids: Vec<&str> = newest.issues.iter().map(|i| i.issue.as_str()).collect();
    assert_eq!(ids[..3], ["2027", "2026", "2025"]);
    assert!(newest.issues.iter().all(|issue| !issue.read_as_tables));

    let of_2021 = listed(&server, LAWS, Some(2021), None).await;
    let ids: Vec<&str> = of_2021.issues.iter().map(|i| i.issue.as_str()).collect();
    assert_eq!((ids, of_2021.total), (vec!["2021-amending"], Some(1)));
    assert_eq!(site.asked(), 11, "every page once");
}

/// The 2027 law stood on the list twice in December 2026.
#[tokio::test]
async fn two_uploads_with_one_title_are_one_law_with_two_addresses() {
    let site = site();
    let title = "Loi des finances pour l'année 2027 (Ar)";
    alone(
        &site,
        80,
        &[
            (title, LAW_2027),
            (title, "/files/copy.pdf"),
            ("Loi des finances 2017", "/files/2017.pdf"),
        ],
    );
    let server = site.server();
    let laws = listed(&server, LAWS, None, None).await;
    assert_eq!((laws.returned, laws.total), (2, Some(2)));
    assert!(laws.issues[0].file.ends_with("LF2027_compressed.pdf"));
    assert_eq!(laws.issues[0].also_at.len(), 1);
    assert!(laws.issues[0].also_at[0].ends_with("/files/copy.pdf"));
    assert!(laws.issues.iter().all(|issue| !issue.replaced));
}

#[tokio::test]
async fn a_law_that_is_not_there_is_refused_with_those_that_are() {
    let site = site();
    let server = site.server();
    let later = read(&server, args(LAWS, Some("2028"))).await.unwrap_err();
    assert_eq!(later.kind(), ToolErrorKind::NotFound);
    let told = said(&later);
    assert!(
        told.contains("no finance law for 2028") && told.contains("newest is for 2027"),
        "{told}"
    );
    assert_eq!(
        site.asked(),
        1,
        "what is not out yet stands on no later page"
    );

    let other = read(&server, args(LAWS, Some("2021"))).await.unwrap_err();
    let told = said(&other);
    assert!(told.contains("Of 2021 it has: 2021-amending."), "{told}");

    for wrong in ["2027-01", "next year", "2027-draft", "-amending"] {
        let failure = read(&server, args(LAWS, Some(wrong))).await.unwrap_err();
        assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments, "{wrong}");
        assert!(said(&failure).contains("2021-amending"), "{failure:?}");
    }
}

/// A brochure is read, and says that no later one was published.
#[tokio::test]
async fn a_brochure_says_that_it_is_an_old_one() {
    let site = site();
    let brochures = listed(&site.server(), BROCHURES, None, Some(1)).await;
    let newest = &brochures.issues[0];
    assert_eq!(newest.issue, "2021-12");
    let path = url::Url::parse(&newest.file).unwrap().path().to_owned();
    site.put(&path, recorded("brochure-2021-12-page-2.pdf"));
    let answer = read(&site.server(), args(BROCHURES, None))
        .await
        .unwrap()
        .data;
    assert_eq!(answer.issue.issue, "2021-12");
    assert!(
        answer.pages[0].text.contains("103679,4"),
        "{}",
        answer.pages[0].text
    );
    assert!(answer.note.unwrap().contains("December 2021"));
}

/// The half-yearly reports stand among the monthly bulletins.
#[tokio::test]
async fn the_reports_are_found_among_the_bulletins() {
    let site = Site::start();
    for number in 0..3 {
        let page = recorded(&format!("list-2026-12-28-page-{number}.html"));
        site.put(&list(75, number), page);
    }
    let reports = listed(&site.server(), REPORTS, None, Some(2)).await;
    let seen: Vec<(&str, &str)> = reports
        .issues
        .iter()
        .map(|issue| (issue.issue.as_str(), issue.period_start.as_str()))
        .collect();
    assert_eq!(seen, [("2024-12", "2024-01-01"), ("2024-06", "2024-01-01")]);
    assert!(
        site.asked
            .lock()
            .unwrap()
            .iter()
            .all(|path| path.contains("target_id=75"))
    );
}

/// The place of an article or a subject in a law of 100 pages is found by the server, not by
/// reading them all.
#[tokio::test]
async fn words_are_found_on_their_pages() {
    let site = site();
    let server = site.server();
    // An article by its number: 18 stands elsewhere too, the article only on page 4.
    for (words, on) in [
        ("الفصل 18", vec![4]),
        ("الفصل 7", vec![2]),
        // A subject, in another spelling and without the article of the noun.
        ("ذوي الاعاقه", vec![4]),
        // Words that stand apart.
        ("قروض الإعاقة", vec![4]),
        ("عجز الميزانية", vec![2]),
    ] {
        let answer = read(&server, finding(words)).await.expect(words);
        let shown: Vec<u32> = answer.data.pages.iter().map(|page| page.number).collect();
        assert_eq!(
            (answer.data.found_on, shown),
            (Some(on.clone()), on.clone()),
            "{words}"
        );
        assert_eq!(answer.data.next_page, None);
        let source = answer.source.url.unwrap();
        assert!(source.ends_with(&format!("#page={}", on[0])), "{source}");
    }
    assert_eq!(site.asked(), 2);
}

#[tokio::test]
async fn the_pages_that_have_the_words_follow_each_other() {
    let site = site();
    let server = site.server();
    let one = |from_page| ReadTextArgs {
        pages: Some(1),
        from_page,
        ..finding("دينار")
    };
    let first = read(&server, one(None)).await.unwrap().data;
    assert_eq!(first.found_on, Some(vec![1, 2, 3, 4]));
    assert_eq!((first.pages[0].number, first.next_page), (1, Some(2)));
    let last = read(&server, one(Some(4))).await.unwrap().data;
    assert_eq!((last.pages[0].number, last.next_page), (4, None));
    // Without words, nothing is said of a search.
    let plain = read(&server, args(LAWS, None)).await.unwrap().data;
    assert_eq!(plain.found_on, None);
}

/// The law is in Arabic. Words in another language are the usual reason for finding nothing.
#[tokio::test]
async fn words_that_are_not_there_are_said_not_to_be() {
    let site = site();
    let failure = read(&site.server(), finding("personnes handicapées"))
        .await
        .unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::NotFound);
    let told = said(&failure);
    assert!(
        told.contains("4 pages") && told.contains("Arabic"),
        "{told}"
    );
    // Arabic words that are not there: another word may be.
    let failure = read(&site.server(), finding("الطاقة الشمسية"))
        .await
        .unwrap_err();
    let told = said(&failure);
    assert!(
        told.contains("another word") && !told.contains("Arabic"),
        "{told}"
    );
    let past = ReadTextArgs {
        from_page: Some(3),
        ..finding("الفصل 7")
    };
    let failure = read(&site.server(), past).await.unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::NotFound);
    assert!(said(&failure).contains("page 2"), "{failure:?}");
}

/// A document that is only pictures has no text, and an empty answer would hide that.
#[tokio::test]
async fn a_scanned_document_is_refused_as_having_no_text() {
    let site = site();
    let mut pdf = lopdf::Document::with_version("1.5");
    let pages = pdf.new_object_id();
    let kids: Vec<lopdf::Object> = (0..3)
        .map(|_| {
            let page = dictionary! {
                "Type" => "Page", "Parent" => pages,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            };
            pdf.add_object(page).into()
        })
        .collect();
    let tree = dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => 3 };
    pdf.objects.insert(pages, lopdf::Object::Dictionary(tree));
    let catalog = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    pdf.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    pdf.save_to(&mut bytes).unwrap();
    site.put(LAW_2027, bytes);
    let server = site.server();
    let failure = read(&server, args(LAWS, None)).await.unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
    let told = said(&failure);
    assert!(
        told.contains("text") && told.contains("LF2027_compressed.pdf"),
        "{told}"
    );
    let asked = site.asked();
    read(&server, args(LAWS, None)).await.unwrap_err();
    assert_eq!(site.asked(), asked, "the refusal is remembered");
}

#[tokio::test]
async fn each_tool_sends_to_the_one_that_reads_the_publication() {
    let site = site();
    let server = site.server();
    let table = server
        .read_publication_table(Parameters(ReadTableArgs {
            publication: LAWS.to_owned(),
            issue: None,
            table: None,
            first_year: None,
            find: None,
            limit: None,
            offset: None,
        }))
        .await
        .map(|_| ())
        .unwrap_err();
    assert!(said(&table).contains("read_publication_text"), "{table:?}");
    let text = read(&server, args("finances/tax-revenue", None))
        .await
        .unwrap_err();
    assert!(said(&text).contains("read_publication_table"), "{text:?}");
    assert_eq!(site.asked(), 0);

    let list = server.list_publications().await.unwrap().0.data;
    for publication in &list.publications {
        let id = publication.publication.as_str();
        let of_files = id.starts_with("ins/census") || id.starts_with("ins/household");
        let of_posts = id == "watchwater/monthly-alerts";
        let tool = if of_files || of_posts || [LAWS, REPORTS, BROCHURES].contains(&id) {
            "read_publication_text"
        } else if publication.publication.starts_with("marchespublics/") {
            "search_public_procurement"
        } else if id.ends_with("/trade") {
            "get_foreign_trade"
        } else {
            "read_publication_table"
        };
        assert_eq!(publication.read_with, tool, "{}", publication.publication);
    }
    let often = |id: &str| {
        let found = list.publications.iter().find(|p| p.publication == id);
        found.unwrap().how_often
    };
    assert_eq!(often(LAWS), HowOften::Yearly);
    assert_eq!(often(REPORTS), HowOften::HalfYearly);
    assert_eq!(often(BROCHURES), HowOften::Monthly);
}

/// A monthly bulletin can be read as text too: it is what is left when a table is refused.
#[tokio::test]
async fn a_page_of_a_bulletin_is_read_as_text() {
    let site = site();
    let page = ReadTextArgs {
        from_page: Some(5),
        pages: Some(1),
        ..args("finances/monthly-budget", Some("2025-12"))
    };
    let bulletin = read(&site.server(), page).await.unwrap().data;
    assert_eq!(bulletin.issue.issue, "2025-12");
    assert!(bulletin.issue.read_as_tables);
    assert!(
        bulletin.pages[0].text.contains("49 699,2"),
        "{}",
        bulletin.pages[0].text
    );
}

#[tokio::test]
async fn search_finds_the_texts_and_fetch_reads_the_newest() {
    let site = site();
    let server = site.server();
    for (query, publication) in [
        ("finance law", "finance-laws"),
        ("loi de finances", "finance-laws"),
        ("قانون المالية", "finance-laws"),
        ("half-yearly report", "budget-reports"),
        ("rapport semestriel", "budget-reports"),
        ("التقرير نصف السنوي", "budget-reports"),
        ("debt brochure", "debt-brochures"),
        ("brochure de la dette", "debt-brochures"),
        ("نشرية الدين حسب العملات", "debt-brochures"),
    ] {
        let asked = PublicationSearchArgs {
            query: query.to_owned(),
        };
        let hits = server.search(Parameters(asked)).await.unwrap().0;
        let expected = format!("finances:sheet:{publication}");
        assert_eq!(hits.results[0].id, expected, "{query}");
    }
    assert_eq!(site.asked(), 0);
    let id = "finances:sheet:finance-laws".to_owned();
    let law = server
        .fetch(Parameters(PublicationFetchArgs { id }))
        .await
        .unwrap()
        .0;
    assert!(law.text.contains("[page 1]") && law.text.contains("[page 4]"));
    assert!(law.text.contains("قانون عدد 22 لسنة 2026"), "{}", law.text);
    assert_eq!(site.asked(), 2);
    assert!(2 <= ceiling("fetch"));
}

/// What `tests/assistant-questions/questions.json` expects of the law of 2027 is printed on its
/// recorded pages (#579).
#[tokio::test]
async fn the_questions_about_a_law_expect_what_it_prints() {
    let server = site().server();
    let asked = ReadTextArgs {
        pages: Some(4),
        ..args(LAWS, Some("2027"))
    };
    let law = read(&server, asked).await.expect("read").data;
    let text: String = law.pages.iter().map(|page| page.text.as_str()).collect();
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/assistant-questions/questions.json");
    let file: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut checked = 0;
    for question in file["questions"].as_array().unwrap() {
        if question["group"] != "law" {
            continue;
        }
        assert_eq!(question["publication"], LAWS, "{}", question["id"]);
        for printed in question["printed"].as_array().unwrap() {
            let printed = printed.as_str().unwrap();
            assert!(text.contains(printed), "{}: {printed}", question["id"]);
            checked += 1;
        }
    }
    assert_eq!(checked, 10);
}
