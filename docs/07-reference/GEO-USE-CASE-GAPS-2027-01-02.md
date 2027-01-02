# What a Tunisian source would add to five geographic questions

The geography program answers five worked questions from the sources it may read
([design](../05-architecture/geo-design.md#five-questions-followed-through)). For each of them a Tunisian body holds data
that would make the answer better, and nobody has read its site for this project yet. This page lists them, for the person
who reads those sites from Tunisia ([#688](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/688)) and has to
know what to look for first.

Everything in the column "To look for" is reconnaissance: it says what the body's task makes likely, and not what its
site was seen to hold, unless it says so. All sites here answered from Tunis on 2027-01-01, most of them over HTTPS, and
few from abroad ([how this was measured](GEO-RECON-2027-01.md#tunisian-public-sites-that-do-not-answer-from-abroad)).

| Question | Missing today | Tunisian body and site | To look for | What it would change |
|---|---|---|---|---|
| **Exploration near Gafsa** | the rock at the surface. No open map of geology was found, so the program has no indicator for it | Office National des Mines, `www.onm.nat.tn`, over HTTPS | a list or a layer of the sheets of the geological map, with the units of rock, and its terms. Its site showed pictures of maps and price lists | a new indicator, answered by the body that draws the map. Today the answer has an estimate of the magnetic field and a European model of faults |
| | a second list of permits | Ministry of Industry, hydrocarbons directorate, `www.energiemines.gov.tn`, over HTTPS | its two lists of the end of 2025, 12 permits and 57 concessions, in a form that a program can read. They are PDF files of 2026-02-23 | an official check of the register of the state oil company, which has 58 concessions. The lists have no positions, so they can confirm a name and not a place |
| **Rain and plants at Sbikha** | a gauge | Agriculture observatory, `www.onagri.nat.tn`, over HTTPS; water directorate of the ministry of agriculture | the daily rain of a station with its position. The reports are read as tables by `tn-publications-mcp` already, and the directorate's list of stations has positions | a measurement on the spot would come before the grid, and the confidence would rise from `medium` to `high` |
| | the usual rain of the month | Institut National de la Météorologie, `www.meteo.tn`, over HTTPS | normals by station | "more or less than usual". The institute sells its data and reserves its rights, so this needs the owner |
| **The aquifer of Ras Jebel** | the depth of water in wells, and the change from year to year | water directorate of the ministry of agriculture | a yearbook or a table of wells by aquifer | a series. Today the program can say how exposed the aquifer is, and refuses to say whether it loses water |
| **The zone of a place in Sousse** | the plan after 2008 | Ministry of Equipment, planning directorate, `geopau.gov.tn`, over HTTPS; the municipality, `www.commune-sousse.gov.tn`, over plain HTTP | the approved plan in force with its date and decree | whether the zones of 2008 still hold. It would also give other cities a plan, which none has today |
| **The coast of Hammamet** | a measurement of the shore that does not come from the same satellites | Agence de Protection et d'Aménagement du Littoral, `www.apal.nat.tn`, over plain HTTP | profiles or positions of the shore by year, and where sand was added | the independent second source that the answer now says is missing. Sand that was added also explains a shore that grows |

Three things hold for all of them:

- A site is admitted only after its robots file and terms are read, and something on it is counted
  ([ADR-0037](../05-architecture/decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md)).
- A Tunisian source of the same kind of evidence comes before a foreign one, without a change of the program: its entry
  in `crates/tn-geo/data/sources.toml` is enough to move it up. The recorded plans in
  `tests/conformance/golden/geo-plans/` will show it.
- Until then each answer says in `gaps` that a Tunisian body answers for the subject and is not read.
