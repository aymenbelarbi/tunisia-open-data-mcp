# Implementation Walkthrough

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
