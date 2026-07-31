# Deployment Guide

## Purpose
This document explains how to install and run the Tunisia MCP servers in local, team, and remote modes.

## Deployment modes
### Local stdio
Use this for Claude Desktop, Cursor, and developer machines. The server runs as a local binary launched by the client.

### Optional local daemon
Use this only for cache-heavy or multi-window scenarios where one local process should own the cache.

### Remote Streamable HTTP
Use this for team or shared deployments where multiple clients need the same server instance.

## Recommended defaults
- Local users: stdio.
- Remote users: Streamable HTTP.
- Avoid SSE for new deployments.

## Install flow
1. Build or download the release binary.
2. Place the binary on PATH or configure the client with an explicit path.
3. Set the required environment variables.
4. Register the server in the client configuration.
5. Run a smoke test.

## Environment matrix
Each server should document its own base URL, rate limit, cache, and log variables in the per-MCP spec.

## Remote deployment notes
- Add authentication at the MCP edge.
- Use one cache volume per stateful server.
- Keep outbound access to the upstream portal allowlisted.
- Add health and readiness checks.

## Packaging notes
- Native binary is the primary artifact.
- OCI image is optional for remote servers.
- Release signing is recommended for all distribution channels.
