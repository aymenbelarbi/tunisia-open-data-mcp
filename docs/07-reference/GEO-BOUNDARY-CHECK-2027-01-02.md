# Check of the delegation outlines, 2 January 2027

`find_containing_areas` says which delegation holds a point. It answers from outlines of the World Bank. This page
records how those outlines were checked and how far they agree with two Tunisian public bodies.

Neither side is the legal limit, so a difference below is a disagreement and not an error of one of them.

| Field | Value |
|---|---|
| Outlines checked | `crates/tn-geo/data/delegations.tsv`, SHA-256 `dd3267f388aa0c7d2ac2e4c827cc38d878faab2dd6be7c0e4541a16d5f2b2fc3` |
| Publisher's file | World Bank Global Administrative Divisions, level 2, service data of 2026-08-28, SHA-256 `08d2639f78c9002c925a5f8db4d740fa7ab3aaaede9abbccc65bd3ee35b09056` |
| Checked on | 2027-01-02 |
| Issue | [#734](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/734) |
| Result | Sound file. 94 % of the schools are in the delegation that the ministry of education names. One area south of Sousse is in dispute, and answers there say so |

## Contents

- [The file itself](#the-file-itself)
- [Against the positions of schools](#against-the-positions-of-schools)
- [Against the limits the city of Sousse publishes](#against-the-limits-the-city-of-sousse-publishes)
- [Repeat the checks](#repeat-the-checks)

## The file itself

| Check | Result |
|---|---|
| Delegations | 279, the 279 codes of the 2024 census, each once |
| Rings | 318, all closed, none crosses itself |
| Corners | 38,728; the largest delegation has 396, and the reader accepts up to 250,000 |
| Extent | every corner is in the extent of Tunisia that [ADR-0034](../05-architecture/decisions/ADR-0034-distance-extent-and-borders.md) sets |
| Names | all 279 pair with a census name of the same governorate; seven are spelled differently enough to note (`crates/tn-geo/data/boundary-names.tsv`) |
| Places held twice | none of 100,000 places drawn over the country is inside two delegations |
| Lookup | on the same 100,000 places it gives what a slower method gives, a count of turns around the place |

The direction of a ring does not matter here: the lookup counts how many times a line from the point crosses it.

## Against the positions of schools

The Centre National des Technologies en Éducation publishes a position and a delegation for each school. The outlines
put the position in a delegation too.

| Field | Value |
|---|---|
| Data set | "Coordonnées GPS des établissements scolaires en Tunisie", on the national catalogue |
| Address | <https://catalog.data.gov.tn/dataset/9e84a521-5a90-461a-8fd9-8b30ba85bcc3/resource/ff93e73a-1b67-4f63-bc9a-0ad4f4043789/download/gps_etablissements_scolaires.xls> |
| Dated | 2024-11-04 by the catalogue, downloaded on 2026-12-25 |
| SHA-256 | `25c8f52caeb9e4de6da31c83b9dc7b4bc26923e9ea9975f5dc1710da61ba9549` |
| Rows | 6,104, of which 8 have no usable position in Tunisia |

| The outlines put the school in | Within 1 km of a border | Farther from every border | Together |
|---|---:|---:|---:|
| the delegation the ministry names | 1,744 | 3,987 | **5,731** |
| another one, and the named one is less than 1 km away | 98 | 0 | 98 |
| a delegation created since 2015 out of the named one | 6 | 37 | 43 |
| another delegation of the governorate | 35 | 75 | 110 |
| another governorate | 24 | 69 | 93 |
| no delegation | 2 | 19 | 21 |
| **Schools compared** | **1,909** | **4,187** | **6,096** |

The two agree on 94.0 % of the schools: 91.4 % within 1 km of a border and 95.2 % farther away. In the first column an
answer of `find_containing_areas` lists the delegations on both sides, so it names the ministry's delegation for 1,842
of the 1,909.

Part of the rest is in the positions and not in the outlines. Seven schools of Tunis, for instance, have a latitude
between 36.46 and 36.54, some 30 km south of the city. How many are of that kind in all was not counted.

The ministry writes many delegations otherwise than the census, `El Jem` and not `El djem` for instance. Its spellings
are now names a caller may use (`crates/tn-geo/data/divisions-notes.tsv`).

## Against the limits the city of Sousse publishes

| Field | Value |
|---|---|
| Layer | `Limite_Delegations`, the four delegations inside the municipality |
| Address | <https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/Limite_Delegations/FeatureServer/0> |
| Dated | last edited 2024-08-29, downloaded on 2027-01-02 |
| SHA-256 | `7b1d0a4a8a91d9f927385fa800690d76cec31c832ee6cc8cc67b6ac2061ab50d` |
| Terms | none stated, so the layer is compared with and not copied |

The ground of each of the city's delegations was cut into cells of about 20 m, and each cell looked up in the outlines.

| The city's delegation | Cells | Same in the outlines | Largest part elsewhere |
|---|---:|---:|---|
| 3151 Sousse medina | 15,983 | 96.9 % | 1.9 % in none |
| 3152 Sousse riadh | 16,038 | 99.3 % | 0.4 % in 3153 |
| 3153 Sousse jawhara | 34,506 | 99.2 % | 0.3 % in 3151 |
| 3154 Sousse Sidi Abdelhamid | 44,298 | **68.5 %** | **30.6 % in 3166 Zaouia - Ksiba - Thrayet** |

An earlier comparison of two other sets had reported the shapes of 3153 and 3154 as exchanged. In these outlines they
are not.

One difference is real. The city puts some 5 km² around Ksibet Ech-Chatt in Sidi Abdelhamid, and the World Bank puts
them in Zaouia - Ksiba - Thrayet. The census lists a sector of that name, 315453, under Sidi Abdelhamid, as the city
does. The list of such places is `crates/tn-geo/data/boundary-differences.tsv`, and an answer inside the area names both
delegations and the city.

## Repeat the checks

Download the two files from the addresses above to a folder outside the repository and compare their checksums. The
programs below read local files and make no request.

```sh
cargo run -p tn-geo --example pack_areas -- path/to/outlines.geojson
cargo test -p tn-geo --test containing --test invariants --test divisions
cargo run --release -p tn-geo --example compare_areas -- schools path/to/schools.xls
cargo run --release -p tn-geo --example compare_areas -- sousse path/to/sousse.geojson
```

The first rewrites the outlines and refuses a file in which a ring is open, crosses itself or leaves the extent of Tunisia. The
second runs the counts, the pairing of names and the 100,000 places. The last two print the figures of the two tables.
Repeat them when a new edition of the outlines is recorded, as
[`geo-data.md`](../06-runbooks/geo-data.md) describes, and write a new dated page.
