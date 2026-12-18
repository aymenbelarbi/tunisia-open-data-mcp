//! The per-item DataStore reads of the three fan-out tools: cached, single-flighted,
//! capped and bounded in time (#160).
//!
//! `list_climate_stations` (one vocabulary read per station), the agridata schema
//! inspection (one schema read per candidate) and `find_taxi_lines` (one page per line
//! resource) each used to `join_all` every read at once and keep nothing. Ten identical
//! calls made ten full sets of requests, all queued on one host's rate limiter, and a
//! failed read was reduced to a count.
//!
//! Now each read goes through one shared cache with single-flight, so identical concurrent
//! calls make one set of requests; at most [`FAN_OUT_CONCURRENCY`] reads are in flight per
//! call; a call returns what answered within [`FAN_OUT_BUDGET`] and names each read that
//! did not, with the failure kind (ADR-0005, ADR-0012).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use futures::{Stream, StreamExt as _};
use tn_cache::Cache;
use tn_ckan_client::{CkanClient, DatastoreQuery, DatastoreSearchResult};
use tn_mcp_common::{CacheAge, ToolFailure};
use tokio::time::Instant;

/// The most per-item reads one call has in flight at once.
///
/// Provisional: the owner's fan-out budget (#144) has not produced a measured number yet.
/// Four keeps one call from taking the shared per-host request budget whole while the
/// seventeen climate stations still arrive in five waves. Change it here, and in the
/// cache policy document, when #144 sets the value.
pub(crate) const FAN_OUT_CONCURRENCY: usize = 4;

/// How long one call waits for its per-item reads (ADR-0012: a fan-out leg keeps its
/// 20-second budget). Reads that have not answered by then are omitted and named.
pub(crate) const FAN_OUT_BUDGET: Duration = Duration::from_secs(20);

/// The cache the three tools share. One value per (portal, kind of read, resource).
pub type FanOutCache = Cache<DatastoreSearchResult>;

/// A new cache for the per-item reads.
pub fn cache() -> FanOutCache {
    Cache::in_memory(tn_cache::policy::presets::fan_out_reads())
}

/// One read that answered, and how old the answer is.
pub(crate) struct Leg {
    pub page: Arc<DatastoreSearchResult>,
    pub age: CacheAge,
}

/// One read that did not answer, and why.
#[derive(Debug, Clone)]
pub(crate) struct LegFailure {
    /// The failure kind (`ToolErrorKind::as_str`), or `deadline` for a read the call's
    /// budget ran out on.
    pub kind: &'static str,
}

impl From<ToolFailure> for LegFailure {
    fn from(failure: ToolFailure) -> Self {
        Self {
            kind: failure.kind().as_str(),
        }
    }
}

/// The failures grouped by kind, for a caveat: `2 upstream_unavailable, 1 deadline`.
pub(crate) fn kinds<'a>(failures: impl IntoIterator<Item = &'a LegFailure>) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for failure in failures {
        *counts.entry(failure.kind).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|(kind, n)| format!("{n} {kind}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What a read is, for the cache key. The query is fixed per kind, so the kind stands for it.
#[derive(Clone, Copy)]
pub(crate) struct Kind {
    pub portal: &'static str,
    pub name: &'static str,
}

/// Read `ids` with `query`, in order, at most [`FAN_OUT_CONCURRENCY`] at a time, until
/// `deadline`. A stream, so a caller that has what it needs stops consuming and the reads
/// not yet started are never made.
pub(crate) fn read_each<'a>(
    client: &'a CkanClient,
    cache: &'a FanOutCache,
    kind: Kind,
    query: &'a DatastoreQuery,
    ids: &'a [String],
    deadline: Instant,
) -> impl Stream<Item = Result<Leg, LegFailure>> + 'a {
    futures::stream::iter(ids)
        .map(move |id| read_one(client, cache, kind, query, id, deadline))
        .buffered(FAN_OUT_CONCURRENCY)
}

async fn read_one(
    client: &CkanClient,
    cache: &FanOutCache,
    kind: Kind,
    query: &DatastoreQuery,
    id: &str,
    deadline: Instant,
) -> Result<Leg, LegFailure> {
    if Instant::now() >= deadline {
        return Err(LegFailure { kind: "deadline" });
    }
    let read = async {
        let owned = client.clone();
        let wanted = query.clone();
        let resource = id.to_owned();
        let fetch = move || async move {
            owned
                .datastore_query(&resource, &wanted)
                .await
                .map_err(ToolFailure::from)
        };
        // A resource id the cache will not take as a key (an id with odd characters) is read
        // directly: correct, only not shared.
        let key = tn_mcp_common::cache_key(&format!("fanout-{}-{}-{id}", kind.portal, kind.name));
        let leg: Result<Leg, ToolFailure> = match key {
            Ok(key) => cache.get_or_refresh(&key, fetch).await.map(|cached| Leg {
                age: CacheAge::new(cached.freshness.age(), cached.freshness.is_stale()),
                page: cached.value,
            }),
            Err(_) => fetch().await.map(|page| Leg {
                page: Arc::new(page),
                age: CacheAge::NOW,
            }),
        };
        leg
    };
    match tokio::time::timeout_at(deadline, read).await {
        Ok(Ok(leg)) => Ok(leg),
        Ok(Err(failure)) => Err(LegFailure::from(failure)),
        Err(_elapsed) => Err(LegFailure { kind: "deadline" }),
    }
}

/// A caveat sentence for reads that did not answer.
pub(crate) fn omitted_sentence(failures: &[LegFailure]) -> String {
    format!(
        "{} (kinds of failure; `deadline` is a read the {}-second budget of this call ran out on)",
        kinds(failures),
        FAN_OUT_BUDGET.as_secs()
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    /// A portal that accepts every connection and never answers: the call's budget is what
    /// ends each read, and each is named `deadline` (#160, ADR-0012).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn reads_that_outlast_the_budget_are_named_deadline_and_the_call_returns() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("address"));
        let held = tokio::spawn(async move {
            let mut sockets = Vec::new();
            while let Ok((socket, _)) = listener.accept().await {
                sockets.push(socket);
            }
        });
        let client = crate::server::tests::loopback_client_unpaced(
            &base,
            tn_ckan_client::Capabilities {
                datastore: true,
                ..tn_ckan_client::Capabilities::default()
            },
        );
        let cache = cache();
        let ids: Vec<String> = (0..6).map(|i| format!("res-{i}")).collect();
        let query = DatastoreQuery::new(0);
        let started = Instant::now();
        let deadline = started + Duration::from_millis(300);
        let kind = Kind {
            portal: "agridata",
            name: "schema",
        };
        let legs: Vec<_> = read_each(&client, &cache, kind, &query, &ids, deadline)
            .collect()
            .await;
        held.abort();
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the call outlived its budget: {:?}",
            started.elapsed()
        );
        assert_eq!(legs.len(), 6, "every id is accounted for");
        let failures: Vec<LegFailure> = legs.into_iter().filter_map(Result::err).collect();
        assert_eq!(failures.len(), 6, "none answered");
        assert!(failures.iter().all(|f| f.kind == "deadline"));
        assert_eq!(kinds(&failures), "6 deadline");
    }
}
