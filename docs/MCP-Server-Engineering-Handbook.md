# MCP Server Engineering Handbook

This handbook distills current best practices for designing, building, securing, testing, distributing, and operating production-quality open-source Model Context Protocol (MCP) servers, with a bias toward practical engineering decisions and Rust-friendly implementation patterns.[cite:238][cite:240][cite:239]

## Executive summary

For a team building MCP servers today, the most stable default is: local **stdio** for desktop/local development, **Streamable HTTP** for remote or shared deployments, stateless request/response semantics aligned with the 2026-07-28 MCP specification, explicit tool and resource schemas, least-privilege access controls, strong validation, and a curated tool surface rather than maximal exposure.[cite:240][cite:239][cite:246]

A production-grade open-source MCP project should separate protocol glue from domain logic, provide deterministic tool/resource catalogs for caching and prompt stability, treat all remote tool metadata and content as untrusted input, and ship with a documented CI/CD, signing, SBOM, testing pyramid, security policy, and migration strategy.[cite:239][cite:240][cite:246]

## Part I — Fundamentals

### Protocol model

MCP is a client-server protocol that lets clients discover and invoke **tools**, read **resources**, and use **prompts** exposed by servers, with JSON-RPC used as the message format and transports handling delivery.[cite:239][cite:240][cite:248]

The 2026-07-28 specification materially changes the architecture by removing the old initialize/session model in favor of a stateless request/response core where every request carries its own protocol version, client identity, and capabilities in `_meta`.[cite:240]

This means MCP server engineering should no longer assume transport-bound hidden session state. If an application needs continuity across calls, the server should mint and return an explicit handle and require the model to pass that handle back on later calls.[cite:239][cite:240]

### Transports

For modern implementations, the practical transport choices are **stdio** and **Streamable HTTP**. The legacy HTTP+SSE transport is deprecated and should not be chosen for new servers.[cite:240][cite:246]

`stdio` is the natural fit for local desktop integrations and tightly-coupled developer workflows because JSON-RPC messages flow directly over standard input/output with no network exposure.[cite:246]

Streamable HTTP is the right target for remote, multi-user, or cloud-hosted servers because the new stateless protocol allows any request to land on any instance behind ordinary load balancers, and the spec now supports header-based routing with `Mcp-Method` and `Mcp-Name`.[cite:240]

### Capability model

Servers advertise capabilities, and a server that supports tools must declare the `tools` capability. The `tools/list` response may be empty, may vary by authorization, and should be returned in deterministic order to improve cacheability and prompt cache stability.[cite:239]

Tool list changes can be signaled via `notifications/tools/list_changed` when the server declared `listChanged`, but this is a protocol capability rather than a universal product guarantee; teams should validate actual client behavior before making dynamic tool loading central to UX design.[cite:239]

### Key recommendations

- Design for the **stateless core** first; add explicit handles where business workflows need continuity.[cite:240][cite:239]
- Default to `stdio` for local binaries and Streamable HTTP for remote deployment modes.[cite:240][cite:246]
- Keep tool/resource listings deterministic and cache-friendly.[cite:239][cite:240]
- Avoid relying on deprecated roots/sampling/logging features in new implementations.[cite:240]

### Fundamentals checklist

- [ ] Every request path includes `_meta` handling.
- [ ] No hidden per-connection business state.
- [ ] `stdio` and/or Streamable HTTP chosen intentionally by deployment mode.
- [ ] Deprecated protocol features excluded from new designs.

## Part II — Server architecture

### Recommended architecture styles

For most open-source MCP servers, a **layered modular monolith** or **ports-and-adapters / hexagonal** architecture is the best default. These patterns keep protocol concerns separate from domain logic while avoiding the coordination overhead of microservices too early.[cite:238][cite:246]

A good structure has at least four layers: transport/protocol adapter, tool/resource/prompt registry, domain services, and infrastructure adapters such as databases, external APIs, caches, or file parsers.[cite:238][cite:239]

Plugin architectures are useful when a single host product needs third-party or team-specific extensibility, but they increase lifecycle and security complexity because plugins expand the trusted computing base and require more robust versioning and sandboxing.[cite:238][cite:246]

### Recommended Rust project layout

