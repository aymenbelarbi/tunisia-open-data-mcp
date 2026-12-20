//! `--version` and `--help` answer and exit without serving (DOC-27, #451).

#![allow(clippy::expect_used)]

const EXE: &str = env!("CARGO_BIN_EXE_tn-environnement-mcp");
const NAME: &str = "tn-environnement-mcp";

include!("../../info_flags.rs");
