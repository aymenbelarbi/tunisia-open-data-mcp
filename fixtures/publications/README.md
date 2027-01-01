# Recorded publications

![What happens to a publisher's file before it is kept. Its SHA-256 is taken as the publisher serves it. Names of employees in its hidden properties are overwritten. Pages the tests do not read are left blank or cut, and fonts and pictures are dropped from cut reports. Error messages and addresses inside the publisher's network are taken out of its pages. Every cell, word and position the tests read is the same.](../../docs/assets/diagrams/recorded-files.svg)

Files that publishers put on their own sites, for the offline tests of the publications
module ([#553](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/553)). Those of the two ministries and
the agriculture observatory come first; [the later ones](#the-sources-added-on-2027-01-01) have a section of their
own. Each of the first was
downloaded on 2026-12-27 and again on 2026-12-28, with the same bytes both times, except the pages
with a date in their name and the other files named below, which were saved on 2026-12-28 only. The evidence
is in [`RECON-2026-12-27.md`](../../docs/07-reference/RECON-2026-12-27.md).

"Whole" means the complete file, "page" one page cut from a longer report. The hash is that of
the file the publisher serves, not of the recording, because each recording was changed:

| | |
|---|---|
| Names | The hidden properties of the workbooks and of the rainfall report name the employee who made them. The name is overwritten with "name removed" of the same length; no other byte changed, and every cell and word reads the same. |
| Pages | A page cut from a report carries none of the report's properties. `conjoncture-2026-10-page-5.pdf` also lost its embedded fonts and picture data, to go from 1.3 MB to 43 KB: the text and the position of each word are the same in this project's reader and in Poppler's. |
| The three energy reports | `conjoncture-2026-10.pdf`, `conjoncture-2024-03.pdf` and `conjoncture-2017-09.pdf` keep the pages of eight tables (six in 2017) and lost their fonts and pictures in the same way. The other pages are blank, so that every page keeps its number. Those of March 2024 and September 2017 were downloaded once, on 2026-12-28. |
| The three yearly balances | `bilan-2025.pdf`, `bilan-2021.pdf` and `bilan-2010.pdf` were cut in the same way, to the pages named in the table. They were downloaded once, on 2026-12-28. |
| The finance ministry's three pages | Cut to their title, headings and links. The pages print error messages of the site's software, with folders of its server in them, which have no place here. Every link to a workbook is as it was, and in its order. |
| The two whole bulletins | Only the pages the tests read stay: 5 to 11 of December 2025 and 5, 7 and 9 of March 2019. The pages before and between them are blank, so that every page keeps its number, and those after them are cut. Page 2, which names a contact, is a blank one. |
| The pages of the ministry's lists of documents, and the energy ministry's page | Cut to their title, their documents and their links. |
| The finance law of 2027 and the brochure of December 2021 | The pages named in the table, and none of the file's properties. |
| The six rainfall lists of 24 hours | Downloaded once, on 2026-12-28, and written anew without their properties, which name an employee. The text and the place of each word are the same. |
| The full rainfall reports of 6 February 2018 and 11 October 2026 | Written anew in the same way. That of 25 December 2026 is as it was served. |
| The nine pages of the list of rainfall and of its search | Cut to their titles, links and count and to the words that were searched. The script that draws the picture of a file is kept for the first row alone. That of June 2014 is a search that found nothing. |
| The four files of wholesale prices | One line is gone from each, a comment with an address inside the observatory's own network. That of July 2026 was downloaded twice, the three others once, on 2026-12-28. |
| The two pages of the list of prices and three pages of a month | Cut to their titles, links and count. The page of August 2024 links an address inside the observatory's network: the recording has `192.0.2.1` in its place, an address reserved for examples. |

| File | Part | SHA-256 of what the publisher serves | Published at |
|---|---|---|---|
| `finances/indicateurs-2026-09-01.xls` | whole | `7e6e169eaed398fdf6e1450f2eecbecfe3ddcb4fcda31b998d5e2865cfb21e2c` | [finances.gov.tn](https://www.finances.gov.tn/sites/default/files/users/user93/indicateurs%20des%20fin%20pub%20LF2026.xls) |
| `finances/recettes-fiscales-2026-07-31.xls` | whole | `251c5aa86f57b5293a10fa048a496e9f9a05c3df8f7cbb271744248054886e03` | [finances.gov.tn](https://www.finances.gov.tn/sites/default/files/users/user93/S%C3%A9rie%20Recettes_fiscales_fr.xls) |
| `finances/recettes-non-fiscales-2026-07-31.xls` | whole | `9e7cb518af6dc2f598e52af76e141149ec1ea942ec32ab8afc491e22a2fef3dc` | [finances.gov.tn](https://www.finances.gov.tn/sites/default/files/users/user93/S%C3%A9rie%20Recettes_non_fiscales.xls) |
| `finances/emprunts-2026-07-31.xls` | whole | `7b2e9dc91a0b0e78b738dc5533cf886f6f4a100cd7d31691b19e59f2279eaff7` | [finances.gov.tn](https://www.finances.gov.tn/sites/default/files/users/user93/S%C3%A9rie%20ressources_emprunts_fr.xls) |
| `finances/depenses-2026-08-04.xls` | whole | `16bd17b320a85b48f1e538b177a19326659ad2ef0db17ac669a76a8c7a62fb71` | [finances.gov.tn](https://www.finances.gov.tn/sites/default/files/users/user93/S%C3%A9rie%20repartition_economique_des_depenses_fr_LF2026.xls) |
| `finances/service-dette-2026-07-31.xls` | whole | `bb0b1c4aca4972ec4a7c7d8508153c5d113e9da114bb4abbddb279e4138fb7f5` | [finances.gov.tn](https://www.finances.gov.tn/sites/default/files/users/user93/S%C3%A9rie%20service%20de%20la%20dette%20publique.xls) |
| `finances/page-synthese-2026-12-28.html` | its links | `f2e566eb16467d09cc0947a6d3c31f6fe4c07bab02b14f4004f8ecc6712da8c7` | [finances.gov.tn](https://www.finances.gov.tn/fr/les-indicateurs/synthese-des-resultats-des-finances-publiques-budget-de-letat) |
| `finances/page-ressources-2026-12-28.html` | its links | `4844e0cb12d9ffbd228f3c17fb8207cd8603da1bc6f5e3f43c033275f4fd9d3b` | [finances.gov.tn](https://www.finances.gov.tn/fr/les-indicateurs/ressources) |
| `finances/page-depenses-2026-12-28.html` | its links | `764b65981361f472dfa4e39b2c09123b629466391ecac13c505bd6609f97b4c3` | [finances.gov.tn](https://www.finances.gov.tn/fr/les-indicateurs/depenses) |
| `finances/bulletin-2025-12-page-6.pdf` | page 6 | `d37ade1e5673b35a2dc10b65fb02853eac80e6cd13fcc5a5484de4ce29fc227f` | [finances.gov.tn](https://www.finances.gov.tn/sites/default/files/2026-02/R%C3%A9sultats%20provisoires%20de%20l%27ex%C3%A9cution%20du%20Budget%20%C3%A0%20fin%20D%C3%A9cembre%202025.pdf) |
| `finances/bulletin-2025-12.pdf` | pages 5 to 11 | `d37ade1e5673b35a2dc10b65fb02853eac80e6cd13fcc5a5484de4ce29fc227f` | [finances.gov.tn](https://www.finances.gov.tn/sites/default/files/2026-02/R%C3%A9sultats%20provisoires%20de%20l%27ex%C3%A9cution%20du%20Budget%20%C3%A0%20fin%20D%C3%A9cembre%202025.pdf) |
| `finances/bulletin-2019-03.pdf` | pages 5, 7 and 9 | `84af44f522b6192989f5478fc00a7d1a7eeae3c9590ae0331465612cbd33ff0d` | [finances.gov.tn](https://www.finances.gov.tn/sites/default/files/2019-08/rsultats_provisoires_de_lexcution_de_budget__fin_mars_2019_0.pdf) |
| `finances/list-2026-12-28-page-0.html` | its documents | `72aa014475ac3b28c3de904e5586e66ef4a4f77b112fe0cb8c9ec8c9a6fccb94` | [finances.gov.tn](https://www.finances.gov.tn/fr/telechargement?field_secteur_et_domaines_target_id=75) |
| `finances/list-2026-12-28-page-1.html` | its documents | `131f7816e2b0dd671a87f67d4976c4279069019f8593a50f6af0cb6007066ed0` | the same, `&page=1` |
| `finances/list-2026-12-28-page-2.html` | its documents | `e20eefbe317f04c96eb53055a8a0dc62dbe8e9cea6db249d7e93db6b40224779` | the same, `&page=2` |
| `finances/laws-2026-12-28-page-0.html` | its documents | `7bd79b3339920b49e370ff9851734f55b125676029bab27304c96f4ecfb8f0ba` | [finances.gov.tn](https://www.finances.gov.tn/fr/telechargement?field_secteur_et_domaines_target_id=80) |
| `finances/laws-2026-12-28-page-3.html` | its documents | `41021f98a3294e8a9f2db5054207b4719f8ccc229073fb98d0434741b76d4628` | the same, `&page=3` |
| `finances/laws-2026-12-28-page-10.html` | its documents | `f4b0249f214291affa5965938bf43db39458e6dc9fc8bebef064b032679fa9c0` | the same, `&page=10`, the last |
| `finances/debt-2026-12-28-page-0.html` | its documents | `841f3803bdae8d2f096e3d0c7295d944e6ba413d8bb6dbb4f8e3045b42722f4a` | [finances.gov.tn](https://www.finances.gov.tn/fr/telechargement?field_secteur_et_domaines_target_id=76) |
| `finances/loi-2027-pages-1-4.pdf` | pages 1 to 4 | `a2caeec817f809268a22518e2c76ff2868b2cf9e7485ecf8aa99bdb94b900a72` | [finances.gov.tn](https://www.finances.gov.tn/sites/default/files/2026-12/LF2027_compressed.pdf) |
| `finances/brochure-2021-12-page-2.pdf` | page 2 | `835f0405e0dd8bbbf3620b58ad3c79761799cad0dafcec5f50c552b0c8633bcc` | [finances.gov.tn](https://www.finances.gov.tn/sites/default/files/2022-04/Brochure%20Mensuelle%20de%20la%20Dette%20de%20l%27Etat%20dec%202021%20v%20Fr_0.pdf) |
| `finances/list-2026-12-28-page-18.html` | its documents | `b1b2533a2b454e8769e9e9d9f98488be0a067990ce2fb217ab6e09aecfb9dd8e` | the same, `&page=18`, the last |
| `energiemines/page-publications-2026-12-28.html` | its links | `5eb1695137412c0027ca306a99f925b27d37cd2993080dfcf5c703efa187626e` | [energiemines.gov.tn](https://www.energiemines.gov.tn/fr/tc/publications/) |
| `energiemines/conjoncture-2026-10-page-5.pdf` | page 5 | `d0ea92e864cf97b55617fe94b5f95e9e989fadc61ac1d3fe3b5d75cdd0cd4a09` | [energiemines.gov.tn](https://www.energiemines.gov.tn/fileadmin/docs-u1/Conjoncture_%C3%A9nerg%C3%A9tique__octobre_2026.pdf) |
| `energiemines/conjoncture-2026-10.pdf` | pages 5, 8, 17, 20, 25, 27, 32 and 35 | `d0ea92e864cf97b55617fe94b5f95e9e989fadc61ac1d3fe3b5d75cdd0cd4a09` | [energiemines.gov.tn](https://www.energiemines.gov.tn/fileadmin/docs-u1/Conjoncture_%C3%A9nerg%C3%A9tique__octobre_2026.pdf) |
| `energiemines/conjoncture-2024-03.pdf` | pages 5, 8, 17, 19, 24, 26, 31 and 34 | `2bbcc21da16e0acbe5594980baf12809556c455daf1f54247a546f845ac28ab5` | [energiemines.gov.tn](https://www.energiemines.gov.tn/fileadmin/docs-u1/Conjoncture_%C3%A9nerg%C3%A9tique_mars_2024.pdf) |
| `energiemines/conjoncture-2017-09.pdf` | pages 6, 10, 17, 19, 22 and 24 | `84fe14b49cd6c3d730ad725750c89477fb9725591c9163c0564411490ad904bf` | [energiemines.gov.tn](https://www.energiemines.gov.tn/fileadmin/user_upload/publications/conjoncture_energetique_septembre_2017.pdf) |
| `energiemines/bilan-2025.pdf` | pages 2 and 3 | `8a994831044a1eb7db3eb51349b3de95e34c1fbdeca5bc72d743a42f64bdedb7` | [energiemines.gov.tn](https://www.energiemines.gov.tn/fileadmin/docs-u1/Bilan_National_de_l_Energie_2025.pdf) |
| `energiemines/bilan-2021.pdf` | page 2 | `9a6123813ce7b0745b1f9b8a4a334a086c6ea5ba37494b2105774944fdea8bbf` | [energiemines.gov.tn](https://www.energiemines.gov.tn/fileadmin/docs-u1/Bilan_National_de_l_Energie_2021___V_10-2023_.pdf) |
| `energiemines/bilan-2010.pdf` | page 1 | `9d36508ce87eee66975d9055de221463277dd22e441338cb4da24d06a18fc2da` | [energiemines.gov.tn](https://www.energiemines.gov.tn/fileadmin/docs-u1/Bilan_National_de_2010.pdf) |
| `onagri/pluviometrie-2026-12-25.pdf` | whole | `a5f92adb61fe5761cf07298ad58b9a84b01f6f98ff3c60f9cdb8317620c3477c` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/1798188576_733c65d2679804b41327.pdf) |
| `onagri/pluviometrie-2026-10-11.pdf` | whole | `f82715cdf3468dd5b5b7528c433fedb773db01c75c194474d1ffd7b4d2c95ad0` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/1791986076_9b9bc8cbef0ff1825eed.pdf) |
| `onagri/pluviometrie-2018-02-06.pdf` | whole | `0867b41f8122fcf41b2a61c2099169af5837eb5ddfc319033bbe11c8d7aa934e` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/pluviometrie/pluvio06-02-2018.pdf) |
| `onagri/pluies-24h-2026-06-25.pdf` | whole | `c72bb48bb07c7098d3696f564f35e1cb19a314c606ba790dbbf2acaa769d2772` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/1782382299_ef9bf1d4a7b4718ff637.pdf) |
| `onagri/pluies-24h-2026-10-23.pdf` | whole | `fbbc20c57db93ab2f14610017547090f04105a33eb54d126d6a79df1e8aa2ff4` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/1792742769_6c158f89bdb16ce7361c.pdf) |
| `onagri/pluies-24h-2026-11-06.pdf` | whole | `730891a7bdd73ea8568b8350673860bdae65183ae346e9accd18c2c82b364580` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/1793957042_59e157a193dd461f4bbf.pdf) |
| `onagri/pluies-24h-2026-11-27.pdf` | whole | `570b60d22c01f37a645ee3ad2f845ca380c1d0784c948f9477fd374a9ddef685` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/1795772869_6b893fba61047d195fd8.pdf) |
| `onagri/pluies-24h-2026-12-28.pdf` | whole | `ce557b20f4f99485d7a0765817a2784fa3f500dce7ef8cb1df86ca10cf2c5274` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/1798446506_6af3e3468e02d182abfe.pdf) |
| `onagri/pluies-24h-2026-12-08.pdf` | whole | `0fd3021f1a6e7dbae5c3f0371a279e56d32dd4347847a72d5ab45cc93ce53a58` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/1796803548_f4894425b5e8214a40d2.pdf) |
| `onagri/pluie-2026-12-28-page-1.html` | its documents | `15642f82fa50439072d87be227bee2ac78f0a6625f12ec129ed61e977dcad7ad` | [onagri.nat.tn](https://www.onagri.nat.tn/Pluviometrie-journaliere/fr/181?limit=100&page=1) |
| `onagri/pluie-recherche-2026-page-1.html` | its documents | `1a5ab6ef8a34f8addea7d65cfdfff110b443a8d5d517392e1c4191e31bc62494` | [onagri.nat.tn](https://www.onagri.nat.tn/search_3/fr/181?limit=100&titre=2026&page=1) |
| `onagri/pluie-recherche-2026-page-2.html` | its documents | `fe9a8d968f9cccfdfc1e76ed6f69e996da554d8c05d125fdc2f81753f3fbd675` | [onagri.nat.tn](https://www.onagri.nat.tn/search_3/fr/181?limit=100&titre=2026&page=2) |
| `onagri/pluie-recherche-2026-12.html` | its documents | `244bff1c1d23b3157cece8aa7f82dfa272f6625740b48ec1ac6580dad9e7808d` | [onagri.nat.tn](https://www.onagri.nat.tn/search_3/fr/181?limit=100&titre=decembre+2026&page=1) |
| `onagri/pluie-recherche-2026-11.html` | its documents | `ab3053cd520dcdca09f82aa72e853dfe52223ef4e2af16f6ecd65f6acb6bf605` | [onagri.nat.tn](https://www.onagri.nat.tn/search_3/fr/181?limit=100&titre=novembre+2026&page=1) |
| `onagri/pluie-recherche-2025-09.html` | its documents | `193ebde1beb5effd5b75d28ec83918190e2cc093cf0fa7d59d50db609a342da4` | [onagri.nat.tn](https://www.onagri.nat.tn/search_3/fr/181?limit=100&titre=septembre+2025&page=1) |
| `onagri/pluie-recherche-2025-09-september.html` | its documents | `963f89d6d6b2b389da5d964fa64cfa0a8f4778376833f7cbc8d25433b2f56eae` | [onagri.nat.tn](https://www.onagri.nat.tn/search_3/fr/181?limit=100&titre=september+2025&page=1) |
| `onagri/pluie-recherche-2014-11.html` | its documents | `bab6d0fd1967bb7a911c0bdbc12b6002630ab44b8e837363c911643dbcfae80d` | [onagri.nat.tn](https://www.onagri.nat.tn/search_3/fr/181?limit=100&titre=novembre+2014&page=1) |
| `onagri/pluie-recherche-2014-06.html` | its documents | `0f370afa3cf0fec07b3f40f1f85c51f1cd656deeb96db0a2e945e8b6db7a76ff` | [onagri.nat.tn](https://www.onagri.nat.tn/search_3/fr/181?limit=100&titre=juin+2014&page=1) |
| `onagri/bir-el-kassaa-2026-07.html` | whole but one line | `ba395bbad6d26326bc4a50b24367cb8e2208137cab00d34ac1f8461d5583167d` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/1785832234_ae8a0db03f6b114c96cc.html) |
| `onagri/bir-el-kassaa-2026-04.html` | whole but one line | `a68787273a1b7241682bfd24adddf1a36bd8f7d689e893a682053e2f9d0e0d8b` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/1778077656_897100c251a169fa05be.html) |
| `onagri/bir-el-kassaa-2024-10.html` | whole but one line | `82c7c0f14ef4b219c79ed4ee8eb45115bc57c781ca6b127ac332cbeab99a7659` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/mercurial/rapp_10_2024.html) |
| `onagri/bir-el-kassaa-2024-02.html` | whole but one line | `07d54b5de65c7853746897bdaa6c587b756552cdb6a34aee46064459fcbd7dde` | [onagri.nat.tn](https://www.onagri.nat.tn/uploads/mercurial/rapport-02_2024.html) |
| `onagri/prix-2026-12-28-page-1.html` | its documents | `99d8a0719080c4c12c666ce3621c9d0143bc7721fc383e3cca3939f500378a37` | [onagri.nat.tn](https://www.onagri.nat.tn/Marche-de-gros-bir-el-kasaa/fr/62?limit=100&page=1) |
| `onagri/prix-2026-12-28-page-2.html` | its documents | `5aade319e35693025aeb5ad1cc1613c1a9040165261029dc9476eff4b5acd2bc` | the same, `&page=2`, the last |
| `onagri/prix-page-2024-10.html` | its links | `4a9c49a00932749bf5752f33177ce3ab4b2ca0221f5307d6b82ea0b6c96364c5` | [onagri.nat.tn](https://www.onagri.nat.tn/post/fr/54816) |
| `onagri/prix-page-2025-07.html` | its links | `6113c20dae5976b2aa430b2c27f78c61ee7a066af4e6fe1214f7e377168deb55` | [onagri.nat.tn](https://www.onagri.nat.tn/post/fr/54807) |
| `onagri/prix-page-2024-08.html` | its links | `62f693b64b4759fe70d0eeb0dc5b6376f41296a6636f13bcd3956d668c16a33f` | [onagri.nat.tn](https://www.onagri.nat.tn/post/fr/54818) |

**The second reader.** `second-reader.tsv` holds the 6,112 numbers of the six workbooks as `xlrd`
2.0.2 reads them, a Python program that shares no code with this project's reader.
`second-reader.py` writes it again. The tests compare every number with it, cell by cell.
`second-reader-places.tsv` does the same for the three recorded PDF pages: 1,462 numbers with their
places, as Poppler 24.02 reads them, written by `second-reader-places.py`.
`second-reader-bulletins.tsv` holds the lines of numbers of the two bulletins, from the same script with
`lines`, `second-reader-energy.tsv` those of the three energy reports with `energy`, `second-reader-balances.tsv` those of the three yearly balances with `balances`, and `second-reader-titles.tsv` the 183 different titles of the ministry's whole list, each with the
period a Python program reads in it. `second-reader-documents.tsv` does so for the 261 titles of the laws,
the half-yearly reports and the debt brochures, 135 of which name a document that is offered.
`second-reader-prices.tsv` holds the 144 rows of the four files of wholesale prices, as Python's own HTML parser
reads them, written by `second-reader-prices.py`.
`second-reader-rain.tsv` holds the 456 lines of the three full rainfall reports, each with its thirteen figures as Poppler
places them on the page, written by `second-reader-rain.py`. `second-reader-rain-days.tsv` holds the 57 ways of writing a
report's title, each with its day.

The date in the name of a finance workbook is the day the server says it last changed. The
publishers state no terms of reuse for these files.

## The sources added on 2027-01-01

Recorded on 2027-01-01, unless the name or the table says otherwise. The Central Bank, the procurement portal and the
statistics institute did not answer outside Tunisia, so their answers came through a public measurement probe in
Tunis, as text and up to 10,000 characters
([how](../../docs/07-reference/RECON-2027-01-01.md#how-the-sites-that-answer-only-in-tunisia-were-read)). No hash of what the
publisher served can be given for those: the tables below say what each recording is.

| File | What it is | Published at |
|---|---|---|
| `bct/daily-rates-2026-12-23.html` | the export, whole | table 203130 of `www.bct.gov.tn` |
| `bct/daily-rates-none.html` | the export of a Sunday, whole: no line | the same |
| `bct/monthly-rates-2026-11.html` | the export, whole | table 213010 |
| `bct/yearly-rates-2025.html` | the export, whole | table 212010 |
| `bct/money-market-2025.html` | the export, whole | table 203105 |
| `bct/policy-rate-2025.html` | the export, whole | table 203260 |
| `bct/savings-rate-2025.html` | the export, whole | table 203250 |
| `bct/operations-2026-12-30.html` | the export, whole | table 203080 |
| `bct/payments-2026-07.html` | the export, whole | table 237010 |
| `bct/external-debt-2025-03.html` | put together from twelve exports of five indicators and six quarters each, because one would not have fitted | table 130200 |
| `marchespublics/tenders-newest-2027-01-01.json` | an answer of the list, whole | `www.marchespublics.gov.tn/fr/appels-doffres` |
| `marchespublics/tenders-assurance-2027-01-01.json` | the same for a word, whole | the same |
| `marchespublics/awards-newest-2027-01-01.json` | an answer of the list, whole | `www.marchespublics.gov.tn/fr/resultats` |
| `marchespublics/awards-assurance-2027-01-01.json` | the same for a word, whole | the same |
| `marchespublics/award-209019.html` | the table of one result, recorded on 2026-12-27; the winner is a company | `www.marchespublics.gov.tn/fr/resultats/Award-209019` |
| `ins/commerce_2026-sample.csv` | 2,240 lines from eight places of the file | `www.ins.tn/sites/default/files-ftp3/files/commerce_exterieur/data/commerce_2026.csv` |
| `ins/nsh-sample.csv` | 303 lines from six places | the same folder, `nsh.csv` |
| `ins/pays.csv` | whole | the same folder |
| `ins/page-census-2024.html` | its links, of 2026-12-27 | `www.ins.tn/enquetes/recensement-general-de-la-population-et-de-lhabitat-2024` |
| `ins/page-census-2024-themes.html` | its links, of 2026-12-27 | the same address with `-analyses-thematiques` |
| `ins/page-household-survey-2021.html` | its links, of 2026-12-27 | `www.ins.tn/enquetes/enquete-nationale-sur-le-budget-la-consommation-et-le-niveau-de-vie-des-menages-2021` |
| `ins/made-for-a-test.xlsx` | **made up**: no workbook of the institute could be opened | nowhere |
| `eurostat/es-150920-2026-01.json` | an answer, whole | `ec.europa.eu`, `DS-045409` |
| `eurostat/es-999998-2026-01.json` | an answer for a product that does not exist, whole | the same |
| `eurostat/eu27-150920-2026.json` | an answer for the Union, whole | the same |
| `eurostat/it-1509-2025.json` | an answer, whole | the same |
| `comtrade/made-it-150920-2024.json` | **made up** in the shape of an answer: the terms of UN Comtrade do not let its figures be passed on | nowhere |
| `comtrade/made-all-150920-2024.json` | **made up**, the same | nowhere |
| `comtrade/made-us-150920-2026-01.json` | **made up**, the same | nowhere |
| `comtrade/made-it-150920-2026.json` | **made up**: an answer without lines | nowhere |
| `watchwater/list-2027-01-01-page-1.html` | titles, dates and links of the list, without pictures | `www.watchwater.tn/fr/blog/publications/?page=1` |
| `watchwater/list-2027-01-01-page-2.html` | the same | page 2 |
| `watchwater/list-2027-01-01-page-3.html` | the same | page 3 |
| `watchwater/list-2027-01-01-page-29.html` | the same, the last page | page 29 |
| `watchwater/post-2026-11.html` | the text of a post, without the page around it | `www.watchwater.tn/fr/blog/2026/12/8/193-carte-de-la-soif-novembre-2026/` |
| `watchwater/post-2026-10.html` | the same | `www.watchwater.tn/fr/blog/2026/11/9/190-carte-de-la-soif-octobre-2026/` |
| `watchwater/post-2025.html` | the same, of a whole year | `www.watchwater.tn/fr/blog/2026/1/10/174-bilan-annuel-des-alertes-carte-de-la-soif-2025/` |
| `watchwater/post-2022-03.html` | the same, a post that is a picture | `www.watchwater.tn/fr/blog/2022/6/17/110-carte-de-la-soif-mars-2022/` |
