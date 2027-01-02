# Layers of places: what was found, what is read, and how good the positions are

Which files and map services with positions of Tunisian places were examined, which of them
`find_geographic_features` reads, and what is wrong with the positions in them. It is written for the person who adds a
layer or doubts an answer. The files were downloaded on 2026-12-25 and the map services were asked on 2027-01-02.

Identity, address, terms and robots file of each source are in
[`GEO-RECON-2027-01.md`](GEO-RECON-2027-01.md); this page does not repeat them.

## Contents

- [1. What happens to a position](#1-what-happens-to-a-position)
- [2. Every layer that is read](#2-every-layer-that-is-read)
- [3. The lists of the culture tools](#3-the-lists-of-the-culture-tools)
- [4. What the counts do not show](#4-what-the-counts-do-not-show)
- [5. What was examined and is not read](#5-what-was-examined-and-is-not-read)
- [6. Personal data](#6-personal-data)
- [7. What was not examined](#7-what-was-not-examined)

## 1. What happens to a position

![A flowchart of what is asked about each record. Is there a position that can be read, in degrees or in degrees, minutes and seconds? If not it is left out. Are the numbers metres of a projection? Then it is left out, because the file does not say which. Are latitude and longitude the wrong way round? Then it is left out and counted as such. Is it a point outside Tunisia and its waters? Then it is left out. Every other record is kept, and two more questions decide its marks. Do three records or more have this very point? Then it is marked representative. Is it more than 5 kilometres outside the governorate that its publisher names? Then the distance is given. Every record left out is counted in the answer.](../assets/diagrams/geo-position-rules.svg)

`left_out` in an answer is the number of records that were left out of a layer. An area or a line has no position of its
own: it gets a place on it, marked `representative`.

The rules are tested with a record of each kind in `crates/tn-geo-server/src/features/read.rs` and with every way the
portals write a coordinate in `crates/tn-geo/src/reading.rs`.

## 2. Every layer that is read

| Layer | Records | Usable | No position | Outside Tunisia | No name, and of no use without | Withheld | At a point of three or more | Far from its governorate | Usable without a name |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `schools` | 6,104 | 6,096 | 6 | 2 | 0 | 0 | 0 | 93 | 0 |
| `hill-lakes` | 908 | 904 | 4 | 0 | 0 | 0 | 0 | 3 | 0 |
| `rainfall-stations` | 125 | 125 | 0 | 0 | 0 | 0 | 0 | 2 | 0 |
| `cultural-centres` | 225 | 225 | 0 | 0 | 0 | 0 | 0 | 5 | 0 |
| `libraries` | 351 | 351 | 0 | 0 | 0 | 0 | 0 | 2 | 0 |
| `sousse-schools` | 62 | 62 | 0 | 0 | 0 | 0 | 0 | — | 0 |
| `sousse-facilities` | 241 | 226 | 1 | 0 | 0 | 14 | 0 | — | 5 |
| `sousse-green-spaces` | 317 | 287 | 30 | 0 | 0 | 0 | 0 | — | 70 |
| `sousse-quarters` | 57 | 57 | 0 | 0 | 0 | 0 | 0 | — | 0 |
| `sousse-streets` | 3,490 | 2,165 | 34 | 0 | 1,291 | 0 | 0 | — | 0 |
| `sousse-shared-taxis` | 12 | 12 | 0 | 0 | 0 | 0 | 0 | — | 0 |
| `sousse-zoning-2008` | 447 | 438 | 0 | 0 | 0 | 9 | 0 | — | 12 |
| `hydrocarbon-permits` | 12 | 12 | 0 | 0 | 0 | 0 | 0 | — | 0 |
| `hydrocarbon-concessions` | 58 | 58 | 0 | 0 | 0 | 0 | 0 | — | 0 |
| `hydrocarbon-open-blocks` | 31 | 31 | 0 | 0 | 0 | 0 | 0 | — | 0 |
| `maritime-zones` | 4 | 4 | 0 | 0 | 0 | 0 | 0 | — | 0 |
| `shared-aquifers` | 3 | 3 | 0 | 0 | 0 | 0 | 0 | — | 0 |
| `earthquakes` | 883 | 883 | 0 | 0 | 0 | 0 | 8 | — | 0 |
| `crustal-faults` | 6 | 6 | 0 | 0 | 0 | 0 | 0 | — | 0 |
| `burnt-areas` | 1,074 | 1,074 | 0 | 0 | 0 | 0 | 0 | — | 1,074 |

"Far from its governorate" counts the records that lie more than 5 km outside the governorate their file names. The
position or the name is wrong, and only the publisher can say which. They are returned with the distance, in
`off_governorate_km`. A dash stands for a layer that names no governorate.

No record of these layers has exchanged axes or metres. Files that do are in [section 5](#5-what-was-examined-and-is-not-read).

To count again, with the publishers' files on disk:

```bash
cargo run -p tn-geo-server --example layer_quality -- schools=gps_etablissements_scolaires.xls hill-lakes=od_lacs.xls
```

## 3. The lists of the culture tools

`find_cultural_sites` and `find_cultural_events` of `tn-openculture-mcp` follow the same rules for a position. They say
in a caveat how many of the places returned are at a point of three or more, and how many rows were left out. Asked on
2027-01-02, every page of both tools:

| List | Rows | Usable | Without a name | Without a readable position | At a point of three or more |
|---|---:|---:|---:|---:|---:|
| Classified monuments | 929 | 901 | 0 | 28 | 296 |
| Archaeological sites | 190 | 190 | 0 | 0 | 0 |
| National museums | 302 | 60 | 239 | 3 | 0 |
| Regional libraries | 24 | 24 | 0 | 0 | 0 |
| Museums and sites of Sousse | 7 | 7 | 0 | 0 | 0 |
| Cultural centres, and public libraries | 225 and 351 | 576 | 0 | 0 | 0 |
| Festivals: national list, Nabeul, Sousse, Tozeur | 6, 31, 18, 12 | 67 | 0 | 0 | 6 |

The point that most monuments share has 22 of them. The 28 monuments without a readable position close the seconds with
the sign of degrees (`36° 50' 52°`), which can be read in two ways. "Archaeological sites" covers one area of 0.25 by 0.34
degrees in the west of the country, which its title does not say.

The stops of `find_transport_stops` could not be counted: their portal has not answered since October 2026.

## 4. What the counts do not show

A position can be a real place in Tunisia and still be the wrong one. What is known of that:

| Layer | Finding |
|---|---|
| `schools` | 94 % of the schools are in the delegation the ministry names for them ([the check](GEO-BOUNDARY-CHECK-2027-01-02.md)). The rest are near a border or wrong: seven schools of the city of Tunis have a latitude between 36.46 and 36.54, some 30 km south of it, and a school of the Zaghouan region is placed in the middle of Sousse. For 73 schools of Manouba the French name of the region says Zaghouan and the Arabic one is right, so the region is read in Arabic |
| `hill-lakes`, `rainfall-stations` | The files state no reference system for the degrees. They were read as WGS 84 |
| `cultural-centres`, `libraries` | The files are of 2019. A centre that opened or moved since is missing or misplaced |
| `sousse-*` | Drawn by the municipality. The public facilities and schools were last edited in 2022, and the urban plan is that of 2008 |
| `earthquakes` | Eight events have a point of three or more: five in 1989 and three in 2002. Small events of one series get one position |
| `burnt-areas` | Seen from satellites at a resolution that misses small fires |

## 5. What was examined and is not read

| File | Resource | Records | Status | Why it is not read |
|---|---|---|---|---|
| Regional offices of the culture ministry | `bc4c8f2b`, culture | 24, all usable | verified and usable | one office for each governorate. No question was found that needs it |
| Museums and archaeological sites of Nabeul | `22e84a76`, `a84f3436`, culture | 54, all usable | verified and usable | one governorate, and its columns differ from those of the national lists. `read_tabular_resource` reads it |
| Cultural centres of Nabeul | `34f0dfe1`, culture | 12, all usable | accessible but incomplete | nine of the twelve are in the national list, within 350 m. The file writes the decimal point as `٫` |
| Cultural institutions of Tozeur | `9790ca31`, `174c5844`, culture | 19, none as labelled | accessible but incomplete | the column named latitude holds the longitude |
| Climate stations of the agriculture ministry, one file each | `d219b2d6`, `c0eeb7e9`, `165ff81d`, `0d93b4a6`, `4d564a84`, `4e7b9a91`, agriculture | 6 | accessible but incomplete | exchanged in five of six, and two stations of different regions have the same position |
| Milk collection centres of Béja | `97240321`, national | 26 | excluded | metres under "Latitude" and "Longitude", without the projection. Some names can be those of persons |
| Industrial zones | `d95b7eea`, national | 152, all usable | accessible but incomplete | copied from the industry portal, which has been out of order since August 2026. The data has no date |
| Mining concessions | `4acd1407`, national | 52, 45 usable | accessible but incomplete | the same. A holder can be a person |
| Fuel stations of AGIL and Shell | `813a15ef`, `56406fcd`, national | 208 and 167, 207 and 167 usable | accessible but incomplete | the same. Two of the brands on the road |
| Business incubators, technology parks, technical centres | `b5c5c49d`, `65939792`, `c2ba6f0c`, national | 27, 10 and 17; 27, 10 and 13 usable | accessible but incomplete | the same |
| Business centres | `7a9acd95`, national | 24, 13 usable | excluded | the file names a person for each centre, with a mobile telephone |
| Stops of the public carriers | transport | 8,148 on 2026-08-03 | unavailable | the portal has not answered since October 2026 ([#740](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/740)) |
| Public and private schools of 2024/2025, school canteens, universities, offices of the electricity company | `d400669d`, `55e810c2`, `756db3e7`, `cdbdddc1`, `00844e63`, national | not counted | lead only | listed by the catalogue and not opened |
| Hospitals, clinics, pharmacies | none | none | unavailable | no official file with positions was found for the country. The city of Sousse maps its own |

The five files that are read from the three portals, and the map services of section 2, are verified and usable. The other
fields of a source entry are answered in [GEO-RECON](GEO-RECON-2027-01.md), and personal data below.

## 6. Personal data

The columns of every file above were read by name, and no value is repeated here. The finding for each is in the
[personal-data register](PERSONAL-DATA-REGISTER-2026-12-28.md#addition-of-2027-01-02-layers-of-places). None of the
columns that can name a person is asked for or passed on.

## 7. What was not examined

- Whether the position of a place is right, other than for schools.
- The five files marked "lead only".
- The districts, quarters' plans and bus lines that the city of Sousse also shows. What is known of them is in
  [GEO-RECON](GEO-RECON-2027-01.md).
- What the positions were measured with. No publisher says.
