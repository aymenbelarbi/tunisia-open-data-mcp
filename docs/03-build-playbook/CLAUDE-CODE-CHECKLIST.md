# Claude Code Checklist

## Before coding
- [ ] Read the program-level docs.
- [ ] Read the target MCP spec.
- [ ] Confirm whether the server is CKAN, XML-based, or file-based.
- [ ] Confirm the correct base URL and path prefix.
- [ ] Confirm whether write operations are excluded.
- [ ] Confirm the cache strategy.

## Before finishing
- [ ] Run unit tests.
- [ ] Run fixture tests.
- [ ] Run contract tests.
- [ ] Run live smoke tests if appropriate.
- [ ] Check for unsafe URL construction.
- [ ] Check for schema drift handling.
- [ ] Check that docs were updated.

## Release readiness
- [ ] Binary builds successfully.
- [ ] Changelog updated.
- [ ] Version bump applied.
- [ ] Security checks passed.
