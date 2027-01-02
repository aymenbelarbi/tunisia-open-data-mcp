//! Count what is wrong with the positions of each layer, from answers on disk (#741).
//!
//! ```text
//! cargo run -p tn-geo-server --example layer_quality -- LAYER=FILE[,FILE...]...
//! ```
//!
//! Prints the table of `docs/07-reference/GEO-LAYER-QUALITY-2027-01-02.md`.

use anyhow::{Context as _, Result, bail};
use tn_geo_server::features::offline::quality;
use tn_geo_server::features::read::LeftOut;

fn main() -> Result<()> {
    println!(
        "| Layer | Usable | No position | Exchanged | Metres | Outside Tunisia | No name | Withheld | Shared by \
         three or more | Far from its governorate | Most at one position | Usable without a name |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for argument in std::env::args().skip(1) {
        let Some((layer, files)) = argument.split_once('=') else {
            bail!("give LAYER=FILE, not {argument}");
        };
        let answers = files
            .split(',')
            .map(|file| std::fs::read(file).with_context(|| format!("reading {file}")))
            .collect::<Result<Vec<_>>>()?;
        let counted = quality(layer, &answers).with_context(|| layer.to_owned())?;
        let out = |why| counted.left_out.get(&why).copied().unwrap_or(0);
        println!(
            "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            counted.layer,
            counted.usable,
            out(LeftOut::NoPosition),
            out(LeftOut::Exchanged),
            out(LeftOut::ProjectedMetres),
            out(LeftOut::OutsideTunisia),
            out(LeftOut::NoName),
            out(LeftOut::Withheld),
            counted.shared,
            counted.astray,
            counted.most_at_one,
            counted.unnamed
        );
    }
    Ok(())
}