```text
workspace/
├── Cargo.toml
├── crates/
│   ├── mcp-common/
│   ├── mcp-protocol-adapter/
│   ├── domain-core/
│   ├── integrations-foo/
│   ├── integrations-bar/
│   └── security-controls/
├── servers/
│   ├── bundled-server/
│   ├── tier1-server/
│   └── portal-specific-server/
├── examples/
├── docs/
├── tests/
│   ├── fixtures/
│   ├── integration/
│   ├── conformance/
│   └── load/
└── .github/workflows/
```

This layout supports one shared codebase with multiple user-facing binaries, which is usually a better OSS distribution model than forcing users to configure a large number of unrelated binaries independently.[cite:238]

### Architecture decision matrix

| Situation | Best fit | Why |
|---|---|---|
| Small local-only MCP | Modular monolith | Lowest complexity, easiest DX.[cite:238] |
| Medium OSS server | Layered or hexagonal | Best separation of concerns and testability.[cite:238] |
| Multi-tenant cloud server | Hexagonal + service boundaries | Stronger isolation and clearer auth/policy boundaries.[cite:246] |
| Ecosystem platform with many adapters | Plugin + policy controls | Useful for extensibility, but raises security burden.[cite:246] |

### Architecture checklist

- [ ] Protocol adapter isolated from domain logic.
- [ ] External APIs/filesystems/datastores behind adapters.
- [ ] Cache/state ownership explicit.
- [ ] Security and policy checks not delegated to the LLM.

## Part III — SDK ecosystem

### Current official SDK landscape

The official MCP ecosystem now includes TypeScript, Python, Go, C#, Java, Kotlin, Swift, Rust, and several other language SDKs, though the maturity tiers differ by language.[cite:257][cite:251]

The 2026-07-28 spec release updated the Tier 1 SDKs in TypeScript, Python, Go, and C# first, while the official Rust SDK trailed slightly.[cite:240][cite:251][cite:249]

> **Correction (verified 2026-08-01).** The Rust SDK is no longer beta. `rmcp` **3.0.0**
> was published on 2026-07-28 — the same day as the specification revision — and **3.1.0**
> followed on 2026-07-31. Both are stable releases, MSRV 1.88. The "beta / Tier 2"
> characterisation above reflects the state during the beta window (`3.0.0-beta.1` through
> `beta.5`, 2026-07-23 to 2026-07-28) and is now out of date. This project targets
> `rmcp` 3.1 with features `server`, `macros`, `schemars`, `transport-io` and
> `transport-streamable-http-server`. **Updated 2026-12-07:** the workspace now requires
> `rmcp` 3.12, because three advisories against earlier 3.x releases reach this family
> (RUSTSEC-2026-0457, -0461, -0462); see `CHANGELOG.md`.

The Rust SDK repository exposes the `rmcp` core crate and associated macros, with async support built around Tokio.[cite:249][cite:253]

### Recommendations by language

| Language | Recommendation | Notes |
|---|---|---|
| TypeScript | Best for fastest ecosystem alignment | Broadest examples and strongest community momentum.[cite:240][cite:252] |
| Python | Best for rapid prototyping and data-heavy tools | Good ergonomics, large AI tooling ecosystem.[cite:257][cite:256] |
| Go | Strong for remote/network services | Production-track official support.[cite:256][cite:240] |
| C# | Strong in Microsoft-heavy enterprises | Official production-track support with Microsoft collaboration.[cite:256] |
| Rust | Best where performance, safety, and single-binary distribution matter | Official Rust SDK is available, but tier/maturity is behind TS/Python.[cite:249][cite:251] |

### Rust-specific guidance

For Rust teams, use the official Rust SDK when protocol fidelity matters more than ecosystem convenience, but plan for a little more implementation effort and fewer community examples than in TypeScript or Python.[cite:249][cite:251]

Rust is especially attractive for MCP servers that need single static binaries, careful memory behavior, structured concurrency, or file parsing with stronger compile-time guarantees.[cite:249]

### SDK checklist

- [ ] Choose SDK based on target deployment and contributor pool, not hype.
- [ ] Verify the SDK covers the current spec version you intend to ship.[cite:240][cite:249]
- [ ] Maintain an abstraction boundary so SDK replacement is possible.

## Part IV — Tool design

### Tool granularity

The MCP security guidance strongly recommends tools with a single, clearly defined purpose and explicit boundaries. Purpose-built tools are safer than overly broad executors because they reduce accidental misuse, prompt ambiguity, and privilege escalation risk.[cite:246]

