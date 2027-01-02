# Changelog

Each change is one line under its kind and names its issue or audit finding. A migration note
(`### Breaking` or `### Deprecated`) keeps its own section. Until 2026-12-21 entries ran to several
paragraphs; that text is in this file's history: `git show 9c06582:CHANGELOG.md`.

Version 1.0.0 is the first release made for the public. The versions below it were renumbered on
2026-12-21: [How the versions were renumbered](#how-the-versions-were-renumbered) gives the
number each one carried before.

![A timeline from 21 December 2026 to 1 January 2027. 21 December: version 1.0.0, the first for the public. 22 December: versions 1.1.0 to 1.3.0, closer to the protocol's text. 23 December: version 1.4.0, sessions and OAuth. 28 December: versions 1.5.0 to 1.7.0, the budget, finance laws and energy. 1 January: version 1.9.0, rain, food prices, the Central Bank, tenders, trade, the census, water cuts and humanitarian data.](docs/assets/diagrams/versions-since-first.svg)

## Unreleased

### Added

- Guides to host a server, each from an empty account to a question answered over HTTPS: Docker Compose, Oracle's free ARM machine, Google Cloud Run, AWS Lambda, Modal, Render, Oracle Kubernetes Engine, K3s, MicroK8s and Talos, with a page that compares them, one on hosting at home and one on Cloudflare Tunnel. `examples/deploy/` has the files. Each guide says what was run and what was not: no cloud provider's account was used.
- `scripts/build-image.sh` builds the container image for x86_64 and ARM from the source or from a release's archives, and refuses a program built for the other architecture. `scripts/test-image.py` starts the image and checks it, documents included. `scripts/check-deployment.py` checks a server that is online. No image is published.
- The website has a page of every source by publisher, Tunisian first, with the terms and the credit of each, the day it was last checked, and a table that finds the source for a subject: 17 Tunisian and 52 international (#780, #795).
- The website's home page lists the Tunisian sources by name and counts the international ones, and it, the examples and the install page present `tn-geo-mcp` with three recorded answers about a place, in three languages (#779, #781).
- The user guide says how to ask for the height, the rain or the ground of a place, and what "high", "medium" and "low" confidence mean (#765).
- 84 questions about places were put to a real assistant in English, French and Arabic. The page of results gives each question, the tool and the answer (#765, #678).
- `tn-geo-mcp`, a tenth program, holds the administrative map: the codes and names of the 24 governorates, 279 delegations and 2,082 sectors of the 2024 census, and the outlines of the delegations. `find_administrative_areas` finds a unit by name or code, `find_containing_areas` says which unit a point is in, and `list_geographic_layers` says whose data it is. For these it needs no network (#744 to #748).
- `find_geographic_features` of `tn-geo-mcp` lists places of one kind near a point, in a governorate or delegation, or by name: 19 kinds from 20 layers of ten publishers. National ones are schools, hill lakes, rainfall stations, cultural centres, libraries, oil and gas titles, and the city of Sousse's streets, facilities and zones; international ones are earthquakes, burnt areas, faults, shared aquifers and maritime zones. Every place names its source, and nothing is merged (#739, #748, #749).
- `read_grid_values` of `tn-geo-mcp` gives what a map holds at one point, from 19 maps of 15 publishers: three heights, the depth of the sea, land cover of each year since 2017, trees lost since 2001, vegetation by month, water seen from space, rain by month since 1981, evaporation, crop growth, soil, people, the magnetic field, and a study of the aquifer of Ras Jebel. It gives the number of one cell with its unit, file and date, and averages nothing. 272 numbers were compared with GDAL and all are equal (#751 to #757).
- `get_geographic_evidence` of `tn-geo-mcp` answers one of 59 questions about a place: it picks the source that fits best by written rules, reads a second one where that helps, and says whether they agree, how sure the answer is, what is missing and which sources were left out. It never averages two sources or fills a gap from another. `find_geographic_sources` shows the same choice without reading (#768 to #776).
- The change of the coast: how fast each kilometre of the shore moved from 2000 to 2025, for 3,782 places, by Digital Earth Africa. It is the twentieth kind of `find_geographic_features`, which also takes `to_date` now (#776).
- `find_administrative_areas` gives the population of 2024 of each unit (#773).
- Every tool of `tn-geo-mcp` that answers about one thing ends with `next_call`, a call that is ready to be made for the likely next question (#775).
- The design of the geography program, with four pictures, and a list of what Tunisian bodies hold that would improve five worked answers (#674, #776).
- A program abroad can ask a relay in Tunisia for a page of a Tunisian site that does not answer it: `TN_RELAY_URL` and a token. The site is always asked first, and the answer says `"route": "relay"`. Unset, nothing changes (#698, ADR-0039).
- `tn-relay`, the program that runs on the machine in Tunisia, with a runbook, a service unit and a proxy file. It reads 12 recorded sites for programs that hold a token, keeps their robots rules and stores nothing. It is built from source and is in no archive, and no public relay exists (#699).
- When neither the site nor a relay answers, the schools, hill lakes, rainfall stations, cultural centres and libraries come from a dated copy, and the answer says `"route": "copy"` and the day (#701).
- An answer read from a site without HTTPS says `"transport": "unencrypted"` under `source`, beside the caveat it had. A site that serves only plain HTTP can now be added by name, with its evidence; none is yet (#691).
- Every layer and grid of `tn-geo-mcp` is compared with its publisher every Monday. `list_geographic_layers` says when a layer was last found as it was (`checked_on`) and when a later check got no answer (`no_answer_on`) (#761).
- `scripts/check-routes.py` makes one call with every program and says by which way each answer came (#702).
- `list_geographic_layers` lists those 19 grids too, with the size of a cell, the unit of each number and the time it is about (#755).
- `find_cultural_sites` finds cultural centres and public libraries too: 2,028 rows in seven resources. Their names are in Arabic only (#738).
- A place tool says when several of the places it returns share one point, which is then that of a site or a town (#741).
- A place that lies more than 5 km outside the governorate its own file names is marked in the answer with the distance: 105 of the 7,701 places in the national files, such as a school of Zaghouan in the middle of Sousse (#741).
- One page says how whole and how old each map, grid and recorded table is, which errors are known, and what the tools do about them (#763).
- A report on every layer of places that was examined: what is read, what is not and why, and how many positions can be used (#737, #741).
- A name as the Ministry of Education writes it finds its delegation too, such as El Jem for the census's Eljem: 116 delegations have such a second spelling (#726, #727).
- The outlines were checked against 6,096 schools whose delegation the ministry names, and against the city of Sousse's own map. 94 % of the schools are in the delegation named. Where the city draws a border otherwise, `find_containing_areas` says so (#734).
- `DATA-NOTICES.txt` names the source and the terms of every table inside the programs. It is in each archive, bundle and container (#735).
- Ten decision records for geographic data and the way to it (ADR-0030 to ADR-0039), the evidence on 87 sources that are open to everyone, a page of questions for a lawyer, and a runbook for the recorded tables (#665 to #682).
- `scripts/probe-from-tunisia.py --ladder` says from which networks a site answers, and a runbook explains each outcome (#687).
- A record of which portals the weekly live run reached, which open routes the three catalogues leave, and what became of the sites that answered from nowhere, asked three times (#689, #690, #692).
- Every Monday, a job asks from Tunis, from France and from GitHub's network which of 26 Tunisian sites answer, and keeps the table for 90 days. So a site that is closed to foreign networks can be told from one that is down (#697).
- `scripts/record-tunisian-sites.py` reads 83 Tunisian public sites from a computer in Tunisia, by the rules of each, so that their terms and layers can be judged abroad. Running it is OA-62 (#688).

### Changed

- The culture catalogue is read by the pages its robots file leaves open, and no longer by the interface that file closes. Its tools keep their names and arguments. A search runs in a list the program holds, checked with one page after an hour, so it also answers while the portal is down; the answer carries the day of the list. A file's columns have no labels or notes any more, a dataset's licence is the address it links instead of an id and a title, and `list_portals` no longer names the version of this portal. The reader of those pages has a fuzz target (#811, ADR-0040).
- Dependencies updated, among them `rmcp` 3.17.1, `calamine` 0.41, `tokio` 1.55 and `flate2` 1.2. `quick-xml` stays on 0.42, the line `calamine` uses (#650, #652, #786, #791).
- `within_km` is at most 1,000 km in `find_cultural_sites`, `find_cultural_events` and `find_transport_stops`. A larger radius is brought down to it, and a caveat says so (#716).
- A place is accepted up to longitude 13.7, which was 12.5: the offshore petroleum blocks the state publishes reach 13.64 (#715).
- The reuse-conditions register quotes the statistics institute's terms, read on 2026-12-19, where it said that they were not read (#685).
- Decision records name files and functions, and no line numbers, which had moved (#721).
- The weekly check of the live sites skips a site whose certificate has run out, and counts it as out of service. It fails once for an outage, when it reaches three weeks, and no longer every Monday after that (#761).
- The issue that counts the weeks of an outage is closed until a site has been silent for three weeks, and opens then. Each run names the sites it did not check on its own page (#628).
- An answer from a site whose certificate has run out says so, and that the operator has to renew it (#761).
- The tool lists are shorter, by 754 bytes for the environment program to 2,652 for the opendata program: an output schema no longer repeats `default` for a field that may be absent. Input schemas keep theirs (#698).

### Fixed

- The weekly check of the live sites no longer fails because a portal is silent. Two of its tests took silence for a fault. Two others were right to fail: a publisher had been added without a page to ask for, which an ordinary test refuses now, and 21 hosts that keep files of the Humanitarian Data Exchange had not been classified (#761).
- The run with the official SDK clients expected every program's `search` to need a portal. `tn-publications-mcp` and `tn-geo-mcp` search the lists they carry, and that is now a check of its own (#744).
- `distance_km` is measured on the WGS 84 ellipsoid. It was measured on a sphere and was up to 0.3 % off: 2 km between the north and the south of the country, some 50 m at 25 km (#712).
- A search around a point outside Tunisia says that the point is outside, and names an exchanged latitude and longitude. It returned an empty list without a word (#713).
- A latitude or longitude that a tool refuses is no longer written to the log. The caller still reads it in the refusal (#718).
- The tool reference no longer offers the stop finder for a question about an address: no tool finds the place of an address (#714).
- `get_administrative_divisions` says that `get_interior_dataset` reads the Arabic page with 274 delegations. It said that no tool reads it (#721).
- `list_geographic_layers` says what the day of `checked_on` means. An assistant told two users that the list does not explain it (#765).
- The instructions of `tn-geo-mcp` say that it draws no map and that a few points do not make one. Asked for a map, an assistant had read point after point to sketch it (#765).
- `list_publication_issues` says that most of the daily rainfall reports have no table. It listed each of them as readable by table, and an assistant tried them one after the other (#765).
- Fourteen tests that failed on macOS or Windows pass there. They relied on what those runners lack or do otherwise: a second loopback address, `/proc`, the form of a path (#817).
- The commit check of the local gate covers every commit that `main` does not have. After a push it found nothing to check, and passed (#817).
- A certificate that this client refuses is named as the reason on the first attempt. Without a proxy it was reported as a site that does not answer, after five attempts (#691).
- The fuzz targets count a broken assertion of their own as a finding. Until now only a crash inside the project's code was one (#754).
- The merge gate names a version of `cargo-deny` that builds on the pinned toolchain (#719).
- The gazetteer page says which files hold codes of delegations. It said that none does (#720).

### Documentation

- The README is written anew. It lists all 69 sources, each tool with what it does, what each folder holds and every document, each in one place, and is a fifth shorter. The table of what each source states about reuse is in the reuse-conditions register now. A test holds the list of sources to the website's. Another refuses a link to a heading that does not exist.
- The ten programs went through the protocol's conformance suite, the MCP Inspector, the Python and TypeScript SDK clients and the comparison with four reference servers on 2027-01-02. None failed, and the pages hold the new figures (#744, #759).
- Every document has diagrams in one theme, each of the type that fits its subject: sequences, state machines, decision trees, class and component diagrams, C4 and network views, timelines and bars. Long passages became tables (#796).

## v1.9.0 — 2027-01-01

Version 1.9.0 brings eight more sources. `tn-publications-mcp` reads wholesale food prices, daily rain, the Central Bank's rates, reserves and external debt, public tenders and who won them, Tunisia's foreign trade by product and country, what partner countries recorded of the same trade, the files of the census of 2024, and the water cuts that citizens reported. `tn-opendata-mcp` reads the Humanitarian Data Exchange. Eight of the Tunisian sites answered only inside Tunisia on the day of this version, the Central Bank, public procurement and the statistics institute among them: use the programs from there. No workbook of the census has been opened by this project. Election results are not read, because the elections authority asks programs to leave its files alone. No tool of an earlier version changed its name. Version 1.8.0 was not made.

### Added

- The Central Bank's tables: exchange rates by day, month and year, the policy, money market and savings rates, monetary operations, external payments and the external debt by sector and term. `read_publication_table` takes `publication="bct/daily-rates"` and eight others, with a day, a month or a year as `issue`. The site answers only inside Tunisia (#600).
- Public tenders and their results: the new tool `search_public_procurement` finds them by words and days, and with `award` gives the amount and the company that won. A person who won is not named. The site answers only inside Tunisia (#601, #602).
- Tunisia's foreign trade by product, country and month since January 2020, from the statistics institute's own files: the new tool `get_foreign_trade`, with the product's code or a French word, and the country in English, French or Arabic. The direction is `from_tunisia` or `to_tunisia`, because one country's export is the other's import (#593, #595, #616).
- What partner countries recorded of the same trade, from Eurostat and UN Comtrade, with the same tool. Each answer says whose record it is and why two records differ (#612).
- Water cuts and other water problems that citizens reported, by month since January 2021: `read_publication_text` takes `publication="watchwater/monthly-alerts"` and a month, or a year for its summary. They come from an association, and each answer says that they are reports and not measurements (#605, #606).
- Election results are not read, because the elections authority's `robots.txt` asks programs to leave its files alone. The reports are listed for people to open (#607, #608).
- The files of the census of 2024 and of the household survey of 2021: `list_publication_issues` lists them by name and `read_publication_text` gives a workbook sheet by sheet. No workbook of them has been opened by this project, because the site answers only inside Tunisia (#594, #596).
- `scripts/probe-from-tunisia.py` asks each source from a network in Tunisia and from France, and prints which answered (#553).
- The Humanitarian Data Exchange: 161 datasets on Tunisia from the United Nations, the World Bank and others, such as refugees since 1951, rainfall by area and daily port traffic. `tn-opendata-mcp` reads it as `portal="hdx"`, and `search` covers it. Its texts are English, so search in English (#611).
- Every result says what kind of publisher it comes from, in `source.terms.publisher_kind` (#611).
- The wholesale prices of fruit, vegetables and fish at Bir El Kassaa, the market near Tunis, for 46 months from July 2021 to July 2026: the average price, the quantity and the days a product was seen, each beside the same month of the year before. `read_publication_table` takes `publication="onagri/wholesale-prices"` and a month such as `issue="2026-07"`. The agriculture observatory publishes them as web pages. Each printed change is checked against its two values, and a file whose layout changed is refused (#569, #589).
- `read_publication_table` takes `find`: one row by its name, as the file writes it, such as `find="TVA"`, `find="خوخ"` or `find="جندوبة"`. A name that is not in the table gets the names that are (#659).
- The tables of the full rainfall reports: `read_publication_table` takes `publication="onagri/daily-rainfall"` and returns the six regions and the country, or with `table="stations"` some 120 stations, with the rain of the day, the month and the season beside the usual amount and that of last season. Without `issue` it reads the newest report that has the table, because most of 2026 are short lists. Each share and difference is checked against its amounts, and each average against its stations: what the page itself contradicts is left out and named, 1.4% of the figures in 65 reports (#587).
- The daily rainfall reports of the agriculture observatory, for most days since 2 July 2014, as text: `read_publication_text` takes `publication="onagri/daily-rainfall"` and a day such as `issue="2026-12-25"`. A full report has the rain of the day, the month and the season at some 120 stations and in six regions, beside the usual values. Most of 2026 are short lists of the last 24 hours, with the stations where it rained. A day without a report gets the nearest days that have one (#586, #588).
- The user guide shows how to set a Tunisian figure beside another country's: the World Bank and the UN Statistics Division run servers of their own, which an assistant can use next to these (#610).

### Fixed

- The descriptions of `tn-publications-mcp` and `tn-opendata-mcp`, in the one-file bundles, in what the programs tell a client, in the README and on the bundles page, name every site they read. A test fails when a bundle leaves one out (#591).
- A hidden sheet of a workbook is no longer given to a reader who asks for the text of a publication, and the first page names it (#594).
- A Tunisian site that gives no answer is no longer reported as if it were down. The error says that some sites answer only inside Tunisia: on 2027-01-01 the national catalogue, the statistics, environment and energy sites and the finance ministry's answered a probe in Tunis and none abroad ([measured](docs/07-reference/REVERIFY-2027-01-01.md)) (#553).
- README, known limitations, portal matrix, specifications, runbooks and website said of such sites that they refuse or do not answer. They now say from where. The transport portal does not answer in Tunis either (OA-22) (#553).
- PDFs whose Arabic is drawn in a font of the family Sultan can be read. These fonts store Arabic letters under Latin signs, so `الولاية` came as `íè÷çÖ]`. Every program that reads PDFs gains from it: 94 of the 125 short rainfall lists of 2026 had no names of stations before (#657).
- A decimal comma or point that a PDF draws after the digits around it is put where the page shows it: `7,5` came as `75,` in one rainfall list (#657).

## v1.7.0 — 2026-12-28

Version 1.7.0 brings Tunisia's energy figures. `tn-publications-mcp` reads the monthly report of the energy ministry's observatory, 86 issues from September 2017 to October 2026: the energy deficit, trade, oil, gas, petroleum products and electricity as tables, and all of it as text. It also reads the energy balance of each year from 2010 to 2025, which says who used energy and in what form. A month's figures run from January, because the report prints no month alone. Nothing of 2018 is on the ministry's page, some tables of some reports are refused because their heading is missing or out of date, and a figure that does not fit the totals beside it is left out and named. No tool changed its name.

### Added

- The energy ministry's monthly report can be read as text: 86 reports, from September 2017 to October 2026, with the energy balance, production, demand, trade and prices from January to the month of the report. The ministry's reports on its yearly energy balances can be read in the same way (#581).
- The primary energy balance of that report can be read as a table: resources, demand and the deficit, with and without the royalty in gas, from January to the end of a month, beside the same months of last year, those of an earlier year and last year as a whole. `read_publication_table` takes `publication="energiemines/monthly-report"` and `table="balance"`. Each figure is checked against the totals and growth rates printed with it (#582).
- More tables of that report: `electricity`, what was produced by producer and source and what was traded with Algeria and Libya, and `electricity-sales`, by voltage. A total that is not the sum of its parts is left out and named: what was available to the local market in 2023 stands again for 2024 and 2025 in the reports of those years and the next (#582).
- And four on fuels: `crude-oil`, by field with the totals of condensate and LPG, `gas`, natural gas by field with the royalty and purchases, `gas-demand`, and `petroleum-products`, from LPG to petroleum coke (#582).
- And energy exports and imports, by product: `trade-value` in million dinars, `trade-energy` in oil equivalent and `trade-tonnes` (#582).
- The national energy balance of each year from 2010 to 2025, as a table: who used energy, by sector, with a column for each form, such as natural gas, diesel or electricity. `read_publication_table` takes `publication="energiemines/annual-balance"` and `issue="2025"`. Every row is checked across and every column down, and the answer says what the ministry estimates (#583).

### Changed

- The code behind `tn-publications-mcp` is a crate of its own, `tn-publications`. Nothing changes for a user (#580).

## v1.6.0 — 2026-12-28

Version 1.6.0 brings the state budget month by month and the text of the finance laws. `tn-publications-mcp` reads the Ministry of Finance's monthly bulletins, from 2018 to that of December 2025, the newest one there, and gives each month beside the same months of the year before and the budget law. It also returns pages of 17 finance laws, up to that of 2027, of the half-yearly budget reports and of the debt brochures, and finds words in them. No bulletin of 2026 is published yet, 15 older laws cannot be read, and no table of a law or a report is rebuilt. Every program reads a PDF better: Arabic comes in reading order, and wrong figures in some files are gone. No tool changed its name.

### Added

- A seventh caveat, `transformed_text`, says that text in the answer is not letter for letter what the file holds. `read_pdf_resource` uses it to name the pages whose Arabic was put in reading order (#570).
- The Ministry of Finance's monthly budget bulletin can be read, from 2018 on. `read_publication_table` takes `issue`, such as `2025-11`, and `table`, and gives revenue, expenditure, borrowing or debt from January to the end of that month, beside the same months of the year before, the budget law and earlier results. Each figure is checked against the totals and growth rates printed around it, and one that does not agree is left out and named (#577).
- `read_publication_text` returns pages of a finance law (`2027`), a half-yearly budget report or a debt brochure (`2024-12`), or a monthly bulletin, as text. 17 of the 32 finance laws on the ministry's page can be read. The others are scans or have fonts that name the wrong letters, and are refused with their address (#578).
- `find` on `read_publication_text` returns only the pages that have the words, so that an article of a law is found in one call: `الفصل 18` (#579).
- Fifty-four questions were put to a real assistant, among them ten about the budget at the end of a month and four about a finance law, in English, French and Arabic. All 34 answers on the budget give the ministry's figures ([record](docs/07-reference/ASSISTANT-QUESTIONS.md), #579).
- `list_publications` names the tool that reads each publication (`read_with`) and what to know about it (`note`) (#578).
- `list_publication_issues` lists the bulletins the ministry has published, with the month each runs to and its file, those before 2018 included (#577).
- `search` and `fetch` on `tn-publications-mcp` find and read the seven tables of the newest bulletin (#577).

### Changed

- `read_pdf_resource` and `fetch` give the Arabic of a PDF in the order it is read. It used to come with its letters in reverse. On 85 reports in Arabic, 149,880 of 159,420 words are now those of a second reader, against 799 before (#570).
- A word whose font does not say which letters it draws stands as `[unreadable]`, and the answer counts these words. A document with no other text is refused with that reason (#570).
- Links on a page that names a base address (`<base href>`) are resolved against it. The energy ministry's page has one, and every link on it would have been wrong (#565).

### Fixed

- **Wrong figures in some PDFs.** `read_pdf_resource` and `fetch` gave `7102` for 2017, and other wrong figures, where Word had written a font's names of digits in reverse. The digits are now read from their codes. Six half-yearly budget reports of 2017 to 2020 and two files of the national catalogue were concerned (#578).
- A number that a PDF draws in pieces from the right, such as `7` and then `201`, is put together as it stands on the page. In the finance laws of 2023, 2025 and 2026 this changes `41` February to `14`, `03%` to `30%` and `02` centimetres to `20` (#578).
- `read_pdf_resource` and `fetch` refuse a PDF whose fonts name other letters than they draw, or lack the letters of most words. The finance law of 2019 gave `111 111 219 01` for the `10 702 000 000` on its page. The laws of 2010, 2011, 2014 and 2016 came as `اٌّب١ٌخ` for `المالية` (#578).
- `read_pdf_resource` and `fetch` no longer leave out a letter that its font draws and does not name. `�` stands in its place, and the answer counts the words that lack one. In three half-yearly budget reports these are four Arabic words in ten: `البيانات` read `بانات`, and nothing told (#570).
- `read_pdf_resource` and `fetch` read reports full of pictures. The size check counted what the pictures expand to, though no text comes from them, and refused 14 of 29 monthly energy reports. Their data is now overwritten before the file is measured or read (#558).
- A PDF page the parser fails on is named, and the other pages are read. One such page used to refuse the file, or hide every page after it (#558).

## v1.5.0 — 2026-12-28

Version 1.5.0 reads a publisher that has no portal. `tn-publications-mcp` answers questions about the state budget and the public debt from the Ministry of Finance's own workbooks, year by year since 1986, and says for each figure whether it was planned or happened. No tool changed its name or arguments. Text read from a PDF keeps neighbouring numbers apart, and decimals read from an old `.xls` file keep their last digit.

### Added

- `tn-publications-mcp`, a ninth program, reads the state budget and the public debt from the Ministry of Finance's own site: six yearly series since 1986, for deficit and debt ratios, tax revenue, non-tax revenue, borrowing, expenditure and debt service. `read_publication_table` gives, for each year, the budget as voted, the amended budget where there is one, and the result, each under its year and status, with its unit and its cell in the ministry's workbook. `list_publications`, `search` and `fetch` complete it. Every number was compared with a second reader's (#571, #576, #566, #567).
- Forty questions in English, French and Arabic were put to a real assistant. It found the right budget table each time, and the test changed the shape of the answer so that a figure is not taken for another year's ([record](docs/07-reference/ASSISTANT-QUESTIONS.md), #616).
- The finance ministry's workbooks have a fuzz target of their own. It, the `.xls` target and the PDF target ran for ten minutes each without a crash (#572).
- The website covers the state budget in English, French and Arabic: the source, a question to ask and how to install the program (#574).
- A weekly look at the finance ministry's live site notices a renamed file, a new layout, a total that does not add up and a certificate with less than two weeks left (#573).
- `docs/07-reference/RECON-2026-12-27.md` records what three publishers of files answer: the finance ministry (state budget and debt), the energy ministry (monthly report) and the agriculture observatory (rainfall and wholesale prices). `scripts/probe-publications.sh` repeats the check from any network (#553).
- The shared client may reach three publishers of files, `www.finances.gov.tn`, `www.energiemines.gov.tn` and `www.onagri.nat.tn`, on a list of their own that only `tn-publications-mcp` uses: over HTTPS only, by exact name, at one request a second (#564).

### Changed

- Any public source about Tunisia that passes five tests can now be added, whoever publishes it (ADR-0024, #554). This settles OA-46 and supersedes ADR-0018. Publishers of files share one program, `tn-publications-mcp` (ADR-0025, #555). Its design is in `docs/05-architecture/publications-program.md` (#562) and its first specification, for the state budget and debt, in `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` (#559).

### Fixed

- `read_pdf_resource` and `fetch` keep the numbers of neighbouring columns apart in a PDF's text. Glyph widths that a file writes as ranges, which `pdf-extract` 0.12.1 ignores, are now read, so `20,8` then `64%` no longer comes back as `20,864%`. Columns drawn from right to left, rows turned on their side and condensed type keep their gaps too. Only spaces and line breaks in the text change (#615).
- Decimal numbers read from a legacy `.xls` workbook keep their last digit. The worker that parses such a file sends its numbers as text, and the reading side changed the last binary digit of some: 332 of the 4,385 decimals in the finance ministry's six workbooks, such as `940.9000000000001`, which came back as `940.9` (#576).

## v1.4.0 — 2026-12-23

Version 1.4.0 closes the statements of the specification that version 1.3.0 left open: of 319 that bind a server, 226 are met and 6 are met in part, where 24 were not fully met. In remote mode a server can take OAuth 2.1 access tokens, and a client of a revision before `2026-07-28` works in a session. Both transports ping such a client and give up one that does not answer. No tool was added or removed and each argument does what it did; a result's own metadata keys have new names, and the old ones stay until the next major version.

### Added

- OAuth mode for the remote edge: with `TN_MCP_OAUTH_ISSUER` and `TN_MCP_OAUTH_RESOURCE` set, `/mcp` accepts signed JWT access tokens that the named authorization server issued for this server, and no static token. `TN_MCP_OAUTH_JWKS_URL` and `TN_MCP_OAUTH_SCOPES` are optional. Static tokens stay the default, and a start with both configured is refused (#544, ADR-0021).
- In OAuth mode the protected resource metadata document (RFC 9728) is served without a token at `/.well-known/oauth-protected-resource` and at the same path followed by the resource's own, and every challenge points to it (#544).
- In OAuth mode the resource has one canonical form: scheme and host in lower case, no trailing slash on the path. `TN_MCP_OAUTH_RESOURCE` is published in that form, and a token whose audience differs from it only in those points is accepted (#547).
- `TN_MCP_OAUTH_SCOPE_IMPLIES` says which scopes include others in OAuth mode, as pairs `broader>narrower`. A token is enough when it holds each required scope or one that implies it. Unset, no scope implies another (#547).
- In OAuth mode each caller has its own rate bucket and its own label in the log, a hash of the token's issuer, subject and client (#544).
- The readiness report and the metrics snapshot count refused credentials by reason in `auth_refusals`, and failed fetches of the issuer's keys in `oauth_key_refresh_failures` (#544).
- Over HTTP, a client of a revision before `2026-07-28` works in a session. `initialize` opens it and names it in `Mcp-Session-Id`; `DELETE`, 300 seconds without use or shutdown ends it. A `notifications/cancelled` in the session stops the call, frees its place and logs the reason; a lost connection no longer stops it, and the answer can be fetched with `Last-Event-ID`. `TN_MCP_LEGACY_SESSIONS=0` turns sessions off, and `TN_MCP_SESSION_IDLE_SECS` and `TN_MCP_SESSION_MAX` set the idle time and the number. A `2026-07-28` request still has no session (#542, ADR-0022).
- In a session no two events share an id: the stream of `initialize` starts with the id `initialize`, and the streams a `GET` opens with `get-1`, `get-2` and so on. A `GET` stream carries pings and nothing that belongs to a request (#542, #547).
- `/readyz` and the metrics snapshot count sessions: open, opened, refused because all 256 places were taken, ended by the idle time, ended for unanswered pings, and refused because another token opened them. They also count the pings that got no answer (#542, #546, #547).
- A client that opened its session with `initialize` is sent a `ping` every 60 seconds: over stdio from 60 seconds after `notifications/initialized`, over HTTP on the stream a `GET` opens in its session. A ping that gets no answer in time is cancelled with `notifications/cancelled` and logged. `TN_MCP_PING_INTERVAL_SECS` sets the interval, and `0` sends none. A client of revision `2026-07-28` is sent no ping (#537, #546, #547).
- Three pings in a row with no answer in time are taken for a failed connection. Over stdio the program stops with status 0, about three and a half minutes after the last answer with the default settings. Over HTTP the session is ended after four and a half minutes, and a later request that names it gets `404`. `TN_MCP_PING_MISSES` sets the number, at most 100, and `0` never ends a session for this. An answer that comes after its ping was given up does not count (#547, ADR-0022, ADR-0023).
- `TN_MCP_STDIO_EOF_GRACE_SECS` sets how many seconds a program may go on after its input ends, to finish answers it owes: 10 by default, at most 660, and `0` stops at once (#536).
- Every result at revision `2026-07-28` names the server in `_meta["io.modelcontextprotocol/serverInfo"]`, with the object `server/discover` gives: tool answers, tool errors, lists, resource reads and the end of a subscription. A JSON-RPC error and a result at an earlier revision do not carry it. It adds 317 to 356 bytes to a tool answer measured over HTTP on four of the programs (#540).
- A subscription at `2026-07-28` is ended with `notifications/cancelled`, which carries the request's id and the reason "The server has no notifications to send on this subscription.", after the acknowledgment and before the final result, over stdio and HTTP. A subscription the client has already cancelled gets none, and the end is logged at `debug` (#541, #547).
- The gate calls every tool of every program just outside each bound its input schema publishes and requires the `invalid_arguments` refusal. A validation keyword that nothing proves fails the test (#538).

### Changed

- Over HTTP, a `Bearer` header without exactly one well-formed token, and an `Authorization` header sent twice, are answered `400` with `error="invalid_request"` in the challenge. They used to get `401`. A header of another scheme, such as `Basic`, is still answered as a missing credential (#544, #547).
- Over HTTP, the challenge of a `401` for a wrong token carries `error="invalid_token"`. The body is the same as for a missing token, and a missing token gets the challenge it always got (#544).
- When 1,024 callers have a rate bucket, the buckets of quiet callers are dropped to make room before a new caller has to share one (#544).
- Over HTTP, a request of a revision before `2026-07-28` that is not `initialize` needs the session header: `400` without it, `404` when the session is unknown, has ended or belongs to another token. Such a request used to be served by itself. Its answers are event streams, where they were plain JSON. `TN_MCP_LEGACY_SESSIONS=0` keeps the earlier behaviour (#542).
- After its input ends, a program stops within ten seconds, whatever is unfinished, and with status 0. It used to go on for as long as a reader kept the output open, and up to eleven minutes for a request with no answer. It still stops as soon as the last answer is written. When answers are dropped, one line on standard error says how many and names the setting. A shell pipeline that waits for a longer call must raise it (#536).
- A count (`limit`, `pages`) no longer publishes `minimum` and `maximum` in its input schema, because a value outside its range is answered and not refused. Its description ends with the range: "A value outside 1 to 100 is brought into range, and the result says so." What the server does with such a value is unchanged (#538).
- The servers' own keys in a result's `_meta` are `io.github.aymenbelarbi/notes` and `io.github.aymenbelarbi/error` (#539).
- 2026-12-22: version 1.3.0 was built from commit `76596ce` by the local release script. The release history, ADR-0016 and the release runbook name the commit and record the run, and `STANDARDS.md` and `PERFORMANCE.md` carry the results measured on the archive (#531).

### Deprecated

- `tn-gov-data/notes` and `tn-gov-data/error` in a result's `_meta` are deprecated since 1.4.0 and leave in the next major version. Until then they carry the same values as `io.github.aymenbelarbi/notes` and `io.github.aymenbelarbi/error`; read the new keys (#539).

### Fixed

- Over HTTP, a request whose `MCP-Protocol-Version` header names a revision the server does not serve gets `400` with `-32022` and the served revisions, `initialize` included. An `initialize` whose header and body both named such a revision used to be negotiated. When the header and the body name different revisions, the answer is `400` with `-32020`; an `initialize` got `-32600` (#543, #547).
- Over HTTP, a refusal written as a JSON-RPC error names the request it answers. A `POST` refused with `400`, `404`, `406`, `415` or `503` after its token was accepted carries the request's `id`, which the server reads from the body within the limits any body has. When no `id` is known the member is left out. Such a refusal carried a null `id` (#543, #547).
- Over stdio, a line that is not JSON is answered with the error `-32700`, where it got no answer. A line that is JSON and not a message is answered with `-32600` and the `id` the line carried, where the `id` was left out. Each such line gets one answer, and the session goes on (#535).
- Over stdio, a line longer than 16 MiB is discarded as it comes and answered once with `-32600` and a message that names the limit. The answer carries the line's `id` when its first 8 KiB show exactly one, complete, at the top level, and it is a string or a whole number. Such a line was answered only when its first 8 KiB showed the `id` and `method` of a request (#547).
- A whole number too large for a 64-bit integer, sent for a whole-number argument such as `table`, is refused as it was sent. It used to be replaced by 9223372036854775807 before it was judged (#538).

### Security

- A guard fails the build when any file outside the portal client makes an HTTP request, except the fetch of an authorization server's public keys, and when that one sends anything but a `GET` (#544).
- An HTTP session answers only the token that opened it. Its id is not written to the log. Another token that names it gets the `404` of an unknown session, and the attempt is counted and logged as `session_refused`. Past the limit on open sessions, `initialize` gets `503` with `Retry-After` (#542).
- In OAuth mode a server refuses to start when `TN_MCP_BIND` is not a loopback address, unless `TN_MCP_TLS_AT_PROXY=1` states that a proxy ends TLS in front of the listener and that the hop between the two is private: an access token must not cross a network unencrypted. `offline_access` among the required scopes refuses the start too (#547, ADR-0021).
- Over HTTP, a `GET` whose session ends while its stream is being opened or taken up again is answered `404` and gets nothing of the session (#547).

### Documentation

- ADR-0021 records OAuth mode and amends decision 4 of ADR-0007. `DEPLOYMENT.md` gives the settings and what the authorization server must issue; `SECURITY-MODEL.md` says what is checked and what is fetched. OA-20 is removed from `OWNER-ACTIONS.md` as settled (#544, #547).
- ADR-0022 records the decision on sessions. `DEPLOYMENT.md` has the settings, what to do behind a load balancer and the memory a session takes; `SECURITY-MODEL.md`, `COMPATIBILITY.md`, `OBSERVABILITY.md` and the troubleshooting runbook follow (#542, #543, #546, #547).
- ADR-0023 records how a faulty or over-long line is answered, what a program does when its input ends, when it pings and when it gives a client up, the keys of a result's metadata, and how a subscription ends (#535, #536, #537, #539, #540, #541, #547).
- `DEPLOYMENT.md` says what happens when the input ends, how a line that is not a message is answered, and when a ping is sent. `troubleshooting.md` has two new symptoms: a one-shot pipeline that loses its answer, and a script that reads a `ping` where it expected an answer (#535, #536, #537).
- The comparison with the specification's text was made again on the code of this version: of 319 statements, 226 are met, 87 do not apply and 6 are met in part; none is not met. Version 1.3.0 left 24 not fully met. `STANDARDS.md` and `KNOWN-LIMITATIONS.md` carry the new counts (#545).

## v1.3.0 — 2026-12-22

Version 1.3.0 closes what the comparison with the specification's text left open on the servers' side. Every tool, argument and result is as in 1.2.1. What changes is how requests outside the tool surface are answered: a paging cursor, an `Origin` that is not allowed, the refusals that were plain text, `subscriptions/listen`, and a burst of tool calls over stdio.

### Added

- `subscriptions/listen` is answered at revision `2026-07-28`: the request is acknowledged with an empty filter and closed at once with a final result, because the servers have nothing to announce. It was "method not found", and still is at an earlier revision, which has no such method (#532, ADR-0020).
- Tool calls over stdio have a rate limit: 100 at once, then 50 a second, set by `TN_MCP_STDIO_CALL_BURST` and `TN_MCP_STDIO_CALL_RPS`. A call past it is refused before the tool runs with the retryable `budget_exceeded` error, and the message names both settings. HTTP mode keeps its limit per caller (#530, ADR-0020).
- The edge counts the requests it refuses for their `Origin` in `origin_refused`, beside its counters for a refused token and a caller over its rate (#527).

### Changed

- Over HTTP, a repeated `Origin`, or one the allowlist does not hold, is refused with 403 before the bearer token is read. Without a valid token such a request used to get 401. A request from the server's own loopback address is served as before (#527).
- Over HTTP, a refusal that the SDK writes as plain text is answered as a JSON-RPC error with `Content-Type: application/json`: `-32022` with the supported revisions for an `MCP-Protocol-Version` the server does not speak, `-32020` for one that is not text, and `-32600` for 405, 406, 415 and a disallowed `Host`. The status codes are unchanged (#528).
- `tools/list`, `resources/list` and `resources/templates/list` refuse a paging cursor with `-32602`. Every list is one page and no cursor is ever issued; a cursor used to be ignored (#529).
- Every served tool has a structured result that the gate checks against the tool's output schema, through the real handler. A guard fails when a served tool has no such check. No result failed its schema (#532).
- The workspace asks for version 3.16 of the Rust SDK, the version the lockfile holds and every check ran against (#532).
- 2026-12-22: version 1.2.1 was built from commit `3adf3fd` by the local release script. The release history, ADR-0016 and the release runbook name the commit and record the run, and `STANDARDS.md` and `PERFORMANCE.md` carry the results measured on the archive (#522).

### Documentation

- ADR-0020 records four decisions: a subscription carries nothing, the servers send no ping, the server's name is not repeated in every result, and tool calls over stdio have a rate limit (#532, #530).
- `docs/07-reference/SPECIFICATION-COMPARISON.md` describes version 1.3.0: of 319 statements that bind a server, 165 are met, 130 do not apply, 14 are met in part and 10 are not met. Of the 24 not fully met, 19 follow from a decision and 5 from the behaviour of the SDK. `STANDARDS.md`, `COMPATIBILITY.md` and `KNOWN-LIMITATIONS.md` follow (#531).
- The conformance record carries the run of 2026-12-22 against the programs of the 1.2.1 release archive, and the SDK client record adds its run against them. The conformance runs against 1.2.0 are in the file's history: `git show 3adf3fd:docs/07-reference/OFFICIAL-CONFORMANCE-RUN.md` (#521).
- The servers were read against the normative text of the MCP specification, statement by statement, in `docs/07-reference/SPECIFICATION-COMPARISON.md`. For version 1.2.1, of 319 statements that bind a server, 148 were met, 137 did not apply, 24 were met in part and 10 were not met. `STANDARDS.md` says which lines of its bar rest on a measure someone else set, `COMPATIBILITY.md` states the schema dialect, and `KNOWN-LIMITATIONS.md` records how a program ends under the specification's shutdown sequence (#525)

## v1.2.1 — 2026-12-22

Version 1.2.1 changes no tool, argument, result or setting. It fixes two things a released program did when it was used outside an MCP client: after its input ended it dropped the answers that took more than five seconds, and with no network it made a call wait ten seconds. [`STANDARDS.md`](docs/04-ops-reference/STANDARDS.md) now opens with the bar the servers are held to, each line with its measure.

### Fixed

- After its input ends, a program answers every request it has already read and writes each answer whole, at the pace its reader takes it. It used to stop five seconds after the end of input: a call that took longer got no answer, and a large answer read slowly was cut in the middle of its line. The program stops when nothing is owed, or when its reader closes the output; a request that gets no answer for eleven minutes is given up (#520).
- With no route to any name server, a static Linux program refuses a lookup at once, as a build against glibc does by itself. A call with no network is answered `portal_unavailable` in about three seconds and the next one at once; in 1.0.0 to 1.2.0 the first call waited ten seconds and the next up to ten. A name server that has a route and never answers is waited for as before (#518).

### Changed

- `scripts/release-local.sh` makes one call with no network on each `tn-opendata-mcp` it builds, and drops the archive when the answer takes more than eight seconds. The manifest records what happened for each target: the time, a failure, or that the machine could not make the call (#518).
- 2026-12-22: version 1.2.0 was built from commit `21d1048` by the local release script. The release history, ADR-0016 and the release runbook name the commit and record the run (#515).

### Documentation

- `STANDARDS.md` opens with the bar the servers are held to: each claim with its pass line, the result on the static programs, the date and the command that repeats it (#521).
- `PERFORMANCE.md` carries the runs of 2026-12-22 beside the reference servers for the code of this version (#521).
- The conformance record and the SDK client record carry the runs of 2026-12-22 against the static programs of the 1.2.0 release archive: the same results as against the build of the tree (#515).

## v1.2.0 — 2026-12-22

Version 1.2.0 changes no tool, argument or result. It is the first version checked by the protocol's official conformance suite, which now runs with one command, and it fixes what the suite and the MCP Inspector found: in remote mode a server on a loopback name serves a request from its own address, a resource-not-found error names the address asked for, and the schema of a table says what a cell is. On Linux a program reads and writes its standard streams on its event loop, which halves a `ping` round trip. It is a minor version because it adds one setting, `TN_MCP_STDIO`.

### Added

- `tests/official-conformance/run.sh` runs the protocol's official conformance suite (`@modelcontextprotocol/conformance` 0.2.0) and the MCP Inspector command line (`@modelcontextprotocol/inspector` 2.20.0) against the eight programs, with no network, at revisions `2025-11-25` and `2026-07-28`. [`OFFICIAL-CONFORMANCE-RUN.md`](docs/07-reference/OFFICIAL-CONFORMANCE-RUN.md) records the run of 2026-12-22: 1,575 checks, none failed or warned outside the baseline of checks that do not apply (#511).
- `tn-conformance-fixture`, a test program built from the code the eight programs share, answers the diagnostic tools the suite calls, so those checks run against the shared code paths. It is never shipped and never counted as a program (#511).
- `TN_MCP_STDIO=blocking` makes a program read and write its standard streams with the blocking handles, as every release before this one did. The default is `auto` (#514).
- `scripts/bench-compare/outside.sh` and `outside.py` measure the programs over stdio beside four reference servers that the protocol's maintainers publish, and `--streams pipes|sockets` chooses what each subject is handed. The figures of 2026-12-22 are in [`PERFORMANCE.md`](docs/04-ops-reference/PERFORMANCE.md#beside-reference-servers-written-by-the-protocols-maintainers) (#514).

### Changed

- On Linux a program reads and writes its standard streams on its event loop when they are anonymous pipes or connected Unix stream sockets. A `ping` over stdio took 0.033 to 0.047 ms where 1.1.0 took 0.081 to 0.100 ms, and back-to-back calls rose from 8,457 to 10,144 per second to 19,759 to 23,599. On other systems, and for a terminal, a file or a named pipe, nothing changes. After input ends, an answer the client has not finished reading within five seconds is cut on those paths, where the blocking handles wait for the reader (#514). Version 1.2.1 removes the cut: [`KNOWN-LIMITATIONS.md`](docs/04-ops-reference/KNOWN-LIMITATIONS.md#an-answer-that-is-not-finished-ten-seconds-after-the-input-ends-is-dropped).
- In remote mode a server reached at a loopback name serves a request whose `Origin` is the address it was sent to. Every other origin is still refused unless it is listed, and a request for another host is still refused whatever its origin. The rule is off for a request that carries a forwarding header or a `Sec-Fetch-Site` that is not `same-origin`, and when the Host allowlist names no loopback address. Behind a proxy, pass `Host` through. [ADR-0019](docs/05-architecture/decisions/ADR-0019-a-server-is-its-own-origin-on-loopback.md) records the rule (#512).
- 2026-12-22: OA-42 is done. The protocol's conformance suite and the MCP Inspector were run against all eight programs, and the item is removed from the owner's page (#511).
- 2026-12-22: version 1.1.0 was built from commit `7df3412` by the local release script. The release history, ADR-0016 and the release runbook name the commit and record the run (#508).

### Fixed

- In remote mode a request that carried `Origin` or `Host` twice was judged on the first value alone, so a listed origin followed by another one was served. Such a request is now refused: `403` for a repeated `Origin`, `400` for a repeated `Host`. A browser sends one of each (#512).
- A resource-not-found error names the address that was asked for in `data.uri`, as revision `2026-07-28` recommends. Before, the error carried no data, and the conformance suite warned (#513).
- The output schema of a row window says what a cell is: text, a number, a boolean or `null`. Before, six programs declared a cell as any value, which the MCP Inspector's schema check reports as an error. No result changes (#516).
- The SDK client run expected an error from every program whose portal is unreachable. Since 1.1.0 the statistics server answers such a search from the catalogue it ships, so the check failed four times. It now accepts that answer only when the answer marks the source failed. The run of 2026-12-22 against 1.2.0 made 1,368 checks and none failed. The record also counted its sessions twice: a run makes 64 (#515).

## v1.1.0 — 2026-12-22

Version 1.1.0 is the first version after 1.0.0. Most of it is the statistics server, `tn-ins-mcp`: it answers catalogue questions from a recorded catalogue while INS refuses requests, and its tools take new optional arguments and return new fields, listed under Added. No tool, argument or result field was removed or renamed, so a client written for 1.0.0 needs no change.

### Added

- `get_ins_observations` takes `frequency` (`annual`, `quarterly`, `monthly`). The server keeps that grain from what INS returns, and the result lists the grains in `frequencies`; an answer of several grains says so in a caveat (#504).
- `get_ins_observations` takes `availability_only`: it asks INS for the first and last year of a selection, reads no value, and returns them as `available_years` (#504).
- A period written `QUARTERS:n.yyyy` is read as a quarter and shown as `yyyy-Qn`, with its first and last day. This project has not seen INS send the form, and the specification marks it reconnaissance-required (#504).
- `list_ins_cubes` and `describe_ins_cube` return `declared_period`, the years each cube claims. The recorded `list_ins_cubes` answer grows from 31,036 to 40,396 bytes (#504).
- `search_ins_indicators` takes `parent`, an element key or `root`, to list the children of an element or to search below it, and `query` becomes optional. Each hit carries `children`, and `aggregate` when the portal sends `ISCALCULATED` (#504).
- The statistics server ships the catalogue it recorded from INS on 2026-08-02. When the portal refuses or does not answer, `list_ins_cubes`, `describe_ins_cube`, `search` and `fetch` answer from it, dated and marked as recorded: at once when the portal refuses, after 20 seconds when it stays silent, and at once for the minute that follows. Indicator search and observations still need the portal. [ADR-0017](docs/05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md) has the decision (#502).
- The launch film of version 1.0.0: 56 seconds, with its poster, its README cover and the project that renders it, under `docs/assets/launch/`. [`LAUNCH-FILM.md`](docs/07-reference/LAUNCH-FILM.md) records what it shows, which replies in it are real and how to render it again (#489).

### Changed

- The contract check lists an argument whose type only gains `null`, as when a required argument becomes optional, and asks for no migration note: every call that was valid still is. Before, it read any change of an argument's type as breaking, which the versioning table does not (#504).
- The `search` tool of the statistics server also matches cube descriptions, after names and identifiers (#504).
- A data request that INS refuses while it serves its catalogue carries a suggestion: INS gives no reason, and the suggestion says what to check (#504).
- The descriptions of `get_ins_observations`, `search_ins_indicators` and their arguments are shorter, so the tool list stays within its size budget (#504).
- The instructions of the statistics server say what an empty result means with `frequency`, and that `availability_only` returns no figures (#504).
- Four frames of the launch film open the README sections they illustrate: the portals, connecting an assistant, a first question and reading an answer. The README's remote-mode section now points to `DEPLOYMENT.md` for the two variables that start it, and its developer section is one paragraph, so the page stays within its length limit. The archive README drops the stills (#503).
- A failed `search_ins_indicators` or `get_ins_observations` says when INS is not serving its catalogue either, so the caller knows the arguments are not the cause. A refusal decided from the recorded catalogue names it. An HTTP 404 from an INS operation is reported as the portal's refusal, not as something the caller named that does not exist (#502).
- 2026-12-21: INS was asked again from the development network, with varied request shapes. It refused every request, well-formed or not, and its web pages answered 403 or 404, so the cause is at the portal and not in the request. OA-45 carries one command to run from a network in Tunisia (#502).
- The documentation's 44 diagrams are redrawn in the launch film's style: its dark ground, inks, red and typefaces, with text drawn as outlines. The renderer measures text as it is drawn, keeps a label clear of lines and boxes, and refuses a label that does not fit its shape. [`CONTRIBUTING.md`](CONTRIBUTING.md#diagrams) has the style and what rendering needs (#500).
- `README.md` opens with the positioning line and the film, ahead of the quick links and the summary. Selecting the cover plays the film from a CDN copy of the committed file, because GitHub offers the file itself as a download. The archive README drops the film block, because an archive holds no film, and a test holds that (#489).
- 2026-12-21: version 1.0.0 was built from commit `bf4a9ff` by the local release script. The release history, ADR-0016 and the release runbook name the commit and record the run (#490).
- The publishing command in the release runbook carries `--verify-tag`, so a release page cannot create its tag on another commit when the tag was not pushed first (#490).
- 2026-12-21: the drift suites ran once on GitHub's runners. INS refused them as it refuses the development network, so the cause is not the network this project is developed on. `REVERIFY-2026-12-21.md` § 10 records the run, and finding out what INS now expects is item OA-45 of the owner page (#490).
- 2026-12-21: the servers and the living documents quote the national catalog's DataStore share from one constant, measured on 2026-12-21: 215 of 5,241 resources (4.1%). The interior total stays 210 and now carries the date 2026-12-21. The server instructions and the description of `query_tabular_dataset` carry the new share and its date; no tool, argument or type changed. The August resource total is refused outside the records that keep that count as evidence, and a test holds the living documents to the constant (#486).
- The fuzz workspace's lockfile takes `zip` 9.10.0, the version the shipped lockfile already holds. Dependabot is told to hold `sha2` on the line `lopdf` 0.42 brings, so the tree keeps one copy of the digest crates, and the guard on held crates covers it (#496).

### Fixed

- The contract check compares a version that is cut and not built yet with the release before it. Before, it took the newest commit whose subject named the same number, which after the renumbering is an older version: for 1.1.0 it picked the commit now numbered 0.8.0 (#508).
- A period label that is not a year, a month or a quarter no longer gets `period_start` and `period_end`. Before, a label of the form `n.yyyy` under any tag was dated as a month (#504).
- When INS returns nothing for a request sent without years, the answer no longer says the available range misses the years asked for. It says INS returned no value and gives the range (#504).
- A script's check could read a line that is there as absent when the machine was busy: ten scripts piped into `grep -q` under `pipefail`, and one conformance run lost the schedule of `portal-drift.yml` from a derived table that way. They now search a here-string, and a conformance test refuses the pipe (#506).
- The `fetch` text of the statistics server ends its availability sentence with one full stop, not two (#502).
- The diagram of the server implementations draws its group of shared crates, which no earlier image of it showed, and the diagram of the test layers spaces its tests evenly (#500).
- Six live tests no longer fail when a portal does not answer. Each prints its suite's skip line and returns, so the drift issue records the host, and a real difference still fails. The INS suite also skips when `GetStructure` answers `IncorrectRequest`, which the drift report does not count as an outage. The rule is one small function per suite, held to real error values by tests that need no network (#491).

### Documentation

- Energy figures: the user guide shows how to reach the energy ministry's series and balances in the national catalogue, `REVERIFY-2026-12-21.md` § 12 records what the catalogue and the ministry's own site held on 2026-12-21, and ADR-0018 records that the ministry's site is not read. Whether it should be is owner item OA-46 (#505).
- Nine documents no longer say whether GitHub starts jobs for this repository. They state the rule: the local gate is the verdict, and a run on GitHub is an additional signal. `after-pushing.md` records what happened by date, up to the jobs that started again on 2026-12-21, and owner item OA-21 says its steps now wait on the owner. The guard against stating runner availability covers the runbooks and the phrases removed (#497).

## v1.0.0 — 2026-12-21

Version 1.0.0 is the first release made for the public, under the project's name, Tunisia Open Data MCP. Its code is the code of 0.17.0: no tool, argument or result field differs. What differs is the name, the numbers of the earlier versions, two values that follow the name (the `User-Agent` sent to the portals and the folder of the drift baseline), and the portal figures counted again on the release date: the dataset counts `list_portals` returns and the date of the culture resource map.

The release is eight server programs with 35 tools that read seven Tunisian public data portals and never write to them. The sections below say how it came to be: results that name their producer and the licence as stated (0.8.0), a hardened remote mode (0.9.0), excess work refused at once and per-stage timings (0.10.0), a governorate gazetteer (0.12.0), MCP Bundles and a parser worker (0.13.0), a table preview for assistants that support MCP Apps (0.14.0), arguments checked before a portal is asked and a Linux ARM archive (0.15.0), counts of missing and empty values per column (0.16.0), and a tool list built once per process (0.17.0).

What may need a change on your side, if you ran a build of 0.17.0 or earlier: the archive and the folder it unpacks to carry the new name, the drift baseline starts again in a folder of the new name unless `TN_DRIFT_BASELINE` names the file, and the portals see a new `User-Agent`.

### Changed

- The project is named Tunisia Open Data MCP and its repository is `tunisia-open-data-mcp`. Documents, package metadata, each server's `websiteUrl`, the bundle manifests, the software bill of materials and the container image name follow, and a release archive is `tunisia-open-data-mcp-<version>-<target>.tar.gz`. Program names, tool names, arguments, result fields and `TN_` variables keep theirs (#482).
- 2026-12-21: the owner renamed the repository on GitHub to `tunisia-open-data-mcp` and gave it a description, which settles item OA-43 of the owner page, the rename. GitHub redirects the old address for web links and for git (#482).
- 2026-12-21: the owner made the repository public, which settles item OA-02 of the owner page, the choice of visibility. A pattern search of every commit reachable from any branch, 1,073 of them, for ten kinds of credential found none. That search is not a full secret scan (#68).
- Requests to the portals carry `User-Agent: tunisia-open-data-mcp/<version>` (#482).
- The drift baseline is kept in a folder named `tunisia-open-data-mcp` under the platform's state directory. A baseline written under the old folder name is not read, so the first run writes a new one; `TN_DRIFT_BASELINE` still names the file outright (#482).
- `list_portals` returns the dataset counts of 2026-12-21: 2,953 for the national catalogue (2,946 on 2026-12-11) and 1,167 for agridata (1,164). Openculture's count is unchanged at 328 and carries the new date. Transport's stays 136, dated 2026-08-01, because its catalogue did not answer (#484).
- The culture resource map is stamped 2026-12-21, the day its nine pinned resources were last checked against the portal, so `map_validated_at` returns that date (#484).
- Every earlier version takes a number below 1.0.0, in its order: the versions cut as 1.0.0 to 1.10.0 are 0.7.0 to 0.17.0, and 0.1.0 to 0.6.0 keep theirs. [How the versions were renumbered](#how-the-versions-were-renumbered) has the table, and ADR-0016 the commit of each (#483).

### Added

- `tests/conformance/golden/release-history.txt` lists every version with the number it carried before and its commit. A conformance test holds the changelog headings, the table in this file and ADR-0016 to it and checks that each commit's manifest carried the listed number, and `scripts/check-contract-change.sh` reads the list to find a renumbered version's commit (#483).

### Fixed

- The live survey of download hosts counts the three hosts taken off the allowlist in #209 and #384 as refused on purpose. It reported them as hosts nobody had classified, and failed (#484).
- The live check of download hosts records `www.cmam.tn` as withheld and answering. It treated every withheld host as recorded dead, so it reported this one as a host that had come back (#484).

### Documentation

- `docs/07-reference/REVERIFY-2026-12-21.md` records what every portal answered on the release date: dataset counts, publisher update dates, licence identifiers, the certificate chain of the three pinned hosts, and the two portals that did not answer, transport and INS. The portal matrix, the endpoint reference, the specifications and the runbooks quote it (#484).
- `docs/06-runbooks/release-local.md` heads each run record with the version's new number, keeps commands and output as they were on the day, and records the build of 0.17.0 (#483).
- `docs/04-ops-reference/PERFORMANCE.md` records the allocator measurement of 2026-12-21: with mimalloc `tn-opendata-mcp` started and answered faster and held 2.4 to 2.7 times the memory, over the release budget, so the static programs keep musl's allocator (#480).
- `docs/04-ops-reference/PERFORMANCE.md` takes its tool-call table and its peak-memory figures from the committed baseline `tests/conformance/perf/baseline-2026-12-19-release.json`, which the page's own table had drifted from, names the version each figure was measured on, and says that no figure was measured again on 1.0.0 (#485).
- `docs/01-program/THREAT-MODEL.md` and `SECURITY.md` say that argument length limits and the worker process for legacy XLS and PDF are built; both pages still called them decided and not built (#485).
- `docs/01-program/OWNER-ACTIONS.md` gives the steps to publish 1.0.0 and to tag every version, which the agent's session is refused, and `docs/06-runbooks/release-local.md` holds the commands. The release workflow is disabled in the repository's settings until the tags are pushed (#483, #485).
- `README.md` gives the keyword counts of `RECON-2026-08.md` for datasets the national catalogue also carries, in place of a figure no record holds; `docs/04-ops-reference/OBSERVABILITY.md` takes its cached-call figure from the performance page; and the pages that quote the DataStore share give its date, 2026-08-17 (#485).

## v0.17.0 — 2026-12-21

Version 0.17.0 answers `tools/list` from a list built once per process. On the build machine that took `tn-opendata-mcp` from 204 to 1,338 requests per second on one HTTP connection and from 45 to 2,808 on eight, and put it ahead of a reference server on the official Python SDK, which 0.16.0 trailed on that request. The official Python and TypeScript SDK clients and Claude Code were run against the programs for the first time, and what they found is fixed here: output schemas no longer carry Rust number formats, a refused argument is explained in plain words, and the descriptions say which tool to pick. No field is removed or retyped.

### Added

- `tests/sdk-interop/run.sh` runs the official Python and TypeScript SDK clients against the built programs with no network. The run of 2026-12-21 made 1,368 checks and none failed: `docs/07-reference/SECOND-CLIENT-RUN.md` (#475).
- `scripts/bench-compare/run.sh` measures a program beside a reference server on the official Python SDK. The run of 2026-12-21 is in `docs/04-ops-reference/PERFORMANCE.md` (#474).
- `scripts/assistant-session.sh` runs Claude Code against `tn-opendata-mcp` and `tn-ins-mcp` with no network. The run of 2026-12-21 is the first row of `docs/07-reference/CLIENT-VERIFICATION.md` (#478).

### Changed

- The first sentence of each `search` and `search_tunisian_open_data` description says which to pick, `fetch` and each `find_*` tool say when to prefer them to the general tools, `list_portals` says what an unavailable portal means for the next call, and each of its entries gains `checked_at_utc`, the check time as RFC 3339 text beside the Unix `checked_at` (#478).
- A refused argument is explained in plain words: the message keeps the value that was sent and what is accepted, without the Rust wording an assistant had to decode (#478).

### Fixed

- Output schemas no longer carry the Rust number formats (`uint`, `uint32`, `uint64`, `int64`, `double`), so a client's validator logs no unknown-format warning; no field is removed or retyped, and `tools/list` is between 66 and 1,416 bytes smaller per program (#477).
- `tools/list` is computed once per server and reused. It was rebuilt on every call, which took longer than a reference server on the official Python SDK and slowed further when callers arrived together; the figures before and after are in `docs/04-ops-reference/PERFORMANCE.md` (#479).

### Documentation

- The 0.16.0 release run of 2026-12-21 is recorded in `docs/06-runbooks/release-local.md`, and the owner's page lists the changelog's form among the decisions already taken (#345).
- The compatibility page says what is compiled, linked, run and tested on each system. The programs compile and link for Windows and type-check for macOS (2026-12-21); none was run there (#476).

## v0.16.0 — 2026-12-21

A minor version: results say more about the values they carry, a text cut at its limit says so, and the documentation is rewritten for its readers. No tool was renamed or removed, and no output field was removed or retyped.

What may need a change on your side: a text cut at its limit now ends in ` [… truncated]`. The marker is counted inside the limit, so the string is never longer than before and the kept text is at least 14 characters shorter. The Unicode line and paragraph separators (U+2028 and U+2029) arrive as a newline in results and are dropped from identifiers (#319).

What results gain: the tabular tools count, per column, the returned cells that are missing, empty or an unexplained marker, and the climate tool returns the same counts by field (#358). `field_classes` declares more of the fields this product computes, converts or joins (#184). Both are additions.

### Added

- `query_tabular_dataset` and `read_tabular_resource` count, per column, the returned cells that are missing, empty or an unexplained marker (`value_states`), and `get_climate_observations` returns the same counts by field. No cell is tagged and the cells are unchanged (#358).
- `field_classes` also declares what the tabular, INS, taxi-line and climate tools compute, convert or join, in the four classes of ADR-0001 (#184).

### Changed

- `Claude.md` is renamed `CLAUDE.md`, the name Claude Code loads by itself; every link, script and test follows (#68).
- Each change in this file is one line under its kind, and a migration note keeps its own section (#456).

### Fixed

- A text cut at its limit ends in ` [… truncated]`, inside the limit, and the cut never separates a letter from its marks; U+2028 and U+2029 become a newline (#319).
- The release route packs no bundle for a Linux target other than x86_64 and says so in words, and `scripts/package-mcpb.sh` reports a program that does not start (#395).

### Documentation

- Fifteen more diagrams, and a diagram on every page that explains a flow (#454).
- `docs/02-server-specs/MCP-01-data-gov-tn.md` is rewritten in the layout of the other specifications, and `docs/05-architecture/repo-architecture.md` is corrected against the tree (#456).
- The security model, the known limitations, the deployment, observability, release and standards references, the owner's page, the contributing guide and eleven smaller pages are rewritten for one reader each; an independent checker compared each with the version before (#456).
- The compatibility policy, the tool reference, the performance page and the two value references are restructured: an opening that says what the page answers, a contents list, short table cells and a section for each long explanation. An independent checker compared each with the version before (#456).
- The 0.15.0 release run of 2026-12-20, the first with a Linux ARM archive, is recorded in `docs/06-runbooks/release-local.md` (#395).

## v0.15.0 — 2026-12-20

A minor version: arguments are checked before a portal is asked, results and errors say more, and the release route gains a Linux ARM archive. No tool was renamed or removed, and no output field was removed or retyped.

- **What may need a change on your side.** Every text argument now takes at most 256 characters and a list at most 16 entries (`tags` 10, `indicators` 20). A call over a limit, a `sort` or `fields` entry the resource does not have, or a malformed dataset or resource id is refused as `invalid_arguments` before any portal request (#213, #214, #341, #363). The limits are in each tool's input schema.
- **Results and errors say more.** The fields named for Arabic carry a script label (#257). A tool error names the portals to try and the delay a portal asked for (#155). The tool reference states the most upstream requests one call of each tool makes (#362). The three place tools say where the full source row can be read (#343).
- **Results corrected.** Region hits of `search_ins_indicators` (#262), the window of the climate tools (#283), a year 0 on an INS cube that declares one year (#282), duplicates in the interior catalogue index (#340) and a legacy `.xls` environment workbook (#294).
- **Hardening.** Text from a client or a portal can no longer forge a log line (#222). An INS document that hides a DOCTYPE behind a long comment is refused (#259). A tool schema that refers to itself cannot crash a server at start (#334).
- **Performance, measured and held.** `search_ins_indicators` is about three times faster on a 7,361-element dimension (#198). Tests hold the release programs' size, start-up, tool-list bytes and memory to budgets, and `docs/04-ops-reference/PERFORMANCE.md` lists each figure with the test that holds it (#457).
- **Every program answers `--version` and `--help`** and exits (#451).
- **Release route.** On a machine with the zig tools it builds a Linux ARM archive and starts the ARM programs under an emulator (#395). It writes one MCP Registry `server.json` for each bundle (#189).
- **Documentation.** The README is rewritten around a table that reaches every document, 27 diagrams are images, old documents are removed, and one page lists what waits on the repository owner (#455, #454, #316, #68).
- **Not checked:** no assistant was run against this version. The first fuzzing run was two minutes a target (#260). The MCP Registry has not been asked to accept the files.

### Security

- An HTTP proxy variable bypasses the public-address check: this is now documented, and the server warns when one is set (#287).

### Added

- The contributor guide lists what a tool change touches (#192).
- Every tool is classed as platform or domain (#356).
- Performance budgets with guards, and a page mapping each standard to its proof (#457).
- Tool errors name the portals to try and the delay a portal asked for; a cut error message says so (#155).
- Every server program answers `--version` and `--help` (DOC-27, #451).
- Hostile seeds for the INS fuzz target, and a stable-toolchain replay of them (#260).
- A first libFuzzer run of all nine targets, with no crash (#260).
- A test fails when the PDF libraries move away from the versions the PDF guard was measured on (#271).
- A test that the row-reading path returns source values unchanged, apart from three named changes (#357).
- The remaining leftovers of the older roadmap epics are settled (#451).
- The local release route builds and tests a Linux ARM archive (#395).
- The release route writes a validated MCP Registry `server.json` for each bundle (#189).

### Changed

- Every text, list and map argument has a size limit, and the CKAN client caps its own paging (#213).
- `sort` and `fields` are checked against the resource's columns, and search filters are validated (#214).
- Malformed identifiers are refused before any portal request (#341).
- The interior dataset and division tools keep hyphenated names, offer a row window and say how a source fails (#279).
- The interior catalogue index is de-duplicated and checked against the portal's total (#340).
- Workflow actions bumped, not exercised (#441, #442, #443, #444).
- Nine small leftovers of the older roadmap (#451).
- Get_ins_observations takes at most 20 indicator keys, stated in the schema (#363).
- `get_ins_observations` names large answers in under a millisecond, and `search_ins_indicators` is about three times faster (#198).
- Every tool states the most upstream requests one call makes, and a test counts them (#362, #113).
- A long-running CKAN client re-probes its portal, and a dropped probe frees its slot (#281).
- Four guards that held less than they said (#451).
- `title_ar` and `notes_ar` say which script they hold, and `fetch` no longer prints a title twice (#257).
- The place tools say where to read the full source row (#343).
- One table decides which tool reads a resource (#266).

### Fixed

- A legacy `.xls` environment workbook is read as `.xls`, and the header flag is documented as what it tests (#294).
- Region hits of `search_ins_indicators` no longer say `measurable: false` (#262).
- The climate tools count only what is in the window and say what they did not read (#283).
- The shared paging and size helpers state only what they know (#308).
- The disk cache no longer serves entries when the clock reads before 1970 (#286).
- Persisted cache entries are versioned, and disk writes cannot go out of order (#280).
- Runbooks no longer fetch a trust certificate over plain HTTP (#254).
- The description length rule measures the author's words (#192).
- Text a client or a portal sent can no longer forge a log line (#222).
- Two conformance tests no longer leave a gap or a stray directory (#311).
- An INS document that hides a DOCTYPE behind a long comment is refused (#259).
- The guard against `curl -k` now catches `curl -sk` (#246).
- A tool schema that refers to itself cannot crash a server at start (#334).
- An INS cube that declares only one year no longer reports a year 0 (#282).
- A client that stops reading progress notifications no longer holds a call past its deadline (#180).

### Documentation

- Old and duplicate documents removed; DOCS-INDEX.md is the one index (#316).
- The never-published 0.x notes leave the changelog (#317).
- Decision records are checked, and one precedence rule decides between documents (#315).
- The documentation's diagrams are images (#454).
- The README is rewritten and maps every document (#455).
- One page lists what waits on the repository owner (#68).
- Forty documents rewritten for one reader each (#456).
- Eleven more diagrams (#454).
- The nine portal specifications, the glossary and the data model reference rewritten (#456).
- Ten more diagrams, one per portal specification and one for the result envelope (#454).
- Why the CKAN client offers no SQL query (#218).
- Which hosted clients accept a static header credential, read from vendor pages (#367).
- The owner's page takes the last leftovers of the older roadmap (#451, #189).

## v0.14.0 — 2026-12-19

A minor version: one tool gains a table preview for assistants that support MCP Apps. No tool was renamed or removed, and no result changed.

- **Table preview.** An assistant that supports MCP Apps can show the rows `read_tabular_resource` returns as a table the person can sort. The tool result is the same for every assistant (#445).
- **A second capability on five programs.** The programs that list `read_tabular_resource` now declare `resources` and serve one static page. A client that lists resources sees one entry; no portal data is a resource. `tn-ins-mcp`, `tn-environnement-mcp` and `tn-interieur-mcp` are unchanged.
- **Tool list.** The description of `read_tabular_resource` gains one sentence and the tool gains two `_meta` keys: 210 bytes more in the tool list of each of those five programs.
- **A third-party script is now inside those programs**, with its notices in `THIRD-PARTY-NOTICES.txt` in the archive and in each bundle.
- **Not checked:** no assistant has shown the page. It was checked in a headless browser against the MCP Apps SDK's own host code.

### Added

- A table preview for assistants that support MCP Apps (#445).

## v0.13.0 — 2026-12-19

A minor version: it adds two optional result fields and a new way to install. No tool was renamed or removed, and no result field was removed or retyped.

- **One-file install.** Each of the four servers is also packed as an MCP Bundle (`.mcpb`), for Linux x86_64. The bundles are not signed, and none is built for macOS or Windows yet (#439).
- **Legacy XLS and PDF files are parsed in a worker process** that the server stops when it passes 28 seconds or 512 MiB, so one hostile file cannot take the server with it (#369, #370). A PDF the worker cannot finish is refused from memory for a minute (#437).
- **New result fields.** An INS point with no value says why (`value_state`), and climate observations count the rows whose date could not be read (`unreadable_dates`) (#358, #314).
- **Measured, not estimated.** An offline harness records each tool's latency, bytes and memory, the heaviest legal call of each tool is held to a budget, and response sizes are tabled (#147, #241, #364).
- **Dependencies.** rmcp 3.16.0 and the other lockfile updates, one XML parser (quick-xml 0.42) and scraper 0.29; `lopdf` and `weezl` are held with the reason recorded (#304, #438).
- **Documents.** The README is rewritten and shorter; ten reference documents are edited into plain words; a glossary, a protocol-feature table and a bundle reference are new (#431, #432, #434, #359, #174).

### Security

- Legacy XLS and PDF files are read in a worker process (#369).

### Added

- Each server can be packed as one MCP Bundle file (#439).
- Measured memory and time of the crafted XLS, PDF and nested XML inputs, and the worker's ceiling (#370).
- The pull request template asks for the security review of each change class (#376).
- An offline performance harness measures each tool's latency, upstream requests, bytes and memory on the recorded fixtures (#147).
- The heaviest legal call of each tool is measured for CPU time and peak memory and held to a recorded budget (#241).
- A table of response size per tool and envelope part on the recorded fixtures, with its regenerating command (#364).
- An INS point with no value says why, and a page records which value states each source shows (#358).
- A glossary and a crosswalk, with a test that every output term is defined (#359).
- The MCP wire behaviour inherited from the SDK is pinned over raw HTTP (#172).
- A second MCP client and the single-portal binaries are covered (#173).

### Changed

- The twelve open Dependabot pull requests are settled (#438).
- The architecture document lists every place a new CKAN portal touches (#207).
- Parser crates brought to one XML parser and the current HTML parser, with the held ones recorded (#304).
- The deployment guide and the observability reference edited into plain words (#434).
- Eight documents edited into plain words (#432).
- The README rewritten in plain words, shorter, with a guard on its length (#431).

### Fixed

- A PDF the worker cannot finish is refused from memory for a minute (#437).
- Comments and one settings row that no longer matched the code (#300).
- An error message, a policy sentence and a request count that did not match the code (#307).
- The deployment guide states the request rates the code applies (#251).
- Four places where reference documents contradicted each other or the code (#252).
- The survey script dates its own runs, and the licence comment names the one copyleft licence allowed (#250).
- The certificate file's header names the hosts and the test that exist (#290).
- Numbers and dates are read by one shared parser in every crate (#314).
- A table that lost columns to the column cap asks for a caveat (#268).

### Documentation

- Protocol-feature support and client-capability behaviour, checked by tests (#174).

## v0.12.1 — 2026-12-19

Everything merged after the 0.12.0 cut; fixes, tests and documents only, and no tool gained or
lost an argument or a result field. Each server's instructions now end with a short paragraph
saying that the servers show the current view only: no earlier versions, no revisions and no
as-known-at queries. The README and the compatibility policy list what the quality signals
do not measure. A threat model, a data-handling statement and security sections of the
incident runbook are added, with the steps that need a person listed on the owner's issue.
The release check now finds the previous release on `main`, so a release built there is
compared with the one before it.

### Security

- Accepted security positions are written down and pinned (#372).
- Threat model added (#225).
- Security incidents in the incident runbook (#227).

### Changed

- The servers say they show the current view only (#373).

### Fixed

- The contract-change check finds the previous release on `main` (#427).

### Documentation

- The README and the compatibility policy say what is not measured, and a test keeps the quality signals in step (#361).
- Data-handling statement (#226).

## v0.12.0 — 2026-12-19

Everything merged after the 0.11.0 cut. A governorate gazetteer, taken from the statistics
institute's own region dimension, gives each of the 24 governorates its INS and ISO 3166-2
codes: administrative divisions, taxi lines, INS search and INS observations now carry the
codes in their results, and a place filter accepts a code as well as a name. Name comparison
handles Unicode variants, no-break spaces, full-width and Arabic presentation forms. Every
tool's contract is now pinned for all eight programs, with their instructions and one
recorded answer per tool family, and the gate fails when a contract change has no changelog
entry. Seven issues that had been kept open for one unmet point are finished, among them
the hostile-portal sweeps, which now call every tool of all four servers with and without
every optional argument.

**One change tightens behaviour; read this before upgrading.** A `governorate` filter no
longer matches by partial text (#228): `Tunisie` no longer matches `Tunis`, and `Arous` no
longer matches `Ben Arous`. A filter matches a governorate's name, a listed spelling or a
code, or a text in which every word of the filter is a whole word. To migrate, pass the
full name or a code such as `TN-61`; the error for an unknown name lists the known ones.
A wrong place was judged worse than none.

No tool was renamed or removed, and no result field was removed or retyped. Results gained
optional fields (`ins_code`, `iso_code`, `region_ins_code`, `region_iso_code`,
`match_kind`), so this is a minor version under
[`COMPATIBILITY.md`](docs/01-program/COMPATIBILITY.md). It is built and checked like the
releases before it, by `scripts/release-local.sh`; the gate every change in it passed is
`./scripts/ci-local.sh` on the exact commit.

### Added

- The golden contract record pins all eight binaries, their instructions and one recorded answer per tool family (#201).
- A change to the tool contract needs its changelog entry, and the gate checks it (#202).
- A versioned gazetteer gives each governorate its INS and ISO codes (#224).

### Changed

- The CKAN server instructions name TSV, and the README says which client steps were not run (#411).
- `search` and `fetch` are held to the facts the typed tools return, and a new tool answers an overlap checklist (#217).
- Place filters match by code and whole words, and say how they matched (#228).
- Name comparison handles Unicode variants, no-break spaces and the Tunisian gaf (#229).
- The culture tool description separates rows surveyed from places returned (#264).

## v0.11.0 — 2026-12-19

Everything merged after the 0.10.0 cut. The Interior reader keeps the governorate column in
tables with spanned cells, no longer mistakes a real page for the home page, never caches a
refused page, and refuses an extra row such as a totals line instead of joining a 25th
governorate. INS answers are compared with what was asked, an invented dimension id is
refused before any request, and catalogue descriptions keep characters written as XML
references. Every successful result is cleaned of hidden and control characters at
dispatch, and the INS cache folder and the remote token file are checked for owner, mode
and size before use. The tool reference's argument tables and the figures quoted in tool
text are now checked against the tool schemas and their sources, and a client verification
log replaces the unbacked "Tested" labels for Claude Desktop and Cursor.

**Two changes tighten behaviour; read these before upgrading.**

- `get_ins_observations` accepts at most 20 indicator keys (#363). A longer list is refused
  before the portal is asked anything. To migrate, split the keys over several calls.
- In remote mode (`TN_MCP_TRANSPORT=http`) the two portals that serve no HTTPS, INS and
  openculture, are refused unless the operator sets `TN_REFUSE_PLAINTEXT=0` (#371). Over
  stdio nothing changes. To migrate, a remote operator who needs those portals sets
  `TN_REFUSE_PLAINTEXT=0` and accepts that their answers travel unencrypted between the
  portal and the server.

Under the table in [`COMPATIBILITY.md`](docs/01-program/COMPATIBILITY.md) a narrowed input
is a major change. These two are taken in a minor version because no version had been
published when they merged: as of 2026-12-19 the repository has no tag and no release page.
The compatibility document records the exception and says that after the first published
version a change like either of these takes a major version. No tool was renamed or
removed, and no result field was removed or retyped. It is built and checked like the
releases before it, by `scripts/release-local.sh`; the gate every change in it passed is
`./scripts/ci-local.sh` on the exact commit.

### Security

- The INS disk cache and the remote token file are checked for owner, mode and size before use (#320).
- Every successful tool result is cleaned of hidden and control characters at dispatch (#335).
- Remote mode refuses plaintext portals by default (#371).

### Added

- Interior generic search is covered by the cache-date test (#380).
- The tool reference's argument tables are checked against the tool schemas (#239).
- Client configurations for every v1 target (#190).

### Changed

- Get_ins_observations takes at most 20 indicator keys, stated in the schema (#363).

### Fixed

- INS answers are checked against what was asked, and an invented dimension id is refused (#261).
- Monthly INS data is pinned by tests, border text is kept, and the year bounds are stated as whole years (#263).
- INS catalogue descriptions keep characters written as XML entity or numeric references (#342).
- Interior tables with row-spanned cells keep their governorate column (#292).
- The Interior home-page check no longer misfires, and a refused page is never cached (#293).
- Interior administrative divisions refuse an extra row instead of adding a 25th governorate (#295).

### Documentation

- INS documentation matches the code (#253).
- Quoted statistics are bound to their measurements (#264).
- Client support claims need a dated record (#175).
- Which hosted clients accept a static header credential (#367).

## v0.10.0 — 2026-12-19

Everything merged after the 0.9.0 cut. A server now refuses excess work at once instead of
queueing it: three settings cap the tool calls in flight, the calls in flight for one
portal and the downloaded files held, and a refused call gets a retryable `budget_exceeded`
error. Each tool call logs per-stage timings at debug level, and the metrics gain response
sizes, in-flight calls and an ordered latency histogram. The drift baseline is safe to share
between processes. In remote mode a call that is running when the server is asked to stop is
answered instead of aborted, and every request leaves one structured security event. The
tool reference says which output fields the interface owns and what each tool does to the
data, and a data-semantics reference states how numbers, nulls, dates and units behave.

No tool was renamed or removed and no tool argument or result schema changed since 0.9.0.
Every server gained three admission settings with working defaults, and a call can now be
refused as busy where it used to wait, so this is a minor version under
[`COMPATIBILITY.md`](docs/01-program/COMPATIBILITY.md). It is built and checked like the
releases before it, by `scripts/release-local.sh`; the gate every change in it passed is
`./scripts/ci-local.sh` on the exact commit.

### Added

- The remote edge writes one structured security event per request and one at start-up (#365).
- The server refuses excess work at once instead of queueing it, and bounds the downloaded files it holds (#161).
- Per-stage spans, per-tool response bytes and in-flight calls, and an ordered cumulative latency histogram (#170).

### Fixed

- A call running when the server is asked to stop is answered instead of aborted (#299).
- The drift baseline is written safely by several processes, and a reported change stays reported (#240).

### Documentation

- The tool reference says which output fields the interface owns and which come from the portal (#203).
- A data-semantics reference states how numbers, nulls, dates and units behave for every tool (#234).
- The tool reference lists what each tool does to the data, and the decision on a transformations list is recorded (#185).

## v0.9.0 — 2026-12-19

Everything merged after the 0.8.0 cut. Remote mode re-reads its token file while it runs,
counts refused requests, keeps its rate limit per token, limits the total time a request
body may take, and refuses zero limits and placeholder tokens at startup. Every documented
drift signal is now emitted, and a parse that outlives its caller is counted and reported.
The failure policy, the tool-contract conventions and a query-capability table are written
down and checked against the tool schemas; the README lists the licence value observed for
each source.

No tool was renamed or removed and no tool argument or result schema changed since 0.8.0.
Remote mode gained settings and readiness fields, and a remote server whose configuration
has a zero limit or a placeholder token no longer starts, so this is a minor version under
[`COMPATIBILITY.md`](docs/01-program/COMPATIBILITY.md). It is built and checked like the
releases before it, by `scripts/release-local.sh`; the gate every change in it passed is
`./scripts/ci-local.sh` on the exact commit.

### Changed

- The remote edge limits the total time a request body may take to arrive (#297).
- The remote edge refuses zero limits, trims the transport value and pauses after accept failures (#298).
- The hosted example ships no token, and the server refuses placeholder tokens (#248).
- Every drift signal in the operations reference is now emitted, and the interior server reports markup changes (#205).
- A parse that outlives its caller is counted, and a full set of such parses is reported at once (#321).
- The remote edge re-reads its token file, so a removed token is refused within seconds (#219).
- The remote edge counts refused requests and logs the peer, with the refusal log sampled (#220).
- The remote edge's rate limit is kept per token, with a server-wide ceiling behind it (#249).

### Documentation

- The failure policy is written down, and the sibling-portal fallback claims are corrected (#156).
- The tool reference states what `limit` counts, the order and the null rules for every tool (#215).
- A table states what each tool can filter, sort, project, range and page by, and where it runs (#216).
- The README lists the licence value observed for each source (#182).
- The cache policy and runbook match what the code does (#187).

## v0.8.0 — 2026-12-19

Everything merged after the 0.7.0 cut. Results now carry the producer, the licence as
published and the source's update date; file reads, listings and fan-outs are cached and
bounded; every paged tool refuses an offset past the end in the same way; spreadsheets are
read without silent alteration and say what was cut or guessed; search hits name their
portal and retrieval time; a redirect loop is an error, not data. The README was rewritten
for a first-time user and its reference material moved under `docs/`, and every living
document was read against the code and corrected.

No tool was renamed or removed and no input schema changed since 0.7.0. Results gained
fields that are always present (`source.terms`, and `portal`, `retrieved_at` and `terms` on
search hits) and `list_portals` gained the reachability value `refused`: additions, so this
is a minor version under [`COMPATIBILITY.md`](docs/01-program/COMPATIBILITY.md). It is built
and checked like 0.7.0, by `scripts/release-local.sh`; the gate every change in it passed is
`./scripts/ci-local.sh` on the exact commit.

### Security

- Untrusted-content gaps closed (#211).
- Read-only behaviour is enforced at the HTTP client and verified at run time (#212).
- `www.cmam.tn` is no longer a download host (#384).

### Added

- Results state the covered period and the declared update frequency (#165).
- Results declare which fields were calculated or merged here (#184).
- `get_resource_schema` returns the portal's own column labels and notes (#235).
- Free-text searches that return nothing name the other language to try (#360).
- Reuse-conditions register for every served source and allowlisted host (#168).
- Results carry the producer, the licence as published and the source's update date (#178).
- Joined, reshaped and cached results list their source-terms ids and say when they are derived (#179).
- A dated register of portal datasets and columns that may hold person-level data (#230).

### Changed

- The README rewritten for a first-time reader; its reference material moved to `docs/` (#405).
- A cache refresh has a deadline, serves the stale value meanwhile and stops when nobody waits (#151).
- A file that fails in a way that repeats is remembered for a minute (#167).
- Climate units are never "unknown", and periods and dinar units gain normalised companions (#233).
- Every living document read against the code after the 0.7.0 release (#406).
- Search hits name their portal and retrieval time, and fetch marks harvested copies (#166).
- Rows dropped by validation are counted in the result (#158).
- Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped (#160).
- The source reconnaissance entry template asks about personal data (#377).

### Fixed

- One upstream request has an overall time budget (#149).
- A redirect loop or an unfollowed 3xx is an error, not data (#210).
- Hints and argument text are accurate about dead hosts, unsupported features and the default portal (#255).
- Taxi and place tools no longer drop resources or ignore location arguments (#284).
- Numbers and dates in spreadsheets are no longer silently misread (#196).
- XLS, XLSX and CSV apply the same column, row and cell caps, and a sheet cut by the column cap is no longer read as empty (#270).
- Row tools address columns with control characters, and the name resolver stops picking counts and file names (#285).
- Cut workbook cells are reported, delimited detection is fuzzed, and the tool description names the reading caveats (#382).
- `fetch` reads or refuses every resource id a fetched dataset lists, PDFs included (#181).
- Paged tools refuse an offset past the end alike, and the Environment `fetch` says when it is partial (#154).
- Paging a place listing or a PDF no longer reads the portal again on every page (#157).
- Climate date windows older than the newest 2,000 rows return rows or state the oldest date read (#188).
- Cached file reads no longer call `resource_show`, and the parsed-file key names the portal (#153).
- The release page notes of a local release fit a release page (#394).
- The release SBOM is generated from the tag being released (#242).
- The release container image carries a CA trust store (#244).
- CKAN results state the true cause of a failure (#256).

### Documentation

- The runbook says plainly that the Linux ARM archive is built on an ARM machine (#395).
- The tag workflow says plainly that the release workflow is started by hand (#243).

## v0.7.0 — 2026-12-18, the first version built as a release

The first version with a release. It holds everything since v0.6.0, which was a version
number in this file and never a published release. It is built and checked by
`scripts/release-local.sh` on a maintainer's machine, because GitHub Actions is not counted
on; the gate that every change in it passed is `./scripts/ci-local.sh`, run on the exact
commit. Pre-built archives exist for Linux; macOS and Windows build from source. There are
no build-provenance attestations and no container image in this release.

### Security

- Hostile spreadsheet and PDF files stay within their memory and time bounds (#208).
- Two dead openbaladiati hosts are no longer download hosts (#209).
- The dependency scan passes again, covers the fuzz lockfile, and gates a release (#236).
- The remote edge: tokens from a file, no repetitive tokens, a quieter readiness probe (SEC-24, SEC-25, M10 #72); CODEOWNERS names a real owner (CI-24, M13 #75).
- The pinned Sectigo intermediate is checked for revocation every week (SEC-29, M16 #78).
- No connection is held by a client that stops making progress (SEC-17 follow-up, M10 review).
- Refusals are said as refusals; no redirect steps down from HTTPS (DOC-21 and SEC-22 follow-up, M10 review).
- Three gaps in the outbound checks closed (SEC-22 follow-up, M10 review).
- Every invisible default-ignorable character is removed; the kept marks' risk is stated (M10 review).
- Every server's tools are checked against a hostile upstream; ten more leaks closed (SEC-10, M10).
- `TN_REFUSE_PLAINTEXT=1` refuses every plaintext request; `SECURITY.md` corrected (DOC-21).
- Debug logging no longer writes portal payloads (SEC-26).
- Portals are contacted on their standard port, and a name that resolves to a private address is refused (SEC-22).
- Idle keep-alive and quiet HTTP/2 connections are closed; the startup line names the Origin policy.
- Remote mode closes silent and slow connections, and caps how many it holds (SEC-17).
- Remote mode refuses a browser page it was not told about (SEC-18, MCP-08).
- Portal text is checked by behaviour, and errors and links are cleaned too (SEC-10, CODE-25).
- Hidden text is stripped from portal text, by one definition on both roads (SEC-09, CODE-22).
- The PDF guard, reviewed: all eleven findings closed, and parsing charged.
- Three more ways a small XLSX could exhaust memory, closed.
- A PDF page too large to parse is skipped instead of parsed into gigabytes.
- A PDF can no longer abort the server (SEC-02, CODE-02, CODE-20).
- A `Retry-After` date can no longer pin a thread for hours (CODE-04).
- A 1.5 KB workbook no longer aborts the server (SEC-01, CODE-01).
- MSRV 1.88 → 1.89, to take calamine's fix for RUSTSEC-2026-0628.
- The dependency upgrade the Security scan had asked for since September (SEC-03 to SEC-07, MCP-01, CODE-21).

### Added

- A local release route that builds, checks and packages a release without GitHub Actions (#378).
- An architecture audit of the whole repository, and the backlog built from it (#94).
- An answer from a pinned resource map says when the map was last checked (TOOL-26, M12 #74).
- Search by publisher and by tag (TOOL-04, M12 #74).
- The conditions that would reopen a parked decision are checked weekly (ISS-09, ISS-16, M16 #78).
- Tools say they only read, and the surface says it can be cached (MCP-03, MCP-04, MCP-20, TOOL-13, M11).
- The whole tool surface is pinned, not just its names (CODE-18, M11).
- Both lifecycles over real HTTP, and examples that use the handshake they name (MCP-02, DOC-22, M11).
- Every protocol revision the SDK knows is simulated (MCP-02, M11).
- A remote server is checked not to keep the tool names it is asked for (SEC-04).
- The weekly scan reports updates the MSRV holds back (SEC-28).
- A long call says it is still working (MCP-09).
- Fuzz targets for every parser of portal files and pages (SEC-20, CODE-12).
- Guards that keep the closed advisories closed (SEC-06, SEC-19, CODE-21).
- Dependabot for Cargo and GitHub Actions (SEC-14, CI-20).
- A failing Security scan files an issue (CI-03, ISS-01).
- `scripts/ci-local.sh`: what CI runs, run here.
- A whole-repository audit, and the roadmap built from it.
- A TLS guard that reads comments, because the workflow's does.
- The local gauntlet is now the one CI runs, and a guard holds it there.

### Changed

- The local run is the gate of record, and it runs the security scan too (#346).
- The thirteen architecture decisions are taken, and the road to 1.0 is written down (#345).
- INS figures come back as series, each attributed once, and can be paged (TOOL-15, M12 #74).
- The drift run keeps count of an outage and escalates it (CI-05, ISS-24, M16 #78).
- The portal facts re-measured, four months on (DOC-08, ISS-11, M16 #78).
- A portal measurement arrives as a pull request with CI, not a push to `main` (CI-29, M16 #78).
- CI hardened: every job bounded, no token where it is not needed, no input spliced into shell, no lost verdicts (M13, #75).
- A failure is a result the model reads, and an argument error says how to fix it (MCP-05, MCP-06, M11).
- Output schemas are shapes, and the tool lists are 40% of their size (TOOL-14, M11).
- Schemas state the limits the code applies, and arguments are checked against them (TOOL-11, TOOL-12, M11).
- An argument a tool does not take is refused by name (TOOL-08, MCP-23, MCP-22, M11).
- Five documents said runners had been absent since 2026-08-06.
- The branch holding the project's first seventeen days now says so.
- V0.6.0 cut, and the version swept everywhere it is load-bearing.

### Fixed

- The generic `search` names portals that failed or timed out, and errors when none answered (#150).
- A multi-indicator INS answer names each requested indicator that returned no series (#152).
- The Interior `search` tool finds Arabic titles, and a failed Arabic read is no longer "both read" (#291).
- CSV reading says when it guessed the separator or the character set, or cut a cell (#195).
- A cached answer reports when its value was fetched, not when it was read (#159).
- The workbook reader no longer hides merged labels, hidden sheets, unopenable sheets or year headers (#194).
- An INS dimension nested too deep is refused instead of ending the process (#258).
- The rest of the second M12 batch's review: series pages, label requests, portals named, and docs that match (#74).
- Paging that reads every item once, harvest caveats that are true, and dated maps that cannot lie (review of the second M12 batch, #74).
- The cache docs describe the caches that exist (CODE-17, M9 #71); every server names itself and its home (MCP-11, M11 #73).
- A single-portal binary lists only the tools its portal serves (TOOL-06, MCP-07, M12 #74).
- The flagship example matches what ships (DOC-10, M12 #74).
- Every dataset says which portal holds it, and a copy names its original (TOOL-25, M12 #74).
- A long report and a long listing can be read to the end (TOOL-20, M12 #74).
- An English question is searched in French or Arabic (TOOL-19, M12 #74).
- From the adversarial review of TOOL-07, TOOL-10 and TOOL-17: citations (M12 #74).
- From the same review: Arabic names without their article, and a live test that could fail (M12 #74).
- From the same review: figures the date check could not see (M12 #74).
- Interior datasets can be searched in Arabic (TOOL-18, M12 #74).
- An unaccented word finds what the accented one finds (TOOL-16, M12 #74).
- A portal's web firewall is reported as such, not as an outage (M12 #74).
- Arabic and French names of a place reach the same data (TOOL-17, M12 #74).
- A citation names the record, not the portal (TOOL-07, M12 #74).
- Every figure a server's own text states says when it was measured (TOOL-10, M12 #74).
- From the adversarial review of M16: the tools and the checks behind the docs (#78).
- From the adversarial review of M16: what the weekly runs report, and when (#78).
- A workbook's other sheets are named, and any one can be read (TOOL-05, M12 #74).
- The text that routes the model names the tools that exist (TOOL-03, M12 #74).
- The interior ministry's totals rows are returned, not dropped (ISS-12, M16 #78).
- A shortcut over a portal that is down no longer suggests another portal (TOOL-02, M16 #78).
- From the adversarial review of the M11 schema changes (#73).
- A log capture that depended on which test ran first.
- From the adversarial review of the M11 protocol changes.
- What the review of MCP-09 and CODE-15 found.
- A cache hit no longer copies the value, and parsed files are bounded in bytes (CODE-15).
- What the review of CODE-09 found.
- The counters move, and a portal that stops answering is noticed (CODE-09, TOOL-09).
- The Windows leg compiles again, and Windows compilation is checked before a push.
- One rate limit per portal, and no client for a refused host (CODE-16).
- A failure says why, to the operator and to the model (CODE-10).
- One crash no longer turns the INS disk cache off for good (CODE-29).
- The CKAN servers answer at once, and a portal that comes back is used again (CODE-08, TOOL-09, DOC-05).
- Callers queued behind a failing refresh no longer each retry the portal (CODE-06).
- A cancelled call no longer cancels the work other callers wait for, or leaks.
- Parsing no longer holds the async workers, and a call stops when cancelled or too slow (SEC-08, CODE-03, CODE-07).
- A tool that panics is answered instead of abandoned (CODE-05).
- The drift report called a portal unreachable when it had answered (CI-04, TOOL-01).
- A third BSD difference: `sed` brace groups.
- Windows checked the tree out as CRLF and printed paths with backslashes (CODE-14).
- BSD `wc` padding broke the derived-docs generator on macOS.
- Five documents and a test said there were no runners, seven weeks after they returned (DOC-01, CI-16, ISS-02).
- The job named *MSRV (1.88)* compiled with 1.94 (CI-14, CODE-13).
- Two scripts behaved differently under the awk macOS ships (AUD-02).
- A safety-guard step matched its own test, and Windows ran no shell script (CI-01, AUD-03).
- A red CI leg reported its first failure and hid the rest (AUD-04).
- CI was red on every commit of 2026-09-03, on the merits, for two weeks.

### Removed

- Public mode is gone from the remote edge (#366).
  - **Remote mode always asks for a bearer token.** `TN_MCP_AUTH=public` and `TN_MCP_PUBLIC_ACK`, which served every request with no credential, were removed before the first release. A start that still sets either now fails with a message saying the mode was removed and naming `TN_MCP_TOKEN`; any other value of `TN_MCP_AUTH` is still refused. `/readyz` keeps its `auth` field, which now always reads `bearer`. A hosted client that cannot send a bearer token cannot reach these servers. README, the deployment guide, the security model, the compatibility table and the hosted example no longer describe the mode.

### Documentation

- What was flagged, what reached this code, and what closed it (SEC-07).

## How the versions were renumbered

On 2026-12-21 the project took its name, Tunisia Open Data MCP, and its versions were renumbered
so that the first public release is 1.0.0. The decision and each version's commit are in
[ADR-0016](docs/05-architecture/decisions/ADR-0016-project-name-and-release-numbering.md). The
notes above are unchanged apart from the version numbers.

Version 1.1.0 was cut on 2026-12-22, after the renumbering, and never carried another number.
Until 2026-12-21 the number 1.1.0 named the version now numbered 0.8.0.
Version 1.2.0 was cut the same day and never carried another number either.
Until 2026-12-21 the number 1.2.0 named the version now numbered 0.9.0.
Version 1.2.1 was cut the same day. No earlier version carried that number.
Version 1.3.0 was cut the same day and never carried another number.
Until 2026-12-21 the number 1.3.0 named the version now numbered 0.10.0.
Version 1.4.0 was cut on 2026-12-23 and never carried another number.
Until 2026-12-21 the number 1.4.0 named the version now numbered 0.11.0.
Version 1.5.0 was cut on 2026-12-28 and never carried another number.
Until 2026-12-21 the number 1.5.0 named the version now numbered 0.12.0.
Versions 1.6.0 and 1.7.0 were cut the same day and never carried another number.
Until 2026-12-21 the numbers 1.6.0 and 1.7.0 named the versions now numbered 0.13.0 and 0.14.0.

| Version | Numbered until 2026-12-21 | Date |
|---|---|---|
| 1.6.0 | (new) | 2026-12-28 |
| 1.7.0 | (new) | 2026-12-28 |
| 1.9.0 | (new) | 2027-01-01 |
| 1.5.0 | (new) | 2026-12-28 |
| 1.4.0 | (new) | 2026-12-23 |
| 1.3.0 | (new) | 2026-12-22 |
| 1.2.1 | (new) | 2026-12-22 |
| 1.2.0 | (new) | 2026-12-22 |
| 1.1.0 | (new) | 2026-12-22 |
| 1.0.0 | (new) | 2026-12-21 |
| 0.17.0 | 1.10.0 | 2026-12-21 |
| 0.16.0 | 1.9.0 | 2026-12-21 |
| 0.15.0 | 1.8.0 | 2026-12-20 |
| 0.14.0 | 1.7.0 | 2026-12-19 |
| 0.13.0 | 1.6.0 | 2026-12-19 |
| 0.12.1 | 1.5.1 | 2026-12-19 |
| 0.12.0 | 1.5.0 | 2026-12-19 |
| 0.11.0 | 1.4.0 | 2026-12-19 |
| 0.10.0 | 1.3.0 | 2026-12-19 |
| 0.9.0 | 1.2.0 | 2026-12-19 |
| 0.8.0 | 1.1.0 | 2026-12-19 |
| 0.7.0 | 1.0.0 | 2026-12-18 |
| 0.6.0 | 0.6.0 | 2026-09-03 |
| 0.5.0 | 0.5.0 | 2026-08-20 |
| 0.4.0 | 0.4.0 | 2026-08-16 |
| 0.3.0 | 0.3.0 | 2026-08-06 |
| 0.2.0 | 0.2.0 | 2026-08-06 |
| 0.1.0 | 0.1.0 | 2026-08-03 |

No version below 1.0.0 was published: no tag and no release page existed for any of them when
1.0.0 was cut. Where their notes say "release", they mean a version that
`scripts/release-local.sh` built.

Commit subjects, pull request titles and issue text written before 2026-12-21 use the old
numbers. So does any text read with `git show` from a commit before that date.

## Earlier versions

Versions 0.1.0 to 0.6.0 were prepared and never published, and none has a release page. Each gets a tag when 1.0.0 is published, so that its source stays reachable under its number.
Their notes can be read with `git show dc93a5e7f23179e9263382849c72d782f0180015:CHANGELOG.md`.
