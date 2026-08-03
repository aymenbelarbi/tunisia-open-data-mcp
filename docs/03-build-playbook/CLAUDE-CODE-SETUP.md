# Claude Code Setup Guide

## Purpose
This document explains how to prepare the environment so Claude Code can build and test the Tunisia MCP family consistently.

## Required local prerequisites
- Rust stable toolchain.
- Cargo.
- Git.
- Network access for live portal smoke tests.
- A clean working copy of the repo.

## Suggested environment variables
- `RUST_LOG=info`
- Portal-specific base URL and cache variables.
- Feature flags for live tests.

## Local development flow
1. Clone the repo.
2. Open the program-level docs.
3. Open the relevant MCP spec.
4. Build shared crates first.
5. Run unit tests.
6. Run fixture tests.
7. Run live smoke tests only after the mock tests pass.

## Claude Desktop notes
For local stdio MCPs, the binary should be invokable directly from the client configuration. The setup docs should show one canonical example and then note portal-specific variations only where required.

## Working directory expectations
- Use a single workspace root.
- Nothing is generated into the tree. Build output goes to `target/`, release archives to `dist/`; neither is committed.
- Keep fixture files under a dedicated tests directory.
