//! The reconnaissance entry template asks about personal data (#377).
//!
//! ADR-0001 requires a recorded reconnaissance entry before any new source, and ADR-0013
//! asks that each entry say whether the source holds person-level data. The template in
//! `RECON-2026-08.md` carries that question, and the register it points to must exist.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::root;

#[test]
fn the_entry_template_asks_the_personal_data_question() {
    let root = root();
    let recon = std::fs::read_to_string(root.join("docs/07-reference/RECON-2026-08.md"))
        .expect("RECON-2026-08.md");
    let template = recon
        .split("## 7. Entry template for a new source")
        .nth(1)
        .expect("RECON has an entry template section");
    let start = template
        .find("6. **Personal data.**")
        .expect("the template has a numbered personal-data question");
    let item = &template[start..];
    let item = &item[..item.find("\n7. ").expect("item 6 is followed by item 7")];
    for class in [
        "no personal data",
        "organisational contact",
        "possible natural person",
        "unknown",
    ] {
        assert!(
            item.contains(class),
            "the personal-data question names the class `{class}`"
        );
    }
    assert!(item.contains("PERSONAL-DATA-REGISTER-2026-12-18.md"));
    assert!(
        root.join("docs/07-reference/PERSONAL-DATA-REGISTER-2026-12-18.md")
            .is_file(),
        "the register the template points to exists"
    );
}
