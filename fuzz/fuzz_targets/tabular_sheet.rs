//! `tn_tabular::parse_sheet` on arbitrary bytes, asking an XLSX for a named sheet.
//!
//! The first byte picks which of a few likely names is asked for, so the named-sheet path,
//! including a hidden sheet and one that cannot be opened, is reached from the same corpus
//! as `tabular_xlsx`.
#![no_main]

const NAMES: [&str; 4] = ["Sheet1", "Feuil1", "2023", "Data"];

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Some((first, rest)) = data.split_first() else {
        return;
    };
    let name = NAMES[usize::from(*first) % NAMES.len()];
    tn_fuzz::contained(|| {
        tn_tabular::parse_sheet(
            rest,
            tn_tabular::TabularFormat::Xlsx,
            &tn_fuzz::limits(),
            Some(name),
        )
    });
});
