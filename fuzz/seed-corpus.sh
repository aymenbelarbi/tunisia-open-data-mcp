#!/usr/bin/env bash
# Build fuzz/corpus/<target>/ from the repository's recorded portal files and
# fuzz/seeds/, the audit's reproductions. The corpus is not committed: libFuzzer
# grows it, and the fixtures it starts from are already in the repository.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(dirname "$here")"

seed() {
    local target="$1"
    shift
    mkdir -p "$here/corpus/$target"
    local file
    for file in "$@"; do
        if [ -f "$file" ]; then
            cp "$file" "$here/corpus/$target/"
        fi
    done
    echo "$target: $(find "$here/corpus/$target" -type f | wc -l | tr -d ' ') file(s)"
}

seed tabular_xlsx "$root"/fixtures/xlsx/*.xlsx "$here"/seeds/tabular_xlsx/*
seed tabular_xls "$root"/crates/tn-tabular/fixtures/*.xls "$root"/fixtures/publications/finances/*.xls "$here"/seeds/tabular_xls/*
seed tabular_csv "$root"/fixtures/csv/*.csv
seed tabular_tsv "$root"/fixtures/tsv/*.tsv
seed tabular_delimited "$root"/fixtures/csv/*.csv "$root"/fixtures/tsv/*.tsv "$here"/seeds/tabular_delimited/*
seed tabular_sheet "$root"/fixtures/xlsx/*.xlsx
seed pdf_text "$root"/fixtures/publications/*/*.pdf "$here"/seeds/pdf_text/*
seed pdf_table "$root"/fixtures/publications/*/*.pdf "$here"/seeds/pdf_text/*
seed ins_xml "$root"/fixtures/ins/*.xml "$here"/seeds/ins_xml/*
seed interieur_html "$root"/crates/tn-html-crawl/fixtures/*.html
seed finances_workbook "$root"/fixtures/publications/finances/*.xls
seed finances_bulletin "$root"/fixtures/publications/finances/list-*.html
seed html_table "$root"/fixtures/publications/onagri/*.html "$here"/seeds/html_table/*
seed geo_coordinate "$here"/seeds/geo_coordinate/*
seed geo_areas "$here"/seeds/geo_areas/*
seed geo_grid_file "$root"/fixtures/geo/grids/*.tif
seed geo_grid_block "$here"/seeds/geo_grid_block/*
seed relay_request "$here"/seeds/relay_request/*
seed catalogue_page "$here"/seeds/catalogue_page/*.txt