For example, `execute_prepared_report(report_id)` is a better tool than `run_any_sql(query)` in almost every production environment because it narrows permissions, improves validation, and makes approval UIs legible.[cite:246]

### Naming and descriptions

Tool names should be unique within a server, composed of simple allowed characters, and stable over time. The specification recommends names between 1 and 128 characters and discourages spaces or special characters.[cite:239]

Descriptions should explain the tool’s purpose, inputs, side effects, and retention/lifetime rules for any returned handles. Descriptions are useful for humans and models, but clients must treat tool annotations as untrusted unless they come from a trusted server.[cite:239][cite:246]

### JSON Schema design

Tool `inputSchema` must be valid JSON Schema, and output schemas are optional but strongly beneficial because they improve validation, integration quality, and structured downstream handling.[cite:239]

For no-parameter tools, the recommended schema is an object with `additionalProperties: false`, which explicitly communicates that only an empty object is accepted.[cite:239]

### Error strategy

The spec distinguishes between protocol errors and tool execution errors. Protocol errors are appropriate for malformed requests and unknown tools; tool execution errors should give the model actionable feedback that enables recovery or retry.[cite:239]

### Tool evolution

Backward compatibility is easier if tool names stay stable, new optional fields are added rather than changing required ones, and destructive semantic changes happen under new tool names or server major versions.[cite:240][cite:238]

### Good vs bad examples

| Pattern | Good | Bad |
|---|---|---|
| Granularity | `create_invoice_draft` | `execute_arbitrary_business_action` |
| State | explicit `draft_id` handle | hidden session cart |
| Validation | constrained enum/date formats | free-form opaque blobs |
| Errors | actionable retry guidance | generic “failed” |

### Tool checklist

- [ ] One clear purpose per tool.[cite:246]
- [ ] Tight schemas and validation.[cite:239]
- [ ] Optional `outputSchema` where structured output matters.[cite:239]
- [ ] Errors usable by models and humans.
- [ ] Sensitive actions approval-friendly.[cite:243][cite:246]

## Part V — Resource design

Resources are best used for identifiable data or documents that benefit from stable URIs, repeat access, or subscription semantics, whereas tools are better for actions or parameterized work.[cite:238][cite:239]

Tool results may include `resource_link` or embedded `resource` content, and those resources are not guaranteed to appear in `resources/list`, so clients must not assume one catalog covers every fetchable item.[cite:239]

### URI guidance

Use stable, opaque, hierarchical URI schemes where possible, avoid leaking internal implementation details, and make freshness/version semantics explicit in the resource itself or adjacent metadata.[cite:238]

### Resource checklist

- [ ] Stable URI conventions.
- [ ] Clear caching/freshness policy.
- [ ] Explicit binary/text handling.
- [ ] Resource permissions independent of conversational context.

## Part VI — Prompt design

Prompts should be treated like any other externally consumed API surface: named, documented, versioned, parameterized when useful, and reviewed for safety. They should not silently encode privilege or hidden side effects.[cite:238][cite:246]

Where prompt output can influence tool invocation, prompt templates should be treated as security-sensitive artifacts because unreviewed changes can alter downstream execution behavior.[cite:246]

### Prompt checklist

- [ ] Prompt names are stable and discoverable.
- [ ] Inputs are explicit.
- [ ] Prompt behavior is documented and tested.
- [ ] Prompt changes follow change management.

## Part VII — Security

### Threat model

The CoSAI MCP Security paper identifies twelve major threat categories across authentication, access control, validation, data/control boundary failures, integrity, transport security, network binding, trust design, resource exhaustion, supply chain, and observability.[cite:246]

Important MCP-specific threats include tool poisoning, full schema poisoning, resource content poisoning, shadow MCP servers, approval fatigue, and overreliance on the LLM for security-critical decisions.[cite:246]

### Recommended defaults

- Run with least privilege and scope reduction; do not pass user OAuth tokens through directly when token exchange is appropriate.[cite:246]
- Validate and sanitize all inputs and outputs at trust boundaries.[cite:239][cite:246]
- Treat tool definitions, annotations, prompts, resources, and tool outputs from untrusted servers as untrusted content.[cite:239][cite:246]
- Use sandboxing and isolation for servers that read files, execute commands, or run LLM-generated code; containers alone are not a strong boundary.[cite:246]
- Produce signed releases and SBOMs, and verify provenance in deployment workflows.[cite:246]

### Security checklist

