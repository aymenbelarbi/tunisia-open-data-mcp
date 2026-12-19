# Hosted clients and a static header credential

The question ([ADR-0007](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md),
"What stays open"): which hosted MCP clients accept a static header credential, that is
`Authorization: Bearer <token>` with a token the operator issued, which is the only credential
the remote mode of these servers understands. The answer has to come from the vendors' own
documentation, read on a stated date.

**State on 2026-12-19: partly answered.** Two vendor pages were read on that date: Claude's
custom-connector page (accepts an API key sent as `Authorization: Bearer`) and OpenAI's
developer-mode page for ChatGPT (unclear: it says to pick an authentication mechanism and
describes only OAuth). The OpenAI API guide for remote MCP tools was also read on that date; it
passes an `authorization` field it describes as an OAuth access token, which is a request
parameter for developers and not a connector setting, so it is not a row. The rows marked "Not
read" were not read. Where this document and a vendor's current page differ, the page wins, as the latest dated
observation ([precedence rule](../../Claude.md#precedence-when-documents-disagree), item 2).

## What the server needs from a client

- Streamable HTTP to `https://<host>/mcp` (HTTP+SSE-only clients are not targeted).
- A request header `Authorization: Bearer <token>`, set once by the person configuring the
  connector, and sent on every request.
- No OAuth: a client whose only authenticated option is the OAuth flow cannot connect
  (ADR-0007, decision 1).

A client "accepts a static header credential" for this purpose when its connector
configuration lets the operator enter that header or a bearer token as a fixed value, without
sending the operator through an OAuth sign-in.

## Findings

One row per hosted client family. A row is filled only by reading the vendor's documentation
page and writing down the address, the date read and the sentence that decides the answer.
"Not read" is the only honest entry until a page has been read.

| Client family | Static header credential | Page read | Date read | Deciding sentence |
|---|---|---|---|---|
| Claude, custom connector | Accepts | https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp | 2026-12-19 | "If you chose 'API key,' paste the key and choose how to send it under Send as. 'Authorization: Bearer' adds 'Bearer' for you." |
| ChatGPT, connector or developer mode | Unclear | https://help.openai.com/en/articles/12584461-developer-mode-apps-and-full-mcp-connectors-in-chatgpt-beta | 2026-12-19 | "Pick the authentication mechanism, if applicable." The page names no static header or API key option; only OAuth is described. |
| A deep-research client | Not read | none | none | none |
| An agent platform that hosts MCP servers | Not read | none | none | none |

## To finish this

Someone reads the vendor's current MCP or connector page for each remaining "Not read" row, then replaces
"Not read" with `Accepts`, `Refuses` or `Unclear`, and fills the page address, the date and the
quoted sentence. The client table in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#clients) then carries the date of that read
beside the hosted rows. A hosted client is "Tested." only through a run in the
[client verification log](CLIENT-VERIFICATION.md), never through this page.
