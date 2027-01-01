# Hosted clients and a static header credential

Which hosted MCP clients can send `Authorization: Bearer <token>` with a token the operator issued? The
remote mode of these servers takes that by default. The answer comes from the vendors' own pages, read on
2026-12-19 and 2026-12-20.

![If the client's settings take a fixed bearer token or Authorization header, it connects with the token the operator issued. Claude's custom connector and Mistral's Le Chat do. If it only offers an OAuth sign-in, it needs a server in OAuth mode. For four others the vendor's pages do not settle it.](../assets/diagrams/hosted-credential.svg)

It answers the open question of
[ADR-0007](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md). A server in
[OAuth mode](../04-ops-reference/DEPLOYMENT.md#oauth-mode) takes the access tokens of an authorization
server instead and is not covered here. The OpenAI API guide for remote MCP tools passes an
`authorization` field it calls an OAuth access token: a parameter for developers, not a connector
setting, so it has no row.

A row can be wrong tomorrow. Where this page and a vendor's current page differ, the vendor's
page wins as the latest dated observation
([precedence rule](../../CLAUDE.md#precedence-when-documents-disagree), item 2).

## What the server needs from a client

| Needed | Detail |
|---|---|
| Streamable HTTP | to `https://<host>/mcp`; clients that speak only HTTP+SSE are not targeted |
| A fixed header | `Authorization: Bearer <token>`, entered once by the person who configures the connector and sent on every request |
| No OAuth sign-in | a client that offers only OAuth connects to a server in OAuth mode ([ADR-0021](../05-architecture/decisions/ADR-0021-oauth-resource-server-mode.md)) |

## Findings

| Entry | Meaning |
|---|---|
| `Accepts` | the page says the operator can enter a bearer token or an `Authorization` value |
| `Unclear` | the page describes an API key or a header without saying what is sent |
| `Not established` | the page was read and does not settle it |
| `Not read` | no page was read, and nothing else is filled in |

| Client family | Static header credential | Page read | Date read | Deciding sentence |
|---|---|---|---|---|
| Claude, custom connector | Accepts | https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp | 2026-12-19 | "If you chose 'API key,' paste the key and choose how to send it under Send as. 'Authorization: Bearer' adds 'Bearer' for you." |
| ChatGPT, connector or developer mode | Unclear | https://help.openai.com/en/articles/12584461-developer-mode-apps-and-full-mcp-connectors-in-chatgpt-beta | 2026-12-19 | "Pick the authentication mechanism, if applicable." The page names no static header or API key option; only OAuth is described. |
| Mistral, Le Chat custom MCP connector | Accepts | https://docs.mistral.ai/le-chat/knowledge-integrations/connectors/mcp-connectors | 2026-12-20 | "HTTP Bearer Token / Basic Auth: for servers that require credentials in the Authorization header." |
| Microsoft Copilot Studio, MCP onboarding wizard | Unclear | https://learn.microsoft.com/en-us/microsoft-copilot-studio/mcp-add-existing-server-to-agent (page dated 2026-11-20) | 2026-12-20 | "Header: Select this option if your MCP server requires the API key to be sent in the request header." and "Enter the name of the header or query parameter where the API key should be included." The page does not say whether a `Bearer` prefix is added or can be typed. |
| Perplexity, custom remote connector (Agent API) | Unclear | https://docs.perplexity.ai/docs/agent-api/tools/connectors | 2026-12-20 | "Register your remote MCP server once and let Perplexity store its API key." The page offers "API Key or None" and does not say how the key is sent. The Help Center page for the consumer app, https://www.perplexity.ai/help-center/en/articles/13915507-adding-custom-remote-connectors, answered 403 and could not be read. |
| Gemini Enterprise, custom MCP server | Not established | https://docs.cloud.google.com/gemini/enterprise/docs/connectors/custom-mcp-server/set-up-custom-mcp-server | 2026-12-20 | The page describes OAuth 2.0 and no authentication as the options, and says "Your custom MCP server must validate the bearer token in the `Authorization` header", the token being the one the identity provider issued. It mentions no static key or custom header option. |
| A deep-research client | Not read | none | none | none |
| An agent platform that hosts MCP servers | Not read | none | none | none |

No client in this table was run against these servers. A hosted client is "Tested." only
through a run in the [client verification log](CLIENT-VERIFICATION.md), never through this
page.

## To finish this

Read the current page of each client family marked `Not read`, replace `Not read`
with `Accepts`, `Refuses` or `Unclear`, and fill the page address, the date and the quoted
sentence. The two `Unclear` rows that name a header or API key option (Copilot Studio,
Perplexity) are settled by the vendor's next version of the page, or by a run in a real
account, which is an owner action. The client table in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#clients) carries the dates of these reads.