- [ ] Threat model documented.
- [ ] Least privilege enforced.
- [ ] Input/output validation implemented.[cite:239][cite:246]
- [ ] Rate limiting and payload limits in place.[cite:239][cite:246]
- [ ] Signing, SBOM, dependency scanning configured.[cite:246]
- [ ] Approval UX enabled for sensitive actions.[cite:239][cite:243]

## Part VIII — Performance engineering

The stateless core in the 2026-07-28 spec improves reliability and scalability by allowing any request to be routed to any instance, and list responses now carry caching hints to reduce unnecessary re-fetching.[cite:240]

Practical performance wins usually come from: deterministic catalogs, client/server caching, bounded payload sizes, output schemas that reduce ambiguity, and carefully limiting the number of tools exposed in any one interaction surface.[cite:239][cite:243][cite:240]

### Performance checklist

- [ ] List/catalog responses deterministic and cacheable.[cite:239][cite:240]
- [ ] Concurrency bounded.
- [ ] Connection pooling for remote backends.
- [ ] Timeouts and payload caps enforced.[cite:239][cite:246]
- [ ] Avoid unnecessary tool-list imports with caching or deferred loading where supported.[cite:243]

## Part IX — Reliability

Reliable MCP servers distinguish transport failures, protocol failures, downstream API failures, and business-logic failures, and they surface recoverable conditions in a way that lets the model or operator take corrective action.[cite:239]

For workflows needing continuity, explicit handles plus clear expiry semantics are more reliable than hidden session state, especially under load-balanced or restart-prone deployments.[cite:239][cite:240]

### Reliability checklist

- [ ] Retries with backoff only for safe/idempotent operations.
- [ ] Health/readiness probes for remote deployments.
- [ ] Graceful shutdown implemented.
- [ ] Handle expiry and stale cache behavior documented.

## Part X — Observability

The security guidance recommends logging at the host, client, and server layers, including which tools were used, with which parameters, and because of which prompt, to support troubleshooting and forensics.[cite:246]

For open-source servers, a good telemetry baseline is structured logs, request IDs/correlation IDs, latency metrics per tool, downstream dependency timing, error categorization, and optional OpenTelemetry tracing in remote/server modes.[cite:238][cite:246]

### Observability checklist

- [ ] Structured logs with redaction.
- [ ] Tool invocation audit trail.[cite:246]
- [ ] Latency/error metrics per tool.
- [ ] Trace propagation in HTTP deployments.

## Part XI — Testing strategy

A robust MCP testing pyramid should combine unit tests, integration tests, schema validation tests, golden/snapshot tests for protocol payloads, conformance tests against official spec behavior, and load or fuzz tests for untrusted inputs.[cite:238][cite:239][cite:246]

For Rust projects, fixture-based tests against known JSON-RPC envelopes and schema validation edge cases are especially valuable because many regressions in MCP servers come from small protocol-shape deviations rather than business logic alone.[cite:239]

### Testing checklist

- [ ] Unit tests for domain logic.
- [ ] Integration tests for tool/resource behavior.
- [ ] Protocol fixture/golden tests.
- [ ] Schema fuzzing for hostile inputs.
- [ ] Cross-version compatibility tests before releases.

## Part XII — Developer experience

Good OSS MCP servers need a fast local loop: examples, scaffolds, one-command runs, sample configs for Claude/OpenAI-compatible clients, and clear environment variable docs. The faster contributors can see tool lists and successful calls locally, the healthier the project becomes.[cite:238][cite:241][cite:243]

### DX checklist

- [ ] Minimal quickstart under 5 minutes.
- [ ] Example client configs.
- [ ] Example server plus fixtures.
- [ ] Lint/format/test commands documented.

## Part XIII — Documentation

The handbook prompt is explicit that documentation should include README guidance, architecture docs, API docs, tutorials, migration guides, CHANGELOG, CONTRIBUTING, CODE_OF_CONDUCT, SECURITY.md, and governance material.[cite:238]

For MCP projects specifically, README files should explain transport modes, trust assumptions, required permissions, approval behavior, supported clients, example tool calls, and limitations around sensitive actions or hosted deployment.[cite:238][cite:243][cite:246]

### Recommended docs structure

```text
docs/
├── architecture.md
├── security-model.md
├── transports.md
├── tool-reference.md
├── resource-reference.md
├── migration-guides/
├── operations.md
└── examples/
```

### Documentation checklist

