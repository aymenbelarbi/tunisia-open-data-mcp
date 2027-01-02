//! Make the dated copies of `crates/tn-geo-server/recorded/` from the publishers' files.
//!
//! ```text
//! cargo run -p tn-geo-server --example record_layers -- LAYER...
//! cargo run -p tn-geo-server --example record_layers -- DAY LAYER=FILE...
//! ```
//!
//! A `LAYER` alone is fetched from its publisher today, as the program would fetch it: run it in
//! Tunisia, or with `TN_RELAY_URL` set, because most of these sites do not answer abroad. With
//! `LAYER=FILE` the file is one that was fetched on `DAY`. `LAYER=FILE=ROWS` says how many rows
//! you counted in it, which a file that is much longer or shorter than the last one needs.
//!
//! Nothing is written for a source whose terms were not read, for a file that lacks rows, or
//! for one that does not read as the tool reads it. The steps are in
//! `docs/06-runbooks/resource-map.md`.

use std::path::Path;

use anyhow::{Context as _, Result, bail};
use sha2::{Digest as _, Sha256};
use tn_geo_server::features::offline::{address_of, dated_copy, quality};
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};

fn main() -> Result<()> {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let fetched_on = arguments
        .first()
        .filter(|first| first.len() == 10 && first.starts_with("20"))
        .cloned();
    if fetched_on.is_some() {
        arguments.remove(0);
    }
    if arguments.is_empty() {
        bail!("name a layer, or a day and LAYER=FILE");
    }
    let today = tn_mcp_common::rfc3339_utc(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs(),
    );
    let today = today.get(..10).context("a date")?;
    for argument in &arguments {
        let mut parts = argument.split('=');
        let layer = parts.next().context("a layer")?;
        let (bytes, day) = match (parts.next(), &fetched_on) {
            (Some(file), Some(day)) => (
                std::fs::read(file).with_context(|| format!("reading {file}"))?,
                day.as_str(),
            ),
            (None, None) => (fetch(layer)?, today),
            _ => bail!("give a day with LAYER=FILE, and none with a LAYER alone"),
        };
        let rows = parts.next().map(str::parse).transpose()?;
        record(layer, &bytes, day, rows)?;
    }
    Ok(())
}

/// The publisher's file, through the client and the lists of the program.
fn fetch(layer: &str) -> Result<Vec<u8>> {
    let address =
        address_of(layer).with_context(|| format!("`{layer}` is not read from a file"))?;
    let url = url::Url::parse(address)?;
    let host = url.host_str().context("a host")?;
    // The default configuration knows the relay, when there is one.
    let client = PortalClient::for_host(
        host,
        HostAllowlist::geographic(),
        PortalClientConfig::default(),
    )?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(client.get_bytes(&url))
        .with_context(|| format!("fetching {address}"))
}

fn record(layer: &str, bytes: &[u8], day: &str, rows: Option<usize>) -> Result<()> {
    let sha256: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let text = dated_copy(layer, bytes, day, &sha256, rows)?;
    let counted = quality(layer, &[bytes.to_vec()])?;
    let to = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("recorded")
        .join(format!("{layer}.tsv"));
    std::fs::write(&to, &text)?;
    println!(
        "{layer}: {} bytes, {} usable, left out {:?}",
        text.len(),
        counted.usable,
        counted.left_out
    );
    Ok(())
}
