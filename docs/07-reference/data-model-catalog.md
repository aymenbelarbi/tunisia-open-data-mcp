# Data Model Catalog

> **This document has moved.** Data shapes are maintained in one place so the two reference
> trees cannot drift apart.

- **Canonical data model reference:** [`docs/04-ops-reference/DATA-MODEL-REFERENCE.md`](../04-ops-reference/DATA-MODEL-REFERENCE.md)
- **Measured field evidence:** [`RECON-2026-08.md`](./RECON-2026-08.md)

## Three things that catch people out

1. **Arabic is in flat sibling fields, not language dicts.** `title_ar`, `notes_ar`,
   `tag_string_ar`, `tag_string_fr`. `ckanext-fluent` is installed on data.gov.tn but
   `title`/`notes` are plain strings and `*_translated` are null. Model as `String`.
2. **`national_theme` is polluted** — raw UUIDs plus `ntheme_test` on 151 datasets. Use
   `group_list` for themes.
3. **DataStore types are not trustworthy.** agridata's climate tables type every value as
   `text`, including numeric readings. Carry the declared type *and* the raw value.