- [ ] README with install + quickstart.
- [ ] Security.md and disclosure process.[cite:238][cite:246]
- [ ] Architecture and ops docs.
- [ ] Migration guide per breaking release.

## Part XIV — Open source engineering

Open-source readiness includes explicit license choice, semantic versioning policy, issue and PR templates, contribution workflow, release process, and a clear maintenance/governance model.[cite:238]

Because MCP servers are security-sensitive integration software, OSS governance should also include signed releases, dependency update policy, security advisories handling, and an allowlist mindset for any hosted connectors or upstream MCP dependencies.[cite:246]

### OSS checklist

- [ ] LICENSE chosen.
- [ ] CONTRIBUTING and governance docs present.
- [ ] Release policy documented.
- [ ] SECURITY.md with disclosure path.

## Part XV — CI/CD

The attached research plan prioritizes release automation, multi-platform builds, package publishing, Docker/OCI publishing, signed releases, dependency scanning, and SBOM production as standard deliverables.[cite:238]

A reference Rust CI pipeline should therefore include: formatting, linting, tests, protocol fixtures, dependency audit, SBOM generation, artifact signing, multi-platform release binaries, and optional container publishing.[cite:238][cite:246]

### Reference CI pipeline

1. `cargo fmt --check`
2. `cargo clippy --all-targets --all-features -D warnings`
3. `cargo test --workspace`
4. protocol fixture tests / conformance suite
5. security audit + dependency scan
6. build release binaries for linux/macos/windows
7. generate SBOM
8. sign artifacts
9. publish GitHub release and optional OCI image

### CI/CD checklist

- [ ] Multi-platform builds.
- [ ] Security scans + SBOM.[cite:246]
- [ ] Signed releases.[cite:246]
- [ ] Changelog/release note automation.

## Part XVI — Distribution

The best distribution strategy depends on the audience. Local developer tools benefit from source install or native binaries; enterprise operators often want OCI images; package manager support helps wider OSS adoption.[cite:238]

For Rust-based MCP servers, native binaries are especially compelling because they simplify local stdio usage and reduce runtime dependencies.[cite:249]

### Recommended distribution order for Rust MCP projects

1. GitHub Releases native binaries.
2. Cargo install path for developers.
3. OCI image for remote deployments.
4. Optional Homebrew/Winget if adoption justifies maintenance cost.

## Part XVII — Deployment

Anthropic’s documentation distinguishes local MCP servers that run on the user’s device from remote MCP servers hosted on the internet, and OpenAI’s MCP tooling likewise focuses on remote MCP servers reachable by URL plus optional authentication.[cite:244][cite:243]

This leads to a practical deployment matrix:

| Deployment mode | Recommended transport | Best use case |
|---|---|---|
| Local desktop | stdio | Claude Desktop, local tools, OSS adoption.[cite:244][cite:246] |
| Internal service | Streamable HTTP | Team or internal agent platform.[cite:240][cite:246] |
| Public remote service | Streamable HTTP + strong auth | Shared SaaS or connector-like experience.[cite:243][cite:246] |

### Deployment checklist

- [ ] Local mode supported if targeting desktop users.
- [ ] Remote mode authenticated and rate-limited.[cite:243][cite:246]
- [ ] Secrets managed outside code.
- [ ] Multi-tenant isolation reviewed before shared hosting.[cite:246]

## Part XVIII — Compatibility and evolution

The 2026-07-28 release introduced a formal deprecation policy with at least a twelve-month minimum window, and it deprecated roots, sampling, logging, and legacy SSE with an offramp rather than abrupt removal.[cite:240]

For OSS maintainers, this means compatibility policy should be explicit: state the MCP spec versions you support, publish migration guidance, avoid silent breaking changes to tool schemas, and version your own API/behavior in ways contributors and users can predict.[cite:240][cite:238]

### Compatibility checklist

- [ ] Supported spec versions documented.
- [ ] Deprecation notices and timelines published.[cite:240]
- [ ] Tool/resource schema changes treated as API changes.
- [ ] Migration guides included for breaking releases.

## Part XIX — Case study rubric

The attached research brief asks for at least 20 popular open-source MCP server case studies, analyzing purpose, architecture, SDK, structure, testing, CI/CD, security, docs, release process, and lessons learned.[cite:238]

The correct engineering approach is to score each server on a repeatable rubric rather than rely on anecdotal impressions. Useful rubric dimensions are:

