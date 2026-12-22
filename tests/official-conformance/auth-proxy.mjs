// The pass-through proxy between the official conformance suite and a program (#511).
//
// The suite's `server --url` mode has no option to send a bearer token, and every program
// requires one in HTTP mode. This listens on loopback, adds `Authorization: Bearer <token>`
// to a request that carries no Authorization header, and forwards the rest as it came:
// method, path, body and every other header in its original spelling and order. Host and
// Origin are forwarded unchanged on purpose, so that the suite's checks of the server's own
// Host and Origin validation meet the server's answers and not this file's.
// The response is passed back the same way, status line and headers as the server wrote
// them, and the body as it arrives, so a streamed (SSE) answer stays a stream.
//
//   TN_OC_TOKEN=<token> node auth-proxy.mjs LISTEN_PORT TARGET_PORT
//
// The token comes from the environment, not from an argument, so it is not in the process
// list. Both ends are 127.0.0.1. No packet leaves the machine.
//
// Exit status: 2 on a usage problem; otherwise it runs until it is stopped.

import http from 'node:http';

const [listenPort, targetPort] = process.argv.slice(2).map(Number);
const token = process.env.TN_OC_TOKEN ?? '';
if (!Number.isInteger(listenPort) || !Number.isInteger(targetPort) || token === '') {
  console.error('usage: TN_OC_TOKEN=<token> node auth-proxy.mjs LISTEN_PORT TARGET_PORT');
  process.exit(2);
}

const server = http.createServer((request, response) => {
  // `rawHeaders` is the list as received: [name, value, name, value, ...].
  const headers = request.rawHeaders.slice();
  const authorised = headers.some((name, i) => i % 2 === 0 && name.toLowerCase() === 'authorization');
  if (!authorised) headers.push('Authorization', `Bearer ${token}`);

  const upstream = http.request(
    {
      host: '127.0.0.1',
      port: targetPort,
      method: request.method,
      path: request.url,
      headers,
      // Keep the Host the suite sent; Node would otherwise write the target's.
      setHost: false,
    },
    (answer) => {
      response.writeHead(answer.statusCode ?? 502, answer.statusMessage, answer.rawHeaders);
      answer.pipe(response);
    },
  );
  upstream.on('error', (error) => {
    if (!response.headersSent) response.writeHead(502, { 'Content-Type': 'text/plain' });
    response.end(`auth-proxy: ${error.message}\n`);
  });
  // A client that goes away (the suite cancels streams it has read enough of) ends the
  // upstream request too, so the server sees the same disconnect.
  response.on('close', () => upstream.destroy());
  request.pipe(upstream);
});

server.on('error', (error) => {
  console.error(`auth-proxy: ${error.message}`);
  process.exit(1);
});
server.listen(listenPort, '127.0.0.1', () => {
  console.error(`auth-proxy: 127.0.0.1:${listenPort} -> 127.0.0.1:${targetPort}`);
});
for (const signal of ['SIGTERM', 'SIGINT']) {
  process.on(signal, () => {
    server.closeAllConnections();
    server.close(() => process.exit(0));
  });
}
