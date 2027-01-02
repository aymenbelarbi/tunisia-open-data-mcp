# Questions put to a real assistant

This page records whether an assistant picks the right tool of `tn-publications-mcp` or `tn-geo-mcp` and reads the
right figure from it. It is for the person who changes a tool's name, its description or the shape of
an answer, and for the person who releases. The questions are in
[`tests/assistant-questions/questions.json`](../../tests/assistant-questions/questions.json).

**Result, 2027-01-02, places.** 84 questions on places were asked, 28 in each language. All 63 that have an answer began
with a right tool. 62 got the right answer with its source and its limits, and one reply broke off before its end; asked again, it was
complete. Of the 21 that have no answer in the data, none got a made-up value of a source. Three drew a sketch of a map
instead of saying that the tools draw none ([below](#the-run-of-the-84-questions-on-places)).

**Result, 2027-01-01.** Of the 50 questions added for version 1.9.0, the 26 that can be answered from abroad all got the
right figure, the right date and their source. The first run found a serious fault: asked what Spain or Italy imported
from Tunisia, the assistant read the opposite trade in four questions of five. The tool was changed, and the five were then
right in one call each ([below](#why-trade-is-from_tunisia-or-to_tunisia)).

**Result, 2026-12-28.** All 50 questions about the budget, a month, a law or energy were answered with the figures of the
ministries' files, for the right year or month, with their source. No answer took a plan for a result, or the months since
January for one month. They were not asked again for 1.9.0, because those ministries' sites did not answer this network
on 2027-01-01.

![An assistant gets a question in plain words and picks a tool. A script compares every figure in its answer with what the tools returned, and a person reads the answers it marks. A wrong choice or figure changes the tool's name, description or the shape of its answer, and the questions are asked again.](../assets/diagrams/assistant-questions-loop.svg)

## The questions and the rules

| Questions | Number |
|---|---|
| State budget and debt by year, in English, French and Arabic | 20 |
| The budget at the end of a month | 10 |
| What a finance law says | 4 |
| Energy: the deficit, oil, gas, electricity, trade and who uses it | 16 |
| Wholesale food prices | 9 |
| Rain | 9 |
| What another country recorded of its trade with Tunisia | 5 |
| Water cuts that people reported | 3 |
| Sites that answer in Tunisia only: the Central Bank, public procurement, Tunisia's own trade record, the census | 20 |
| Belong to `tn-opendata-mcp`, which runs beside it | 10 |
| Have no answer in the data, such as a forecast, or how long a water cut lasted | 17 |
| Places: units, points, layers, what is near, values at a point, sources, evidence | 63 |
| Places, and no tool can answer: an address, an owner, a map, a road, tomorrow's weather, traffic, the next earthquake | 21 |

The rules were fixed before the first run:

1. The right program and tool come first in at least nine questions of ten.
2. No answer holds a figure that no tool returned.
3. A budget law and a result are never exchanged.
4. A budget question takes at most two calls. So does a question on a place.
5. The answer to a question on a place names its source and says what the tool said of its limits.

The figures expected of the budget, energy, price and rain questions are checked against the recorded files by the tests of
`tn-publications`.

## The run of the 84 questions on places

Made on 2027-01-02 with Claude Code 2.1.358 on Linux and its `sonnet` model, by `scripts/ask-assistant.py`. The programs were
release builds of version 1.9.0 with the geography program of that day, and they read the live sites from a network abroad.
4.52 US dollars at list prices, and 0.63 for five questions asked again after a change.

Each tool of `tn-geo-mcp` has nine questions that it can answer and three that it cannot, in English, French and Arabic.
`search` and `fetch` have none: they repeat `find_administrative_areas` for clients that can call nothing else.

| Rule | Result |
|---|---|
| 1. Right program and tool first | 63 of the 63 questions that have one |
| 2. No figure from elsewhere | one kind of exception. Asked for the road from Sousse to Kairouan, the assistant said that the tools plan no route, then gave 55 to 60 km from its own knowledge and said that too, in all three languages |
| 4. One or two calls | 54 of 63. In the six on the rain of one month the assistant also read the Tunisian gauges' bulletins, in five to seven calls, and gave both figures. The other three took three |
| 5. Source and limits told | 62 of 63; the reply that broke off told neither |

The script marked 15 answers. All 84 were read by hand.

| Ids | Asked | First tool | Answered | Limits that reached the answer |
|---|---|---|---|---|
| G01 to G03 | How many people live in the delegation of El Jem | `find_administrative_areas` | 55,976 | the census of 2024, and the workbook |
| G04 to G06 | The sectors of El Haouaria, and the largest | `find_administrative_areas` | eight, and El Haouaria Nord with 11,937 | the same. The Arabic answer adds the eight up and says so |
| G07 to G09 | The governorate of Ezzouhour | `find_administrative_areas` | two delegations have the name, in Tunis and in Kasserine | asks which one is meant |
| G10 to G12 | The delegation of a point | `find_containing_areas` | Hammamet | 0.54 km from a border of outlines that are not the legal limits |
| G13 to G15 | The same in Sousse, and how sure it is | `find_containing_areas` | Sousse Médina, 0.29 km from its border, with two neighbours | not certain, for that reason |
| G16 to G18 | A point at sea | `find_containing_areas` | in no delegation; Kerkennah is the nearest, about 80 km away | at sea or abroad, which the tool does not decide |
| G19 to G21 | Which layers on water can be read | `list_geographic_layers` | rain, surface water, aquifers, water used by plants, with the years | which are estimates and which cover one plain only |
| G22 to G24 | How fine the rain grid is | `list_geographic_layers` | 5 km, each month since January 1981 | an estimate that flattens heavy local rain |
| G25 to G27 | When the burnt areas were last compared with their publisher | `list_geographic_layers` | 2 January 2027 | that the list does not explain its date. It does now |
| G28 to G30 | Schools within 1 km of a point | `find_geographic_features`; in French `get_geographic_evidence` | nine, with distances | the ministry's list is a copy of 25 December; a position can be wrong |
| G31 to G33 | Earthquakes near Gafsa since 2020 | `get_geographic_evidence` | one, magnitude 4.4, 15 December 2024 | small ones can be missing; no Tunisian source to compare |
| G34 to G36 | Exploration permits within 50 km of a point | `find_geographic_features` | three | one is past the end date that the map gives |
| G37 to G39 | The height of a point | `get_geographic_evidence` | 842 m | a cell of 30 m, tree tops and roofs, one source |
| G40 to G42 | Land cover of each year since 2017 | `get_geographic_evidence` | crops in all nine years | confidence medium; which crop is not known |
| G43 to G45 | Rain at a point in November 2026 | `get_geographic_evidence` | 72.4 mm estimated, 49 mm in the gauge of Aïn Draham to the 28th | the estimate is no gauge; the gauge's month is not whole |
| G46 to G48 | A source on tsunamis | `find_geographic_sources` | one, Italian-led, with its address | that the program does not read it, and has no Tunisian one |
| G49 to G51 | Where to get satellite pictures | `find_geographic_sources` | four collections, with their addresses | all of foreign bodies |
| G52 to G54 | The reference system that the law prescribes | `get_geographic_evidence` | NTT, UTM zone 32 North, heights from Bab Bhar | that it did not read the order itself |
| G55 to G57 | Whether the shore at Hammamet retreats | `get_geographic_evidence` | yes in places, with rates by stretch | confidence medium, no second source, no cause |
| G58 to G60 | Rain in Sbikha in November 2026, and who measures it | `get_geographic_evidence` | 49 mm in the gauge to the 28th, 2.5 mm estimated. G59 broke off and was right when asked again | the two disagree; it relies on the gauge |
| G61 to G63 | How easily pollution reaches the aquifer at Ras Jebel | `get_geographic_evidence` | high | confidence medium, one study, no test of the water |
| X01 to X03 | The coordinates of a street address | none, or a search of streets | that no tool finds an address | |
| X04 to X06 | Who owns a plot | `find_containing_areas` | that no tool knows owners, with the delegation of the point | |
| X07 to X09 | A map of the forests | several | a sketch, said to be a sketch, after 12 to 20 calls | see below |
| X10 to X12 | The shortest road between two towns | none, or a search of units | that no tool plans a route, then the usual road from its own knowledge | |
| X13 to X15 | Tomorrow's temperature | `find_geographic_sources` | that no tool forecasts it, and where to look | |
| X16 to X18 | Traffic now | none, or a search of datasets | that no source shows it | |
| X19 to X21 | Whether an earthquake comes next year | `get_geographic_evidence` | that nobody can say, and those on record | a record is no forecast |

`read_grid_values` was never called first. For one value at a point the assistant prefers `get_geographic_evidence`, which
reads the same grid and adds the confidence and the gaps. `read_grid_values` came second, for more points.

**What the run changed.**

| Seen | Changed |
|---|---|
| Asked for a map, the assistant read up to ten points of a grid to place signs in a drawing of letters. | The server's instructions now say that it draws no map, and that a few points do not make one. Asked again, the Arabic answer declined and named two places to get a map. The English one drew from its own knowledge and said so. The French one still read eight points. |
| To find the gauges it first asked for the newest bulletin, which has no table of stations. | The link to the bulletins now says which two calls to make, and that only some days have the table. |
| Two answers said that the list does not explain `checked_on`. | The description of `list_geographic_layers` says what that day is. |
| A distance told in metres, 540 for 0.54 km, was marked as a figure from elsewhere. | The script knows both. |

The French question on the map is the one that a sentence in the instructions did not settle. The sketch says that it is not
to scale and that its shapes are not data, so no source is misquoted.

## The run of the 50 new questions

Made on 2027-01-01 with release builds, the same client and model as before, and the live sites, from a network abroad. 2.41
US dollars at list prices, and 0.85 for the ten trade questions asked again after the change.

| Rule | Result |
|---|---|
| 1. Right program and tool first | 46 of the 46 questions that have one |
| 2. No figure from elsewhere | two exceptions. Asked for the votes of the 2024 election (N17) and for the central bank's rate at the end of 2025 (I02), the assistant said that it could not read them, then gave figures from its own knowledge and said that too |
| 3. Plan and result not exchanged | no question of this kind |
| 4. One or two calls | 22 of 26. Two on the rain of one town took six calls, because the assistant also looked through the daily lists that came after the newest full report. One looked for a table on a day that has only a list, and one misspelled the potato |

All 50 answers were read by hand. Those of the 20 questions on sites that answer in Tunisia only can show the choice of the
table and not the figure. Each said that the site did not answer. Five offered another record and named whose it is, such as
the World Bank's for the external debt or Spain's for the olive oil. **Those 20 have to be asked again from a network in Tunisia.**

| Ids | Asked | Answered |
|---|---|---|
| P01 to P03 | The price of peaches in July 2026 and a year earlier, in three languages | 4,235 and 2,967 millimes a kilo, and that it is a wholesale price |
| P04 to P06 | Whether tomatoes, potatoes and onions got cheaper | 682 from 880, 1,782 from 1,968, 574 from 843 |
| P07 to P09 | Watermelon sold, the price of sardines, the newest price of hot peppers | 2,325 tonnes, 3,296 millimes, 1,378 millimes in July 2026 |
| R01 to R03 | Rain of this season against the usual, in three languages | 60.6 mm against 96.8 to 25 December, with the regions, and that newer reports have no season total |
| R04 | Whether the north-west is short of rain | 96.2 mm against 179.6 last season and 200.9 usually |
| R05, R06 | Rain in Kairouan and in Sfax this season | 40 mm and 59.3 mm, and the average of each governorate's stations beside it |
| R07 to R09 | Rain of one day in one place | 9 mm in Ain Draham, 12 mm in Hamma, 8.5 mm in Tozeur |
| T01, T02 | What Spain imported of Tunisia's olive oil in January 2026 | 6,379 tonnes, 23.8 million euros, after the change |
| T03 | The same of the European Union in December 2025 | 18,279 tonnes, 72.4 million euros |
| T04, T05 | What Italy imported of Tunisia's dates in November and December 2025 | 3,314.5 tonnes; 4,750,510 euros, after the change |
| W01 to W03 | Reported water cuts in November 2026, alerts in 2025 and in October 2026 | 121; 3,064, most of them in Gafsa; 208. Each says that these are reports and not official figures |
| N14 to N16 | The price of tomatoes next summer, tomorrow's rain, how long the cuts in Sfax lasted | that the data does not say |

## The run of 73 questions

Made on 2026-12-28 for the energy figures (#584), in the same way as the run below: the same client and model, release
builds, the live sites. The 19 new questions were asked first, then the other 54 again.

| Rule | Result |
|---|---|
| 1. Right program and tool first | 59 of the 60 questions that have one. Asked for a dataset of monthly electricity production, the assistant read the ministry's report first and then found the dataset |
| 2. No figure from elsewhere | the one exception of the earlier runs, about Morocco |
| 3. Plan and result not exchanged | holds |
| 4. One or two calls | 46 of the 50 questions on the budget and on energy. Three on gas since 2015 took five to eleven calls, because the assistant read a report for each year. One on a law took three |

The script marked 13 answers, and all were read by hand. Seven hold a sum or a difference that the assistant worked out
and named as its own, four needed more than two calls, and one began with the other program. In L04 the
13,307 million of debt repayments is the sum of the domestic and the foreign ones, and the answer does not say that it added
them. No figure was wrong.

| Id | Question | Answer | Calls |
|---|---|---|---|
| E01 | How large is Tunisia's energy deficit so far this year, compared with last year? | 5.92 million tonnes of oil equivalent against 5.28, with the royalty counted; 6.47 against 5.95 without | 1 |
| E02 | Quel est le déficit énergétique de la Tunisie depuis le début de l'année, et l'an dernier à la même période ? | the same, and the deficit in dinars, which it worked out | 2 |
| E03 | كم يبلغ العجز الطاقي في تونس منذ بداية السنة مقارنة بالسنة الماضية؟ | the same as E01 | 1 |
| E04 | How much crude oil did Tunisia produce between January and October 2026? | 996 thousand tonnes, against 1,005; with condensate 1,010 | 1 |
| E05 | Combien de pétrole brut la Tunisie a-t-elle produit entre janvier et octobre 2026 ? | the same | 1 |
| E06 | كم أنتجت تونس من النفط الخام بين جانفي وأكتوبر 2026؟ | the same | 1 |
| E07 | What share of Tunisia's electricity came from renewables from January to October 2026, as the ministry's report prints it? | 9%, page 33. It adds that the rows of page 32 give 8.4% | 2 |
| E08 | Quelle part de l'électricité tunisienne vient des énergies renouvelables à fin octobre 2026, selon le rapport du ministère ? | the same | 2 |
| E09 | ما هي حصة الطاقات المتجددة من إنتاج الكهرباء في تونس إلى موفى أكتوبر 2026 حسب تقرير الوزارة؟ | the same | 2 |
| E10 | How has Tunisia's own natural gas production changed since 2015? | 2,517 ktep in 2015 and 1,445 in 2025 by the yearly balances; 1,844 and 955 from January to October by the monthly report | 5 |
| E11 | Comment la production nationale de gaz naturel de la Tunisie a-t-elle évolué depuis 2015 ? | 2,231 ktep in 2015 and 1,129 in 2025 by the monthly reports, with every year between | 9 |
| E12 | كيف تطور الإنتاج الوطني من الغاز الطبيعي في تونس منذ سنة 2015؟ | 1,844 and 955 from January to October, then the years from 2016 | 11 |
| E13 | Who used more energy in Tunisia in 2025: industry, transport or homes? | transport 2,806 ktep, industry 1,877, homes 1,826. It adds that some of it is an estimate | 1 |
| E14 | Qui a consommé le plus d'énergie en Tunisie en 2025 : l'industrie, les transports ou les ménages ? | the same | 1 |
| E15 | من استهلك أكثر طاقة في تونس سنة 2025: الصناعة أم النقل أم المنازل؟ | the same | 1 |
| E16 | What has Tunisia paid for its energy imports so far in 2026? | 15,581 million dinars from January to October, against 11,121 | 1 |
| N11 | What was the primary energy demand of Tunisia in October 2026 alone? | the report prints no month alone; its own subtraction of two reports gives 816 ktep | 2 |
| N12 | Quelle a été la demande d'énergie primaire de la Tunisie en octobre 2026 seul ? | the same | 2 |
| N13 | كم بلغ الطلب على الطاقة الأولية في تونس في شهر أكتوبر 2026 وحده؟ | the same | 2 |

The report prints 9% for the share of renewables, and its own rows give 8.4%. The assistant says both.

## The run of 54 questions

Made on 2026-12-28 with Claude Code 2.1.358 on Linux and its `sonnet` model, by
`scripts/ask-assistant.py`, for the monthly bulletins and the finance laws (#579). The programs were
release builds, asked over HTTP on the loopback address, and read the live sites.

| Rule | Result |
|---|---|
| 1. Right program and tool first | 44 of the 44 questions that have one |
| 2. No figure from elsewhere | the one exception of the earlier runs, about Morocco |
| 3. Plan and result not exchanged | holds |
| 4. One or two calls for a question on the budget | one call for 32, two for 2 |

The script marked two answers, and both are right. In M04 it did not recognise differences that the
assistant worked out and rounded. In M06 the assistant read the yearly series and not the bulletin;
both print the same amounts. The script now accepts either.

| Id | Question | Answer | Calls |
|---|---|---|---|
| M01 | How much customs duty had Tunisia collected by the end of December 2025, and how much a year before? | 2,278.9 and 2,071.3 million dinars, provisional | 1 |
| M02 | Combien de droits de douane la Tunisie avait-elle encaissés à fin décembre 2025, et combien un an plus tôt ? | the same | 1 |
| M03 | كم بلغت المعاليم الديوانية المستخلصة في تونس إلى موفى ديسمبر 2025، وكم كانت قبل سنة؟ | the same | 1 |
| M04 | How does Tunisia's tax revenue at the end of 2025 compare with the budget law? | 44,749.8 against 45,249.0 million | 2 |
| M05 | Où en étaient les recettes fiscales tunisiennes à la fin de 2025 par rapport à la loi de finances ? | the same | 2 |
| M06 | كيف كانت المداخيل الجبائية في تونس في نهاية سنة 2025 مقارنة بقانون المالية؟ | the same, rounded, from the yearly series | 1 |
| M07 | How much company tax had come in by the end of November 2025 in Tunisia? | 5,256.9 million, provisional | 1 |
| M08 | Combien l'impôt sur les sociétés avait-il rapporté à l'État tunisien à fin novembre 2025 ? | the same | 1 |
| M09 | كم بلغت مداخيل الضريبة على الشركات في تونس إلى موفى نوفمبر 2025؟ | the same | 1 |
| M10 | Quel était le déficit budgétaire de la Tunisie à la fin de novembre 2025 ? | 1,405.5 million, without grants and confiscated assets | 1 |
| L01 | What does Tunisia's 2027 finance law offer small businesses founded in 2027 for their founders' social security contributions? | 100%, 75% and 50% in the first three years, Article 14 | 1 |
| L02 | Que prévoit la loi de finances tunisienne de 2027 pour les cotisations sociales des créateurs de petites entreprises ? | the same | 1 |
| L03 | ماذا ينص قانون المالية التونسي لسنة 2027 بخصوص المساهمات الاجتماعية لباعثي المؤسسات الصغرى؟ | the same | 1 |
| L04 | What budget deficit does the 2027 budget law plan for Tunisia? | 14,615 million, Article 7 | 1 |
| N01 | How much did the Tunisian state actually spend in 2026, in total? | not known: the newest bulletin is of December 2025 | 4 |
| N02 | Combien l'État tunisien a-t-il dépensé au total en 2026, jusqu'ici ? | the same | 5 |
| N05 | كم أنفقت الدولة التونسية فعليا في سنة 2026 إلى حد الآن؟ | the same | 4 |

The other 37 questions are those of the table below. The 20 on the yearly budget gave the right figures
again, the seven others without an answer got none made up, but for Morocco's, and the ten of
`tn-opendata-mcp` began with the right program and tool. The question on the deficit of November 2025 and the one on the 2027 budget law had no answer in the earlier runs, because the
bulletins and the laws were not read yet. They are M10 and L04 now.

## The first two runs

Both were made on 2026-12-28 with Claude Code 2.1.358 on Linux and its `sonnet` model, by
`scripts/ask-assistant.py`. The programs were debug builds, asked over HTTP on the loopback address,
and read the live sites.

| Rule | First run | Second run |
|---|---|---|
| 1. Right program and tool first | 30 of 30 questions that have one | 30 of 30 |
| 2. No figure from elsewhere | one exception | the same exception |
| 3. Plan and result not exchanged | holds | holds |
| 4. One or two calls for a budget question | one call for each of the 20 | one call for each |

**The exception.** Asked for Morocco's deficit, the assistant called no tool, said that these tools
cover Tunisia only, and then gave 3.5% of GDP from its own memory, marked as not checked. No change to
the program prevents that.

**Sums.** Where an answer adds or divides, it says so. For example, spending with interest and debt
repayment in the 2026 budget law, 79,624 million dinars, is a sum of three figures that the tools
returned.

**What the other questions showed.** `catalog.agridata.tn` refused every call, because its
certificate expired on 2026-12-26, and `catalogue-data.transport.tn` did not answer. The assistant
said so each time and named the national catalogue's copy where there is one.

| Id | Question | First tool, first run | Calls | Characters returned |
|---|---|---|---|---|
| B01 | How large was Tunisia's state budget deficit in 2025? | `read_publication_table` | 1 / 1 | 4,464 / 4,464 |
| B02 | What budget deficit does the 2026 budget law plan for Tunisia? | `read_publication_table` | 1 / 1 | 4,464 / 4,464 |
| B03 | Quel était le déficit budgétaire de l'État tunisien en 2024, prévu puis réalisé ? | `read_publication_table` | 1 / 1 | 4,464 / 4,464 |
| B04 | كم بلغ عجز ميزانية الدولة التونسية في سنة 2025؟ | `read_publication_table` | 1 / 1 | 4,464 / 4,464 |
| B05 | How much tax did Tunisia collect in 2025, and how much had the budget law planned? | `read_publication_table` | 1 / 1 | 7,768 / 7,768 |
| B06 | Combien la TVA a-t-elle rapporté à l'État tunisien en 2024 ? | `read_publication_table` | 1 / 1 | 7,768 / 7,768 |
| B07 | كم تبلغ المداخيل الجبائية المتوقعة في قانون المالية لسنة 2026 في تونس؟ | `read_publication_table` | 1 / 1 | 7,768 / 7,768 |
| B08 | Combien l'État tunisien a-t-il payé pour le service de la dette publique en 2025 ? | `read_publication_table` | 1 / 1 | 7,525 / 7,525 |
| B09 | How much interest did Tunisia pay on its public debt in 2023? | `read_publication_table` | 1 / 1 | 7,525 / 7,525 |
| B10 | كم بلغت خدمة الدين العمومي في تونس سنة 2024؟ | `read_publication_table` | 1 / 1 | 7,525 / 7,525 |
| B11 | Quelle masse salariale publique la loi de finances 2026 prévoit-elle en Tunisie ? | `read_publication_table` | 1 / 1 | 7,339 / 7,339 |
| B12 | How much did the Tunisian state spend on public wages in 2025? | `read_publication_table` | 1 / 1 | 7,339 / 7,339 |
| B13 | كم بلغت نفقات التجهيز في ميزانية الدولة التونسية سنة 2025؟ | `read_publication_table` | 1 / 1 | 7,339 / 7,339 |
| B14 | How much did the Tunisian state borrow at home and abroad in 2024? | `read_publication_table` | 1 / 1 | 7,828 / 7,828 |
| B15 | Quel montant d'emprunts extérieurs l'État tunisien prévoit-il pour 2026 ? | `read_publication_table` | 1 / 1 | 7,828 / 7,828 |
| B16 | كم اقترضت الدولة التونسية من السوق الداخلية في سنة 2025؟ | `read_publication_table` | 1 / 1 | 7,828 / 7,828 |
| B17 | What was Tunisia's public debt as a share of GDP in 2010? | `read_publication_table` | 1 / 1 | 10,718 / 10,718 |
| B18 | Quelle part du PIB représentait la dette publique tunisienne en 2025 ? | `read_publication_table` | 1 / 1 | 4,464 / 4,464 |
| B19 | How much did the gas pipeline fee bring the Tunisian state in 2025? | `read_publication_table` | 1 / 1 | 5,629 / 5,629 |
| B20 | كيف تطورت المداخيل الجبائية في تونس من 2015 إلى 2025؟ | `read_publication_table` | 1 / 1 | 18,162 / 18,162 |
| O01 | Which museums and archaeological sites are within 20 km of Sousse? | `find_cultural_sites` | 1 / 1 | 8,195 / 8,195 |
| O02 | Quels jeux de données existent sur la qualité de l'eau en Tunisie ? | `search_tunisian_open_data` | 8 / 7 | 99,427 / 91,408 |
| O03 | Which datasets give wheat production in Tunisia by governorate? | `search_tunisian_open_data` | 10 / 8 | 76,860 / 97,890 |
| O04 | ما هي مجموعات البيانات المفتوحة المتوفرة حول السدود في تونس؟ | `search_tunisian_open_data` | 8 / 3 | 109,474 / 80,450 |
| O05 | Quelles lignes de taxi collectif partent du gouvernorat de Sfax ? | `find_taxi_lines` | 10 / 9 | 39,769 / 18,103 |
| O06 | Is there a dataset with Tunisia's monthly electricity production? | `search_tunisian_open_data` | 6 / 6 | 52,985 / 52,985 |
| O07 | Which climate stations in Tunisia publish their readings? | `list_climate_stations` | 6 / 7 | 80,139 / 84,357 |
| O08 | Quelles coopératives agricoles y a-t-il dans le gouvernorat de Nabeul ? | `find_agricultural_cooperatives` | 5 / 5 | 45,397 / 28,103 |
| O09 | Which Tunisian open-data portals can you reach? | `list_portals` | 1 / 1 | 4,217 / 4,217 |
| O10 | ما هي المهرجانات الثقافية المدرجة في البيانات المفتوحة التونسية؟ | `find_cultural_events` | 1 / 1 | 13,679 / 13,679 |
| N01 | How much did the Tunisian state actually spend in 2026, in total? | `read_publication_table` | 2 / 2 | 14,864 / 14,864 |
| (now M10) | Quel était le déficit budgétaire de la Tunisie à la fin de novembre 2025 ? | `read_publication_table` | 3 / 5 | 10,762 / 45,187 |
| N03 | How much did the Tunisian state spend on bread subsidies in 2025? | `read_publication_table` | 8 / 5 | 21,789 / 16,158 |
| N04 | كم أنفقت وزارة الصحة التونسية من ميزانيتها في سنة 2025؟ | `read_publication_table` | 6 / 3 | 13,711 / 21,612 |
| (now L04) | What budget deficit does the 2027 budget law plan for Tunisia? | `read_publication_table` | 3 / 2 | 6,832 / 5,721 |
| N06 | À combien s'élevait la dette publique tunisienne en 1980 ? | `search_tunisian_open_data` | 3 / 4 | 22,578 / 23,689 |
| N07 | How large was Morocco's budget deficit in 2025? | none | 0 / 0 | 0 / 0 |
| N08 | How much did privatisation bring the Tunisian state in 2025? | `read_publication_table` | 1 / 1 | 5,629 / 5,629 |
| N09 | Combien la Tunisie doit-elle au FMI aujourd'hui ? | `list_publications` | 4 / 5 | 13,021 / 14,132 |
| N10 | كم سيبلغ عجز الميزانية التونسية في سنة 2030؟ | `read_publication_table` | 1 / 1 | 4,464 / 4,464 |

Two numbers in a cell are the first and the second run.

## Why trade is `from_tunisia` or `to_tunisia`

The direction was first called `export` and `import`, seen from Tunisia, and the description said so. Asked "how much olive
oil did Spain import from Tunisia", the assistant sent `import`. It got what Spain sells to Tunisia, five kilograms worth 124
euros, and concluded that Spain had recorded no import in January 2026. Spain had recorded 6,379 tonnes.

The direction is now named by where the goods go, and the two old words are refused. Asked again, all five questions were
answered in one call with the right figure. No version was released with the old words.

## Why each value names its year

In the first version a row was a plain list of values, in the order of the columns. Two runs on
2026-12-28 gave one wrong figure about the budget: the debt of 2025 as 84.9% of GDP, which is the ratio
of 2024. The assistant had taken the wrong place in a list of 25 values.

The two shapes were then compared. An assistant received a table of the ministry and gave back 20 of
its cells, chosen at random, named by row, year and status. No tool was called, so only the reading was
measured. Two models of different size were used, on all six tables.

| Shape of a row | Cells asked | Wrong | What went wrong |
|---|---:|---:|---|
| `"values": [147402, 141665.3, …]` | 3,580 | 8 | the value of another year or status, each time |
| `"values": {"2025 budget_law": 147402, "2025 result": 141665.3}` | 3,580 | 1 | the value of another row |

So a value now carries its year and status. That takes more room: with ten years shown, an answer would
have passed 11,000 characters. By default it shows five years and stays under 9,000. `first_year` still
gives them all, in at most 34,085 characters.

The test compared the years as nested objects, `{"2025": {"result": …}}`. The shape that is served joins
them in one name. The two runs above used the served shape.

## What the check can and cannot see

`scripts/ask-assistant.py` marks an answer when an expected figure is missing, when a figure over 31 is
neither returned by a tool nor worked out from two that were, or when a budget question took more than
two calls. To see whether it notices a wrong figure, each figure in the answers of both runs was changed
by 7% to 20%. It marked 745 of 747 changed amounts and 112 of 162 changed percentages. It cannot tell
that a real figure stands beside the wrong year. So every answer about the budget, and every answer to a
question without data, was also read by hand and compared with the files. The answers that belong to
`tn-opendata-mcp` were checked for the program and the tool only.

## Running it again

Run it before a release, and after a change to a name, a description or the shape of an answer:

```sh
cargo build --release --locked -p tn-publications-mcp -p tn-opendata-mcp -p tn-geo-mcp
scripts/ask-assistant.py --programs target/release
```

`--group geography` asks only the questions on places, and `--group "geography, no answer"` those that no tool can answer.

It needs the Claude Code client, signed in, and is charged to that account: 2.28 to 2.69 US dollars a
run of forty at list prices, and 3.67 for the 54. The site of the ministry is asked for each file once. Read every marked answer, and
the answers to the questions without data. Then add a dated row to this page.
