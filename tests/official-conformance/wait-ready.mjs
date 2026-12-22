// Wait until a loopback URL answers 200, so `run.sh` starts the suite against a server
// that is serving (#511).
//
//   node wait-ready.mjs URL [TIMEOUT_MS]
//
// `run.sh` asks for the program's `/healthz` through the proxy, so one answer shows that
// both are up. Only 127.0.0.1 is accepted. Exit status: 0 when the URL answered 200 within
// the time (15000 ms unless given), 1 when it did not, 2 on a usage problem.

import http from 'node:http';

const [target, limit = '15000'] = process.argv.slice(2);
let url;
try {
  url = new URL(target);
} catch {
  url = null;
}
if (!url || url.protocol !== 'http:' || url.hostname !== '127.0.0.1' || !Number.isFinite(Number(limit))) {
  console.error('usage: node wait-ready.mjs http://127.0.0.1:PORT/PATH [TIMEOUT_MS]');
  process.exit(2);
}

const deadline = Date.now() + Number(limit);

function attempt() {
  const retry = () => {
    if (Date.now() >= deadline) {
      console.error(`wait-ready: ${target} did not answer 200 within ${limit} ms`);
      process.exit(1);
    }
    setTimeout(attempt, 100);
  };
  const request = http.get(url, { agent: false, timeout: 1000 }, (response) => {
    response.resume();
    if (response.statusCode === 200) process.exit(0);
    retry();
  });
  request.on('timeout', () => request.destroy(new Error('timeout')));
  request.on('error', retry);
}

attempt();
