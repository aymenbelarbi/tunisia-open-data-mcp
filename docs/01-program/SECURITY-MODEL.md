# Security Model

## Security posture
All portals, files, and tool inputs are untrusted until validated.

## Core principles
- Least privilege.
- Explicit allowlists.
- Input validation at every trust boundary.
- Output validation before returning structured data.
- Narrow tool scope.

## Threats to model
- Prompt injection.
- Tool poisoning.
- Resource poisoning.
- Hidden state abuse.
- Path traversal and file-parser abuse.
- Repeated-call DoS.
- Supply-chain compromise.

## Required controls
- Host allowlists.
- Rate limiting.
- Payload and timeout caps.
- Schema validation.
- Signed releases.
- SBOM generation.
- Dependency scanning.

## Portal file parsing guidance
Where portals expose XLSX, HTML, or similar files, parse them in small, isolated modules and reject malformed or oversized input early.

## Authentication guidance
Most Tunisian open-data portals are read-only public sources, but remote MCP deployments must still add authentication at the MCP edge.

## Approval guidance
Avoid broad approval fatigue by keeping sensitive actions out of the default tool set.
