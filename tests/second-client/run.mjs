// A second MCP client implementation, run against the real binary (#173).
//
// Every conformance client in this repository is rmcp, the same SDK as the servers, so a
// defect both halves share cannot show. This script uses the TypeScript SDK instead and, over
// stdio and over the Streamable HTTP edge, does what a first session does: initialize,
// tools/list, and one tools/call that needs no portal answer: `list_portals`, or the list a
// program without portals ships (`CALLS`).
//
// No packet leaves the machine: the binary is started with every proxy variable pointing at a
// local socket that accepts connections and says nothing, exactly as the Rust tests do, so
// each portal is as unreachable as a blackholed host.
//
//   cd tests/second-client && npm ci && node run.mjs ../../target/debug/tn-opendata-mcp
//
// Exit status 0 when both transports complete all three steps; the output is the record.

import { spawn } from "node:child_process";
import net from "node:net";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";

const binary = process.argv[2];
if (!binary) {
  console.error("usage: node run.mjs <path to a program that lists one of the tools in CALLS>");
  process.exit(2);
}

// A throwaway token: 64 hex characters, never reused and never written anywhere.
const token = Array.from({ length: 64 }, () => "0123456789abcdef"[Math.floor(Math.random() * 16)]).join("");

function blackhole() {
  const held = [];
  const server = net.createServer((socket) => held.push(socket));
  return new Promise((resolve) =>
    server.listen(0, "127.0.0.1", () => resolve({ server, url: `http://127.0.0.1:${server.address().port}` })),
  );
}

function environment(proxy, extra) {
  const env = { ...process.env, ...extra };
  for (const name of ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"]) {
    env[name] = proxy;
  }
  delete env.NO_PROXY;
  delete env.no_proxy;
  env.TN_DRIFT_BASELINE = join(mkdtempSync(join(tmpdir(), "second-client-")), "baseline.json");
  return env;
}

// The call each program has to answer with no network: the first of these that it lists.
const CALLS = [
  { name: "list_portals", arguments: {}, rows: (data) => data?.length },
  { name: "list_publications", arguments: {}, rows: (data) => data?.publications?.length },
  { name: "list_geographic_layers", arguments: {}, rows: (data) => data?.layers?.length },
];

function show(label, value) {
  console.log(`${label}: ${value}`);
}

async function session(label, client) {
  const server = client.getServerVersion();
  show(`${label} initialize`, `server ${server?.name} ${server?.version}, capabilities ${JSON.stringify(client.getServerCapabilities())}`);
  const listed = await client.listTools();
  const names = listed.tools.map((tool) => tool.name);
  show(`${label} tools/list`, `${names.length} tools: ${names.join(", ")}`);
  const unannotated = listed.tools.filter((tool) => tool.annotations?.readOnlyHint !== true).map((tool) => tool.name);
  if (unannotated.length > 0) throw new Error(`${label}: not read-only annotated: ${unannotated.join(", ")}`);
  const call = CALLS.find((known) => names.includes(known.name));
  if (!call) throw new Error(`${label}: none of ${CALLS.map((known) => known.name).join(", ")} is listed`);
  const called = await client.callTool({ name: call.name, arguments: call.arguments });
  if (called.isError) throw new Error(`${label}: ${call.name} failed: ${JSON.stringify(called.content)}`);
  const text = called.content.map((part) => part.text ?? "").join("");
  const rows = call.rows(called.structuredContent?.data);
  show(`${label} tools/call ${call.name}`, `${text.length} characters of text, ${rows} rows in structuredContent`);
  if (!rows) throw new Error(`${label}: ${call.name} returned no row`);
}

async function overStdio(proxy) {
  const transport = new StdioClientTransport({
    command: binary,
    // Many calls must be served: the stdio call rate is set out of the way (#530).
    env: environment(proxy, { TN_MCP_TRANSPORT: "stdio", TN_MCP_STDIO_CALL_RPS: "1000000", TN_MCP_STDIO_CALL_BURST: "1000000" }),
    stderr: "ignore",
  });
  const client = new Client({ name: "second-client", version: "0" });
  await client.connect(transport);
  try {
    await session("stdio", client);
  } finally {
    await client.close();
  }
}

async function overHttp(proxy) {
  const port = 20000 + Math.floor(Math.random() * 20000);
  const child = spawn(binary, [], {
    env: environment(proxy, {
      TN_MCP_TRANSPORT: "http",
      TN_MCP_TOKEN: token,
      TN_MCP_BIND: `127.0.0.1:${port}`,
    }),
    stdio: "ignore",
  });
  try {
    const url = new URL(`http://127.0.0.1:${port}/mcp`);
    // Wait for the listener, not for the portals.
    for (let tries = 0; ; tries += 1) {
      const up = await new Promise((resolve) => {
        const socket = net.connect(port, "127.0.0.1", () => (socket.destroy(), resolve(true)));
        socket.on("error", () => resolve(false));
      });
      if (up) break;
      if (tries > 100) throw new Error("the HTTP edge did not start");
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    const transport = new StreamableHTTPClientTransport(url, {
      requestInit: { headers: { Authorization: `Bearer ${token}` } },
    });
    const client = new Client({ name: "second-client", version: "0" });
    await client.connect(transport);
    try {
      await session("http", client);
    } finally {
      await client.close();
    }
  } finally {
    child.kill();
  }
}

const { server, url } = await blackhole();
try {
  await overStdio(url);
  await overHttp(url);
  console.log("OK: both transports completed initialize, tools/list and tools/call");
} catch (error) {
  console.error(`FAILED: ${error?.stack ?? error}`);
  process.exitCode = 1;
} finally {
  server.close();
  server.unref();
}
process.exit(process.exitCode ?? 0);
