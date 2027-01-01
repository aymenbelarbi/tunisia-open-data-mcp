# ADR-0021: OAuth 2.1 resource-server mode

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-22 |
| Decided | 2026-12-22. The comparison of the servers with the specification's text, made that day, listed the authorization statements that static tokens leave unmet. The AI agent working on this repository, as Technical Lead, decided them on the owner's standing instruction to decide such questions |
| Decision owner | Technical Lead |
| Questions | None from the audit of 2026-12-12 |
| Decision issue | [#544](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/544); scope hierarchies, the canonical form of the resource, `offline_access`, headers of another scheme and who provides TLS: [#547](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/547) |

![The operator turns the mode on and names an authorization server. The client gets a token there. On every request this server checks the signature with that server's public keys, then the issuer, the audience, the times and the scopes. A valid caller is known by a hash in the rate limit and the logs. This server issues no token and calls no one about it.](../../assets/diagrams/adr-0021-oauth-token.svg)

## Context and problem

[ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md) chose static bearer tokens for the
remote edge: the operator issues one to each client application. It kept the validation of
externally issued tokens as a later step, to be taken when a named deployment is blocked by a
client that requires OAuth.

The MCP specification makes authorization optional. A server that supports it over HTTP follows
OAuth 2.1 as a resource server: it publishes a protected resource metadata document (RFC 9728),
points to it in its challenge, and accepts only tokens issued for it. Static tokens do none of
that. A client whose only authenticated option is OAuth therefore cannot connect, and the operator
has no setting that would let it.

No deployment has been named, so the condition of ADR-0007 is not met. What has changed is the
goal: the servers are to follow the specification where it says what a server does, and this is
the largest part of it that they left out.

## Decision drivers

- The tools are read only and the data is public. Authentication decides who may spend the
  portals' capacity, not who may see what.
- An operator who uses static tokens must notice nothing.
- The server must never accept a token issued for another service, and never send one on.
- The servers contact portals only. Any other request needs a reason, a narrow shape and a test.
- Each dependency is a cost to audit.

## Options considered

### Whether to support OAuth

| Option | Taken |
|---|---|
| A. A second mode, off by default, that validates the tokens of an authorization server the operator names. A client that requires OAuth can connect, and nothing changes for anyone else. It adds signature checks, a key fetch and settings to maintain | **yes** |
| B. Static tokens only, as ADR-0007 left it. Nothing to maintain, and a class of clients stays out | no |
| C. Issue tokens here. It would need client registration, sign-in and a token store in a service that has no users. ADR-0007 refused it, and so does this record | no |

### How a token is validated

| Option | Taken |
|---|---|
| A. Check a signed JWT with the issuer's public keys. No request per call, and it works while the authorization server is briefly down | **yes** |
| B. Ask the authorization server about each token (introspection). It covers opaque tokens and sees a withdrawal at once. It needs a credential of our own and a request to another host for each call or a cache of the answers | no |

### What does the cryptography

| Option | Taken |
|---|---|
| A. The library that already carries the servers' TLS, called directly, with the token format read by this repository's own code. No new package enters the build. The parsing is small, and what to refuse, with which class, is ours to state and test | **yes** |
| B. A JWT library over the same cryptography. Less code here, and one more package. The choice of the key, the time rules and the classes of refusal would still be written here | no |

## Decision

1. **OAuth mode is a second mode the operator turns on.** `TN_MCP_OAUTH_ISSUER` and
   `TN_MCP_OAUTH_RESOURCE` turn it on together. Static tokens stay the default. The two never run
   together: a start with both configured is refused.
2. **The server is a resource server only.** It issues no token and registers no client.
3. **A token is a signed JWT for this server.** Its signature, issuer, audience, times and
   required scopes are checked on every request. The algorithms are a fixed list of asymmetric
   ones. Opaque tokens and tokens bound to a client's key are not supported.
   - **Scopes may imply others.** The operator says which in `TN_MCP_OAUTH_SCOPE_IMPLIES`, as pairs
     `broader>narrower`. A token is enough when, for each required scope, it holds that scope or
     one that implies it, directly or through other pairs. The server cannot know the hierarchy of
     an authorization server, so without the setting no scope implies another. The challenge and
     the metadata document name the required scopes only.
   - **The resource has one canonical form**: scheme and host in lower case, no trailing slash on
     the path. It is what is published and what a token's audience, brought to the same form, is
     compared with. Only one slash is dropped, and a resource whose path ends in more is refused at
     start. Nothing else is normalised. The issuer is compared character for character.
   - **`offline_access` is not a scope to require.** A server asks for the scopes of its
     operations, and the client decides about refresh tokens. A start with it is refused.
4. **The keys are fetched with a `GET` from the host the operator configured**, or the one that
   host's metadata names, at start, every ten minutes, and at most once a minute for a key not
   held. A server that cannot fetch them at start does not start. One that loses the host later
   keeps the last good keys. This is the only request to a host that is not a portal.
5. **A caller is a hash of the token's issuer, subject and client.** It takes the place of the
   token label in the rate limit and the logs.
6. **A `Bearer` header without exactly one well-formed token is a `400` in both modes**, as is an
   `Authorization` header sent twice. A wrong token is named `invalid_token` in the challenge of
   both, as RFC 6750 says. A header of another scheme is a missing credential in both: `401` and a
   challenge without an error code, as OAuth 2.1 section 5.3 says for a client that used a method
   the server does not support.
7. **A proxy provides TLS, and the operator says so.** The specification has access tokens
   protected in transit (OAuth 2.1 section 1.5). This server speaks plain HTTP in both modes and
   leaves TLS to a proxy in front of it. On a loopback address that needs nothing more: the proxy
   is on the same host. On any other address OAuth mode starts only with `TN_MCP_TLS_AT_PROXY=1`,
   by which the operator states that a proxy ends TLS in front of the listener and that the hop
   between the two is private. The server cannot see whether that is true, so it refuses to assume
   it and logs the statement at start. Static tokens start as before, with a warning in the log.

This record amends decision 4 of ADR-0007. The rest of that record stands.

## Consequences and trade-offs

- A client that requires OAuth can connect, if the operator has an authorization server that
  issues JWT access tokens whose audience is this server. Some do not, or need it configured.
- A token withdrawn at the authorization server is accepted until it expires. A short life is the
  control, and it is not ours to set.
- The edge trusts a second party. Whoever controls the authorization server or its key can admit
  a caller to read-only tools over public data.
- The number of callers is not known in advance. The ceiling for all of them together is sized for
  four, and a deployment that needs more raises `TN_MCP_RPS`.
- An operator who runs OAuth mode in a container sets one more variable. A false statement in it
  exposes tokens, and nothing here can detect that.
- A client that sent a `Bearer` header without a token and expected `401` now gets `400`.
- The mode is tested with a stand-in authorization server on loopback. No commercial one, and no
  OAuth client product, has been run against it.

## Review this decision when

Reconsider if:

- a deployment needs an authorization server that issues only opaque tokens;
- a deployment needs a withdrawn token refused at once;
- the specification requires tokens bound to the client's key;
- a tool returns data that depends on who asks, which would need more than one gate;
- an operator needs static tokens and OAuth on one server at the same time.

## Related work

- [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md): static tokens, labels, rate
  limits and security events.
- [`DEPLOYMENT.md`](../../04-ops-reference/DEPLOYMENT.md#oauth-mode): the settings and what the
  authorization server must issue.
- [`SECURITY-MODEL.md`](../../01-program/SECURITY-MODEL.md#what-oauth-mode-checks): what is
  checked and what is fetched.
- `crates/tn-mcp-remote/src/oauth.rs` and `crates/tn-mcp-remote/tests/oauth.rs`.
