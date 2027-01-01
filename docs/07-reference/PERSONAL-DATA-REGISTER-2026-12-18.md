# Register of portal datasets and columns that may hold person-level data — 2026-12-18

## Purpose

[ADR-0013](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md)
asks for a dated survey of the portal datasets and columns that may hold person-level
data, because the servers relay rows as published and nothing in the repository says which
datasets those are. This is that survey, from recorded fixtures only. It is the factual
input to the posture decision (#146) and to any later omission hook (#231).

**This document draws no legal conclusion.** It records what each source states, with its
location and date. Whether any column holds personal data in the legal sense, whether
relaying it is processing, and what follows from that, are questions for a lawyer
qualified in Tunisian law and are not answered here.

![Every column name of every recorded schema was matched against words for a name, a contact or a person, in French and English. Each match was then read with its dataset and set aside, as a place, an installation or a count, or given one of three classes. No portal was asked and no cell value was read. Arabic headers were not matched.](../assets/diagrams/register-method.svg)

## Classes

Four classes, taken from ADR-0013. A class is a statement about a *column name and the
dataset around it*, never about a value.

| Class | Meaning here |
|---|---|
| no personal data | The column name and dataset show an aggregate, a place, an installation or a measurement. Not listed individually. |
| organisational contact | A telephone, fax, e-mail or postal address that the dataset presents as the contact of an organisation or an office. A person's line could still be given; the fixtures do not show it. |
| possible natural person | A name or role column that can hold the name of a person: an owner, director, author or agent. |
| unknown | A name-like column whose subject the fixture does not show. |

The register holds identifiers only: portal, dataset slug and column name. It holds no
cell value and no person's name. The recorded schema files also hold sample cell values in
some portals; those were not read to classify anything.

## Method

1. **Sources.** The recorded DataStore schema surveys under `fixtures/ckan/`
   (`agridata_datastore_schemas.json`, `agridata_domain_schemas.json`,
   `openculture_datastore_schemas.json`, `transport_datastore_schemas.json`,
   `transport_taxi_schemas.json`, recorded 2026-08-03), the recorded catalogue responses
   under `fixtures/ckan/*/package_*.json` (checked for the catalogue contact fields), the
   Interior HTML fixtures under `crates/tn-html-crawl/fixtures/`, and the environment
   workbook fixture `fixtures/xlsx/inventaire_ANGED.xlsx`.
2. **Column names.** Every column name of every recorded resource was matched, after
   removing accents and case, against name, contact, owner, director, agent, author,
   beneficiary, household, member and similar terms (French and English). Every match was
   then read by a person, together with the dataset slug and the other columns of the
   resource, and either set aside (a place, an installation, a count) or classified. A
   match on a count column such as a number of beneficiaries, members or households was
   set aside as an aggregate.
3. **No live check.** Nothing was fetched from any portal for this register. No portal
   load was added. A live inspection of values is opt-in and was not run.
4. **Heuristic limits.** A name match is cheap and noisy. A column that holds a person's
   name under a name the list does not contain (an abbreviation, an Arabic header, a
   header consumed as data) is missed. Arabic-script headers were not matched.

## Coverage achieved

Counts are of what the fixtures hold on their recording dates, not of the portals today.

| Source | What was examined | What was not |
|---|---|---|
| `catalog.agridata.tn` (CKAN) | 183 DataStore resources in 149 datasets (survey of 2026-08-03) and 360 resources in 271 datasets matching production, water, dam or fishing terms (same date); 310 distinct datasets together | The portal listed 1,132 datasets on 2026-08-01 ([RECON](RECON-2026-08.md)); datasets with no DataStore resource, and files that are not in the DataStore, were not examined |
| `www.openculture.gov.tn` (CKAN) | 87 DataStore resources in 66 datasets that matched festival, heritage, library or museum terms (2026-08-03) | 328 datasets on 2026-08-01; datasets that matched none of the four terms; files that are not in the DataStore |
| `catalogue-data.transport.tn` (CKAN) | 177 DataStore resources in 92 datasets (2026-08-03); the 20 DataStore-active taxi resources of `taxis-collectifs` are among them, and a second taxi survey of the same date lists one further resource of that dataset | 136 datasets on 2026-08-01; files that are not in the DataStore |
| `catalog.data.gov.tn` (CKAN) | One recorded catalogue record for the contact fields only (below) | No DataStore schema survey exists for it. It harvests the sector portals, so most of its rows are those of the three portals above, which is expected but not shown by the survey |
| `opendata.interieur.gov.tn` (HTML crawl) | Twelve recorded pages: listings, one dataset detail page, tables of governorates, delegations and capitals. The tables seen carry place names, counts and coordinates | **No column inventory of its 210 datasets exists** (RECON, 2026-08-01). The detail page links a page headed "Liste des cadres chargés du dossier d’accès", a list of officials; the page behind that link was not recorded and not examined |
| `environnement.gov.tn` (XLSX) | One recorded workbook, the ANGED inventory of datasets. Its columns are direction, titles, descriptions, keywords, periodicity, collection years and geographic coverage: a catalogue of datasets, not person-level rows | The other six workbooks of the seven RECON counted were not recorded and not examined |
| `dataportal.ins.tn` (XML) | Not examined for person-level columns. It serves statistical series by indicator, region and unit | Whether any cube holds unit-level data was not checked |

Datasets not examined are therefore: all datasets outside the DataStore surveys above on
the three CKAN portals, everything on the national catalogue except one record, all 210
Interior datasets beyond the twelve pages, six of seven environment workbooks, and the
INS cubes. Nothing in this register shows that those hold no person-level column.

## Findings by portal

A column appears once, with every dataset in which it was recorded. A dataset absent from
the tables had no column that matched or the match was set aside.

### agridata

**possible natural person**

| Column | Datasets (CKAN slugs) | Why it is listed |
|---|---|---|
| `Auteur` | `documents-et-livres-sur-la-peche-et-l-aquaculture`, `documents_livres_ressources_hydrauliques` | author of a published document; may be a person or an institution |

**organisational contact**

| Column | Datasets (CKAN slugs) | Why it is listed |
|---|---|---|
| `Local_tel` | `groupements-de-developpement-agricole-gouvernorat-de-kef` | telephone of an agricultural development group; may be a personal line |

**unknown**

| Column | Datasets (CKAN slugs) | Why it is listed |
|---|---|---|
| `Nom du groupement` | `groupements-de-developpement-agricole-gouvernorat-de-kef` | name of a group; unclear whether any name is a person |
| `nom` | `station-kebili-avfa` | one-row station resource; what the name designates is not shown |
| `Client` | `evolution-du-tarif-de-vente-du-m3-d-eau-en-millime_secadenord` | customer column of a water tariff resource; may be a category, a company or a person |

### openculture

**possible natural person**

| Column | Datasets (CKAN slugs) | Why it is listed |
|---|---|---|
| `Directeur` | `liste-des-bibliotheques-regionales-et-leurs-coordonnees-2020` | director of a regional library, an office-holder; beside telephone and e-mail columns |
| `Proprietaire du projet` | `subvention-selon-les-secteurs-2017` | owner of a subsidised project beside a subsidy amount |
| `Proprietaire-de-projet` | `beneficiant-de-subvention-du-secteur-du-patrimoine-culturel-et-d-artisanat-d-art-de-2015-a-2018` | owner of a subsidised project beside a subsidy amount |

**organisational contact**

| Column | Datasets (CKAN slugs) | Why it is listed |
|---|---|---|
| `Adresse` | `horaires-et-tarifs-d-acces-aux-musees-sites-archeologiques-et-monuments-historiques-annee-2019`, `liste-des-bibliotheques-regionales-et-leurs-coordonnees-2020` | postal address of a library or museum |
| `E-mail` | `liste-des-bibliotheques-regionales-et-leurs-coordonnees-2020` | e-mail of a regional library |
| `Tel` | `horaires-et-tarifs-d-acces-aux-musees-sites-archeologiques-et-monuments-historiques-annee-2019` | telephone of a museum or site |
| `Telephone` | `liste-des-bibliotheques-regionales-et-leurs-coordonnees-2020` | telephone of a regional library |

**unknown**

| Column | Datasets (CKAN slugs) | Why it is listed |
|---|---|---|
| `Nom` | `donnees-sur-le-nombre-d-abonnes-aux-bibliotheques-public-du-crac-nabeul-2024`, `donnees-sur-les-nombres-d-abonnes-des-biliotheques-bublic-crac-nabeul-2023`, `jeux-de-donnees-sur-les-adherents-annuel-des-bibliotheques-public-de-nabeul2019`, `les-visiteurs-des-musees-des-sites-archeologiques-et-des-monuments-historiques-en-2018`, `nombres-d-abonnes-aux-bibliotheques-public-de-nabeul-2020`, `rapport-annuelle-sur-les-nombres-d-abonnes-dans-les-bibliotheques-public-nabeul2018` | sits beside age-and-sex or visitor counts, which suggests institution names, but the fixture does not show it |
| `Nom de l'organisme organisateur` | `tableau-de-suivi-de-la-programmation-culturelle-de-mois-du-patrimoine` | organising body of an event; may be an association or a person |

### transport

**possible natural person**

| Column | Datasets (CKAN slugs) | Why it is listed |
|---|---|---|
| `Nom de l'agent` | `reseau-des-agents-generaux-de-la-ctn-a-l-etranger` | name of an agent in a transport company's network abroad; may be a person or a firm |

**organisational contact**

| Column | Datasets (CKAN slugs) | Why it is listed |
|---|---|---|
| `ADRESSE` | `les-agences-de-la-societe-tunisienne-d-acconage-et-de-manutention-stam` | postal address of an agency |
| `Addresse` | `les-sites-et-les-ateliers-de-srtgn` | postal address of a site or workshop |
| `Adresse` | `cas-d-usage-3-le-transport-en-milieu-rural`, `les-aeroports-tunisiens-exploites-par-l-office-de-l-aviation-civile-et-des-aeroports-oaca`, `liste-des-agences-de-la-ctn-a-l-etranger`, `liste-des-agences-de-la-ctn-en-tunisie`, `liste-des-agences-et-depots-de-la-sntri`, `reseau-des-agents-generaux-de-la-ctn-a-l-etranger` | postal address of an agency, port office or airport |
| `FAX` | `les-agences-de-la-societe-tunisienne-d-acconage-et-de-manutention-stam`, `liste-des-agences-de-la-ctn-a-l-etranger`, `liste-des-agences-de-la-ctn-en-tunisie`, `region-maritimes`, `reseau-des-agents-generaux-de-la-ctn-a-l-etranger` | fax number of an agency |
| `Fax` | `les-aeroports-tunisiens-exploites-par-l-office-de-l-aviation-civile-et-des-aeroports-oaca` | fax number of an airport |
| `MAIL` | `les-agences-de-la-societe-tunisienne-d-acconage-et-de-manutention-stam` | e-mail of an agency |
| `TEL` | `liste-des-agences-de-la-ctn-a-l-etranger`, `liste-des-agences-de-la-ctn-en-tunisie`, `reseau-des-agents-generaux-de-la-ctn-a-l-etranger` | telephone of an agency |
| `TELEPHONE` | `les-agences-de-la-societe-tunisienne-d-acconage-et-de-manutention-stam` | telephone of an agency |
| `Tel` | `les-sites-et-les-ateliers-de-srtgn` | telephone of a site or workshop |
| `Telephone` | `cas-d-usage-3-le-transport-en-milieu-rural`, `les-aeroports-tunisiens-exploites-par-l-office-de-l-aviation-civile-et-des-aeroports-oaca`, `les-quartiers-maritimes`, `les-services-de-securite-maritime`, `region-maritimes` | telephone of an agency, port office or airport |
| `telephone` | `liste-des-agences-et-depots-de-la-sntri` | telephone of an agency or depot |

**unknown**

| Column | Datasets (CKAN slugs) | Why it is listed |
|---|---|---|
| `Nom` | `pistes-runways-aeriennes-en-tunisie`, `reseau-des-agents-generaux-de-la-ctn-a-l-etranger`, `sations-lignes-d-exploitation-et-horaires-des-bus-de-la-sntri` | what the name designates differs by dataset (agency, station, runway); not shown for the agents network resource |
| `Nom du client` | `tarif-gaz-sens-unique` | customer named in a one-row tariff resource; may be a company or a person |
| `Proprietaire de la station` | `positions-geographiques-des-stations-de-la-societe-regionale-de-transport-de-jendouba-srtj`, `positions-geographiques-des-stations-du-reseau-bus-de-la-soretras`, `positions-geographiques-des-stations-du-reseau-bus-de-la-srtgn`, `referentiel-d-arret-de-la-transtu`, `referentiel-national-d-arret` | owner of a bus stop; expected to be an operator, not shown |
| `nom du client` | `le-tarif-a-sens-unique-pour-le-transfert-de-petrole-a-travers-la-societe-de-transport-a-kerkana` | customer named in a one-row tariff resource; may be a company or a person |

### What was set aside

Name columns that designate a place or an installation (weather stations, aquifers, dams,
lakes, stops, bus and rail lines, ports, museums, monuments, festivals), group names of
water-user associations, and counts of beneficiaries, members, households, subscribers by
age and sex were not listed. They are aggregates or non-person names on the evidence of
the column name and dataset title. That is a reading of names, not a check of values.

## Dataset-level contact fields (catalogue records)

The CKAN catalogue record carries `author`, `author_email`, `maintainer` and
`maintainer_email`. The client keeps them in the flattened `extra` map
(`crates/tn-ckan-client/src/models.rs`), and the metadata output type has no field for
them, so they are not returned ([ADR-0013](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md)
decision 3). The recorded catalogue responses, checked for whether each field is filled
(state only, no values):

| Recorded response | author | author_email | maintainer | maintainer_email |
|---|---|---|---|---|
| `fixtures/ckan/agridata/package_search_rows1.json` | filled | empty | filled | filled |
| `fixtures/ckan/data-gov-tn/package_search_rows1.json` | filled | empty | filled | filled |
| `fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json` | filled | filled | filled | empty |
| `fixtures/ckan/openculture/package_search_rows1.json` | empty | filled | empty | empty |
| `fixtures/ckan/transport/package_search_rows1.json` | empty | empty | empty | empty |

Class: **possible natural person** for every filled field, because the fixtures do not show
whether a value is a person or an office. One recorded `author_email` field does not hold
an e-mail address: it holds free text that has the shape of a personal name. The
data.gov.tn record was recorded with placeholders in place of some contact values; no
written rule says why the openculture one was not. The recorded response is a fixture and
is not changed by this register.

## Data Steward review

Status: **not reviewed.** No Data Steward is named in the repository and none has seen
this register. The review is a separate step: the reviewer records name, date and
outcome in this section. Until then the register is an unreviewed engineering survey.

## What this register does not decide

- Whether any listed column holds the names of natural persons, and whether publication
  makes reuse lawful: counsel (#146).
- Whether any column is omitted or masked: only a written request from a qualified legal
  review that names datasets or columns triggers the hook (#231, ADR-0013 decision 2).
- The register is not kept current by code. A portal can publish a dataset with a person
  column tomorrow. Reconsider if a portal publishes a new dataset, a complaint arrives or
  counsel's review is returned.

## Handing on

Hand this register, with ADR-0013, to Legal Counsel for the separate posture decision.
Legal interpretation is not part of it.
