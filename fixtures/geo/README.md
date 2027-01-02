# Recorded map services and grids

Four sets of files for the offline tests of `tn-geo-mcp`, and the points that the twelve scenarios ask about
(`scenarios.json`, each copied from a recorded file that it names, with the date and the terms of that file):

| Folder | What it holds | Used by |
|---|---|---|
| this one | answers of map services and files of the portals | `find_geographic_features`, below |
| [`grids/`](#grids) | small grids that a script wrote | the reader of grid files |
| [`grid-parts/`](#grid-parts) | parts of the publishers' grid files | `read_grid_values` |
| [`use-case-parts/`](#five-questions-from-start-to-end), with `use-cases.json` | what five real questions were answered from | `get_geographic_evidence` |

## Map services

Answers of the map services and files of the portals that `find_geographic_features` reads, for its offline tests
([#739](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/739)). The services were asked on 2027-01-02,
with the addresses that `crates/tn-geo-server/resources/features.toml` holds. The three files were downloaded on
2026-12-25. The evidence for each source is in
[`GEO-RECON-2027-01.md`](../../docs/07-reference/GEO-RECON-2027-01.md).

The files are cut, and a few values were changed. The hash is that of what the publisher sent, before the cut.

| | |
|---|---|
| Records | Each answer keeps a few records, those with the smallest outlines. One that the program has to refuse is kept beside them: a green space without an outline, a street without a name, an earthquake without a magnitude. |
| Sea zones | Every 25th corner of each outline is kept, and islets with too few corners are gone. |
| Counts | The number of records that an answer states is that of the records kept. |
| Military and police sites | A clinic, a post and a zone in the maps of Sousse keep their kind, which is what the program withholds them by. Their outlines are squares made up for the test. |
| Earthquakes | The address that the service repeats in its answer is gone. |
| The workbook of stations | The properties name the computer that made it. That name is overwritten, and no other byte changed. |
| What is not here | The files of schools and of hill lakes. The tests use them for a portal that does not answer. |

| File | Part | SHA-256 of what the publisher sends | Asked of |
|---|---|---|---|
| `sousse-schools-1.json` | 3 of 62 records | `fd00e2df15703d12cdf64fb6f59fed52f7d10120a59f4067482d553c1ec99cbe` | [services5.arcgis.com](https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/C05_Equipements_publics/FeatureServer/3/query?where=1%3D1&outFields=Nom_FR,Nom,code,Sous_cat%C3%A9,Nbr_classe,Nbr_eleves&outSR=4326&f=geojson) |
| `sousse-facilities-1.json` | 5 of 241 records | `1d041a8967bb6f83ed060161706b9a32b4b6386f12ff67b3a9595222edc2d109` | [services5.arcgis.com](https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/C05_Equipements_publics/FeatureServer/4/query?where=1%3D1&outFields=NOM_FR,NOM_AR,SECTEUR,EQUIPEMENT,PROPRIETE&outSR=4326&f=geojson) |
| `sousse-green-spaces-1.json` | 3 of 317 records | `5a07ad8ff009b85664b5d405fd02a88f66eede31d858928460251f1f726c0bf2` | [services5.arcgis.com](https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/Espace_Vert_Polygon/FeatureServer/0/query?where=1%3D1&outFields=Nom,Type_Espace,Surface,Etat&outSR=4326&f=geojson) |
| `sousse-quarters-1.json` | 3 of 57 records | `7db430fa8359052676d93a6a775aa6c865a7df39ca04d9508da83c15030b4c24` | [services5.arcgis.com](https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/QUARTIERS/FeatureServer/0/query?where=1%3D1&outFields=Quartier_F,Quartier_A,Arrond,POPULATION,NBR_MENAGE&outSR=4326&f=geojson) |
| `sousse-streets-1.json` | 4 of the first 2,000 records | `fd2da08dd5cf66d7969f160148ae47559cb679a687829d96187ff670d5b6a446` | [services5.arcgis.com](https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/VOIE_Nom_Rues_Arabe/FeatureServer/0/query?where=1%3D1&outFields=NomFr,NomAr,Largeur&outSR=4326&orderByFields=FID&f=geojson) |
| `sousse-streets-1-page-2.json` | 2 of the other 1,490 records | `693cec2ac3922ddebb3cd5e313ff370f5909b6670bf6b258ee918402461785e0` | [services5.arcgis.com](https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/VOIE_Nom_Rues_Arabe/FeatureServer/0/query?where=1%3D1&outFields=NomFr,NomAr,Largeur&outSR=4326&orderByFields=FID&f=geojson&resultOffset=2000) |
| `sousse-shared-taxis-1.json` | 4 of 12 records | `b7d15de2d2d89ec92b244edd28e6de40be8e871eb768a91d2276f7011046ab09` | [services5.arcgis.com](https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/Station_Taxi_Collectif/FeatureServer/0/query?where=1%3D1&outFields=Nom_Station,Legale&outSR=4326&f=geojson) |
| `sousse-zoning-2008-1.json` | 3 of 447 records | `bdd5024ac146c76f85fde4244a5a3589a5d8079a0177546ff921b066e7b440c2` | [services5.arcgis.com](https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/URB_PAU_2008/FeatureServer/0/query?where=1%3D1&outFields=NOM,cat,des&outSR=4326&f=geojson) |
| `hydrocarbon-permits-1.json` | 3 of 12 records | `986b53ffdef9234d8e5a585889df4a5740b2b0aee331cbff9239626d62f32b48` | [services-eu1.arcgis.com](https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/HYDROCARBON_TITLES_/FeatureServer/0/query?where=1%3D1&outFields=Nom,TYP,HOLDERS,PARTICIPAT,ACREAGE,DATE,VALIDITY,EXPIRE_DAT&outSR=4326&f=geojson) |
| `hydrocarbon-concessions-1.json` | 3 of 58 records | `924c85b2587f029824d67fb42e2704a6cd219fd74efbcc8ede3e8b74fb2790a1` | [services-eu1.arcgis.com](https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/Oil_and_Gas_Licence_Fields2/FeatureServer/0/query?where=1%3D1&outFields=NAME,Type,HOLDERS_CO,AREA_KM_,GRANTING_O,JORT_N__D,EXPIRY_DAT&outSR=4326&f=geojson) |
| `hydrocarbon-open-blocks-1.json` | 2 of 10 records | `3013abe46fc4608a31017e574e791b9ea6c8b7ac2185a583dc3a9d7ea6d51940` | [services-eu1.arcgis.com](https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/Southern_blocks/FeatureServer/0/query?where=1%3D1&outFields=*&outSR=4326&f=geojson) |
| `hydrocarbon-open-blocks-2.json` | 2 of 6 records | `4541532295f760426bd06c906c3b75aae6c07e14e8a48be08c7b5662b02c862d` | [services-eu1.arcgis.com](https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/Central_blocks-1/FeatureServer/0/query?where=1%3D1&outFields=*&outSR=4326&f=geojson) |
| `hydrocarbon-open-blocks-3.json` | 2 of 15 records | `a1f66dec9bd2b248767dcd89f8b8700efbffcdfbf857ffe5abedd431bb56f2e5` | [services-eu1.arcgis.com](https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/Offshore_Blocks_-2/FeatureServer/0/query?where=1%3D1&outFields=*&outSR=4326&f=geojson) |
| `maritime-zones-1.json` | its one record, outline thinned | `ce2ac33141436ebffb5aa9aac54ef820672f9481b839202c479f681ef650d304` | [geo.vliz.be](https://geo.vliz.be/geoserver/MarineRegions/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=MarineRegions:eez_internal_waters&cql_filter=sovereign1%3D%27Tunisia%27&outputFormat=application/json) |
| `maritime-zones-2.json` | its one record, outline thinned | `d9dc395379aa180aeb0fef4e6c68ce00e50094178e33d05dfec55eb7c026c0c2` | [geo.vliz.be](https://geo.vliz.be/geoserver/MarineRegions/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=MarineRegions:eez_12nm&cql_filter=sovereign1%3D%27Tunisia%27&outputFormat=application/json) |
| `maritime-zones-3.json` | its one record, outline thinned | `da71f3c611c29aabfc71dda08f8ab8bbc0b282f5507b4796b8f9858d31d0458f` | [geo.vliz.be](https://geo.vliz.be/geoserver/MarineRegions/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=MarineRegions:eez_24nm&cql_filter=sovereign1%3D%27Tunisia%27&outputFormat=application/json) |
| `maritime-zones-4.json` | its one record, outline thinned | `3030d001937029f45245d2cab38647cb2ca139b952536b3272f5a5b01d6ea20b` | [geo.vliz.be](https://geo.vliz.be/geoserver/MarineRegions/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=MarineRegions:eez&cql_filter=sovereign1%3D%27Tunisia%27&outputFormat=application/json) |
| `shared-aquifers-1.json` | 2 of 3 records | `2d978a03d52e634c48f89abb5751ab42a12109c1d21d9b00c0d16f6d43918f24` | [ggis.un-igrac.org](https://ggis.un-igrac.org/geoserver/ows?service=WFS&version=1.0.0&request=GetFeature&typeName=geonode:tba_map_2025&outputFormat=application/json&bbox=7.5,30.2,11.7,37.6) |
| `earthquakes-1.json` | 4 of 883 records | `fb6328b4d309048e95a6b85a23816da1b3ada5adb34e1ace31bf841e7d482964` | [earthquake.usgs.gov](https://earthquake.usgs.gov/fdsnws/event/1/query?format=geojson&eventtype=earthquake&minlatitude=29&maxlatitude=38.5&minlongitude=6&maxlongitude=13.7&starttime=1900-01-01&orderby=time) |
| `crustal-faults-1.json` | 2 of 6 records | `1c3c30ca431cf46e1ec18db790013b958d2617070b0d6d02f4ea46530177c60b` | [services.seismofaults.eu](https://services.seismofaults.eu/EFSM20/ows?service=WFS&version=1.0.0&request=GetFeature&typeName=EFSM20:efsm20_cf_top&outputFormat=application/json&bbox=7.5,30.2,11.7,37.6) |
| `burnt-areas-1.json` | 3 of 1074 records | `33237e99e5ca3f78898be6411bdf2d9804d38bd48524519394d4525144744066` | [maps.effis.emergency.copernicus.eu](https://maps.effis.emergency.copernicus.eu/effis?service=WFS&version=1.1.0&request=GetFeature&typename=ms:modis.ba.poly&outputformat=geojson&Filter=%3CFilter%3E%3CPropertyIsEqualTo%3E%3CPropertyName%3ECOUNTRY%3C/PropertyName%3E%3CLiteral%3ETN%3C/Literal%3E%3C/PropertyIsEqualTo%3E%3C/Filter%3E) |
| `cultural-centres.csv` | the first 6 of 225 rows | `7c566e49f10f178eb023d6e99f52f77c9df383ddf23d60120c265e3349d0af85` | [www.openculture.gov.tn](http://www.openculture.gov.tn/dataset/f04e47ce-0b08-4a74-9072-79c04a2c4702/resource/be7967a0-b6c6-41d6-9c92-fe525b862751/download/tunisiemc2.csv) |
| `libraries.csv` | the first 6 of 351 rows | `5d4c82f717bc7fe050c0d8a41b0facac035bcf1764d9dc5cd013e128215d1330` | [www.openculture.gov.tn](http://www.openculture.gov.tn/dataset/f04e47ce-0b08-4a74-9072-79c04a2c4702/resource/ebe893b4-9359-4636-b7c7-26f33cbea37d/download/tunisie-g-b1.csv) |
| `rainfall-stations.xls` | whole | `7700e9761df8f8bc810703bd80d89fc0523c60bf14de9064e283d690e8bbd8ca` | [catalog.agridata.tn](https://catalog.agridata.tn/dataset/eca09b82-cae4-44aa-8d03-3a096f4200d2/resource/f448a7e2-c321-4cf7-9fc1-1cb89556190d/download/stations_pluviometrie.xls) |

## Grids

`grids/` holds 17 small TIFF files, 40 by 24 cells each, that `scripts/make-test-grids.py` wrote on 2027-01-02 with GDAL
3.12.2. None holds anybody's data. Each has one property that the reader has to get right: tiles or rows, each way of
packing, each kind of number, a corner or a centre as the anchor, a scale, a cell without a value, a block that was never
written, and each projection. `expected.json` is what GDAL reads in them. The four named `refused-…` have a property that
the reader does not know and must name. `SHA256SUMS` holds their checksums, and a test compares them.

## Grid parts

`grid-parts/` holds the answers that the stores of grids gave on 2027-01-02, when `read_grid_values` read each of its layers
at eight places. One `.bin` file holds the answers of one layer, and `index.json` has one entry for each answer: host, path,
bytes asked for, status, mark of edition, the time it was read and the SHA-256 of what the publisher sent. An answer is up
to two megabytes and a test looks at one cell, so it is cut: `cut` is then true, and the bytes outside `pieces` are read as
zeros. `compared.tsv` has the number that this program found beside the one that GDAL found in the same file.

| File | Whose | Terms, read on 2027-01-02 |
|---|---|---|
| `elevation.bin` | European Space Agency, Copernicus programme | free of charge, with credit to the producers |
| `elevation-srtm.bin` | NASA and the United States Geological Survey; copy by Digital Earth Africa | Creative Commons Attribution 4.0 for the copy; NASA's data are in the United States public domain |
| `elevation-aw3d30.bin` | Japan Aerospace Exploration Agency; copy by OpenTopography | free of charge, with credit to the agency |
| `geoid-height.bin` | United States National Geospatial-Intelligence Agency; file by the PROJ project | public domain |
| `sea-depth.bin` | EMODnet, European Commission | free of charge, with credit |
| `land-cover-2021.bin` | European Space Agency, WorldCover consortium | Creative Commons Attribution 4.0 |
| `land-cover-2020.bin` | European Space Agency, WorldCover consortium | Creative Commons Attribution 4.0 |
| `land-cover-yearly.bin` | Impact Observatory, with Esri and Microsoft | Creative Commons Attribution 4.0 |
| `tree-cover.bin` | Hansen and others, University of Maryland, with Google, USGS and NASA | Creative Commons Attribution 4.0 |
| `vegetation.bin` | Digital Earth Africa | Creative Commons Attribution 4.0 |
| `surface-water.bin` | European Commission, Joint Research Centre | free of charge, without restriction of use |
| `surface-water-yearly.bin` | Digital Earth Africa | Creative Commons Attribution 4.0 |
| `rainfall.bin` | Climate Hazards Center, University of California, Santa Barbara; served by the United States Geological Survey | public domain, and Creative Commons Attribution 4.0 |
| `evapotranspiration.bin` | Food and Agriculture Organization of the United Nations | Creative Commons Attribution 4.0 |
| `crop-year.bin` | Food and Agriculture Organization of the United Nations | Creative Commons Attribution 4.0 |
| `population-2021.bin` | WorldPop, University of Southampton | Creative Commons Attribution 4.0 |
| `soil.bin` | iSDA, Innovative Solutions for Decision Agriculture | Creative Commons Attribution 4.0 |
| `magnetic-anomaly.bin` | NOAA National Centers for Environmental Information | none stated |

`scripts/record-grid-parts.py` records them again, and the head of it says how.

## Five questions from start to end

`use-cases.json` has ten questions to `get_geographic_evidence`, two for each of five uses: looking for minerals near Gafsa,
farming at Sbikha, ground water at Ras Jebel, building in Sousse, and the shore at Hammamet. `use-case-parts/` holds what the
publishers answered when they were asked on 2027-01-02, so the whole way from a question to its evidence is tested without a network
([#776](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/776)).

The `.bin` files and `index.json` are made like those of [`grid-parts/`](#grid-parts), by the same script, and each has the terms
of the file of the same name there. The `.json` files are answers of map services. They keep the records near the places asked about, and
every outline is whole, because a test asks whether a point is inside. The hash is that of what the publisher sent:

| File | Part | SHA-256 of what the publisher sends | Asked of |
|---|---|---|---|
| `hydrocarbon-permits-1.json` | 2 of 12 records | `986b53ffdef9234d8e5a585889df4a5740b2b0aee331cbff9239626d62f32b48` | [services-eu1.arcgis.com](https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/HYDROCARBON_TITLES_/FeatureServer/0/query?where=1%3D1&outFields=Nom,TYP,HOLDERS,PARTICIPAT,ACREAGE,DATE,VALIDITY,EXPIRE_DAT&outSR=4326&f=geojson) |
| `hydrocarbon-concessions-1.json` | 0 of 58 records | `924c85b2587f029824d67fb42e2704a6cd219fd74efbcc8ede3e8b74fb2790a1` | [services-eu1.arcgis.com](https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/Oil_and_Gas_Licence_Fields2/FeatureServer/0/query?where=1%3D1&outFields=NAME,Type,HOLDERS_CO,AREA_KM_,GRANTING_O,JORT_N__D,EXPIRY_DAT&outSR=4326&f=geojson) |
| `hydrocarbon-open-blocks-1.json` | 0 of 10 records | `3013abe46fc4608a31017e574e791b9ea6c8b7ac2185a583dc3a9d7ea6d51940` | [services-eu1.arcgis.com](https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/Southern_blocks/FeatureServer/0/query?where=1%3D1&outFields=*&outSR=4326&f=geojson) |
| `hydrocarbon-open-blocks-2.json` | 4 of 6 records | `4541532295f760426bd06c906c3b75aae6c07e14e8a48be08c7b5662b02c862d` | [services-eu1.arcgis.com](https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/Central_blocks-1/FeatureServer/0/query?where=1%3D1&outFields=*&outSR=4326&f=geojson) |
| `hydrocarbon-open-blocks-3.json` | 0 of 15 records | `a1f66dec9bd2b248767dcd89f8b8700efbffcdfbf857ffe5abedd431bb56f2e5` | [services-eu1.arcgis.com](https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/Offshore_Blocks_-2/FeatureServer/0/query?where=1%3D1&outFields=*&outSR=4326&f=geojson) |
| `crustal-faults-1.json` | 1 of 6 records | `ac6fb987cb22f498ce8014fb49062e29ac9e84d1b86f20e5c904362af0be6861` | [services.seismofaults.eu](https://services.seismofaults.eu/EFSM20/ows?service=WFS&version=1.0.0&request=GetFeature&typeName=EFSM20:efsm20_cf_top&outputFormat=application/json&bbox=7.5,30.2,11.7,37.6) |
| `earthquakes-1.json` | 19 of 883 records | `1c963db68af7cae6461aec1ef5427392c1a27d7367856a3e200cb5fb0a9d6dc9` | [earthquake.usgs.gov](https://earthquake.usgs.gov/fdsnws/event/1/query?format=geojson&eventtype=earthquake&minlatitude=29&maxlatitude=38.5&minlongitude=6&maxlongitude=13.7&starttime=1900-01-01&orderby=time) |
| `sousse-zoning-2008-1.json` | 61 of 447 records | `bdd5024ac146c76f85fde4244a5a3589a5d8079a0177546ff921b066e7b440c2` | [services5.arcgis.com](https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/URB_PAU_2008/FeatureServer/0/query?where=1%3D1&outFields=NOM,cat,des&outSR=4326&f=geojson) |

`scripts/record-use-case-places.py` records the places again, and its head says how.
