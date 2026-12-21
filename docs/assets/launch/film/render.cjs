#!/usr/bin/env node
/* Render the launch film: serve this folder, open film.html in Chromium, ask it for each frame.
   Usage:
     node render.cjs --stills 1.5,3,6.5 --out /tmp/stills        a few frames, by time in seconds
     node render.cjs --out /tmp/frames [--workers 3]              all 1,680 frames as f_00000.png ...
     add --tagline plain for the cut without the word "first"
   Needs Node, Playwright with Chromium, and nothing from the network. */
const { chromium } = require("playwright");
const http = require("node:http");
const fs = require("node:fs");
const path = require("node:path");
const here = __dirname;
const arg = (name, fallback) => { const i = process.argv.indexOf("--" + name); return i > 0 ? process.argv[i + 1] : fallback; };
const WIDGET = process.env.WIDGET_HTML || path.resolve(here, "../../../../crates/tn-ckan-server/widget/table.html");
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".json": "application/json", ".woff2": "font/woff2" };
const FPS = 30, SECONDS = 56;

const server = http.createServer((req, res) => {
  const url = decodeURIComponent(req.url.split("?")[0]);
  try {
    if (url === "/widget/table.html") {
      const shim = fs.readFileSync(path.join(here, "widget-host.js"), "utf8");
      const page = fs.readFileSync(WIDGET, "utf8").replace("/*__EXT_APPS_BUNDLE__*/", () => shim);
      res.writeHead(200, { "content-type": TYPES[".html"] }); return res.end(page);
    }
    const file = path.join(here, path.normalize(url).replace(/^(\.\.[/\\])+/, ""));
    if (!file.startsWith(here)) throw new Error("outside");
    res.writeHead(200, { "content-type": TYPES[path.extname(file)] || "application/octet-stream" });
    res.end(fs.readFileSync(file));
  } catch { res.writeHead(404); res.end("not found"); }
});

(async () => {
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const base = `http://127.0.0.1:${server.address().port}/film.html?tagline=${arg("tagline", "first")}`;
  const out = arg("out", path.join(here, "frames")); fs.mkdirSync(out, { recursive: true });
  const stills = arg("stills", null);
  const jobs = stills
    ? stills.split(",").map((s, i) => ({ t: Number(s), file: path.join(out, `s_${String(i).padStart(2, "0")}_${s.replace(".", "_")}.png`) }))
    : Array.from({ length: FPS * SECONDS }, (_, f) => ({ t: f / FPS, file: path.join(out, `f_${String(f).padStart(5, "0")}.png`) }));
  const workers = Math.min(Number(arg("workers", stills ? 1 : 3)), jobs.length);
  const browser = await chromium.launch();
  const started = Date.now();
  await Promise.all(Array.from({ length: workers }, async (_, w) => {
    const page = await browser.newPage({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1 });
    page.on("pageerror", (e) => { console.error("page error:", e.message); process.exitCode = 1; });
    await page.goto(base);
    await page.evaluate(() => window.__ready);
    if (w === 0) console.log("film:", JSON.stringify(await page.evaluate(() => window.__filmInfo)));
    for (let i = w; i < jobs.length; i += workers) {
      await page.evaluate((t) => window.renderAt(t), jobs[i].t);
      await page.screenshot({ path: jobs[i].file, clip: { x: 0, y: 0, width: 1920, height: 1080 } });
    }
    await page.close();
  }));
  await browser.close(); server.close();
  console.log(`${jobs.length} frame(s) in ${((Date.now() - started) / 1000).toFixed(1)} s -> ${out}`);
})().catch((e) => { console.error(e); process.exit(1); });
