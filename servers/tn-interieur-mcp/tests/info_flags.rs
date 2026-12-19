//! `--version` and `--help` answer and exit without serving (DOC-27, #451).

#![allow(clippy::expect_used)]

const EXE: &str = env!("CARGO_BIN_EXE_tn-interieur-mcp");
const NAME: &str = "tn-interieur-mcp";

include!("../../info_flags.rs");
