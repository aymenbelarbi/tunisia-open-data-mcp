# Portal-by-Portal Implementation Guide

> **Superseded, archived 2026-08-20.** The M0 per-portal build order, written before any of
> it existed. Three of its ten entries are now wrong:
>
> - **MCP-06** — *"Treat as conditional until backend access is verified."* Verified, and
>   shipped as `tn-interieur-mcp` with five tools.
> - **MCP-08** — *"Treat as conditional until API confirmation."* Confirmed dead instead:
>   HTTP 503 on every path. Parked.
> - **MCP-09** — *"Implement inventory crawling, filtering, and cross-reference support."*
>   Decided not to build: six records, three of them test data, none open. Three real
>   datasets is not a catalogue.
>
> The kept-current record is [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md), which
> accounts for every prescribed tool name and what became of it, and the
> implementation-status block in each [server spec](../02-server-specs/).
>
> Kept rather than deleted, because a plan and what became of it are both part of the
> record.

## MCP-01
Build the CKAN base client and generic catalog tools.

## MCP-02
Reuse MCP-01 and add agriculture/water normalization and resource maps.

## MCP-03
Build a separate XML client and preserve mandatory attribution.

## MCP-04
Reuse CKAN core and add spatial nearest-stop logic.

## MCP-05
Reuse CKAN core but make the action-path prefix configurable.

## MCP-06
Treat as conditional until backend access is verified.

## MCP-07
Implement file discovery, parsing, and cache-backed normalization.

## MCP-08
Treat as conditional until API confirmation.

## MCP-09
Implement inventory crawling, filtering, and cross-reference support.
