# INS requests checked against what was asked

This decision record tells a contributor what the server does when the INS portal answers
with data outside what a request asked for, and what happens to an empty answer for an
invented dimension id. It lists the questions, the evidence for each and the decision.
Decision record and finding, 2026-12-19. Owner: the Technical Lead. Issue #261.

## Questions

1. Does the INS portal return coordinates or periods outside the request on a dimension it
   knows?
2. Does an invented dimension id leave an empty answer in the dimension cache?
3. What does the server do about either?

## What was tested and what it showed

| Question | Method | Evidence | Conclusion |
|---|---|---|---|
| Does the portal widen a constraint on a known dimension? | Not established. The portal was unreachable from the audit network (`docs/07-reference/REVERIFY-2026-12-11.md`) and live checks are opt-in, so none was run for this record. The recorded fixtures show the portal dropping an unknown dimension id (`docs/04-ops-reference/KNOWN-LIMITATIONS.md`) and expanding an unconstrained one. | `tests/conformance/tests/ins_request_checks.rs` serves `fixtures/ins/getdata_series.xml` (region `0`, 2000 to 2014) to requests for another region and for a narrower window. | Left open for an owner-run, opt-in live check. The server now treats the answer as unverified either way. |
| Does an invented dimension id reach the cache? | Offline: a loopback upstream answers `GetDimensionElements` with an empty `<Elements/>`, then with the recorded dimension. | `an_empty_dimension_answer_is_not_cached`. Before the change the empty value was stored (the emptiness check ran after the cache refresh) and the second call, after the portal had elements, still failed. | It was cached. The refusal now happens inside the refresh, so an empty answer is never stored and displaces nothing. |
| Is an unknown `dimension` argument of `search_ins_indicators` sent to the portal? | Offline: the same upstream logs requests. | `an_unknown_dimension_id_is_refused_before_any_portal_request_for_it`. | It was sent. It is now checked against the cube's declared dimensions and refused with the cube's real dimension ids, before any request. |

## What the server does

![You list the cubes with list_ins_cubes, then describe one with describe_ins_cube and find its indicators with search_ins_indicators. get_ins_observations first checks every dimension id against the cube's declared dimensions; an id the cube does not have is refused locally and nothing is sent. Otherwise it calls GetData. A result with values is returned with its attribution. An empty result triggers GetDataBorders, which tells a selection with no data at any period from a window that was wrong.](../assets/diagrams/ins-observation-path.svg)

The server checks each answer against the request and adds a caveat instead of failing.
After `GetData`, every observation is compared with the selection that was sent. The
coordinate of each constrained dimension (indicator, region, `filters`) must be one of the
keys requested, and a period that reads as `yyyy` or `m.yyyy` must lie inside the requested
years. With `frequency: quarterly` no window is sent: the server applies the years itself,
leaves out the quarters outside them or without a readable year, and reports no period
mismatch. A mismatch adds a `partial_coverage` caveat that names the dimension and the keys, or
the periods, and says how many observations are affected. The observations are returned as
sent. A caveat is chosen over a refusal because the portal's behaviour on a known dimension
is unmeasured: a cube that expands a dimension by design would otherwise be refused.

Dimension ids are validated before any request. `search_ins_indicators` refuses an id the
cube does not declare; `get_ins_observations` already did for `filters`.

Empty dimension answers are not cached.

Two cases are not checked: an observation that omits a constrained dimension's attribute,
and period labels in any other form. Both are skipped rather than guessed at.

Reconsider if a recorded or owner-run live check shows the portal never widens a constraint
(the caveat can stay, it costs nothing), or widens one by design on some cubes (the caveat
would then need to name that cube).
