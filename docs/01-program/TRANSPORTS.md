# Transport Strategy

## Supported transports
- stdio for local desktop and CLI-launched usage.
- Streamable HTTP for remote or multi-client deployments.

## Excluded transports
- Do not build new HTTP+SSE servers.
- Treat SSE only as legacy compatibility, not a target architecture.

## Default choice by use case
| Use case | Transport |
|---|---|
| Claude Desktop local install | stdio |
| Cursor local install | stdio |
| Single-user developer CLI | stdio |
| Team server | Streamable HTTP |
| Public remote service | Streamable HTTP |

## Transport principles
- Keep local use frictionless.
- Keep remote use routable and authenticated.
- Avoid transport-bound hidden state.
- Prefer stateless request handling.

## Operational notes
- The local process should be the default installation story.
- HTTP deployments should be explicit and documented as a separate mode.
- Clients should not need to know internal portal differences just to connect.
