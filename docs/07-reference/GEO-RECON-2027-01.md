# Geographic sources: what they served in December 2026 and January 2027

<!-- historical-count: section 12 counts the tools that the servers of other publishers
     listed on 2027-01-02. This family has none of them. -->

Which geographic sources on Tunisia answer, what they hold, on which terms, and which of them this
project can read. The sources were examined from 2026-12-25 to 2026-12-31 and every address of a source
in this record was asked again on 2027-01-01. The specifications and the geography crates cite this page.

A source in this record **may** be read under
[ADR-0024](../05-architecture/decisions/ADR-0024-which-public-sources-are-admitted.md) and
[ADR-0037](../05-architecture/decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md). Whether the
product reads it is a separate decision, and the server's specification states it.

## Contents

- [1. How the sources were examined](#1-how-the-sources-were-examined)
- [2. Result in numbers](#2-result-in-numbers)
- [3. National sources](#3-national-sources)
- [4. International sources](#4-international-sources)
- [5. Grids, as their files describe them](#5-grids-as-their-files-describe-them)
- [6. Outlines on the Tunisian catalogues](#6-outlines-on-the-tunisian-catalogues)
- [7. Files behind the figures](#7-files-behind-the-figures)
- [8. Robots files](#8-robots-files)
- [9. Every address asked on 2027-01-01](#9-every-address-asked-on-2027-01-01)
- [10. Where the research broke its own rule](#10-where-the-research-broke-its-own-rule)
- [11. What was not established](#11-what-was-not-established)
- [12. Link or read: which publishers run a server of their own](#12-link-or-read-which-publishers-run-a-server-of-their-own)
- [13. Acts and lists behind the administrative units](#13-acts-and-lists-behind-the-administrative-units)
- [14. From where the sites the programs read answer](#14-from-where-the-sites-the-programs-read-answer)

## 1. How the sources were examined

Two places asked. A machine outside Tunisia read files and services directly, with the client name
`geo-research-probe/1.0`, no cookie, no login and no name sent. A public measurement probe in Tunis read
the Tunisian sites that do not answer from abroad; it returns at most the first 10,000 characters of an
answer, as text, so a workbook cannot be read through it.

On 2027-01-01 the robots file of a host was read before anything else on it. Each address then got one
request for its first 65,536 bytes (`Range: bytes=0-65535`), and section 9 gives the time, the status, the
size and the SHA-256 of the bytes that came back. A server that ignores the range sends the whole file;
the reading stopped at the same length. Hosts were asked side by side, and one host got one request at a
time.

The eight questions of the
[entry template](RECON-2026-08.md#7-entry-template-for-a-new-source) are answered in these places:
identity, size and limits in sections 3 to 5, what answered in section 9, terms in the "Terms" column,
personal data in section 3, refuted claims and what was not examined in section 11.

## 2. Result in numbers

| Result | Sources |
|---|---|
| May be read, national (a Tunisian body answers for the content) | 22 |
| May be read, international | 65 |
| Answers inside Tunisia, content not read yet (groups of sites) | 13 |
| Waits for the owner: the publisher sells the data or reserves its rights | 6 |
| Lead: a page or a paper names the data, and no address for it was found | 73 |
| Restricted: an account, a robot check, a robots file or the terms close it, or it was not meant for the public | 40 |
| Did not answer from anywhere | 6 |
| Out of scope, or a copy of another source | 6 |
| **Examined** | **231** |

A restricted source and a lead are counted and never named, in this record or anywhere else in the
repository.

On 2027-01-02 the numbers changed by two: see the [last row of section 10](#10-where-the-research-broke-its-own-rule).

## 3. National sources

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **Stops of the public carriers** `tn-transport-national-stop-referential` | Ministry of Transport (open data portal data.transport.tn) | 8,148 rows, 8,144 with coordinates, all inside the Tunisia box; 16 operators (TRANSTU 2,617, SRT Medenine 1,560, STS 1,103, SRT Sfax 852, SRT Nabeul 525, SNCFT 222, SNTRI 220 and others); collected 2018-12 to 2021-03 | — | — | — | portal licence, not re-read in this round | recorded table |
| **Geographic files in the national, agriculture and culture catalogues** `tn-catalogue-geodata-existing-portals` | Tunisian ministries through data.gov.tn, agridata.tn and openculture.gov.tn | 98 resources in a geographic format (national 81, agriculture 11, culture 6; 36 opened and valid); 60 coordinate tables with 18,645 rows, 98.8 percent inside the Tunisia box | — | — | — | Licence Nationale de Donnees Publiques Ouvertes where the catalogue states one | recorded table |
| **Hydrocarbon exploration and prospection titles, layer used by ETAP's official map …** `etap-titles-official-map` | Entreprise Tunisienne d'Activités Pétrolières (ETAP), the state petroleum … | 14 polygons for 12 titles (Jeneien Sud and Boughrara are each two polygons); point 32.0,9.5 falls in title ARAIFA | layer last edited 2026-03-13T08:29Z; expiry dates in it run to 2039 | ArcGIS FeatureServer (JSON, GeoJSON), Query only, max 2000 records | EPSG:3857 declared | None stated | features |
| **Hydrocarbon titles, newer ETAP layer (HYDROCARBON_TITLES_)** `etap-titles-newer-layer` | Entreprise Tunisienne d'Activités Pétrolières (ETAP), the state petroleum … | 12 polygons, 12 titles (11 exploration, 1 prospection), matching the ministry's list at end 2025 | layer last edited 2026-04-02T11:35Z | ArcGIS FeatureServer (JSON, GeoJSON), Query only | EPSG:3857 declared | None stated | features |
| **Oil and gas production concessions (Oil_and_Gas_Licence_Fields2)** `etap-licence-fields` | Entreprise Tunisienne d'Activités Pétrolières (ETAP), the state petroleum … | 58 polygons; box Gabès 9.9,33.7,10.9,34.3 returns 2 (Robbana, Mazrane); point 32.0,9.5 returns none | layer last edited 2026-03-13T06:07Z | ArcGIS FeatureServer (JSON, GeoJSON), Query only | EPSG:3857 declared | None stated | features |
| **Open blocks offered to investors: southern, central and offshore (three services)** `etap-open-blocks` | Entreprise Tunisienne d'Activités Pétrolières (ETAP), the state petroleum … | 10 southern + 6 central + 15 offshore polygons; sea point 34.0,10.6 falls in offshore block LA SKHIRA (O7) | southern and offshore edited 2026-04-01, central 2026-03-13 | ArcGIS FeatureServer (JSON, GeoJSON), Query only | EPSG:3857 declared | None stated | features |
| **List of hydrocarbon research and prospection permits at end 2025 (hydrocarbons directorate)** `dgh-hydrocarbon-permits-2025` | Ministry of Industry, Mines and Energy, hydrocarbons directorate (Direction … | 12 permits: 11 research, 1 prospection; no coordinates, names and areas in km2 | state at end 2025; file created 2026-02-23 | PDF with extractable text, 2 pages, 458,982 bytes | none (no coordinates) | None stated | recorded table |
| **List of hydrocarbon production concessions at end 2025 (hydrocarbons directorate)** `dgh-hydrocarbon-concessions-2025` | Ministry of Industry, Mines and Energy, hydrocarbons directorate | 57 concessions; no coordinates, names and areas in km2 | state at end 2025; file created 2026-02-23 | PDF with extractable text, 4 pages, 685,672 bytes | none (no coordinates) | None stated | recorded table |
| **Order of the minister of national defence of 10 February 2009 fixing the unified national terrestrial …** `tn-order-2009-02-10-reference-system` | Ministry of national defence (signatory); OTC is charged by article 2 with … | Defines, for the whole country: geodetic system NTT (Nouvelle Triangulation Tunisienne) on the Clarke 1880 (F) ellipsoid; projection UTM zone 32 North; orthometric heights referred to the general levelling benchmark at Bab Bhar, Tunis, 7 m above mean sea level. No numeric datum parameters in the text. | text of 10 February 2009, JORT no. 14 of 17 February 2009, pages … | PDF (2 pages), French; Arabic and English texts in the gazette search | not applicable (legal text) | None stated | recorded table |
| **Sousse, sector (imada) limits 2023: secteurs_Sousse_2023** `sousse-sectors-2023` | Commune de Sousse (municipality) | 17 polygons, all 17 inside the Sousse box; attribute population sums to 221,715 | data last edited 2024-08-29 (title says 2023; population figures … | ArcGIS feature layer (REST, JSON/GeoJSON) | EPSG:3857 stored | None stated | features |
| **Sousse, limits of the four delegations inside the municipality: Limite_Delegations** `sousse-delegations` | Commune de Sousse (municipality) | 4 polygons (codes 31 51 to 31 54) | data last edited 2024-08-29; attributes POP_2014, Nbr_Menage, Nbr_Log … | ArcGIS feature layer (REST, JSON/GeoJSON) | EPSG:3857 | None stated | features |
| **Sousse, quarters (quartiers): QUARTIERS** `sousse-quartiers` | Commune de Sousse (municipality) | 57 polygons | data last edited 2023-06-05 | ArcGIS feature layer (REST, JSON/GeoJSON) | EPSG:22391 | None stated | features |
| **Sousse, limit of the municipality: Commune** `sousse-commune-limit` | Commune de Sousse (municipality) | 1 polygon (ID 3111, Surf_Ha 4521, Pop_2013 223844) | 2019-12-03 | ArcGIS feature layer (REST, JSON/GeoJSON) | EPSG:3857 | None stated | features |
| **Sousse, streets with Arabic and French names: VOIE_Nom_Rues_Arabe** `sousse-street-names` | Commune de Sousse (municipality) | 3,490 lines, 3,456 inside the Sousse box; 2,166 with an Arabic name, 2,997 with a French name, 2,099 with both (2026-12-29) | data last edited 2026-06-02; layer touched 2026-12-15 | ArcGIS feature layer (REST, JSON/GeoJSON) | EPSG:3857 | None stated | features |
| **Sousse, public facilities: C05_Equipements_publics, layers 3 to 7** `sousse-facilities` | Commune de Sousse (municipality) | layer 4 facilities 241 (all inside the Sousse box); layer 3 public schools 62; layer 5 plots reserved for facilities 434; layer 6 private schools 29; layer 7 pharmacies 54 | data last edited 2022-07-19 | ArcGIS feature layer (REST, JSON/GeoJSON) | EPSG:22391 | None stated | features |
| **Sousse, green spaces: Espace_Vert_Polygon** `sousse-green-spaces` | Commune de Sousse (municipality) | 317 polygons | data last edited 2026-02-03 | ArcGIS feature layer (REST, JSON/GeoJSON) | EPSG:3857 | None stated | features |
| **Sahel bus company (STS) stops and lines as shown by the city: Lignes_de_Bus_STS** `sousse-bus-sts` | not established: shown by the Commune de Sousse; the attributes point to a 2018 … | layer 0 stops 518, of which 215 inside the Sousse box (the rest in Kalaa Kebira, Msaken, Monastir, Akouda and other Sahel towns); layer 1 lines 54 | uploaded 2021-07-09; survey of about 2018 | ArcGIS feature layer (REST, JSON/GeoJSON) | EPSG:3857 | None stated | features |
| **Sousse, shared taxi lines and stations: Ligne_Taxi_Collectif and Station_Taxi_Collectif** `sousse-shared-taxi` | Commune de Sousse (municipality) | 12 stations (field Legale: Oui/Non), 17 lines | data last edited 2026-04-06 | ArcGIS feature layer (REST, JSON/GeoJSON) | EPSG:3857 | None stated | features |
| **Sousse, urban development plan (PAU) of 2008, zoning: URB_PAU_2008** `sousse-pau-2008` | Commune de Sousse (municipality) | 447 polygons | 2021-06-29 (plan of 2008) | ArcGIS feature layer (REST, JSON/GeoJSON) | EPSG:22391 | None stated | features |
| **INS 2024 census code list: district, governorate, delegation, sector with codes and French and Arabic names …** `ins-census2024-code-list` | Institut National de la Statistique (INS) | 5 districts, 24 governorates, 279 delegations, 2,082 sectors; every sector code nests in its delegation and governorate code; no blank French or Arabic name; all 15 delegations created 2015-2020 present; Ras Jebel = 1764 'Ras djebel' (7 sectors), Kairouan Nord = 4151, Gafsa Nord = 6151 | census of November 2024; file Last-Modified 2025-11-10 | XLSX, 649,843 bytes, sheet 'Ménages' 3,462 data rows (one per sector … | none (codes and names only) | "La présente licence permet la réutilisation commerciale et non commerciale de toutes données publiques et informations mises à disposition par le producteur dans les …" ([page](https://www.ins.tn/conditions-utilisation)) | recorded table |
| **INS 2024 census result workbooks by governorate, delegation and sector (61 files)** `ins-census2024-small-area-workbooks` | Institut National de la Statistique (INS) | 61 XLSX workbooks (43 MB): 45 have a 'Secteurs' sheet or sector rows, keyed '115151-Sidi Bou Saïd' (6-digit code + name); delegation sheets keyed '1151-Carthage' or '1151. Carthage'; 279 delegation codes and 2,082 sector codes in each of the 5 files compared, identical to the code list; district files use … | census of November 2024; files posted 2025-05 to 2026-02 … | XLSX pivot-style sheets (National, Gouvernorats, Délégations … | none | "La présente licence permet la réutilisation commerciale et non commerciale de toutes données publiques et informations mises à disposition par le producteur dans les …" ([page](https://www.ins.tn/conditions-utilisation)) | recorded table |
| **Daily rainfall bulletins (Pluviométrie journalière), stations named in Arabic** `onagri-daily-rain-bulletin` | Direction Générale des Ressources en Eau (DGRE), Ministry of Agriculture | 32 stations with rain in 7 governorates in the bulletin of 30 December 2026 (1 page); the full reports hold 126 station names in 21 groups (the project's own reader) | 2026-12-30 | PDF (text; station names drawn with a font that has no usable letter … | none: no coordinates in the bulletins | None stated | link |

**Personal data.** The layers of the city of Sousse carry the account names of the staff who edited them,
in the fields `Creator` and `Editor`. They are a possible identification of a person and are never returned.
Some coordinate tables of the catalogues
have contact columns beside the coordinates; the existing tools project only the named columns. No other
national source of this table holds data on people.

**Limits.** An ArcGIS service returns at most the number of records its layer states, 2,000 for the
petroleum company and the city, and says `exceededTransferLimit` when it cut the answer. The petroleum
company renames its service every year, so the address is found through its map
(`c45ec77e345a4471974b470cf3616bc6`) and not written down once.

## 4. International sources

An international source is read beside a national one and never in place of it. None of these holds data on a person, except that a species record can name its observer, and that field is not returned.

### Administrative units

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **World Bank Global Administrative Divisions, level 2 (Tunisia delegations)** `wb-global-admin-divisions-adm2` | World Bank (codes and names equal those of UN SALB) | 279 delegations in 24 governorates; the point Tunis 36.806,10.181 returns NAM_1 Tunis, NAM_2 Bab El Bhar, ADM2CD_c TUN022001 | service data last modified 2026-08-28; catalogue version 2026-12-17 … | ArcGIS FeatureServer (JSON, GeoJSON) | EPSG:4326 | "License: Creative Commons Attribution 4.0" ([page](https://datacatalog.worldbank.org/search/dataset/0038272/world-bank-official-boundaries)) | features |
| **FAO Global Administrative Unit Layers 2025, level 2** `fao-gaul-2025-l2` | FAO; for Tunisia it cites UN SALB (accessed 25 May 2023) | 279 level-2 units in 24 level-1 units (WFS numberMatched 279 today; 279 features read 2026-12-29) | edition 2025, catalogue entry modified 2026-12-14; unit list as of … | WFS 2.0 (GeoJSON), WMS, zip 642 MB for the world | EPSG:4326 | "You may access, download, create copies, adapt, use and re-disseminate the GAUL dataset subject to the Creative Commons Attribution-4.0 International licence (CC BY 4.0) …" ([page](https://data.apps.fao.org/catalog/dataset/03bc8f0e-0d3d-4211-80b5-2e51b71c08d7)) | features |

### Elevation and depth

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **Copernicus DEM GLO-30 elevation** `registry-07-dea_cop_dem_glo30` | European Space Agency / Copernicus programme | Read from the Copernicus public bucket; Tunis 36.806,10.181 gives 6.16 m. One value costs 2 to 4 range requests. | — | — | see evidence | Copernicus DEM licence: free of charge, credit required ([page](https://copernicus-dem-30m.s3.amazonaws.com/readme.html)) | value at a point |
| **EMODnet bathymetry 2024** `registry-12-emodnet_bathymetry_dtm_2024` | EMODnet (European Commission) | One request per point: 10.5E 36.9N gives -51.69 m, reference GEBCO2024. Gulf of Gabes -22.0 m, Gulf of Tunis -68.6 m in the researchers' reads. | — | — | see evidence | Free to use with credit, as read on 2026-12-29; the page answered 403 on 2027-01-01 ([page](https://emodnet.ec.europa.eu/en/terms-use)) | value at a point |
| **SRTM elevation (Digital Earth Africa copy)** `registry-30-dea_srtm` | NASA and USGS; copy by Digital Earth Africa | One 41 GB cloud-optimised file for Africa; kept as a corroborating source for rank 7. | — | — | see evidence | United States public domain ([page](https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits)) | value at a point |
| **JAXA AW3D30 elevation** `registry-71-jaxa_aw3d30` | JAXA | JAXA's own download needs an account. OpenTopography's public bucket holds the tiles; Tunis 8 m. | — | — | see evidence | Terms of the Japanese space agency; the page did not answer ([page](https://www.eorc.jaxa.jp/ALOS/en/dataset/aw3d30/aw3d30_e.htm)) | value at a point |
| **NASADEM elevation** `registry-72-nasadem` | NASA | NASA's archive needs an Earthdata login. OpenTopography's public bucket holds the tiles; Tunis 6 m. | — | — | see evidence | "Use License: Not Provided"; made by a United States public body ([page](https://portal.opentopography.org/raster?opentopoID=OTSDEM.032021.4326.2)) | value at a point |

### Water and rain

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **Transboundary Aquifers of the World, edition 2025** `igrac-transboundary-aquifers-2025` | IGRAC and UNESCO-IHP | 3 aquifers touch Tunisia: AF069 North-Western Sahara Aquifer System (Algeria; Libya; Tunisia), AF079 Coastal Aquifer System of the Jeffara Plain (Libya; Tunisia), AF126 Kasserine Aquifer System (Algeria; Tunisia); 41 attributes | edition 2025 | WFS 1.0 (GeoJSON) | EPSG:4326 | None stated | features |
| **AQUASTAT geo-referenced dams database, Africa file** `aquastat-dams-africa` | FAO AQUASTAT | 81 rows for Tunisia with name, governorate, nearest city, river, basin, completion year, height, capacity, area, uses and coordinates; e.g. Nebeur (Le Kef, Mellegue river, 1954, 72 m, 200 million m3, 36.2822 N 8.6422 E) | file Last-Modified 2019-01-14 | XLSX (sheets Legend, Dams) | Not declared | "Unless specified otherwise in their metadata or webpage, all datasets disseminated through FAO corporate statistical databases (see examples in Annex 1) are licensed …" ([page](https://www.fao.org/contact-us/terms/db-terms-of-use/en/)) | recorded table |
| **Water Observations from Space, per scene** `registry-08-dea_wofs_feature` | Digital Earth Africa | Bucket prefix wofs_ls/1-0-0/ answers. Per-scene layers are returned as links; the annual and all-time summaries (ranks 32, 33) carry the values. | — | — | see evidence | CC BY 4.0 ([page](https://docs.digitalearthafrica.org/en/latest/data_specs/Landsat_WOfS_specs.html)) | link |
| **FAO WaPOR v3 level 2 (100 m) evapotranspiration and biomass** `registry-11-dea_wapor_v3_l2` | FAO | Read from FAO's own public bucket and catalogue API (crawl delay 10 s on the API host), not from the Digital Earth Africa copy. Newest monthly file 2026-11; dekadal files to 2026-12-D2. | — | — | see evidence | CC BY 4.0 ([page](https://www.fao.org/contact-us/terms/db-terms-of-use/en/)) | value at a point |
| **JRC Global Surface Water v1.5** `registry-14-jrc_global_surface_water` | European Commission Joint Research Centre | Two open hosts answer for the same tiles. Occurrence on Lake Ichkeul read as 97 percent. | — | — | see evidence | "free of charge, without restriction of use" ([page](https://global-surface-water.appspot.com/download)) | value at a point |
| **FAO WaPOR v3 level 1 (250 to 300 m)** `registry-28-dea_wapor_v3_l1` | FAO | Same route as rank 11. | — | — | see evidence | CC BY 4.0 ([page](https://www.fao.org/contact-us/terms/db-terms-of-use/en/)) | value at a point |
| **Water Observations from Space, annual summary** `registry-32-dea_wofs_annual_summary` | Digital Earth Africa | 1984 to 2025 in 34 Tunisian cells. | — | — | see evidence | CC BY 4.0 ([page](https://docs.digitalearthafrica.org/en/latest/data_specs/Landsat_WOfS_specs.html)) | value at a point |
| **Water Observations from Space, all-time summary** `registry-33-dea_wofs_alltime_summary` | Digital Earth Africa | A Tunisian tile or prefix answered on 2027-01-01 (see evidence) | — | — | see evidence | CC BY 4.0 ([page](https://docs.digitalearthafrica.org/en/latest/data_specs/Landsat_WOfS_specs.html)) | value at a point |
| **Waterbodies historical extent** `registry-34-dea_waterbodies_historical` | Digital Earth Africa | GeoPackage version 0.0.3 (933,404,672 bytes, modified 2024-08-08) is open; like rank 13 it is usable only as a Tunisia extract built ahead of time. | — | — | see evidence | CC BY 4.0 ([page](https://docs.digitalearthafrica.org/en/latest/data_specs/Waterbodies_specs.html)) | recorded table |
| **Ras Jebel aquifer study: lithology** `registry-44-unesco_ras_jebel_lithology` | UNESCO IHP-WINS (publisher of a Tunisian aquifer study) | Small GeoTIFF files (slope file 7,366 bytes, unchanged since 2026-01-30). Covers the Ras Jebel area only. Host rules: /api/ disallowed, crawl delay 10 s; the download path is allowed. | — | — | see evidence | CC BY-SA, on the catalogue record ([page](https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153)) | value at a point |
| **Ras Jebel aquifer study: land use** `registry-45-unesco_ras_jebel_landuse` | UNESCO IHP-WINS (publisher of a Tunisian aquifer study) | Small GeoTIFF files (slope file 7,366 bytes, unchanged since 2026-01-30). Covers the Ras Jebel area only. Host rules: /api/ disallowed, crawl delay 10 s; the download path is allowed. | — | — | see evidence | CC BY-SA, on the catalogue record ([page](https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153)) | value at a point |
| **Ras Jebel aquifer study: slope** `registry-46-unesco_ras_jebel_slope` | UNESCO IHP-WINS (publisher of a Tunisian aquifer study) | Small GeoTIFF files (slope file 7,366 bytes, unchanged since 2026-01-30). Covers the Ras Jebel area only. Host rules: /api/ disallowed, crawl delay 10 s; the download path is allowed. | — | — | see evidence | CC BY-SA, on the catalogue record ([page](https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153)) | value at a point |
| **Ras Jebel aquifer study: water-table depth** `registry-47-unesco_ras_jebel_water_table_depth` | UNESCO IHP-WINS (publisher of a Tunisian aquifer study) | Small GeoTIFF files (slope file 7,366 bytes, unchanged since 2026-01-30). Covers the Ras Jebel area only. Host rules: /api/ disallowed, crawl delay 10 s; the download path is allowed. | — | — | see evidence | CC BY-SA, on the catalogue record ([page](https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153)) | value at a point |
| **Ras Jebel aquifer study: effective recharge** `registry-48-unesco_ras_jebel_effective_recharge` | UNESCO IHP-WINS (publisher of a Tunisian aquifer study) | Small GeoTIFF files (slope file 7,366 bytes, unchanged since 2026-01-30). Covers the Ras Jebel area only. Host rules: /api/ disallowed, crawl delay 10 s; the download path is allowed. | — | — | see evidence | CC BY-SA, on the catalogue record ([page](https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153)) | value at a point |
| **Ras Jebel aquifer study: overall vulnerability** `registry-49-unesco_ras_jebel_vulnerability_overall` | UNESCO IHP-WINS (publisher of a Tunisian aquifer study) | Small GeoTIFF files (slope file 7,366 bytes, unchanged since 2026-01-30). Covers the Ras Jebel area only. Host rules: /api/ disallowed, crawl delay 10 s; the download path is allowed. | — | — | see evidence | CC BY-SA, on the catalogue record ([page](https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153)) | value at a point |
| **Ras Jebel aquifer study: horizontal vulnerability** `registry-50-unesco_ras_jebel_vulnerability_horizontal` | UNESCO IHP-WINS (publisher of a Tunisian aquifer study) | Small GeoTIFF files (slope file 7,366 bytes, unchanged since 2026-01-30). Covers the Ras Jebel area only. Host rules: /api/ disallowed, crawl delay 10 s; the download path is allowed. | — | — | see evidence | CC BY-SA, on the catalogue record ([page](https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153)) | value at a point |
| **Ras Jebel aquifer study: vertical vulnerability** `registry-51-unesco_ras_jebel_vulnerability_vertical` | UNESCO IHP-WINS (publisher of a Tunisian aquifer study) | Small GeoTIFF files (slope file 7,366 bytes, unchanged since 2026-01-30). Covers the Ras Jebel area only. Host rules: /api/ disallowed, crawl delay 10 s; the download path is allowed. | — | — | see evidence | CC BY-SA, on the catalogue record ([page](https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153)) | value at a point |
| **GRACE and GRACE-FO mass anomalies** `registry-63-jpl_grace_mascons` | NASA | The JPL product needs an Earthdata login: account_or_key. NASA Goddard's own mascon solution is one open file (176,142,402 bytes, modified 2026-12-01) readable by ranges: 5 requests and 21 MB for one cell. Coarse (about 1 degree): it measures total water mass change of a region, never a well or an aquifer. | — | — | see evidence | None found; the page asks for a citation ([page](https://earth.gsfc.nasa.gov/geo/data/grace-mascons)) | value at a point |

### Climate

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **CHIRPS v3 daily rainfall** `registry-21-chirps_v3_daily` | Climate Hazards Center, UC Santa Barbara, with USGS | The publisher's host disallows the product path in its robots file. Open substitute: the daily archive on a public bucket published by dynamical.org (16,770 days to 2026-11-30), which agreed with the USGS monthly files to 0.01 mm. | — | — | see evidence | Public domain, and CC BY 4.0 ([page](https://www.chc.ucsb.edu/data/chirps3)) | value at a point |
| **CHIRPS v3 five-day rainfall** `registry-22-chirps_v3_pentad` | Climate Hazards Center, UC Santa Barbara, with USGS | Read from the USGS early-warning host (3,306 files). One point costs one range request of 16 to 33 KB. | — | — | see evidence | Public domain, and CC BY 4.0 ([page](https://www.chc.ucsb.edu/data/chirps3)) | value at a point |
| **CHIRPS v3 monthly rainfall** `registry-23-chirps_v3_monthly` | Climate Hazards Center, UC Santa Barbara, with USGS | Read from the USGS early-warning host (551 files to November 2026): Tunis 2.15 mm, Ras Jebel 22.68, Kairouan 0.0, Gafsa 0.10, Gabes 8.35; sea cells are -9999. | — | — | see evidence | Public domain, and CC BY 4.0 ([page](https://www.chc.ucsb.edu/data/chirps3)) | value at a point |
| **CHIRPS-GEFS rainfall forecast** `registry-53-chirps_gefs_forecast` | Climate Hazards Center, UC Santa Barbara, with USGS | Read from the USGS host: 5, 10 and 15-day forecasts. A forecast, never to be shown as an observation; sea cells are not masked. | — | — | see evidence | Public domain, and CC BY 4.0 ([page](https://www.chc.ucsb.edu/data/chirps-gefs)) | value at a point |
| **CHIRPS v2 daily rainfall (Digital Earth Africa copy)** `registry-56-dea_chirps_v2_daily` | Climate Hazards Center, UC Santa Barbara | Version 2 ends with December 2026; kept for history, version 3 (ranks 21 to 23) is the current series. | — | — | see evidence | Public domain ([page](https://www.chc.ucsb.edu/data/chirps3)) | value at a point |
| **CHIRPS v2 monthly rainfall (Digital Earth Africa copy)** `registry-57-dea_chirps_v2_monthly` | Climate Hazards Center, UC Santa Barbara | As rank 56. | — | — | see evidence | Public domain ([page](https://www.chc.ucsb.edu/data/chirps3)) | value at a point |

### Land cover and use

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **Monthly NDVI anomaly** `registry-09-dea_ndvi_anomaly_monthly` | Digital Earth Africa | Monthly grids 2017-01 to 2026-11 on the public bucket. | — | — | see evidence | CC BY 4.0 ([page](https://docs.digitalearthafrica.org/en/latest/data_specs/NDVI_Anomaly_specs.html)) | value at a point |
| **ESA WorldCover 2021 (10 m land cover)** `registry-29-esa_worldcover_2021` | European Space Agency / Copernicus programme | Tunis reads class 50 (built-up), Sahara 60, sea 80. | — | — | see evidence | CC BY 4.0 ([page](https://esa-worldcover.org/en/data-access)) | value at a point |
| **Dynamic World near-real-time land cover** `registry-31-dynamic_world` | Google and World Resources Institute | Reachable only through Earth Engine, which needs an account: account_or_key. A different product fills the same need on an open bucket: Impact Observatory 10 m annual land cover 2017 to 2025. It is not Dynamic World and must never be labelled as such. | — | — | see evidence | CC BY 4.0 (Impact Observatory) ([page](https://registry.opendata.aws/io-lulc/)) | value at a point |
| **ESA WorldCover 2020 (10 m land cover)** `registry-40-esa_worldcover_2020` | European Space Agency / Copernicus programme | Different algorithm version from 2021: a difference between the two years is not a measured change, and the answer must say so. | — | — | see evidence | CC BY 4.0 ([page](https://esa-worldcover.org/en/data-access)) | value at a point |
| **Fractional cover, per scene** `registry-54-dea_fractional_cover_scene` | Digital Earth Africa | Bucket prefixes fc_ls/1-0-0/ and 1-1-0/ answer; links only. | — | — | see evidence | CC BY 4.0 ([page](https://docs.digitalearthafrica.org/en/latest/data_specs/Fractional_Cover_specs.html)) | link |
| **Fractional cover, annual summary** `registry-55-dea_fractional_cover_annual` | Digital Earth Africa | A Tunisian tile or prefix answered on 2027-01-01 (see evidence) | — | — | see evidence | CC BY 4.0 ([page](https://docs.digitalearthafrica.org/en/latest/data_specs/Fractional_Cover_specs.html)) | value at a point |
| **GEDI L3 canopy height** `registry-69-gedi_l3` | NASA | The NASA archive needs an Earthdata login. OpenTopography's public bucket holds the version 2 grids (file names read on 2027-01-01). | — | — | see evidence | None stated on the page ([page](https://portal.opentopography.org/raster?opentopoID=OTSDEM.042023.4326.2)) | value at a point |
| **Global Forest Change (Hansen)** `registry-70-global_forest_change` | University of Maryland GLAD | Version 1.13 (to 2025). Loss in 2025: Kroumirie box 35.8 ha, Mogods box 113.1 ha in the researchers' reads. | — | — | see evidence | CC BY 4.0 ([page](https://storage.googleapis.com/earthenginepartners-hansen/GFC-2025-v1.13/download.html)) | value at a point |

### Geology and soils

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **iSDAsoil 30 m soil properties for Africa** `registry-17-isdasoil` | iSDA (Innovative Solutions for Decision Agriculture) | Machine-learning predictions. Only 54 percent of Tunisian cells carry a value (the south is masked), so every answer must state coverage. | — | — | see evidence | CC BY 4.0 ([page](https://registry.opendata.aws/isdasoil/)) | value at a point |
| **SOTER soil and terrain database for Tunisia** `registry-39-soter_tunisia_v1` | ISRIC World Soil Information | One zip of 5,508,988 bytes (modified 2018-08-24) holding a shapefile; survey-based, compiled 2008 to 2014. | — | — | see evidence | Not read: the robots file closes the page ([page](https://data.isric.org/geonetwork/srv/eng/catalog.search)) | recorded table |
| **EMAG2 v3 magnetic anomaly** `registry-66-noaa_emag2_v3` | NOAA National Centers for Environmental Information | Point samples through the image service. | — | — | see evidence | United States public body; no licence on the page ([page](https://www.ncei.noaa.gov/products/earth-magnetic-model-anomaly-grid-2)) | value at a point |

### Hazards

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **EFFIS burnt area polygons (modis.ba.poly)** `effis-burnt-areas` | European Commission, Joint Research Centre (EFFIS, Copernicus Emergency … | 1,074 polygons with COUNTRY='TN', fire dates 2016-06-14 to 2026-11-18, 126,086 ha in total, 283 polygons dated 2026; PROVINCE and COMMUNE are 'N.A.' for all of them | 2026-11-18 | WFS 1.0/1.1 (GML) | EPSG:4326 | "Unless otherwise indicated (e.g. in individual copyright notices), content owned by the EU on this website is licensed under the Creative Commons Attribution 4.0 …" ([page](https://forest-fire.emergency.copernicus.eu/about-effis/data-license)) | features |
| **FAO ASIS Agricultural Stress Index by governorate, dekadal** `fao-asis-tunisia` | FAO (GIEWS Earth Observation) | CSV of 3,374,783 bytes; one row per governorate and dekad from 1984-10-01 to 2026-12-11; on 2026-12-11: Siliana 82.706, Zaghouan 65.219, Tozeur 44.828, Sousse 38.848, Tunis 33.333, Sidi Bouzid 7.259 (% of crop area with mean VHI below 35) | 2026-12-11 (file Last-Modified 2026-12-22) | CSV | none (table keyed by ADM1_CODE of FAO GAUL) | "Unless specified otherwise in their metadata or webpage, all datasets disseminated through FAO corporate statistical databases (see examples in Annex 1) are licensed …" ([page](https://www.fao.org/contact-us/terms/db-terms-of-use/en/)) | recorded table |
| **NEAM Tsunami Hazard Model 2018 (NEAMTHM18) hazard curves at offshore points** `neamthm18-tsunami-hazard` | TSUMAPS-NEAM consortium led by INGV (Italy) | 44 points of interest inside the country box, 38 of them east of 8.65 E; nearest to Tunis: med04493 (10.376 E, 36.967 N, depth -49.48 m) p2e_03avg 1.71098, p5e_04avg 2.93383; nearest to Gabes: med04107 (11.408 E, 33.994 N) p2e_03avg 2.98822, p5e_04avg 4.46313 | 2018 model | WFS (GeoJSON, CSV, GML) | EPSG:4326 | "Except where otherwise noted, the NEAM Tsunami Hazard Model 2018 (NEAMTHM18) is licensed under a Creative Commons Attribution 4.0 International (CC BY 4.0) license. …" ([page](https://www.tsumaps-neam.eu/neamthm18/)) | features |
| **European Fault-Source Model 2020 (EFSM20), crustal fault sources** `efsm20-fault-sources` | INGV and the EFSM20 authors (Basili et al.), input of the European seismic … | 6 crustal fault traces intersect the country box (idfs TNCF000, TNCF001, TNCF002, TNCF003, DZCF002, DZCF00F), 44 attributes each (strike, dip, rake, depth, slip rate min/max, maximum magnitude percentiles) | 2020 model, paper 2024 (doi 10.5194/nhess-24-3945-2024) | WFS (GeoJSON) | Not declared | "Except where otherwise noted, this dataset is licensed under a Creative Commons Attribution 4.0 International (CC BY 4.0) license." ([page](https://seismofaults.eu/efsm20)) | features |
| **NASA FIRMS active fires** `registry-64-nasa_firms` | NASA | Per-country yearly files and regional 7-day files answer without a key. | — | — | see evidence | Open data policy of the publisher; the page answered 403 on 2027-01-01 ([page](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-information-guidance)) | features |
| **USGS earthquake catalogue** `registry-68-usgs_comcat` | US Geological Survey | 194 events since 1900 in the Tunisia box on 2027-01-01. | — | — | see evidence | United States public domain ([page](https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits)) | features |

### Sea and coast

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **Marine Regions Maritime Boundaries v12: EEZ, 12 NM, 24 NM, internal waters, boundary lines** `marine-regions-maritime-boundaries` | Flanders Marine Institute (VLIZ) | EEZ 1 feature 99,701 km2 (mrgid 8366); 12 NM 21,370 km2; 24 NM 19,462 km2; internal waters 13,596 km2; 10 boundary lines naming Tunisia (treaty lines with Italy 1971, Libya 1988, Algeria 2002; connection lines; straight baselines citing Decree No. 73-527 of 3 November 1973) | version 12 (2023) per the gazetteer source string | WFS 2.0 (GeoJSON, GML) | Not declared | "Marine Regions' products have been licensed under CC-BY since Maritime Boundaries version 11 (2019). [...] We kindly request our users not to make our products available …" ([page](https://www.marineregions.org/disclaimer.php)) | features |
| **Annual shorelines 2000 onward** `registry-13-dea_coastline_annual_lines` | Digital Earth Africa | The feature service answered 503 on 2026-12-29 and twice on 2027-01-01. The published GeoPackage (version 0.4.4, 2,263,437,312 bytes, modified 2026-09-30) is open, but reading one gulf out of it by byte ranges cost 209 requests (Gulf of Tunis, 221 lines) and 552 requests (Gulf of Gabes, 512 lines): far over any per-call … | — | — | see evidence | CC BY 4.0 ([page](https://docs.digitalearthafrica.org/en/latest/data_specs/Coastlines_specs.html)) | recorded table |
| **Shoreline rates of change (points every 30 m)** `registry-15-dea_coastline_rates` | Digital Earth Africa | Layer rates_of_change of the same GeoPackage as rank 13; same route and same cost. | — | — | see evidence | CC BY 4.0 ([page](https://docs.digitalearthafrica.org/en/latest/data_specs/Coastlines_specs.html)) | recorded table |
| **Shoreline change hotspots, 1 km** `registry-16-dea_coastline_hotspots_1km` | Digital Earth Africa | Layer hotspots_zoom_3 of the same GeoPackage as rank 13. | — | — | see evidence | CC BY 4.0 ([page](https://docs.digitalearthafrica.org/en/latest/data_specs/Coastlines_specs.html)) | recorded table |
| **Shoreline change hotspots, 5 km** `registry-18-dea_coastline_hotspots_5km` | Digital Earth Africa | Layer hotspots_zoom_2 of the same GeoPackage as rank 13. | — | — | see evidence | CC BY 4.0 ([page](https://docs.digitalearthafrica.org/en/latest/data_specs/Coastlines_specs.html)) | recorded table |
| **Shoreline change hotspots, 15 km** `registry-20-dea_coastline_hotspots_15km` | Digital Earth Africa | Layer hotspots_zoom_1 of the same GeoPackage as rank 13. | — | — | see evidence | CC BY 4.0 ([page](https://docs.digitalearthafrica.org/en/latest/data_specs/Coastlines_specs.html)) | recorded table |

### Satellite scenes

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **Sentinel-1 GRD radar scenes** `registry-01-cdse_sentinel1_grd` | European Space Agency / Copernicus programme | Publisher route (Copernicus Data Space downloads) needs an account: account_or_key. Open substitute: Earth Search catalogue (15,462 items over Tunisia) and the public bucket sentinel-s1-l1c, which answered without a key. Scenes are returned as links, never as values. | — | — | see evidence | Sentinel: "Access to Sentinel data is free, full and open" ([page](https://registry.opendata.aws/sentinel-1/)) | link |
| **Sentinel-2 L2A optical scenes** `registry-02-cdse_sentinel2_l2a` | European Space Agency / Copernicus programme | Publisher downloads need an account. Open substitute: Earth Search catalogue (49,956 items over Tunisia, 2016-12-12 to 2026-12-30) with files on the public bucket sentinel-cogs; band values were read at Tunis (B04 1155, B08 1360, SCL 5 on 2026-12-18). | — | — | see evidence | Sentinel: "Access to Sentinel data is free, full and open" ([page](https://registry.opendata.aws/sentinel-2-l2a-cogs/)) | link |
| **Sentinel-2 L2A collection 1 (Digital Earth Africa copy)** `registry-03-dea_sentinel2_l2a_c1` | Digital Earth Africa | 35,441 tile-scenes over Tunisia, 2015-10-22 to 2026-12-28, listed from the public bucket. | — | — | see evidence | Sentinel: "Access to Sentinel data is free, full and open" ([page](https://registry.opendata.aws/deafrica-sentinel-2/)) | link |
| **Sentinel-1 radiometrically terrain-corrected backscatter** `registry-04-dea_sentinel1_rtc` | Digital Earth Africa | 48,329 tile-scenes over Tunisia, 2018-01-01 to 2026-12-24. | — | — | see evidence | Sentinel: "Access to Sentinel data is free, full and open" ([page](https://registry.opendata.aws/deafrica-sentinel-1/)) | link |
| **Landsat collection 2 level 2 surface reflectance** `registry-06-dea_landsat_c2_l2_sr` | US Geological Survey; copy by Digital Earth Africa | 15,897 scenes on the 12 Tunisian path/rows: Landsat 5 1984 to 2011, Landsat 7 1999 to 2023, Landsat 8 from 2013, Landsat 9 from 2021 (newest 2026-12-23). | — | — | see evidence | Landsat: "no restrictions"; credit asked for ([page](https://registry.opendata.aws/deafrica-landsat/)) | link |
| **Sentinel-3 ocean and land products** `registry-26-cdse_sentinel3` | European Space Agency / Copernicus programme | Publisher downloads need an account. A public bucket (meeo-s3) lists the products; returned as links only. | — | — | see evidence | Copernicus Sentinel legal notice: free, full and open ([page](https://registry.opendata.aws/sentinel-3/)) | link |

### Population

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **WorldPop Tunisia 2021 population, 100 m** `registry-43-worldpop_tunisia` | WorldPop, University of Southampton | One file of 24,050,427 bytes. The host ignores range requests, so one read is the whole file; it fits under the shared client's 32 MiB cap but is the most expensive read in the plan. Values: Tunis 60.93, Ras Jebel 72.50, Kairouan 31.30, Gafsa 18.06, Gabes 116.22 people per cell. Modelled, not counted. | — | — | see evidence | CC BY 4.0 ([page](https://www.worldpop.org/faq/)) | value at a point |

### Species

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **GBIF species occurrences** `registry-59-gbif` | GBIF Secretariat (records owned by their publishers) | 248,418 Tunisian records with coordinates on 2027-01-01. The licence is per record; records under a non-commercial licence fall under the restricted rule and must be filtered out in the request. | — | — | see evidence | Per record: CC0, CC BY or CC BY-NC ([page](https://www.gbif.org/terms)) | features |
| **OBIS marine species occurrences** `registry-67-obis` | OBIS (IOC of UNESCO) | 52,328 records, 2,263 species, 126 datasets for the Tunisian area on 2027-01-01. | — | — | see evidence | Per dataset; most are CC BY 4.0 ([page](https://obis.org/data/datapolicy/)) | features |

### Air

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **Sentinel-5P atmospheric composition** `registry-27-cdse_sentinel5p` | European Space Agency / Copernicus programme | Publisher downloads need an account. Public bucket meeo-s5p holds cloud-optimised files: NO2 at Tunis 9.12e-05 mol/m2 on 2026-12-20, quality value 33 (below the usual 75 threshold, which the answer must say). | — | — | see evidence | Copernicus Sentinel legal notice: free, full and open ([page](https://registry.opendata.aws/sentinel5p/)) | value at a point |

### Reference surfaces

| Source | Publisher | What it holds on Tunisia | Newest | Format | Reference system | Terms, read 2026-12-25 to 2027-01-01 | Read as |
|---|---|---|---|---|---|---|---|
| **EGM2008 geoid** `registry-65-nga_egm2008` | US National Geospatial-Intelligence Agency; file by PROJ | Tunis 42.161 m (nearest cell). Reading the cell as corner-registered instead of centre-registered gives 42.226 m: a required test. | — | — | see evidence | Public domain ([page](https://cdn.proj.org/us_nga_README.txt)) | value at a point |

## 5. Grids, as their files describe them

Read on 2027-01-01 from the header of each file. "Cell" is the size of one cell in degrees, or in metres
where the grid is in Web Mercator (EPSG:3857). "Anchor" says what the coordinate of the first cell marks:
`area` its corner, `point` its centre. A reader that ignores it is out by half a cell: at Tunis the geoid
reads 42.226 m instead of 42.161 m.

| Grid | Columns × rows | Cell | Anchor | Values | Compression | Layout | No value |
|---|---|---|---|---|---|---|---|
| Copernicus DEM, 30 m, tile N36 E010 | 3,600 × 3,600 | 0.0002778 | point | 32-bit float | Deflate, predictor 3 | tiles of 1024, 3 overviews | not declared |
| SRTM, Africa in one file | 334,801 × 334,801 | 0.0002778 | area | 16-bit signed | Deflate | tiles of 512, 10 overviews | -32768 |
| Geoid EGM2008, 2.5 minutes | 8,640 × 4,321 | 0.0416667 | point | 32-bit float | Deflate, predictor 3 | tiles of 256 | not declared |
| ESA WorldCover 2021, tile N36 E009 | 36,000 × 36,000 | 0.0000833 | area | 8-bit unsigned | Deflate | tiles of 1024, 6 overviews | 0 |
| ESA WorldCover 2020, tile N36 E009 | 36,000 × 36,000 | 0.0000833 | area | 8-bit unsigned | Deflate | tiles of 1024, 6 overviews | 0 |
| Surface water occurrence, Google copy | 40,000 × 40,000 | 0.00025 | area | 8-bit unsigned | LZW, predictor 2 | strips of 1 row | not declared |
| Surface water occurrence, CloudFerro copy | 40,000 × 40,000 | 0.00025 | area | 8-bit unsigned | Deflate, predictor 2 | tiles of 1024, 6 overviews | not declared |
| iSDAsoil clay content | 328,563 × 289,306 | 30 m | area | 8-bit unsigned, 4 bands | Deflate | tiles of 512, 10 overviews | 255 |
| WaPOR 3, level 2, monthly | 368,640 × 122,880 | 0.0009766 | area | 16-bit signed | LZW | tiles of 512, 10 overviews | -9999 |
| WaPOR 3, level 1, monthly | 122,880 × 61,440 | 0.0029297 | area | 16-bit signed | LZW | tiles of 256, 9 overviews | -9999 |
| CHIRPS 3, five days | 7,200 × 2,400 | 0.05 | area | 32-bit float | LZW | strips of 1 row | not declared |
| CHIRPS 2, month | 1,500 × 1,600 | 0.05 | area | 32-bit float | Deflate | tiles of 512, 2 overviews | -9999 |
| Forest loss year, tile 40N 000E | 40,000 × 40,000 | 0.00025 | area | 8-bit unsigned | LZW | strips of 1 row | not declared |
| Tree cover 2000, tile 40N 000E | 40,000 × 40,000 | 0.00025 | area | 8-bit unsigned | LZW | strips of 1 row | not declared |
| Ras Jebel slope | 130 × 51 | 0.0021724 | area | 8-bit unsigned | none | strips of 51 rows | 255 |
| Ras Jebel depth to water | 130 × 51 | 0.0021724 | area | 8-bit unsigned | none | strips of 51 rows | 255 |
| AW3D30, tile N36 E010 | 3,600 × 3,600 | 0.0002778 | area | 16-bit signed | LZW | tiles of 512, 3 overviews | not declared |
| NASADEM, tile N36 E010 | 3,601 × 3,601 | 0.0002778 | point | 16-bit signed | Deflate | tiles of 512, 3 overviews | -32768 |

The WorldPop file is served without support for ranges, so its header was not read this way: one value
costs the whole file of 24,050,427 bytes.

The reader in Rust that was tried against an independent one gave the same value at 15 of 15 points, on
four grids, in 2026-12.

## 6. Outlines on the Tunisian catalogues

The catalogues publish one set of outlines under several titles. It is not used, because no publication
says where the lines come from, which reference system they are in or what date they describe.

| File | Where | Bytes | Features | What was found |
|---|---|---|---|---|
| `0a2d20fb-fca4-4487-b457-3154f67c35e4` | Culture | 3,276,609 | 272 | Delegations: the 264 codes of the list before 2015 and 7 water bodies, 103,535 vertices, no reference system, one ring crosses itself at 10.91792, 36.649631 |
| `fd1d28bb-38f0-486e-8a0c-54e4044242c7` | National | 3,225,728 | 272 | The same features with fewer attributes |
| `4b3d85dd-a523-425c-b477-ab9fec6e51a0` | Culture | 1,780,986 | 24 | Governorates, with the same crossed ring |
| `8f45fbd2-ee4a-411d-b492-5a5aac2c2516` | Culture, under a title about music schools | 2,068,401 | 24 | Governorates |
| `779dae17`, `bade4911`, `38867e42` | National, three times | 2,094,217 | 27 | Constituencies |
| `9e445b0b-13fe-4c88-820b-2e9cdc75e1cf` | National | 28,176 | 1 | The country. Its field names are those of a world map in the public domain, which the record does not name |

Two fields of the delegations, `hasc_2` and `engtype_2`, follow the naming of an international set whose
terms limit passing it on. That is an inference from the names, and the question of origin is with a
lawyer ([OWNER-ACTIONS](../01-program/OWNER-ACTIONS.md)). Read on 2026-12-25.

## 7. Files behind the figures

| File | Publisher | Bytes | SHA-256 | Figures taken from it |
|---|---|---|---|---|
| 2024 census: population by sector | Statistics institute | 9,247,324 | `70f8f9f872862d6947d08fc1b2775c66cf6b4d114a55f68092e7a4ce70d5d9ae` | Codes, names and population of 24 governorates, 279 delegations and 2,082 sectors |
| Global administrative divisions, level 2, features of Tunisia | World Bank | 1,487,913 | `08d2639f78c9002c925a5f8db4d740fa7ab3aaaede9abbccc65bd3ee35b09056` | 279 outlines, 38,728 vertices |
| Order of 10 February 2009 | Mapping office | 40,526 | `806087587c87760f0bcd1d4386b874afbd269fef58019abac4dfef1b705df756` | The reference system of the country |

The commands that turn the first two into the recorded tables are in
[`geo-data.md`](../06-runbooks/geo-data.md). The stop figures were counted from 8,148 rows read through the
catalogue's row interface, so no single file stands behind them.

## 8. Robots files

A site that publishes no robots file closes nothing. [ADR-0037](../05-architecture/decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md)
says what follows from one that does. The picture of that decision is there.

### Hosts of the sources above

| Host | Read at (UTC) | Status | Bytes | SHA-256 (first 16) | For every program |
|---|---|---|---|---|---|
| `catalogue-data.transport.tn` | 2027-01-01T23:35:45Z | — | — | — | No answer from abroad |
| `catalog.data.gov.tn` | 2027-01-01T23:35:45Z | — | — | — | No answer from abroad |
| `geo.vliz.be` | 2027-01-01T23:35:45Z | 404 | — | — | No robots file |
| `maps.effis.emergency.copernicus.eu` | 2027-01-01T23:35:45Z | 404 | — | — | No robots file |
| `www.fao.org` | 2027-01-01T23:35:45Z | 206 | 1056 | `4813213a20ec84cc` | Leaves the paths of this record open |
| `services.tsunamidata.org` | 2027-01-01T23:35:45Z | 206 | 764 | `f1a6b5e3f6e69a71` | Leaves the paths of this record open |
| `services.seismofaults.eu` | 2027-01-01T23:35:46Z | 206 | 764 | `f1a6b5e3f6e69a71` | Leaves the paths of this record open |
| `ggis.un-igrac.org` | 2027-01-01T23:35:46Z | 200 | 91 | `30089e5d77c2ccd0` | Leaves the paths of this record open |
| `services.arcgis.com` | 2027-01-01T23:35:46Z | 403 | — | — | No robots file is served (403) |
| `data.apps.fao.org` | 2027-01-01T23:35:46Z | 206 | 146 | `189af3632ae60c20` | Open; 10 s between requests |
| `earth-search.aws.element84.com` | 2027-01-01T23:35:46Z | 403 | — | — | No robots file is served (403) |
| `sentinel-s1-l1c.s3.amazonaws.com` | 2027-01-01T23:35:46Z | 404 | — | — | No robots file |
| `sentinel-cogs.s3.us-west-2.amazonaws.com` | 2027-01-01T23:35:46Z | 404 | — | — | No robots file |
| `deafrica-sentinel-2-l2a-c1.s3.af-south-1.amazonaws.com` | 2027-01-01T23:35:46Z | 404 | — | — | No robots file |
| `deafrica-sentinel-1.s3.af-south-1.amazonaws.com` | 2027-01-01T23:35:46Z | 404 | — | — | No robots file |
| `deafrica-landsat.s3.af-south-1.amazonaws.com` | 2027-01-01T23:35:46Z | 404 | — | — | No robots file |
| `copernicus-dem-30m.s3.eu-central-1.amazonaws.com` | 2027-01-01T23:35:46Z | 404 | — | — | No robots file |
| `deafrica-services.s3.af-south-1.amazonaws.com` | 2027-01-01T23:35:46Z | 404 | — | — | No robots file |
| `storage.googleapis.com` | 2027-01-01T23:35:46Z | 404 | — | — | No robots file |
| `rest.emodnet-bathymetry.eu` | 2027-01-01T23:35:46Z | 404 | — | — | No robots file |
| `geoserver.digitalearth.africa` | 2027-01-01T23:35:47Z | 404 | — | — | No robots file |
| `s3.waw4-1.cloudferro.com` | 2027-01-01T23:35:47Z | 404 | — | — | No robots file |
| `isdasoil.s3.amazonaws.com` | 2027-01-01T23:35:48Z | 404 | — | — | No robots file |
| `stac.dynamical.org` | 2027-01-01T23:35:48Z | 404 | — | — | No robots file |
| `data.chc.ucsb.edu` | 2027-01-01T23:35:48Z | 200 | 26 | `331ea9090db0c9f6` | Closes the whole host: the rain archive is read from the United States Geological Survey and from a public bucket instead |
| `dmsdata.cr.usgs.gov` | 2027-01-01T23:35:48Z | 404 | — | — | No robots file |
| `meeo-s3.s3.amazonaws.com` | 2027-01-01T23:35:48Z | 404 | — | — | No robots file |
| `meeo-s5p.s3.amazonaws.com` | 2027-01-01T23:35:48Z | 404 | — | — | No robots file |
| `esa-worldcover.s3.eu-central-1.amazonaws.com` | 2027-01-01T23:35:48Z | 404 | — | — | No robots file |
| `deafrica-input-datasets.s3.af-south-1.amazonaws.com` | 2027-01-01T23:35:49Z | 404 | — | — | No robots file |
| `io-10m-annual-lulc.s3.amazonaws.com` | 2027-01-01T23:35:49Z | 404 | — | — | No robots file |
| `files.isric.org` | 2027-01-01T23:35:49Z | 206 | 22 | `6118c60d6796cec5` | Leaves the paths of this record open |
| `data.worldpop.org` | 2027-01-01T23:35:49Z | 404 | — | — | No robots file |
| `ihp-wins.unesco.org` | 2027-01-01T23:35:49Z | 206 | 1217 | `b92282581bf2ebe9` | Closes `/api/`; the download addresses are open; 10 s between requests |
| `api.gbif.org` | 2027-01-01T23:35:49Z | 206 | 356 | `a0b77089a46b82e2` | Leaves the paths of this record open |
| `earth.gsfc.nasa.gov` | 2027-01-01T23:35:50Z | 206 | 2141 | `8e8cb58d810473a5` | Leaves the paths of this record open |
| `firms.modaps.eosdis.nasa.gov` | 2027-01-01T23:35:50Z | 206 | 1177 | `ded8513f93964c00` | Open; 1 s between requests |
| `cdn.proj.org` | 2027-01-01T23:35:50Z | 404 | — | — | No robots file |
| `gis.ngdc.noaa.gov` | 2027-01-01T23:35:51Z | 206 | 113 | `1b4d9388a0d5701c` | Leaves the paths of this record open |
| `api.obis.org` | 2027-01-01T23:35:51Z | 404 | — | — | No robots file |
| `earthquake.usgs.gov` | 2027-01-01T23:35:51Z | 404 | — | — | No robots file |
| `opentopography.s3.sdsc.edu` | 2027-01-01T23:35:51Z | 403 | — | — | No robots file is served (403) |
| `services-eu1.arcgis.com` | 2027-01-01T23:35:51Z | 403 | — | — | No robots file is served (403) |
| `www.energiemines.gov.tn` | 2027-01-01T23:35:52Z | — | — | — | No answer from abroad |
| `www.otc.nat.tn` | 2027-01-01T23:35:52Z | 200 | — | — | No robots file |
| `services5.arcgis.com` | 2027-01-01T23:35:52Z | 403 | — | — | No robots file is served (403) |
| `www.ins.tn` | 2027-01-01T23:35:52Z | — | — | — | No answer from abroad |
| `www.onagri.nat.tn` | 2027-01-01T23:35:52Z | 200 | — | — | No robots file |

### Hosts the product already reads

The Tunisian ones were asked through the probe in Tunis on 2027-01-01, which gives no checksum of the
bytes sent. The three publishers added that day (`www.bct.gov.tn`, `www.marchespublics.gov.tn`,
`www.watchwater.tn`) are in [RECON-2027-01-01](RECON-2027-01-01.md) with their robots files.

| Host | Status | Bytes | For every program |
|---|---|---|---|
| `catalog.data.gov.tn` | 200 | not kept | Closes `/api/` and every address with a question mark; 10 s between requests. Read under the owner's exception |
| `catalog.agridata.tn` | 200 | 123 | Closes `/api/`, `/revision/`, `/dataset/rate/` and the history pages; 10 s between requests. Read under the owner's exception |
| `openculture.gov.tn`, `www.openculture.gov.tn` | 200 | not kept | Closes `/api/` and the dataset searches; 10 s between requests. Read under the owner's exception |
| `data.transport.tn`, `catalogue-data.transport.tn`, `s3-data.transport.tn` | none | — | No answer in Tunis or abroad |
| `opendata.interieur.gov.tn`, `registre.data.gov.tn` | none | — | No answer to the robots address in Tunis on 2027-01-01. On 2026-12-25 the interior site closed `/uploads/` and `/api/`, with 10 s between requests |
| `dataportal.ins.tn` | 302 | — | No robots file: the address leads to a page that answers 404 |
| `www.ins.tn` | 200 | not kept | Open; closes the administration and search pages |
| `www.finances.gov.tn` | 200 | not kept | Open; closes the administration pages |
| `www.energiemines.gov.tn`, `www.environnement.gov.tn`, `www.commune-jendouba.gov.tn` | 404 | — | No robots file |
| `www.onagri.nat.tn` | 200 | — | No robots file: the address answers with the home page |
| `www.commune-metouia.gov.tn` | 503 | — | No robots file could be read |
| `data.humdata.org` | 202 | 0 | An empty answer, which is a robot check. Admitted by [ADR-0024](../05-architecture/decisions/ADR-0024-which-public-sources-are-admitted.md) and #611 |
| `ec.europa.eu` | 200 | 10,827 | Leaves the statistics interface open; SHA-256 begins `fc082fc26f8bfdd4` |
| `firms.modaps.eosdis.nasa.gov` | 200 | 1,177 | Open; SHA-256 begins `ded8513f93964c00` |
| `comtradeapi.un.org` | 404 | — | No robots file |
| `hot.storage.heigit.org`, `s3.us-east-1.amazonaws.com` | 403 | — | No robots file is served |

### Tunisian public sites that do not answer from abroad

98 sites were asked on 2027-01-01 from Tunis, after none of them had answered from abroad.

| Answer in Tunis | Sites |
|---|---|
| Over HTTPS, and the certificate verifies | 23 |
| Over HTTPS, and it does not: 12 name another site, 7 leave out an intermediate, 6 have expired, 1 is self-signed | 26 |
| Over plain HTTP only | 41 |
| None | 8 |

Of the 90 that answered, 67 publish no robots file, 16 have one with ordinary rules, 3 close the path of
their interface (the three catalogues above), 1 closes its whole site and is therefore restricted, and 3 did
not answer the robots address.

## 9. Every address asked on 2027-01-01

96 addresses, of which 88 answered. Three more were asked that day and are left out: two belong to sources that are now
counted as restricted, and one answered with a notice ([section 11](#11-what-was-not-established)). "Read" is the number of bytes taken, "Size" what the server says the whole file holds.

| Source | Address | At (UTC) | Status | Read | Size | SHA-256 of the bytes read |
|---|---|---|---|---|---|---|
| `tn-transport-national-stop-referential` | <https://catalogue-data.transport.tn/api/3/action/package_show?id=referentiel-national-d-arret> | 2027-01-01T23:36:16Z | none | — | — | — |
| `tn-catalogue-geodata-existing-portals` | <https://catalog.data.gov.tn/api/3/action/package_search?q=geojson&rows=1> | 2027-01-01T23:36:02Z | none | — | — | — |
| `marine-regions-maritime-boundaries` | <https://geo.vliz.be/geoserver/MarineRegions/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=MarineRegions:eez&cql_filter=sovereign1='Tunisia'&outputFormat=application/json> | 2027-01-01T23:35:47Z | 200 | 65536 | — | `f3d2599ab789c25d50754fbf2cc9436bda2514c70278bcbe1ae228f61a8ef2cb` |
| `effis-burnt-areas` | <https://maps.effis.emergency.copernicus.eu/effis?service=WFS&version=1.1.0&request=GetFeature&typename=ms:modis.ba.poly&Filter=<Filter><PropertyIsEqualTo><PropertyName>COUNTRY</PropertyName><Literal>TN</Literal></PropertyIsEqualTo></Filter>> | 2027-01-01T23:35:47Z | 200 | 65536 | 5,087,449 | `ce99bb433cbf1c3b5814e4e544613c758448c31410d8324c02e1511bcfab8045` |
| `fao-asis-tunisia` | <https://www.fao.org/giews/earthobservation/asis/data/country/TUN/MAP_ASI/DATA/ASI_Dekad_Season1_data.csv> | 2027-01-01T23:35:47Z | 206 | 65536 | 3,374,783 | `3da9081e52a25b71a9f5ddd56ef693c23f47388c92909dcfc136de98a7bae5dd` |
| `aquastat-dams-africa` | <https://www.fao.org/aquastat/en/databases/dams/index.html> | 2027-01-01T23:35:48Z | 206 | 65536 | 291,450 | `5cebf5628f17c1efeed0569bfd821c7d45feb8266b2ba37b850ce7870b47b179` |
| `neamthm18-tsunami-hazard` | <https://services.tsunamidata.org/NEAMTHM18/ows?service=WFS&version=1.0.0&request=GetFeature&typeName=NEAMTHM18:neamthm18&outputFormat=application/json&bbox=7.5,30.2,11.7,37.6> | 2027-01-01T23:35:48Z | 200 | 65536 | — | `a2109dff3ad64ed09cc3f9ad4dfc3d6b69d9b7156593b8cdd9c98f41955d0463` |
| `efsm20-fault-sources` | <https://services.seismofaults.eu/EFSM20/ows?service=WFS&version=1.0.0&request=GetFeature&typeName=EFSM20:efsm20_cf_top&outputFormat=application/json&bbox=7.5,30.2,11.7,37.6> | 2027-01-01T23:35:48Z | 200 | 11899 | — | `8db5d4f20709a49d9a29df36cae145f586aee64b862d84434dbeed8e371e8c2e` |
| `igrac-transboundary-aquifers-2025` | <https://ggis.un-igrac.org/geoserver/ows?service=WFS&version=1.0.0&request=GetFeature&typeName=geonode:tba_map_2025&outputFormat=application/json&bbox=7.5,30.2,11.7,37.6> | 2027-01-01T23:35:47Z | 200 | 21327 | — | `e89c4791cfc19ba50c89d63123fc9fd0b0e791a31881f55bf2586d158d17ecd0` |
| `wb-global-admin-divisions-adm2` | <https://services.arcgis.com/iQ1dY19aHwbSDYIF/arcgis/rest/services/World_Bank_Global_Administrative_Divisions/FeatureServer/3/query?where=ISO_A3%3D%27TUN%27&returnCountOnly=true&f=json> | 2027-01-01T23:35:47Z | 200 | 13 | — | `80203db8dc21b5ae83e1c5ca1ad0c6e5be99f0905b24f7ca8712d7693b904f71` |
| `fao-gaul-2025-l2` | <https://data.apps.fao.org/map/gsrv/gsrv1/gaul/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=gaul:gaul_2025_l2&resultType=hits&cql_filter=gaul0_name%3D%27Tunisia%27> | 2027-01-01T23:35:56Z | 200 | 772 | — | `14e5bb3d0d50d62d332e9a8cda65cfcac317f7d0db3e28f0303d6f8afe7d44a4` |
| `registry-11-dea_wapor_v3_l2` | <https://data.apps.fao.org/gismgr/api/v2/catalog/workspaces/WAPOR-3/mapsets/L2-AETI-M> | 2027-01-01T23:36:07Z | 200 | 1811 | — | `3fb2716456273d8fd35c5c3c9f9e61f9a79fc6d4d66af66535251bd7018cc0b3` |
| `registry-01-cdse_sentinel1_grd` | <https://earth-search.aws.element84.com/v1/collections/sentinel-1-grd> | 2027-01-01T23:35:47Z | 200 | 5718 | 5,718 | `068efaf192a9eff78845eb219a36f9307447240351d39cbf031c6d7d05322616` |
| `registry-02-cdse_sentinel2_l2a` | <https://earth-search.aws.element84.com/v1/collections/sentinel-2-l2a> | 2027-01-01T23:35:48Z | 200 | 18299 | 18,299 | `9c5fe9a8c8785d8439a1697cd91adc21f7ac45f7f3b95786c1398904c413975e` |
| `registry-01-cdse_sentinel1_grd` | <https://sentinel-s1-l1c.s3.amazonaws.com/GRD/2027/1/1/IW/DV/S1D_IW_GRDH_1SDV_20270101T053028_20270101T053049_006159_00BF23_DDDB/manifest.safe> | 2027-01-01T23:35:47Z | 206 | 24553 | 24,553 | `44099f7fa337edfd81f7011ff9cf077d87c8a27554ae4f6295eb89839787c3d7` |
| `registry-02-cdse_sentinel2_l2a` | <https://sentinel-cogs.s3.us-west-2.amazonaws.com/sentinel-s2-l2a-cogs/32/S/NF/2026/12/S2B_32SNF_20261218_0_L2A/S2B_32SNF_20261218_0_L2A.json> | 2027-01-01T23:35:47Z | 206 | 22448 | 22,448 | `270169d279f0af5c6cfae29e3635c78cdb39f01c9e2a89e0938956e08bc54511` |
| `registry-03-dea_sentinel2_l2a_c1` | <https://deafrica-sentinel-2-l2a-c1.s3.af-south-1.amazonaws.com/?list-type=2&max-keys=2&prefix=sentinel-2-c1-l2a/32/S/NF/2026/12/&delimiter=%2F> | 2027-01-01T23:35:48Z | 200 | 729 | — | `c5fe25336a4f502866c81e9a0b39bb13b4598d5933617b3a701b181216da5b5c` |
| `registry-04-dea_sentinel1_rtc` | <https://deafrica-sentinel-1.s3.af-south-1.amazonaws.com/?list-type=2&max-keys=2&prefix=s1_rtc/N36E010/2026/12/&delimiter=%2F> | 2027-01-01T23:35:48Z | 200 | 569 | — | `54ef766e8a831295852f7ac4596dc7c1ed9a93400cebc9355055e523d2301474` |
| `registry-06-dea_landsat_c2_l2_sr` | <https://deafrica-landsat.s3.af-south-1.amazonaws.com/?list-type=2&max-keys=2&prefix=collection02/level-2/standard/oli-tirs/2026/191/034/&delimiter=%2F> | 2027-01-01T23:35:48Z | 200 | 813 | — | `175eebe1fc4c644a258eddc3efe1fcbb194bb1f705cc0ebe6ca4bf41489ef997` |
| `registry-07-dea_cop_dem_glo30` | <https://copernicus-dem-30m.s3.eu-central-1.amazonaws.com/Copernicus_DSM_COG_10_N36_00_E010_00_DEM/Copernicus_DSM_COG_10_N36_00_E010_00_DEM.tif> | 2027-01-01T23:35:47Z | 206 | 65536 | 30,744,687 | `840391f57196fe4e4c0cb94bf13e9de58b0f317543152c1bc3ec87c87e0b433a` |
| `registry-08-dea_wofs_feature` | <https://deafrica-services.s3.af-south-1.amazonaws.com/?list-type=2&max-keys=3&prefix=wofs_ls/&delimiter=%2F> | 2027-01-01T23:35:48Z | 200 | 341 | — | `36baf4eec999663c17599de5880ce091f48402e4b154db9180b495ab539d3227` |
| `registry-09-dea_ndvi_anomaly_monthly` | <https://deafrica-services.s3.af-south-1.amazonaws.com/?list-type=2&max-keys=3&prefix=ndvi_anomaly/&delimiter=%2F> | 2027-01-01T23:35:50Z | 200 | 624 | — | `af481cdd87444e2339160bbbc63b9ad2dbf541cc154986221bc6ba1911f9c2f9` |
| `registry-13-dea_coastline_annual_lines` | <https://deafrica-services.s3.af-south-1.amazonaws.com/coastlines/v0.4.4/deafricacoastlines_v0.4.4.gpkg> | 2027-01-01T23:35:52Z | 206 | 65536 | 2,263,437,312 | `5a1b7fa7e6c983f7a61f2ae8d6adb849d07e746e375a59d67929bf9b65328f26` |
| `registry-15-dea_coastline_rates` | <https://deafrica-services.s3.af-south-1.amazonaws.com/coastlines/v0.4.4/deafricacoastlines_v0.4.4.gpkg> | 2027-01-01T23:35:54Z | 206 | 65536 | 2,263,437,312 | `5a1b7fa7e6c983f7a61f2ae8d6adb849d07e746e375a59d67929bf9b65328f26` |
| `registry-16-dea_coastline_hotspots_1km` | <https://deafrica-services.s3.af-south-1.amazonaws.com/coastlines/v0.4.4/deafricacoastlines_v0.4.4.gpkg> | 2027-01-01T23:35:56Z | 206 | 65536 | 2,263,437,312 | `5a1b7fa7e6c983f7a61f2ae8d6adb849d07e746e375a59d67929bf9b65328f26` |
| `registry-18-dea_coastline_hotspots_5km` | <https://deafrica-services.s3.af-south-1.amazonaws.com/coastlines/v0.4.4/deafricacoastlines_v0.4.4.gpkg> | 2027-01-01T23:35:58Z | 206 | 65536 | 2,263,437,312 | `5a1b7fa7e6c983f7a61f2ae8d6adb849d07e746e375a59d67929bf9b65328f26` |
| `registry-20-dea_coastline_hotspots_15km` | <https://deafrica-services.s3.af-south-1.amazonaws.com/coastlines/v0.4.4/deafricacoastlines_v0.4.4.gpkg> | 2027-01-01T23:36:00Z | 206 | 65536 | 2,263,437,312 | `5a1b7fa7e6c983f7a61f2ae8d6adb849d07e746e375a59d67929bf9b65328f26` |
| `registry-32-dea_wofs_annual_summary` | <https://deafrica-services.s3.af-south-1.amazonaws.com/?list-type=2&max-keys=3&prefix=wofs_ls_summary_annual/&delimiter=%2F> | 2027-01-01T23:36:02Z | 200 | 448 | — | `8ee3c5bc5fc9c4ffbba59eb6e89b24e1e200fb4ddd7514bcef6c1ee56dcb7bac` |
| `registry-33-dea_wofs_alltime_summary` | <https://deafrica-services.s3.af-south-1.amazonaws.com/?list-type=2&max-keys=3&prefix=wofs_ls_summary_alltime/&delimiter=%2F> | 2027-01-01T23:36:04Z | 200 | 694 | — | `a0a5291fb2b45dc31d922141f099d9b04e311ed1755ee99d29d99bcc7e7d64a6` |
| `registry-34-dea_waterbodies_historical` | <https://deafrica-services.s3.af-south-1.amazonaws.com/waterbodies/v0.0.3/historical_extent/waterbodies.gpkg> | 2027-01-01T23:36:06Z | 206 | 65536 | 933,404,672 | `d59090606f3920d4516c122bc78cbce25d238296629826924ea1d312e24d0800` |
| `registry-54-dea_fractional_cover_scene` | <https://deafrica-services.s3.af-south-1.amazonaws.com/?list-type=2&max-keys=3&prefix=fc_ls/&delimiter=%2F> | 2027-01-01T23:36:08Z | 200 | 726 | — | `d01b088b8134e6b82777a8eef1cf11794fcc524ea4ab6c518b5af03bcdc94b6d` |
| `registry-55-dea_fractional_cover_annual` | <https://deafrica-services.s3.af-south-1.amazonaws.com/?list-type=2&max-keys=3&prefix=fc_ls_summary_annual/&delimiter=%2F> | 2027-01-01T23:36:10Z | 200 | 654 | — | `403c639f05725b3d32dabf2292f736e3cfd1742bc60ad909d7f293fe17487324` |
| `registry-11-dea_wapor_v3_l2` | <https://storage.googleapis.com/fao-gismgr-wapor-3-data/DATA/WAPOR-3/MAPSET/L2-AETI-M/WAPOR-3.L2-AETI-M.2026-11.tif> | 2027-01-01T23:35:47Z | 206 | 65536 | 3,737,977,791 | `907064b8cb181c71b92d479fb3272adb7d0e4f9936738bf3ca1646487884f968` |
| `registry-14-jrc_global_surface_water` | <https://storage.googleapis.com/water-world/download2024/VER1-5/occurrence/occurrence_0E_40N_v1_5_2024.tif> | 2027-01-01T23:35:49Z | 206 | 65536 | 35,063,772 | `0660ae002c5978a6ff9a9bf82e0f925faaa68f8699ebc6eddb059a138c4c1c72` |
| `registry-28-dea_wapor_v3_l1` | <https://storage.googleapis.com/fao-gismgr-wapor-3-data/DATA/WAPOR-3/MAPSET/L1-AETI-M/WAPOR-3.L1-AETI-M.2026-11.tif> | 2027-01-01T23:35:50Z | 206 | 65536 | 1,319,462,065 | `709ca0253a8afd0e82b72d60f51c3bd407c8a02943e76844c085ca424443584f` |
| `registry-70-global_forest_change` | <https://storage.googleapis.com/earthenginepartners-hansen?prefix=GFC-2025-v1.13/Hansen_GFC-2025-v1.13_lossyear_40N_0&max-keys=3> | 2027-01-01T23:35:52Z | 200 | 1238 | 1,238 | `2d2f9094b19a145161cd791314c7ac37e3b109439a3525504473a121de8895ed` |
| `registry-12-emodnet_bathymetry_dtm_2024` | <https://rest.emodnet-bathymetry.eu/depth_sample?geom=POINT(10.5%2036.9)> | 2027-01-01T23:35:47Z | 200 | 166 | 166 | `c003d9e330b38ba4b17d3739999e4d6e129a91d5dc5d57fe3c0350a007c3977c` |
| `registry-13-dea_coastline_annual_lines` | <https://geoserver.digitalearth.africa/geoserver/wfs?service=WFS&version=2.0.0&request=GetCapabilities> | 2027-01-01T23:35:54Z | 503 | 162 | 162 | `258c66556e2e065b0d04f6ae39a98fcf182e3e584cd0b7bdb20d0a395796347b` |
| `registry-14-jrc_global_surface_water` | <https://s3.waw4-1.cloudferro.com/swift/v1/global-surface-water/download2024/Aggregated/VER1-5/occurrence/occurrence_0E_40N_v1_5_2024.tif> | 2027-01-01T23:35:49Z | 206 | 65536 | 29,985,443 | `a0374a7f2c24de419b3852cb7dfc92dbc36fd75d423494bf81cdf8e665b41013` |
| `registry-17-isdasoil` | <https://isdasoil.s3.amazonaws.com/soil_data/clay_content/clay_content.tif> | 2027-01-01T23:35:49Z | 206 | 65536 | 40,384,206,720 | `2913b2e68f146c99fa4f5d05e9184bd171d6d7adc8e531bbfe87956b9147e61b` |
| `registry-21-chirps_v3_daily` | <https://stac.dynamical.org/ucsb-chc-chirps-analysis-final/collection.json> | 2027-01-01T23:35:49Z | 206 | 10915 | 10,915 | `55e3c125cd4b49c9f6b7a41cd47a481c7eab3d75c80326ae4158788f2d3f050e` |
| `registry-21-chirps_v3_daily` | <https://data.chc.ucsb.edu/products/CHIRPS/v3.0/> | 2027-01-01T23:35:48Z | none | — | — | — |
| `registry-22-chirps_v3_pentad` | <https://dmsdata.cr.usgs.gov/cogs/fews/chirps_global_pentad_data/data_20261126_20261130.tif> | 2027-01-01T23:35:49Z | 206 | 65536 | 16,032,502 | `68df62ef383194b7a0042ba17cfc202b9d7121f9b7b484026557fa17eaeec388` |
| `registry-23-chirps_v3_monthly` | <https://dmsdata.cr.usgs.gov/cogs/fews/chirps_global_month_data/> | 2027-01-01T23:35:51Z | 200 | 65536 | 130,925 | `73fffcd7f0dd921dd179ca1fa51ce6407cf023287390e4cad5c6b82b8cd28312` |
| `registry-53-chirps_gefs_forecast` | <https://dmsdata.cr.usgs.gov/cogs/fews/chirps-gefs5_global_pentad_data/> | 2027-01-01T23:35:53Z | 206 | 3882 | 3,882 | `686ded2978db6af15f6490a103a33e84b25f7b4bb5058d3e33db56fd8a708de6` |
| `registry-26-cdse_sentinel3` | <https://meeo-s3.s3.amazonaws.com/?list-type=2&delimiter=/&max-keys=3&prefix=NTC/S3A/OL_2_LFR___/> | 2027-01-01T23:35:49Z | 200 | 615 | — | `dc4e448f85905cf3e7d4e2b8e209c32453d873ee2087f44019f927eec6442263` |
| `registry-27-cdse_sentinel5p` | <https://meeo-s5p.s3.amazonaws.com/?list-type=2&delimiter=/&prefix=OFFL/L2__NO2___/&max-keys=3> | 2027-01-01T23:35:50Z | 200 | 592 | — | `78e85226385cf5a8fa0834d932e98c98e6a643979e3c4fa3b9171393a690b14c` |
| `registry-29-esa_worldcover_2021` | <https://esa-worldcover.s3.eu-central-1.amazonaws.com/v200/2021/map/ESA_WorldCover_10m_2021_v200_N36E009_Map.tif> | 2027-01-01T23:35:50Z | 206 | 65536 | 29,789,027 | `9936c98c68baa25885a4a2491289886749c4489cfa754b3d3aa7bd9f52cc3c12` |
| `registry-40-esa_worldcover_2020` | <https://esa-worldcover.s3.eu-central-1.amazonaws.com/v100/2020/map/ESA_WorldCover_10m_2020_v100_N36E009_Map.tif> | 2027-01-01T23:35:51Z | 206 | 65536 | 32,091,565 | `e2eaf30f2ebc53b703f70cbb0ffbe0960a39022280e1c77083597180cf4fad04` |
| `registry-30-dea_srtm` | <https://deafrica-input-datasets.s3.af-south-1.amazonaws.com/srtm_dem/srtm_africa.tif> | 2027-01-01T23:35:50Z | 206 | 65536 | 41,103,318,874 | `992792f6c55af59211289abf7e1fe3922f3125749a7bc642b96410a38d44936b` |
| `registry-56-dea_chirps_v2_daily` | <https://deafrica-input-datasets.s3.af-south-1.amazonaws.com/?list-type=2&max-keys=3&prefix=rainfall_chirps_daily/&delimiter=%2F> | 2027-01-01T23:35:53Z | 200 | 663 | — | `44b0533b84c15ca143db3b45b9fa845c00e3fec6051f1b1ad2ca2b2a125eb218` |
| `registry-57-dea_chirps_v2_monthly` | <https://deafrica-input-datasets.s3.af-south-1.amazonaws.com/rainfall_chirps_monthly/chirps-v2.0_2020.01.tif> | 2027-01-01T23:35:54Z | 206 | 65536 | 5,763,691 | `215b3165d0f18d3233e2b7f37654e0f0103fcbd48c274c2f9e8d0b9ca9c8c303` |
| `registry-31-dynamic_world` | <https://io-10m-annual-lulc.s3.amazonaws.com/?list-type=2&delimiter=/&max-keys=5> | 2027-01-01T23:35:50Z | 200 | 1506 | — | `ac3be4ab7fcbdcbe0b6bd0f4d1fbff30567287fde3135bff4c6ac949088e8df5` |
| `registry-39-soter_tunisia_v1` | <https://files.isric.org/public/soter/TN-SOTER.zip> | 2027-01-01T23:35:50Z | 206 | 65536 | 5,508,988 | `cd710556ac4abc89604312f4098fb7b15756d4e61e29b2e6c6288c4e3b369f9b` |
| `registry-43-worldpop_tunisia` | <https://data.worldpop.org/GIS/Population/Global_2015_2030/R2025A/2021/TUN/v1/100m/constrained/tun_pop_2021_CN_100m_R2025A_v1.tif> | 2027-01-01T23:35:50Z | 200 | 65536 | 24,050,427 | `4f1f144e4a90f542aac0dfbe0c6d2a1892c0f8f41121b094fcdede0fdba98af6` |
| `registry-44-unesco_ras_jebel_lithology` | <https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153/resource/da74209f-f2f0-423d-a255-a8246bf33e47/download/pente.tif> | 2027-01-01T23:36:00Z | 206 | 7366 | 7,366 | `34a411871854286942e4c1b9d5c837c9b42bc0ff0d0988b74e5337cf9877284a` |
| `registry-45-unesco_ras_jebel_landuse` | <https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153/resource/da74209f-f2f0-423d-a255-a8246bf33e47/download/pente.tif> | 2027-01-01T23:36:10Z | 206 | 7366 | 7,366 | `34a411871854286942e4c1b9d5c837c9b42bc0ff0d0988b74e5337cf9877284a` |
| `registry-46-unesco_ras_jebel_slope` | <https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153/resource/da74209f-f2f0-423d-a255-a8246bf33e47/download/pente.tif> | 2027-01-01T23:36:21Z | 206 | 7366 | 7,366 | `34a411871854286942e4c1b9d5c837c9b42bc0ff0d0988b74e5337cf9877284a` |
| `registry-47-unesco_ras_jebel_water_table_depth` | <https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153/resource/da74209f-f2f0-423d-a255-a8246bf33e47/download/pente.tif> | 2027-01-01T23:36:32Z | 206 | 7366 | 7,366 | `34a411871854286942e4c1b9d5c837c9b42bc0ff0d0988b74e5337cf9877284a` |
| `registry-48-unesco_ras_jebel_effective_recharge` | <https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153/resource/da74209f-f2f0-423d-a255-a8246bf33e47/download/pente.tif> | 2027-01-01T23:36:43Z | 206 | 7366 | 7,366 | `34a411871854286942e4c1b9d5c837c9b42bc0ff0d0988b74e5337cf9877284a` |
| `registry-49-unesco_ras_jebel_vulnerability_overall` | <https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153/resource/da74209f-f2f0-423d-a255-a8246bf33e47/download/pente.tif> | 2027-01-01T23:36:54Z | 206 | 7366 | 7,366 | `34a411871854286942e4c1b9d5c837c9b42bc0ff0d0988b74e5337cf9877284a` |
| `registry-50-unesco_ras_jebel_vulnerability_horizontal` | <https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153/resource/da74209f-f2f0-423d-a255-a8246bf33e47/download/pente.tif> | 2027-01-01T23:37:06Z | 206 | 7366 | 7,366 | `34a411871854286942e4c1b9d5c837c9b42bc0ff0d0988b74e5337cf9877284a` |
| `registry-51-unesco_ras_jebel_vulnerability_vertical` | <https://ihp-wins.unesco.org/dataset/f945d214-ea73-4ad2-ac99-d03a7cf96153/resource/da74209f-f2f0-423d-a255-a8246bf33e47/download/pente.tif> | 2027-01-01T23:37:16Z | 206 | 7366 | 7,366 | `34a411871854286942e4c1b9d5c837c9b42bc0ff0d0988b74e5337cf9877284a` |
| `registry-59-gbif` | <https://api.gbif.org/v1/occurrence/search?country=TN&hasCoordinate=true&limit=0> | 2027-01-01T23:35:51Z | 206 | 83 | — | `4b91757fdefc0307ee41867bb7e506a85bd7ad67b3486545c46e953f03f45ec1` |
| `registry-63-jpl_grace_mascons` | <https://earth.gsfc.nasa.gov/sites/default/files/geo/GSFC.glb_.200204_202609_RL06v2.0_OBP-ICE6GD.h5> | 2027-01-01T23:35:51Z | 206 | 65536 | 176,142,402 | `a8d12a3ad4301366c9f1f5a0b8268e14c0ba6b860cf760a8b5ce2ac638ebce48` |
| `registry-64-nasa_firms` | <https://firms.modaps.eosdis.nasa.gov/data/country/modis/2025/modis_2025_Tunisia.csv> | 2027-01-01T23:35:51Z | 206 | 19749 | 19,749 | `f1cc4fa9a89e28186be47456a2dad38ece360c4d2d5f0f7391f7e7c1e26bafbd` |
| `registry-64-nasa_firms` | <https://firms.modaps.eosdis.nasa.gov/data/active_fire/suomi-npp-viirs-c2/csv/SUOMI_VIIRS_C2_Northern_and_Central_Africa_7d.csv> | 2027-01-01T23:35:53Z | 206 | 112 | 112 | `fe0401e40606fd90dd4cf24dff508a93539089a4aecf701e2a3c85851fe9bf40` |
| `registry-65-nga_egm2008` | <https://cdn.proj.org/us_nga_egm08_25.tif> | 2027-01-01T23:35:52Z | 206 | 65536 | 80,585,622 | `ba176877b20a7b5cbe8d87d95b56deda94a3de535e867f17a350ca40775cb46b` |
| `registry-66-noaa_emag2_v3` | <https://gis.ngdc.noaa.gov/arcgis/rest/services/EMAG2v3/ImageServer?f=json> | 2027-01-01T23:35:52Z | 200 | 5377 | — | `3d31ccb209c122f93b0437df2a81b3e700a4b1f21e8bd46a42ce451a2a64d632` |
| `registry-67-obis` | <https://api.obis.org/v3/statistics?areaid=242> | 2027-01-01T23:35:52Z | 200 | 104 | 104 | `654ba8b585be652a2e0315732fd3e904a455ca5ad50fec7409146df0b8cafe1b` |
| `registry-68-usgs_comcat` | <https://earthquake.usgs.gov/fdsnws/event/1/count?format=geojson&minlatitude=30&maxlatitude=38&minlongitude=7&maxlongitude=12&starttime=1900-01-01> | 2027-01-01T23:35:52Z | 206 | 32 | 32 | `3ee14d93354b0663ca9709587725c8c8828f539eca9ea7f862436958e24f4af1` |
| `registry-69-gedi_l3` | <https://opentopography.s3.sdsc.edu/raster?prefix=GEDI&max-keys=5> | 2027-01-01T23:35:53Z | 200 | 1728 | 1,728 | `89dbd82e2a58a72f7f032168311785282f4dc1902f6b69d6bb85dc3177fd62de` |
| `registry-71-jaxa_aw3d30` | <https://opentopography.s3.sdsc.edu/raster?prefix=AW3D30/AW3D30_global/ALPSMLC30_N036E010&max-keys=5> | 2027-01-01T23:35:54Z | 200 | 658 | 658 | `e0b5203440e15ec1e2da3e76853200a02ac8286c91206e7109acd98f317931e0` |
| `registry-72-nasadem` | <https://opentopography.s3.sdsc.edu/raster?prefix=NASADEM/NASADEM_be/NASADEM_HGT_n36e010&max-keys=5> | 2027-01-01T23:35:57Z | 200 | 651 | 651 | `7555e9fc5c3c15fcb4f36456f816be9ba28fbc0855d225884b7db12e477eefd2` |
| `etap-titles-official-map` | <https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/HYDROCARBON_TITLES_2026_(2)/FeatureServer/0> | 2027-01-01T23:35:53Z | 206 | 7150 | 7,150 | `60bc61183fe55a749e75ec7066cf3e5c3374b68b86be6fb17fed4e994b0d180a` |
| `etap-titles-newer-layer` | <https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/HYDROCARBON_TITLES_/FeatureServer/0> | 2027-01-01T23:35:55Z | 206 | 7014 | 7,014 | `efe54ad18085524994f03b8f10d984067d1d4ea5e80782b0d5da3d0d4321b48d` |
| `etap-licence-fields` | <https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/Oil_and_Gas_Licence_Fields2/FeatureServer/0> | 2027-01-01T23:35:56Z | 206 | 7172 | 7,172 | `27f2a46ae73e0896a510b9750bc26d923f89924d68e862e6f5704546e620a92a` |
| `etap-open-blocks` | <https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/Southern_blocks/FeatureServer/0> | 2027-01-01T23:35:58Z | 206 | 6651 | 6,651 | `03bd9e420eee84860b32d55e3ad8201fb9712febc43103f06805895fe1ef40a5` |
| `etap-open-blocks` | <https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/Central_blocks-1/FeatureServer/0> | 2027-01-01T23:35:59Z | 206 | 6964 | 6,964 | `474dd1c3c8382f354371e0a2ecd0c35f2a78443f6c0c57d023b7fddca418aded` |
| `etap-open-blocks` | <https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/Offshore_Blocks_-2/FeatureServer/0> | 2027-01-01T23:36:01Z | 206 | 6853 | 6,853 | `b3ca4e8eba644929f199722500766862b37e222311665437d931f4cefc370100` |
| `dgh-hydrocarbon-permits-2025` | <https://www.energiemines.gov.tn/fileadmin/docs-u1/Liste_des_Permis_de_recherche_et_de_prospection_des_Hydrocarbures_en_Tunisie_%C3%A0_Fin_2025.pdf> | 2027-01-01T23:36:23Z | none | — | — | — |
| `dgh-hydrocarbon-concessions-2025` | <https://www.energiemines.gov.tn/fileadmin/docs-u1/Concessions_d_exploitation_d_hydrocarbures_en_Tunisie_%C3%A0_fin_2025.pdf> | 2027-01-01T23:36:53Z | none | — | — | — |
| `tn-order-2009-02-10-reference-system` | <https://www.otc.nat.tn/pdf/juridical/Arrete2009_214.pdf> | 2027-01-01T23:35:58Z | 206 | 40526 | 40,526 | `806087587c87760f0bcd1d4386b874afbd269fef58019abac4dfef1b705df756` |
| `sousse-sectors-2023` | <https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/secteurs_Sousse_2023/FeatureServer/0> | 2027-01-01T23:35:53Z | 206 | 8247 | 8,247 | `5eb1e8a17f5ff8c9f018966f845be247348bb107899228103fe409c67109b3b2` |
| `sousse-delegations` | <https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/Limite_Delegations/FeatureServer/0> | 2027-01-01T23:35:55Z | 206 | 7656 | 7,656 | `c3e8e099d5dc53b4d4037395429055f8b79e10dcc41cbe8fbfdf9748a1d9b17d` |
| `sousse-quartiers` | <https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/QUARTIERS/FeatureServer/0> | 2027-01-01T23:35:56Z | 206 | 7378 | 7,378 | `5136cce8286722d4f91c25b80627b3ffdaf6c1b1206504a1f9702ded44cfa49b` |
| `sousse-commune-limit` | <https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/Commune/FeatureServer/0> | 2027-01-01T23:35:57Z | 206 | 6415 | 6,415 | `b6656d06d5ac0adeb91934006380f9633ead44d20d4e840959f3d07d7a66e74e` |
| `sousse-street-names` | <https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/VOIE_Nom_Rues_Arabe/FeatureServer/0> | 2027-01-01T23:35:59Z | 206 | 9430 | 9,430 | `978a9697e9536e47d1cb23c19b0a425d34ae6a9d72be8a403dca61cd9ad768c9` |
| `sousse-facilities` | <https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/C05_Equipements_publics/FeatureServer/4> | 2027-01-01T23:36:00Z | 206 | 17904 | 17,904 | `7c55619844ce9642cc27931b25407e4425a30c24aab833047cca235a41a8a591` |
| `sousse-green-spaces` | <https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/Espace_Vert_Polygon/FeatureServer/0> | 2027-01-01T23:36:01Z | 206 | 9027 | 9,027 | `8a54fb8368b5dfb54cec07129863de1558d655e6893221c7e1607cf590a83285` |
| `sousse-bus-sts` | <https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/Lignes_de_Bus_STS/FeatureServer/0> | 2027-01-01T23:36:03Z | 206 | 8320 | 8,320 | `18c852c3414d48b598962587493200a35620d65fc3c78d0ba0e29f1f3ae48bc2` |
| `sousse-shared-taxi` | <https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/Station_Taxi_Collectif/FeatureServer/0> | 2027-01-01T23:36:04Z | 206 | 9368 | 9,368 | `4f9248f324c912bee1a413611178e4fab791ba1b88d9736821ddccd2a16718f4` |
| `sousse-pau-2008` | <https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/URB_PAU_2008/FeatureServer/0> | 2027-01-01T23:36:06Z | 206 | 6569 | 6,569 | `a1a7b86772a263a51b7fd9ae49b18d780b8e53f923b5b92a4d44fc47d560ae8d` |
| `ins-census2024-code-list` | <https://www.ins.tn/sites/default/files-ftp3/files/2025-11/Nombre%20de%20m%C3%A9nages%20par%20Secteurs.xlsx> | 2027-01-01T23:36:23Z | none | — | — | — |
| `ins-census2024-small-area-workbooks` | <https://www.ins.tn/enquetes/recensement-general-de-la-population-et-de-lhabitat-2024> | 2027-01-01T23:36:54Z | none | — | — | — |
| `onagri-daily-rain-bulletin` | <https://www.onagri.nat.tn/Pluviometrie-journaliere/fr/181> | 2027-01-01T23:35:56Z | 200 | 65536 | — | `e23a7d28ad64532ee8ca162fc43572677137ce7ca85854e45b7703174b072bed` |

An address with status `none` was reset before it answered, from abroad. Those hosts answer in Tunisia, and
their content was read there or in December. An address with status `closed` was not asked, because the
robots file closes it. Answer 503 came from the feature service of Digital Earth Africa on 2026-12-29
and twice on 2027-01-01; its published files answer.

## 10. Where the research broke its own rule

The rule is to read a robots file before the first request to a host. On 2026-12-25 it was not kept, and
what was done is recorded here so that nobody builds on it by mistake.

| What happened | Count | What was changed |
|---|---|---|
| Requests to the interface of the national catalogue before its robots file was read, about a second apart against a stated 10 | 46 requests and 24 files | Stopped at 06:57 UTC. The file closes the interface; the owner ruled on 2027-01-01 that the three catalogues stay |
| The same at the agriculture catalogue | 14 requests and 73 files before, 8 files after at 10 s | As above |
| The same at the culture catalogue | the catalogue list, 9 tables and about 54 files | As above |
| Downloads from hosts that close their whole site to automated programs | 5 hosts | Nothing from them is in the repository, and the sources are counted as restricted |
| One page on a legal site whose robots file answered 503, one on a site that bars this kind of program, and a delay of 60 s not kept on one map site | 3 hosts | None of it was used |
| A page of the statistics institute's map, read 13 seconds before its robots address was followed | 1 page | No robots file exists there |
| Two international sources were asked by a program although their terms forbid any automatic access. Their licence is open, their hosts publish no robots file, and a script draws the page of terms, so the clause was read only on 2027-01-02, in a browser | 2 sources | Their code, addresses and answers were taken out, and they are counted as restricted |

From 2026-12-29 the robots file was read first, by the program that sends the requests.

On 2027-01-02 the terms of the other international publishers were searched for the same clause. The pages of
Marine Regions, the European Forest Fire Information System, the European Commission, the European Fault-Source Model,
the World Bank, FAO, OBIS, the US Geological Survey, NOAA's data centre, iSDA, the University of Maryland's forest
data, WorldPop, ESA WorldCover, Global Surface Water, the Climate Hazards Center, OpenTopography, ISRIC and
JAXA have none. UNESCO forbids automatic access except where a licence allows the use: the Ras Jebel maps are under
such a licence, and the program carries the six files and does not ask for them. IGRAC and GBIF refused a program
on their pages of terms (403), so these two were not searched.

## 11. What was not established

- The content and the terms of the sites that answer only inside Tunisia. A recording from a Tunisian
  connection is asked of the owner ([OWNER-ACTIONS](../01-program/OWNER-ACTIONS.md)).
- How long the refusal from abroad lasts, and who set it. It was seen in October, on 2026-12-11 and on
  2027-01-01 and 2027-01-02, on different sites. It is measured every week since
  ([section 14](#14-from-where-the-sites-the-programs-read-answer)).
- Whether FAO's terms for its statistical databases cover the drought table and the list of dams. Both are
  under the same publisher's general statement.
- What the 95 value fields of the tsunami model mean one by one. The publisher's documentation has them.
- Which of its two layers of titles the petroleum company treats as current, and why its layer holds one
  concession more than the ministry's list.
- The accuracy of any layer on the ground.
- Wind and sun. No source that a program may read gave a value. The Joint Research Centre's service for solar
  radiation (PVGIS) was asked on 2027-01-01 and on 2027-01-02, and answered both times with a notice that it is
  closed until 4 January. This record counted the first notice as an answer until 2027-01-02.

Claims in the list of sources this research started from that the probes disproved: the rain archive's own
host is closed to automated programs, so it is read elsewhere; the coast service of Digital Earth Africa
does not answer, while its files do; "Dynamic World" needs an account, and a different product under
CC BY 4.0 covers the same years; the soil grid has a value for about half of Tunisia's cells only.


## 12. Link or read: which publishers run a server of their own

[ADR-0027](../05-architecture/decisions/ADR-0027-international-sources-link-or-read.md) links to a source whose
publisher runs an MCP server, and reads the others. On 2027-01-02 the publishers of the international sources
in section 4 were looked up in the [official registry of servers](https://registry.modelcontextprotocol.io) and
by a web search for the larger ones. Servers by third parties exist for many of them and do not count.

Three publishers run one. Each was asked `initialize` and `tools/list`:

| Publisher | Server | What it answers with | Does it hold what the source was admitted for? |
|---|---|---|---|
| NASA | `https://cmr.earthdata.nasa.gov/mcp/v1`, in the registry as `io.github.nasa/earthdata-mcp` | 7 tools that find datasets, their files, variables and citations. A search for `NASADEM_HGT` returned 3 collections | No. It gives descriptions and addresses, and no value at a place |
| World Bank | `https://maimcpext.worldbank.org/ext/data360/mcp`, documented at `worldbank.github.io/data360-mcp` | 16 tools for indicators by country | No. No tool returns an outline or a place inside a country |
| UN Statistics Division | `https://unsd-datacommons.gcp.un-icc.cloud/mcp` | 6 tools for statistical series | No. It publishes none of the sources in section 4 |

| Publishers | Registry, 2027-01-02 | Mark |
|---|---|---|
| NASA (elevation, water mass, active fires, forest structure) | Its own server, for descriptions | Read the values. The user guide links the server for a search of NASA's datasets |
| World Bank (outlines of delegations) | Its own server, for indicators | Read |
| FAO, GBIF, US Geological Survey, NOAA, WorldPop, UNESCO, Copernicus, Marine Regions, University of Maryland | Servers by third parties only | Read |
| Climate Hazards Center, Digital Earth Africa, EMODnet, Joint Research Centre, JAXA, OBIS, ISRIC, iSDA, IGRAC, INGV | None | Read |

A presentation of March 2026 by the operator of the Copernicus Data Space names an MCP server among its plans. None was
found in service. The table is asked again when a source enters the catalogue, and at the latest with the yearly review of
the sources.

## 13. Acts and lists behind the administrative units

The printing office publishes the official gazette at `http://www.iort.gov.tn`. The site has no robots file and no
lasting address for a text: a reader opens the advanced search and enters the number and the year. Everything marked
"read" below was read there in Arabic on 2026-12-25, except where another copy is named. The site was asked again on
2027-01-02, eight times within ten minutes, and did not answer (`503` or no connection).

### Delegations

Decree 96-543 of 1 April 1996 names the delegations of each governorate. Seven decrees amended it since the list of
2012, and each states the new total of the governorate:

| Decree | Date | Gazette | Creates (census code) | Total it states |
|---|---|---|---|---|
| 2015-220 | 2015-05-21 | no. 43 of 2015-05-29, p. 1409 | Essaida (4363) | Sidi Bouzid 13 |
| 2015-240 | 2015-06-01 | no. 44 of 2015-06-02, p. 1430 | Sidi Boubaker (6162), Zanouche (6163) | Gafsa 13 |
| 2015-1517 | 2015-10-20 | no. 86 of 2015-10-27, pp. 3011-3012 | Dkhilet Toujane (5161), Rjim Maatoug (6357) | Gabès 11, Kébili 7 |
| 2016-487 | 2016-04-11 | no. 31 of 2016-04-15, p. 1384 | Ain Jeloula (4162), Menzel M'hiri (4163), Hammat Ejrid (6256) | Kairouan 13, Tozeur 6 |
| 2016-1103 | 2016-08-23 | no. 71 of 2016-08-30, p. 3056 | Etouiref (2362) | Le Kef 12 |
| 2017-822 | 2017-07-18 | no. 58 of 2017-07-21, pp. 2368-2369 | Beni Mhira (5358) | Tataouine 8 |
| 2020-367 | 2020-06-16 | no. 57 of 2020-06-19, pp. 1476-1477 | El Hichria (4364), Ouedhref (5162), El Hamma Ouest (5163), Rejiche (3362), El Bradaa (3363) | Sidi Bouzid 14, Gabès 13, Mahdia 13 |

A search of the gazette's titles for decree 96-543 found these seven and the seven of 1999 to 2004, and none after
June 2020. A decree with an unusual title would not appear in it.

No decree names the delegation a new one was taken from. What shows it:

| Basis | Delegations |
|---|---|
| An order of the Interior minister that lists the sectors of both: of 2016-06-14 (gazette no. 51 of 2016-06-24, pp. 2317-2318) or of 2020-12-30 (no. 1 of 2021-01-05, pp. 4-5, read in a copy on a news site) | 3362, 3363, 4162, 4163, 4364, 5162, 5163, 6256 |
| The title of an order of 2015-08-03 that names both | 4363 |
| The institute's list of 2012, where the sectors of the new delegation stand under the older one | 2362, 5161, 5358, 6162, 6163, 6357 |

`crates/tn-geo/data/divisions-notes.tsv` gives the older delegation of each.

Counts that official bodies state, each with its date:

| Who | Delegations | Sectors | State of |
|---|---|---|---|
| Statistics institute, geographic code book | 264 | 2,083 | 2012-12-31 |
| Statistics institute, data portal | 264 | 2,079 | file of 2024-02-26 |
| Interior ministry, Arabic page of sectors | 274 | 2,085 names | read 2026-08-17; no date of its own |
| Statistics institute, census presentation, slide 6 | 279 | 2,085 | the division of 2023 |
| Statistics institute, census workbook | 279 | 2,082 codes | census of 2024 |

### Sectors

An order of the Interior minister creates a sector. The ministry's Arabic page and the census workbook were compared
name by name on 2027-01-02. In 21 governorates both have the same number, and names differ only in spelling. The
ministry has one more in each of the other three:

| Sector | Arabic | Delegation | Governorate |
|---|---|---|---|
| Galite island | جزيرة جالطة | Bizerte Nord | Bizerte |
| Borj El Khadra | برج الخضراء | Remada | Tataouine |
| Ain Ouled El Ghrissi | عين أولاد الغريسي | Hazoua | Tozeur |

That is the whole difference between 2,085 and 2,082. No text that was read says why the workbook leaves them out. The
test `the_ministry_lists_three_sectors_that_the_census_has_not` in `tests/conformance/tests/gazetteer_drift.rs` repeats
the comparison.

The gazette's index has 24 orders of July 2023, one for each governorate, that fix the limits of the sectors:

| Date of the order | Governorates |
|---|---|
| 2023-07-12 | Tozeur |
| 2023-07-18 | Ariana, Ben Arous, Kébili |
| 2023-07-20 | Tataouine |
| 2023-07-21 | Gafsa |
| 2023-07-22 | Tunis, Manouba, Nabeul, Jendouba, Sidi Bouzid, Mahdia, Gabès |
| 2023-07-24 | Médenine |
| 2023-07-25 | Zaghouan, Bizerte, Béja, Le Kef, Siliana, Sousse, Monastir, Sfax, Kairouan, Kasserine |

None was read. The index gives the title and the date, and the gazette's number and page are in the file. The file for
Kairouan has 8,971,821 bytes, and 525,849 arrived in 60 seconds before the request ended. The site did not answer on
2027-01-02. The owner can save the files from a Tunisian connection
([OWNER-ACTIONS](../01-program/OWNER-ACTIONS.md#oa-48-check-five-sites-from-a-computer-in-tunisia)).

### Municipalities

The ministry in charge of local affairs publishes a list at `http://data.collectiviteslocales.gov.tn`, over plain HTTP.
It was posted on 2021-05-10 as `Municipalites_Liste.xlsx`, and the copy read on 2026-12-25 has 20,890 bytes and the
checksum `6d02d1ba04b9a8d77096be0850c83491446c3d01464e753e07e8342bc33cf643`.

| Question | Answer |
|---|---|
| What it has | 350 rows with a four-digit code, and the name in Arabic and French. The code begins with the governorate's |
| What it lacks | the delegation, the sectors, the area and a date |
| Terms | the record says "Public" and nothing else |
| Against the institute's list of 2012 | all 264 codes of that list are in it, and 86 more |
| Decree 2016-600 of 2016-05-26, gazette no. 43 of 2016-05-27, pp. 1961-1963 | read. It creates 8 municipalities and names the sectors of each. Two hold one sector of a delegation |
| Decree 2016-601 of the same day, same issue from p. 1963 | the title, the recitals and the start of article 1 were read. It creates municipalities in 20 governorates. Its table was not read |
| Decrees 2016-602, 2017-253, 2017-254 and 2017-255 | titles only: limits of municipalities, and amendments |
| A newer list, or an encrypted address | not established. On 2027-01-02 the site answered `503` over HTTP and nothing over HTTPS |

So 8 of the 86 are tied to a decree that was read, and 78 are not. The institute's code book of 2012 says that a
municipality can hold parts of sectors and reach into several delegations, so the sectors of a municipality cannot be
worked out from its code.

## 14. From where the sites the programs read answer

The programs were measured from abroad, where most of these sites did not answer. So the same question was put from several
countries: on 2027-01-01 ([REVERIFY-2027-01-01](REVERIFY-2027-01-01.md)) and twice on 2027-01-02. On that second day it was a
`HEAD` request for the first page, from one probe of [Globalping](https://globalping.io) in each of five countries. Each probe
stands in a data centre.

`-` means that no connection was made or that it was cut before an answer. A number is the status of an answer.

### The result by site

| Site | 1 January, 15:53 to 16:03 UTC | 2 January, 06:10 | 2 January, 16:33 to 16:38 | So |
|---|---|---|---|---|
| `catalog.agridata.tn` | everywhere | everywhere | everywhere | open, with an expired certificate |
| `www.onagri.nat.tn` | everywhere | everywhere | everywhere | open |
| `www.openculture.gov.tn`, plain HTTP | everywhere | everywhere | everywhere | open |
| `www.watchwater.tn` | everywhere | everywhere | everywhere | open |
| `opendata.interieur.gov.tn` | at times, in Tunisia and abroad | not from France and Germany | not from Tunisia and Germany | unsteady from every side |
| `www.bct.gov.tn` | abroad an error 500 | abroad an error 500 | abroad an error 500 | an error abroad |
| `catalog.data.gov.tn` | Tunisia only | Tunisia only | Tunisia only | Tunisia only |
| `dataportal.ins.tn`, plain HTTP | Tunisia only | Tunisia only | Tunisia only | Tunisia only |
| `registre.data.gov.tn` | Tunisia only, 502 | Tunisia only, 502 | Tunisia only, 502 | Tunisia only, and with an error |
| `www.energiemines.gov.tn` | Tunisia only | Tunisia only | Tunisia only | Tunisia only |
| `www.environnement.gov.tn` | Tunisia only | Tunisia only | Tunisia only | Tunisia only |
| `www.finances.gov.tn` | Tunisia only | Tunisia only | Tunisia only | Tunisia only |
| `www.ins.tn` | Tunisia only | Tunisia only | Tunisia only | Tunisia only |
| `www.marchespublics.gov.tn` | Tunisia only | Tunisia only | Tunisia only | Tunisia only |
| `catalogue-data.transport.tn` | nowhere | nowhere | nowhere | nowhere |
| `data.transport.tn`, `s3-data.transport.tn` | not in this table | nowhere | nowhere | nowhere |
| `www.commune-jendouba.gov.tn`, `www.commune-metouia.gov.tn` | not in this table | nowhere | nowhere over HTTPS | Tunisia only, over plain HTTP (404 and 503 at 16:40) |
| `openculture.gov.tn`, HTTPS | not asked | nowhere | nowhere | the site serves plain HTTP |

**In these two days the barrier followed neither the hour nor the day.** Every site but the interior ministry's gave the
same result each time. Over weeks it does change: the finance and energy ministries answered a network abroad on 2026-12-28, and the
national catalogue did on 2026-12-21.

### How it goes on

Two days say little about a barrier that moves over weeks, so the question is asked every Monday by the job `reach` of
`.github/workflows/portal-drift.yml`. It asks each of these sites, and six that no program reads
([WAYS-IN, section 4](WAYS-IN-2027-01-02.md#4-sites-that-answered-from-nowhere)), for its robots file: from Tunis, from France and
from GitHub's network. The table is kept with the run for 90 days ([runbook](../06-runbooks/reach-ladder.md#every-week)).

What the programs do about the barrier is in
[ADR-0039](../05-architecture/decisions/ADR-0039-route-to-tunisian-sites-from-abroad.md).

### 2027-01-02, by country

The status at 06:10 UTC, and after the bar at 16:33 to 16:38 UTC where it differs.

| Site | Tunisia | France | Germany | United States | Egypt |
|---|---|---|---|---|---|
| `catalog.agridata.tn` | 302 | 302 | 302 | 302 | 302 |
| `www.onagri.nat.tn` | 404 | 404 | 404 | 404 | 404 |
| `www.openculture.gov.tn`, plain HTTP | 200 | 200 | 200 | 200 | 200 |
| `www.watchwater.tn` | 302 | 302 | 302 | 302 | 302 |
| `opendata.interieur.gov.tn` | 200 / - | - / 200 | - | 200 | 200 |
| `www.bct.gov.tn` | 301 | 500 | 500 | 500 | 500 |
| `catalog.data.gov.tn` | 301 | - | - | - | - |
| `dataportal.ins.tn`, plain HTTP | 401 | - | - | - | - |
| `registre.data.gov.tn` | 502 | - | - | - | - |
| `www.energiemines.gov.tn` | 302 | - | - | - | - |
| `www.environnement.gov.tn` | 200 | - | - | - | - |
| `www.finances.gov.tn` | 301 | - | - | - | - |
| `www.ins.tn` | 200 | - | - | - | - |
| `www.marchespublics.gov.tn` | 301 | - | - | - | - |
| `catalogue-data.transport.tn`, `data.transport.tn`, `s3-data.transport.tn` | - | - | - | - | - |
| `www.commune-jendouba.gov.tn`, `www.commune-metouia.gov.tn`, HTTPS | - | - | - | - | - |
| `openculture.gov.tn`, HTTPS | - | - | - | - | - |

### What the programs returned from abroad on 2027-01-02, 07:14 UTC

One call with each program, from a data centre outside Tunisia, with no relay: `scripts/check-routes.py`. A second run a
minute later gave the same answers and the same checksums.

| Program | Call | The answer came | Seconds |
|---|---|---|---|
| `tn-opendata-mcp`, `tn-datagovtn-mcp` | organisations of `catalog.data.gov.tn` | not at all | 10.1 |
| `tn-agridata-mcp` | organisations | not at all: the certificate ran out on 2026-12-26 | 0.8 |
| `tn-transport-mcp` | organisations | not at all | 10.0 |
| `tn-openculture-mcp` | organisations | from the site | 0.8 |
| `tn-ins-mcp` | list of cubes | from a dated copy | 20.3 |
| `tn-environnement-mcp` | list of inventories | not at all | 52.6 |
| `tn-interieur-mcp` | administrative divisions | from the site | 4.4 |
| `tn-publications-mcp` | months of the budget bulletin, `finances/monthly-budget` | not at all | 51.7 |
| `tn-publications-mcp` | months of the energy report, `energiemines/monthly-report` | not at all | 52.6 |
| `tn-publications-mcp` | tables of the census, `ins/census-2024` | not at all | 20.3 |
| `tn-publications-mcp` | days of the food prices, `onagri/wholesale-prices` | from the site | 3.5 |
| `tn-publications-mcp` | public tenders, `marchespublics/tenders` | not at all | 20.2 |
| `tn-geo-mcp` | schools in Tozeur | from a dated copy | 15.4 |
| `tn-geo-mcp` | the area named Tozeur | from the program itself | 0.0 |

The same run from a machine in Tunisia, and from abroad through a relay, is owner action OA-59 in
[OWNER-ACTIONS.md](../01-program/OWNER-ACTIONS.md).
