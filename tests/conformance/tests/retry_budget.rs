//! The overall budget of one upstream request fits the tool deadline (#149, ADR-0012).
//!
//! `tn-http` cannot see the tool deadline, which lives in `tn-mcp-common`, so the
//! relation between the two is pinned here, where both are visible.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::time::Duration;

use tn_http::{RetryPolicy, TOTAL_BUDGET, api_hosts};
use tn_mcp_common::TOOL_DEADLINE;

/// A call may make two sequential upstream requests; a parse may wait and run for this
/// long after them.
const REQUESTS_PER_CALL: u32 = 2;
const PARSE_ALLOWANCE: Duration = Duration::from_secs(60);

#[test]
fn the_budgets_of_the_sequential_requests_of_a_call_fit_in_the_tool_deadline() {
    assert!(TOTAL_BUDGET < TOOL_DEADLINE);
    assert!(
        TOTAL_BUDGET * REQUESTS_PER_CALL + PARSE_ALLOWANCE <= TOOL_DEADLINE,
        "{REQUESTS_PER_CALL} x {TOTAL_BUDGET:?} + {PARSE_ALLOWANCE:?} must fit in {TOOL_DEADLINE:?}"
    );
}

#[test]
fn every_host_carries_that_budget() {
    for host in api_hosts() {
        assert_eq!(
            RetryPolicy::for_host(host).total_budget,
            TOTAL_BUDGET,
            "{host}"
        );
    }
}
