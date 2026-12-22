# Hosted clients and a static header credential

This page answers which hosted MCP clients accept a static header credential, that is
`Authorization: Bearer <token>` with a token the operator issued, which is the credential
the remote mode of these servers takes by default. A server in
[OAuth mode](../04-ops-reference/DEPLOYMENT.md#oauth-mode) takes access tokens of an authorization
server instead, and this page does not cover it. It is the open question of
[ADR-0007](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md)
("What stays open"), and the answer comes from the vendors' own documentation, read on a
stated date.

**State on 2026-12-20: answered for six client families, from vendor pages read on 2026-12-19
and 2026-12-20.** Two accept a static bearer credential (Claude's custom connector, Mistral's
Le Chat), three are unclear (ChatGPT, Microsoft Copilot Studio, Perplexity's custom connectors)
and one is not established (Gemini Enterprise). The OpenAI API guide for remote MCP tools passes
an `authorization` field it describes as an OAuth access token. That field is a request
parameter for developers and not a connector setting, so it has no row.

A row can be wrong tomorrow. Where this page and a vendor's current page differ, the vendor's
page wins as the latest dated observation
([precedence rule](../../CLAUDE.md#precedence-when-documents-disagree), item 2).

## What the server needs from a client

- Streamable HTTP to `https://<host>/mcp` (HTTP+SSE-only clients are not targeted).
- A request header `Authorization: Bearer <token>`, set once by the person configuring the
  connector, and sent on every request.
- No OAuth sign-in: a client whose only authenticated option is the OAuth flow connects only to a
  server in OAuth mode ([ADR-0021](../05-architecture/decisions/ADR-0021-oauth-resource-server-mode.md)).

A client "accepts a static header credential" for this purpose when its connector
configuration lets the operator enter that header or a bearer token as a fixed value, without
sending the operator through an OAuth sign-in.

## Findings

One row per hosted client family. A row is filled only by reading the vendor's documentation
page and writing down the address, the date read and the sentence that decides the answer.
`Accepts` means the page says the operator can enter a bearer token or an `Authorization`
header value. `Unclear` means the page describes an API key or header option without saying
what is sent. `Not established` means the page was read and does not settle it. `Not read`
means no page was read, and a client family with that entry has nothing else filled in.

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
