# Release Guide

## Purpose
This document defines how to release the Tunisia MCP family safely.

## Release policy
- Use semantic versioning.
- Document breaking changes.
- Keep changelogs current.
- Sign release artifacts.
- Publish SBOMs.

## Release steps
1. Run the full test suite.
2. Run packaging and build checks.
3. Update version and changelog.
4. Publish binaries and optional containers.
5. Announce support changes clearly.

## Compatibility policy
Do not break tool names or schemas without a versioned migration path.
