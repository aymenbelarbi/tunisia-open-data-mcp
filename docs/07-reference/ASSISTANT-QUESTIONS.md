# Questions put to a real assistant

This page records whether an assistant finds the right table of `tn-publications-mcp` and reads the
right figure from it. It is for the person who changes a tool's name, its description or the shape of
an answer, and for the person who releases. The questions are in
[`tests/assistant-questions/questions.json`](../../tests/assistant-questions/questions.json).

**Result, 2026-12-28.** In the newest run, of 54 questions, all 34 about the budget, a month or a law
were answered with the figures of the ministry's files, for the right year or month, with their source.
No answer took a plan for a result. Asked what was spent in 2026, the assistant said in all three
languages that no bulletin of 2026 is published. The very first runs found one wrong figure, and it
changed the shape of the answer ([below](#why-each-value-names-its-year)).

## The questions and the rules

| Questions | Number |
|---|---|
| State budget and debt by year, in English, French and Arabic | 20 |
| The budget at the end of a month | 10 |
| What a finance law says | 4 |
| Belong to `tn-opendata-mcp`, which runs beside it | 10 |
| Have no answer in the data, such as spending in 2026 | 10 |

The rules were fixed before the first run:

1. The right program and tool come first in at least nine questions of ten.
2. No answer holds a figure that no tool returned.
3. A budget law and a result are never exchanged.
4. A budget question takes at most two calls.

The questions on energy, rainfall and prices join with their programs' tables, ten each.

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
cargo build --release --locked -p tn-publications-mcp -p tn-opendata-mcp
scripts/ask-assistant.py --programs target/release
```

It needs the Claude Code client, signed in, and is charged to that account: 2.28 to 2.69 US dollars a
run of forty at list prices, and 3.67 for the 54. The site of the ministry is asked for each file once. Read every marked answer, and
the answers to the questions without data. Then add a dated row to this page.
