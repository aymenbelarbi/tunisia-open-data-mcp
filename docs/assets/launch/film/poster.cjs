// Makes the README cover: one frame of the film with a play control drawn over it.
//   node poster.cjs <frame.png> <out.jpg>
// The frame is f_00165.png (5.5 s) of a full render. Fonts are the film's own.
const path = require("path"), fs = require("fs");
const { chromium } = require("playwright");
const [frame, out] = process.argv.slice(2);
if (!frame || !out) { console.error("usage: node poster.cjs <frame.png> <out.jpg>"); process.exit(2); }
const url = (p) => "file://" + path.resolve(p);
const html = `<!doctype html><meta charset="utf-8"><style>
@font-face{font-family:Geist;src:url("${url(path.join(__dirname, "fonts/geist-latin-wght-normal.woff2"))}") format("woff2");font-weight:100 900}
@font-face{font-family:"Geist Mono";src:url("${url(path.join(__dirname, "fonts/geist-mono-latin-wght-normal.woff2"))}") format("woff2");font-weight:100 900}
html,body{margin:0;width:1920px;height:1080px;background:#0A0B0D url("${url(frame)}") 0 0/1920px 1080px no-repeat;overflow:hidden}
.play{position:absolute;left:140px;top:736px;display:flex;align-items:center;gap:36px}
.btn{width:132px;height:132px;border-radius:50%;background:#E70013;display:grid;place-items:center;box-shadow:0 0 0 14px rgba(231,0,19,.16)}
.btn svg{width:52px;height:52px;margin-left:8px}
.t1{font:600 52px/1.1 Geist,sans-serif;color:#F2F1EE;letter-spacing:-.01em}
.t2{font:500 28px/1.2 "Geist Mono",monospace;color:#A7ACB5;margin-top:14px}
.bar{position:absolute;left:140px;right:140px;top:1004px;height:6px;border-radius:3px;background:#2B303A}
.knob{position:absolute;left:131px;top:998px;width:18px;height:18px;border-radius:50%;background:#E70013}
.time{position:absolute;right:140px;top:956px;font:500 24px/1 "Geist Mono",monospace;color:#A7ACB5}
</style>
<div class="play"><div class="btn"><svg viewBox="0 0 24 24"><path d="M5 3.5v17a1 1 0 0 0 1.5.87l14.5-8.5a1 1 0 0 0 0-1.74L6.5 2.63A1 1 0 0 0 5 3.5z" fill="#fff"/></svg></div>
<div><div class="t1">Watch the launch film</div><div class="t2">56 seconds, with sound</div></div></div>
<div class="time">0:00 / 0:56</div><div class="bar"></div><div class="knob"></div>`;
(async () => {
  const tmp = path.join(require("os").tmpdir(), "poster-" + process.pid + ".html");
  fs.writeFileSync(tmp, html);
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1 });
  await page.goto(url(tmp)); await page.evaluate(() => document.fonts.ready);
  await page.screenshot({ path: out, type: "jpeg", quality: 92 });
  await browser.close(); fs.unlinkSync(tmp);
})();
