//! Make the dated copies of `crates/tn-geo-server/recorded/` from the publishers' files.
//!
//! ```text
//! cargo run -p tn-geo-server --example record_layers -- DAY LAYER=FILE...
//! ```
//!
//! `DAY` is the day the files were fetched. The steps are in `docs/06-runbooks/resource-map.md`.

use std::path::Path;

use anyhow::{Context as _, Result, bail};
use sha2::{Digest as _, Sha256};
use tn_geo_server::features::offline::{dated_copy, quality};

fn main() -> Result<()> {
    let mut arguments = std::env::args().skip(1);
    let day = arguments.next().context("give the day, YYYY-MM-DD")?;
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("recorded");
    for argument in arguments {
        let Some((layer, file)) = argument.split_once('=') else {
            bail!("give LAYER=FILE, not {argument}");
        };
        let bytes = std::fs::read(file).with_context(|| format!("reading {file}"))?;
        let sha256: String = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let text = dated_copy(layer, &bytes, &day, &sha256)?;
        let counted = quality(layer, &[bytes])?;
        let to = folder.join(format!("{layer}.tsv"));
        std::fs::write(&to, &text)?;
        println!(
            "{layer}: {} bytes, {} usable, left out {:?}",
            text.len(),
            counted.usable,
            counted.left_out
        );
    }
    Ok(())
}