- protocol/version freshness
- transport support
- schema quality
- security posture
- documentation quality
- test coverage signals
- release hygiene
- maintainability signals

Because this handbook draft prioritizes framework and best practices first, the next research pass should attach a dedicated appendix of 20 server profiles against this rubric.[cite:238]

## Part XX — Anti-patterns

Common MCP anti-patterns are now fairly clear across the spec, platform docs, and security guidance:

- exposing overly broad tools and trusting the LLM to use them safely.[cite:246]
- hidden connection/session state rather than explicit handles.[cite:239][cite:240]
- weak schemas or no validation.[cite:239][cite:246]
- shipping unsigned artifacts or weak supply-chain hygiene.[cite:246]
- flooding users with approvals until they approve blindly.[cite:243][cite:246]
- treating remote MCP servers as inherently trustworthy.[cite:243][cite:246]
- overexposing tool catalogs when only a few tools are needed, increasing latency and risk.[cite:243]

### Anti-pattern alternatives

| Anti-pattern | Better alternative |
|---|---|
| `run_shell(command)` | purpose-built tools with allowlisted operations.[cite:246] |
| hidden transport session state | explicit handles in tool args/results.[cite:239][cite:240] |
| no output schema | structured content + output schema.[cite:239] |
| all tools always exposed | curated or filtered tool imports.[cite:243] |
| no provenance | signed releases + SBOM.[cite:246] |

## Recommended defaults for an OSS Rust MCP server

### Technology stack

- Language: Rust.
- SDK: official Rust MCP SDK (`rmcp`) if current protocol fidelity is the priority.[cite:249][cite:253]
- Async runtime: Tokio.[cite:249]
- Serialization: Serde.
- Validation: JSON Schema validator compatible with 2020-12.
- HTTP client/server: reqwest + axum/hyper class stack where remote mode is needed.
- Telemetry: tracing + OpenTelemetry exporter in remote mode.
- Storage: SQLite or another explicit store for durable handles/caches where needed.

### Default product posture

- One shared workspace.
- One primary bundled server artifact for most users.
- Optional portal/domain-specific binaries for debugging or specialist use.
- Local stdio first; Streamable HTTP second.[cite:240][cite:246]
- Static curated tool surface rather than speculative dynamic tool loading.
- Cache locking and stale-read strategy for any crawler or stateful integration.

## Reference repository structure

```text
repo/
├── Cargo.toml
├── crates/
│   ├── mcp-common/
│   ├── mcp-security/
│   ├── mcp-domain-core/
│   ├── mcp-integration-foo/
│   └── mcp-integration-bar/
├── servers/
│   ├── bundled/
│   ├── local-stdio/
│   └── remote-http/
├── docs/
├── examples/
├── tests/
├── .github/workflows/
├── README.md
├── SECURITY.md
├── CONTRIBUTING.md
├── CODE_OF_CONDUCT.md
└── CHANGELOG.md
```

## Production readiness checklist

- [ ] Current MCP spec target chosen and documented.[cite:240]
- [ ] Transport mode chosen intentionally per deployment.[cite:240][cite:246]
- [ ] Threat model and least privilege controls implemented.[cite:246]
- [ ] Tool/resource schemas validated.[cite:239]
- [ ] Deterministic catalogs with caching behavior specified.[cite:239][cite:240]
- [ ] Structured logging and audit trail enabled.[cite:246]
- [ ] Tests, signing, SBOM, and release automation in place.[cite:238][cite:246]
- [ ] Migration policy and deprecations documented.[cite:240]

## Open source readiness checklist

- [ ] Clear license and governance.
- [ ] Good quickstart and examples.
- [ ] Security policy and disclosure contact.
- [ ] Cross-platform release artifacts.
- [ ] Maintainer triage process.

## Areas where the ecosystem has not fully converged

Several areas remain fluid. Client support for dynamic list-change UX varies in practice even though the protocol supports it.[cite:239] Authentication and authorization patterns are still evolving rapidly, with the 2026-07-28 spec continuing to harden issuer validation and move away from older registration approaches.[cite:240] The Rust SDK is official and usable, but still behind the most mature Tier 1 ecosystem experience found in TypeScript and Python.[cite:249][cite:251]

## Next research extension

The most valuable next pass is a dedicated case-study appendix covering at least 20 major open-source MCP servers, each scored against a fixed rubric for architecture, security, testing, docs, release hygiene, and transport/version support, as requested by the attached prompt.[cite:238]
