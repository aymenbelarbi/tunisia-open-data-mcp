# Implementation Walkthrough

> **Superseded, archived 2026-08-20.** This was the M0 build order, written before any of
> it existed. It no longer describes the tree and had not for months:
>
> - **Step 5** says *"Implement MCP-07 and MCP-09."* MCP-07 shipped as
>   `tn-environnement-mcp`. **MCP-09 was decided not to be built** — `registre.data.gov.tn`
>   holds six records, three of them test data and none open.
> - **Step 6** says *"Implement MCP-06 and MCP-08 only after backend verification."* MCP-06
>   was verified and shipped as `tn-interieur-mcp`. **MCP-08 is parked** — the industrie
>   portal returns HTTP 503 on every path.
>
> What actually happened, and why, is recorded in the places that are kept current:
> [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md) for every prescribed name and its
> outcome, the implementation-status block in each
> [server spec](../02-server-specs/), and
> [`repo-architecture.md`](../05-architecture/repo-architecture.md), which is regenerated
> from the tree rather than edited by hand.
>
> Kept rather than deleted, because a plan and what became of it are both part of the
> record.

## Purpose
This document gives the build order for the Tunisia MCP family.

## Step 1 — workspace and shared crates
Create the Rust workspace and add the shared crates first.

## Step 2 — CKAN core
Implement the reusable CKAN client and the generic dataset/resource tools.

## Step 3 — Tier 1 servers
Build MCP-01, MCP-02, MCP-04, and MCP-05 on top of the shared CKAN core.

## Step 4 — INS server
Implement MCP-03 separately with XML parsing and attribution enforcement.

## Step 5 — stateful and file-based servers
Implement MCP-07 and MCP-09.

## Step 6 — conditional or provisional servers
Implement MCP-06 and MCP-08 only after backend verification.

## Step 7 — packaging and release
Add binaries, Docker images if needed, release notes, and signing.

## Step 8 — maintenance
Add refresh commands, cache policies, and compatibility notes.
