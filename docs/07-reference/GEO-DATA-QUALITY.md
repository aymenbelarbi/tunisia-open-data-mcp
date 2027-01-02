# How far the maps can be trusted

For whoever uses an answer of `tn-geo-mcp` and asks what could be wrong with it. Each recorded table, each layer of places
and each grid has one row: whether it is whole, how old it is, which errors are known, and what the program does about them.
State of 2 January 2027. Three reports hold the measurements behind the rows:

| Report | What it measured |
|---|---|
| [The outlines of delegations](GEO-BOUNDARY-CHECK-2027-01-02.md) | against the schools' positions and the city of Sousse's own map |
| [The layers of places](GEO-LAYER-QUALITY-2027-01-02.md) | how many records of each have a position that can be used, and why the others do not |
| [The grids](GEO-GRID-CHECK-2027-01-02.md) | each number against the number another reader finds in the same file |

The day on which a layer was last compared with its publisher is in the answer of `list_geographic_layers`, as `checked_on`.

## Contents

- [What the program does with an error](#what-the-program-does-with-an-error)
- [Recorded tables](#recorded-tables)
- [Layers of places](#layers-of-places)
- [Grids](#grids)

## What the program does with an error

| | Which error | How you see it |
|---|---|---|
| **Refused** | a point that is no point of Tunisia; a file whose layout is unknown, or that lost a column | the call fails and says why. No number is guessed |
| **Left out and counted** | a record without a position, outside Tunisia, or without the name it is useless without; military and police sites | `left_out` of the layer; the reasons are in the report |
| **Given with a mark** | a place more than 5 km outside the governorate its file names; a position that stands for an area or for several records; a point within 1 km of a border; a piece of ground that two publishers put in two delegations; a copy in place of a silent portal | `off_governorate_km`; `point_kind`; `near_border`; `notes`; `read_from` and a caveat |
| **Given as published** | a name cut short or misspelled; a wrong position inside the right governorate; content that is out of date | `limits` of the layer, where it is known. Otherwise you do not see it |

The program never corrects a record, and never makes one out of two. The same school in the ministry's list and on
Sousse's map comes twice, each with its source.

## Recorded tables

They are inside the program, and no publisher is asked. A test pins what the second column says.

| Table | Whole? | As of | Known errors | What the program does |
|---|---|---|---|---|
| `divisions.tsv`, the units | every governorate, delegation and sector of the census, each code once | the census of 2024 | five French names of delegations are cut at 20 characters, and capitals are irregular | gives them as published, and finds a unit by its other spellings too |
| `delegations.tsv`, the outlines | every delegation, no outline crossing itself, no ground in two | the World Bank's service on 2026-08-28 | simplified; some 5 km² around Ksibet Ech-Chatt are drawn in another delegation than the city of Sousse draws them | marks a point near a border and gives both sides; names both delegations on the disputed ground |
| `schools.tsv`, `hill-lakes.tsv`, `rainfall-stations.tsv`, `cultural-centres.tsv`, `libraries.tsv` | as the layers of the same names below | 2026-12-25 | those of the layers | used only when the portal is silent, with the day of the copy |
| `shoreline-change.tsv` | every kilometre of coast for which the publisher has a rate | yearly shorelines of 2000 to 2025 | as the layer `shoreline-change` below | gives `certainty` with each rate |

## Layers of places

| Layer | Whole? | As of | Known errors | What the program does |
|---|---|---|---|---|
| `schools` | the ministry's whole list; eight records have no usable position | file of 2024-11-04 | some positions are tens of kilometres off; the French name of a region is wrong for 73 schools | leaves out the eight, marks a place far outside its governorate, reads the region in Arabic |
| `hill-lakes` | the whole list; four records have no position | on the portal since 2025-02-25, undated | neither the reference system nor the day of a capacity is stated | reads the degrees as WGS 84, and says so in `limits` |
| `rainfall-stations` | the stations of the agriculture ministry, all usable | on the portal since 2025-02-26, undated | no reference system stated | as above. It tells where a station is, not what it measured |
| `cultural-centres`, `libraries` | the ministry's two lists, all usable | files of 2019-04-01 | a centre that opened or moved since is missing or misplaced; most names are in Arabic only | gives the year in `limits` |
| `sousse-schools` | public schools of one city | last edited 2022-07-19 | changes since are missing | gives the year in `limits` |
| `sousse-facilities` | one city; one record has no outline | last edited 2022-07-19 | as above | leaves out 14 military and police sites and counts them |
| `sousse-green-spaces` | one city; 30 records have no outline | last edited 2026-02-03 | one in four has no name | leaves out the 30, gives the unnamed ones without a name |
| `sousse-quarters` | one city | last edited 2023-06-05 | the year of the population is not stated | says so in `limits` |
| `sousse-streets` | one city; more than a third of the lines have no name | last edited 2026-06-02 | no house numbers | leaves out the lines without a name |
| `sousse-shared-taxis` | one city | last edited 2026-04-06 | none found | gives the city's word on whether a station is recognised |
| `sousse-zoning-2008` | one city | the plan of 2008, put on the map in 2021 | whether it is in force is not known | leaves out nine military and police zones, and says whom to ask |
| `hydrocarbon-permits`, `hydrocarbon-concessions` | the state company's map of the country and its waters | the day it is asked | the ministry's own list is the authority | says so in `limits` |
| `hydrocarbon-open-blocks` | the south, the centre and the sea; the northern blocks are missing at the source | the day it is asked | an offer, which can end | says so in `coverage` |
| `maritime-zones` | the four zones | version 12, of 2023 | not for legal use or navigation | says so in `limits` |
| `shared-aquifers` | the three that touch the country | edition of 2025 | drawn for a map of the world | says that an outline is not the limit of usable water |
| `earthquakes` | since 1900, without small and early ones | the day it is asked, kept for an hour | small events of one series get one position | marks a position that three events or more share as `representative` |
| `crustal-faults` | the north and its sea | model of 2020, published in 2024 | a fault that is not in it can exist | says so in `limits` |
| `burnt-areas` | since 2016, without small fires | the day it is asked, kept for an hour | no governorate and no place are named | gives the date and the area, and works out the distance |
| `shoreline-change` | the coast and the islands, one point for each kilometre | 2000 to 2025, file of 2026-09-30 | the middle of many lines, not one beach | gives `certainty`, and says that a rate has no cause |

## Grids

Every number agrees with what a second reader finds in the same file, at eight places. Whether a map is right is its publisher's
statement. None was made by a Tunisian body, and none is a measurement at the point.

| Grid | Where it has no value | As of | Known errors | What the program does |
|---|---|---|---|---|
| `elevation`, `elevation-srtm`, `elevation-aw3d30` | the sea | files of 2022; February 2000; files of 2021 | roofs and trees count as ground; the three differ by metres | compares two of them on request, and calls them different only past 10 metres |
| `geoid-height` | nowhere | model of 2008, file of 2019-12-27 | the nearest point of a net of 2.5 minutes, about 4 km | says so in `limits` |
| `sea-depth` | none of the eight places. On land it gives a height | edition of 2024 | worked out between soundings; the tide of its zero is not stated | says that it is not for navigation, and that the point is sent to the publisher |
| `land-cover-2020`, `land-cover-2021` | the open sea | 2020 and 2021 | right for about three in four of the publisher's check points, over the world | keeps the two apart: two methods made them |
| `land-cover-yearly` | the open sea | 2017 to 2025 | one cell that changes can be an error of either year | says so in `limits` |
| `tree-cover` | the sea | 2000 to 2025, edition of March 2026 | a loss is a fire, a felling or an orchard pulled out | gives the year of a loss and no cause |
| `vegetation` | water, and months without a clear view | the month asked | weak where few pictures were clear | gives the number of clear views beside the value |
| `surface-water`, `surface-water-yearly` | the yearly one: a cell without one clear view in the year, as in a forest | 1984 to 2024; the year asked | water narrower than a cell is missed; dark shade and wet salt flats can pass for water | gives the clear views of a year beside it, and never compares the two |
| `rainfall` | months not yet published | the month asked | heavy local rain is flattened over 25 km²: at Sbikha it gives 2.5 mm for November 2026, where the ministry's gauge had 49 mm by the 28th | answers `no_file` for a month without a map, never zero |
| `evapotranspiration`, `crop-year` | months and years not yet published | the month or year asked | computed, not measured; the last two months are corrected later | as above. `dry_matter` is every plant, not a harvest |
| `aquifer-ras-jebel` | everywhere but one plain of 25 by 12 km | study of 2026-01-30 | classes of one study, without a unit | says so in `limits`. Its files are also inside the program, for when the publisher is silent |
| `population-2021` | where no building was seen | release 2025A, a first version | shared out from totals by a model | says never to add cells up, and names the census |
| `soil` | the whole south: about half of the country has no value | 2001 to 2017 | predicted from samples all over Africa | answers `no_data` there, and says to have the soil of a field analysed |
| `magnetic-anomaly` | where no survey went, as at Kairouan | version 3, of 2017 | worked out between surveys | says that it proves no ore, and that the point is sent to the publisher |
