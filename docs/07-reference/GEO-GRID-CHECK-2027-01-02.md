# Grids: what the program reads against what another reader reads

`read_grid_values` reads a number out of the file of a publisher with a reader that this project wrote. This page shows
that it reads the number that is there. Each layer was read at eight places on 2027-01-02 by this program and by GDAL, and
the results are side by side below. It also says what a series of months or years costs. It is for the person who adds a
grid, changes the reader or doubts a value.

Identity, address, terms and robots file of each publisher are in
[`GEO-RECON-2027-01.md`](GEO-RECON-2027-01.md). How a value is read is in
[the specification](../02-server-specs/MCP-21-geography-21.md#how-a-value-of-a-grid-is-read).

## Contents

- [1. Result](#1-result)
- [2. How it was done](#2-how-it-was-done)
- [3. The values](#3-the-values)
- [4. Corner or centre](#4-corner-or-centre)
- [5. What was not compared](#5-what-was-not-compared)
- [6. What a series costs](#6-what-a-series-costs)
- [7. Grids that were looked at and are not read](#7-grids-that-were-looked-at-and-are-not-read)

## 1. Result

**272 values, 272 the same.** 19 layers with 34 numbers, at eight places each. A place with no value counts as the same
when both readers say so.

Two layers, `sea-depth` and `magnetic-anomaly`, are services that answer for one point. There is no file to read twice,
so their own answer was asked for again. This checks the field and the unit, and not the service.

## 2. How it was done

| | |
|---|---|
| Day | 2027-01-02, both readers |
| This program | `cargo run --release -p tn-geo-server --example grid_values` |
| The other reader | rasterio 1.5.2 with GDAL 3.12.2, which finds the cell with the PROJ library and applies the scale and the mark for no data |
| Comparison | `python3 scripts/check-grids.py`. A number counts as the same when the two differ by less than one part in a million |
| Kept | every line with the address of its file, in `fixtures/geo/grid-parts/compared.tsv` |
| Tested offline | `crates/tn-geo-server/tests/grid_values.rs` reads the recorded parts of the same files and expects the numbers of GDAL. It fails when a layer of the table has no line here |

The places are in the program as `TEST_POINTS`: Tunis 36.806 N 10.181 E, Ras Jebel 37.215 N 10.12 E, Kairouan 35.678 N
10.096 E, Gafsa 34.425 N 8.784 E, Gabes 33.881 N 10.098 E, the Sahara at 31.5 N 9.5 E, the lake of Ichkeul at 37.165 N
9.67 E, and the forest of the Kroumirie at 36.7234 N 8.7789 E. Between them they have a town, a plain, a desert, water
and trees. The last two were added so that the layers on water and on lost trees have a value that is not zero.

## 3. The values

Units are in [the tool reference](../04-ops-reference/TOOL-REFERENCE.md#the-grids). A class is shown as its number in the file; the tool gives the publisher's word.

<!-- grid-values -->
| Layer | Number | Period | Tunis | Ras Jebel | Kairouan | Gafsa | Gabes | Sahara | Ichkeul | Kroumirie |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `elevation` | `height` | — | 6.160082 | 60.26281 | 65.5644 | 293.8631 | 10.37258 | 264.5555 | 0 | 924.5829 |
| `elevation-srtm` | `height` | — | 7 | 59 | 67 | 295 | 10 | 268 | -6 | 922 |
| `elevation-aw3d30` | `height` | — | 8 | 62 | 68 | 303 | 13 | 265 | -6 | 928 |
| `geoid-height` | `geoid_height` | — | 42.16103 | 42.82861 | 38.39865 | 33.74763 | 33.52371 | 30.05001 | 42.94846 | 43.39494 |
| `sea-depth` | `height` | — | 7.013143 | 58.21074 | 67.2686 | 294.4037 | 9.821958 | 262.8525 | -6 | 926.9416 |
| `land-cover-2021` | `land_cover` | — | 50 | 50 | 50 | 50 | 50 | 60 | 80 | 10 |
| `land-cover-2020` | `land_cover` | — | 50 | 50 | 50 | 50 | 50 | 60 | 80 | 10 |
| `land-cover-yearly` | `land_cover` | 2025 | 7 | 7 | 7 | 7 | 7 | 8 | 1 | 2 |
| `tree-cover` | `tree_cover_2000` | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 95 |
| `tree-cover` | `loss_year` | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 17 |
| `vegetation` | `ndvi` | 2026-11 | 0.09108616 | 0.1156586 | 0.03460759 | 0.05950486 | 0.05114223 | 0.07607502 | no data | 0.860916 |
| `vegetation` | `ndvi_anomaly` | 2026-11 | 1.121322 | -0.3101709 | -2.532232 | -1.257621 | -3.015767 | -1.520834 | no data | 0.4190459 |
| `vegetation` | `clear_views` | 2026-11 | 12 | 7 | 8 | 11 | 6 | 11 | 0 | 7 |
| `surface-water` | `occurrence` | — | 0 | 0 | 0 | 0 | 0 | 0 | 98 | 0 |
| `surface-water-yearly` | `frequency` | 2025 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | no data |
| `surface-water-yearly` | `clear_views` | 2025 | 17 | 50 | 27 | 33 | 24 | 37 | 37 | 0 |
| `rainfall` | `rain` | 2026-11 | 2.154135 | 22.67511 | 0 | 0.09573314 | 8.345449 | 1.714322 | 23.74833 | 47.46222 |
| `evapotranspiration` | `evapotranspiration` | 2026-11 | 10 | 10 | 10 | 10 | 11 | 0 | 85 | 68 |
| `crop-year` | `dry_matter` | 2025 | 42 | 59 | 0 | 60 | 18 | 9 | 0 | 35466 |
| `crop-year` | `evapotranspiration` | 2025 | 164.3 | 100.3 | 190.4 | 164.6 | 110.4 | 8.2 | 1619.3 | 1069.8 |
| `aquifer-ras-jebel` | `slope` | — | outside | 90 | outside | outside | outside | outside | outside | outside |
| `aquifer-ras-jebel` | `water_depth` | — | outside | 50 | outside | outside | outside | outside | outside | outside |
| `aquifer-ras-jebel` | `recharge` | — | outside | 60 | outside | outside | outside | outside | outside | outside |
| `aquifer-ras-jebel` | `vertical_vulnerability` | — | outside | 62.51 | outside | outside | outside | outside | outside | outside |
| `aquifer-ras-jebel` | `horizontal_vulnerability` | — | outside | 2 | outside | outside | outside | outside | outside | outside |
| `aquifer-ras-jebel` | `overall_vulnerability` | — | outside | 4 | outside | outside | outside | outside | outside | outside |
| `population-2021` | `people` | — | 60.92963 | 72.50303 | 31.30011 | 18.05638 | 116.2202 | no data | no data | 0.390734 |
| `soil` | `clay_0_20_cm` | — | 26 | 23 | 18 | 18 | 18 | no data | no data | 28 |
| `soil` | `clay_20_50_cm` | — | 29 | 27 | 20 | 18 | 21 | no data | no data | 31 |
| `soil` | `sand_0_20_cm` | — | 51 | 56 | 57 | 62 | 67 | no data | no data | 50 |
| `soil` | `sand_20_50_cm` | — | 50 | 55 | 55 | 62 | 69 | no data | no data | 47 |
| `soil` | `ph_0_20_cm` | — | 6.6 | 6.4 | 6.8 | 7.1 | 7 | no data | no data | 5.7 |
| `soil` | `ph_20_50_cm` | — | 6.7 | 6.4 | 6.8 | 7.2 | 7 | no data | no data | 5.7 |
| `magnetic-anomaly` | `anomaly` | — | -30.48257 | -28.62435 | no data | -25.82404 | -12.1686 | 37.81993 | -31.18214 | 17.88956 |
<!-- /grid-values -->

"Outside" is a place the file does not cover. "No data" is a cell where the publisher gives no value: a model of soils
has none in the desert, and a year with no clear view of a forest has no frequency of water.

## 4. Corner or centre

A GeoTIFF file says whether the coordinate of its first cell is a corner of the cell or its centre. A reader that takes one
for the other is out by half a cell. At Tunis the height of the geoid is then 42.226 m and not 42.161 m. The reader
applies what the file says, and `crates/tn-geo-grid/tests/against_gdal.rs` holds a small file of each kind.

## 5. What was not compared

| | |
|---|---|
| Other days | of a layer with a map for each month or year, one was compared: November 2026 or 2025 |
| Other places | eight points are not a country. They fall in several files of most layers, all read without a difference, and the program refuses a layout it does not know |
| The publisher's value itself | whether the height of a hill is right is the publisher's statement. Its accuracy is in `limits`, where it states one |

## 6. What a series costs

A layer with a map for each month or year keeps them in one file each, so twelve months are twelve files. Measured on
2027-01-02 with a cache that began empty, at five requests a second, the pace that the program keeps with these stores.
None of the values was missing.

| Layer | Place | Steps read | Requests | Megabytes | Seconds |
|---|---|---:|---:|---:|---:|
| `rainfall` | Tunis | 12 | 36 | 0.81 | 6.4 |
| `rainfall` | Tunis | 60 | 180 | 4.08 | 25.9 |
| `rainfall` | Tunis | 120 | 360 | 8.14 | 51.6 |
| `rainfall` | Kairouan | 12 | 12 | 0.18 | 2.2 |
| `rainfall` | Kairouan | 60 | 60 | 0.88 | 10.6 |
| `rainfall` | Kairouan | 120 | 120 | 1.73 | 20.5 |
| `evapotranspiration` | Tunis | 12 | 60 | 3.18 | 14.1 |
| `evapotranspiration` | Tunis | 60 | 300 | 16.01 | 70.5 |
| `evapotranspiration` | Tunis | 107 | 535 | 28.45 | 127.1 |
| `evapotranspiration` | Kairouan | 12 | 36 | 2.84 | 9.1 |
| `evapotranspiration` | Kairouan | 60 | 180 | 13.88 | 45.2 |
| `evapotranspiration` | Kairouan | 107 | 321 | 24.18 | 81.1 |
| `vegetation` | Tunis | 12 | 72 | 51.33 | 29.7 |
| `vegetation` | Tunis | 60 | 360 | 256.02 | 153.9 |
| `vegetation` | Kairouan | 12 | 72 | 51.76 | 29.2 |
| `vegetation` | Kairouan | 60 | 360 | 258.41 | 147.2 |
| `surface-water-yearly` | Tunis | 12 | 48 | 2.88 | 15.1 |
| `surface-water-yearly` | Tunis | 42 | 168 | 13.86 | 54.4 |
| `surface-water-yearly` | Kairouan | 12 | 48 | 1.53 | 13.6 |
| `surface-water-yearly` | Kairouan | 42 | 168 | 7.11 | 49.7 |
| `land-cover-yearly` | Tunis | 9 | 36 | 0.45 | 4.4 |
| `land-cover-yearly` | Kairouan | 9 | 27 | 0.17 | 3.5 |
| `crop-year` | Tunis | 8 | 80 | 9.50 | 19.1 |
| `crop-year` | Kairouan | 8 | 48 | 10.11 | 13.4 |

A value takes one to six requests. How many depends on where its block lies in the file, so one place can cost more than
another. Vegetation moves the most data: three numbers a month, with some 1.4 MB for each.

One call therefore reads at most 12 months or years, and at most 120 requests
([ADR-0036](../05-architecture/decisions/ADR-0036-what-a-geographic-answer-computes.md#amendment-of-2027-01-02)). The
answer names where the next call should begin. Ten years of rain at one place are ten calls and under a minute.

## 7. Grids that were looked at and are not read

| Grid | Why |
|---|---|
| CHIRPS 3, rain by day | the publisher's robots file closes its path to programs |
| CHIRPS 3 by five days, and its forecast | no question by month or year needs them, and a forecast is not an observation |
| CHIRPS 2 | version 3 of the same publisher replaces it |
| NASADEM | no licence is stated; three other heights are read |
| Height of trees from a laser on the space station | no terms are stated |
| WaPOR, level 1 | the same quantity in cells of 300 m; level 2 has 100 m and covers the country |
| Water seen over all years, from Digital Earth Africa | `surface-water` answers the same question |
| Shares of green, dry and bare ground, from Digital Earth Africa | `vegetation` and the maps of land cover answer the questions that were asked for |
| Mass of water under the ground, from GRACE | the file is HDF5, which the reader does not open. A cell is about 100 km wide and never says anything of one aquifer |
| Gases in the air, from Sentinel-5P | one file for each pass of the satellite, with a quality mark that an answer would have to judge |

They stay in the list of sources as links. Nothing says how strong the wind or the sun is at a place. [Known limitations](../04-ops-reference/KNOWN-LIMITATIONS.md#values-of-a-grid-what-they-do-not-say)
says what to use.
