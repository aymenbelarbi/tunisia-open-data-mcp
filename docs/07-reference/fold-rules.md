# Comparison rules of `fold`

`tn_mcp_common::fold` (`crates/tn-mcp-common/src/text.rs`) turns a name into a key so that two
spellings of one name compare equal. This page lists every rule and says whether it is lossless
or lossy, for a user who wants to know why two names matched and a contributor who changes a
rule.

`fold` is for comparing only. Display text is never altered, both sides of every comparison go
through it, and it is idempotent. A rule is **lossless** when it merges only spellings of the
same thing, and **lossy** when it can merge two things a reader would call different. There is
no normalisation crate: the rules are written by hand, and `crates/tn-mcp-common/src/text.rs`
holds the tests of each.

![Each of two spellings goes through fold, which applies the Unicode normalisation rules first and the letter rules after, and gives a key. The names match when the two keys are equal. The text shown to the user is never altered.](../assets/diagrams/fold-order.svg)

Names of places go one step further, through `place_key` (`crates/tn-mcp-common/src/governorates.rs`): after `fold` it
drops spaces, hyphens, underscores, apostrophes and dots, the Arabic word for "governorate of" and the Arabic article.
So `Sidi-Bou Said` meets `Sidi bou said`, and `الكاف` meets `كاف`. A spelling that no rule reaches, `El Jem` for the
census's `El djem`, is a recorded row in `crates/tn-geo/data/divisions-notes.tsv` or `boundary-names.tsv`.

## Unicode normalisation, applied first (#229)

| Rule | Input | Output | Kind | Why |
|---|---|---|---|---|
| Combining marks | a letter and a mark in U+0300 to U+036F (`e` + U+0301) | the letter | lossy | The accent is dropped exactly as `é` to `e` drops it below, so decomposed and precomposed input meet. |
| Space variants | no-break space, en and em spaces, thin, narrow no-break, ideographic space | a space | lossless | Pasted text carries them; they separate words as a space does. |
| Invisible characters | the family's one list of hidden format characters (`tn_mcp_security::is_hidden_format`): zero-width space, byte-order mark, soft hyphen, bidirectional overrides and the rest | removed | lossless | They are not part of a name. The zero-width non-joiner and joiner and the direction marks (U+200C to U+200F) are not on that list and are kept. |
| Full-width ASCII | U+FF01 to U+FF5E | the ASCII character | lossless | The same letter in a wide form. |
| Arabic Presentation Forms-B | U+FE70 to U+FEFC | the letters they shape | lossless | Text copied from PDFs holds shaped forms; the lam-alef ligatures become the two letters. |
| Apostrophes | U+02BC, U+2018, U+2019 | `'` | lossless | One mark written three ways. |
| Gaf | `ڨ` (U+06A8) | `ق` | **lossy** | The Tunisian gaf is how a Tunisian writes the sound the qaf stands for in the national spelling of Gabès; the cost is that a word spelled with a real gaf and the same word with a qaf compare equal. Decided in ADR-0003. |
| Keheh and farsi yeh forms | U+FB8E to U+FB91, U+FBFC to U+FBFF | `ك`, `ي` | lossless | Presentation shapes of those letters. |

## Letter rules, applied after

| Rule | Kind |
|---|---|
| Lowercase, trim | lossless |
| French accented letters to ASCII (`é` `è` `ç` and the rest) | lossy: `é` and `e` are different letters, merged for matching |
| French ligatures `œ` `æ` to `oe` `ae` | lossless |
| Two CP850 byte leaks (`U+0082`, `U+008A`) to `e` | lossless |
| Arabic vowel marks, superscript alef, tatweel removed | lossless |
| Hamza forms of alef to `ا`; `ة` to `ه`; `ى` `ئ` `ی` to `ي`; `ؤ` to `و`; `ک` to `ك` | lossy: they are distinct letters that writers confuse |
| Arabic-Indic digits, both sets, to ASCII digits | lossless |

The rules do not transliterate between scripts, match by edit distance or stem. Names that need
a bridge between Arabic and Latin go through the gazetteer, not through `fold`
([gazetteer](gazetteer.md)).
