# Compatibility and Evolution

## Scope
This document defines how the family handles MCP spec evolution, portal drift, tool changes, and client compatibility.

## Compatibility goals
- Support documented MCP versions explicitly.
- Avoid silent breaking changes.
- Make deprecations visible.
- Keep tool and resource schemas stable where possible.

## Versioning rules
- Tool name changes are breaking changes.
- Required input changes are breaking changes.
- Optional field additions are usually safe.
- Output schema changes must be documented.

## Spec evolution policy
When the upstream MCP specification changes, the project should:
1. note supported versions,
2. add feature detection where helpful,
3. document migration steps,
4. keep the default path stable for local users.

## Portal drift policy
Upstream portals may change IDs, fields, or availability. The specs should explicitly mark reconfirmation points and refresh procedures for those values.
