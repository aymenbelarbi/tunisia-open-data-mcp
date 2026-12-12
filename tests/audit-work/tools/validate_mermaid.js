// Parse every Mermaid block in the given Markdown files with the real Mermaid parser (in headless Chromium).
// Usage: node validate_mermaid.js <file.md> [...]   exit 1 if any block fails to parse.
const fs = require('fs'), path = require('path');
const { chromium } = require('playwright');
const MERMAID = process.env.MERMAID_JS || '/tmp/claude-0/s/915362962993/scratchpad/node-tools/node_modules/mermaid/dist/mermaid.min.js';
(async () => {
  const blocks = [];
  for (const f of process.argv.slice(2)) {
    const lines = fs.readFileSync(f, 'utf8').split('\n'); let cur = null;
    lines.forEach((l, i) => {
      if (cur === null && /^```mermaid\s*$/.test(l)) cur = { file: f, line: i + 1, code: [] };
      else if (cur !== null && /^```\s*$/.test(l)) { blocks.push({ ...cur, code: cur.code.join('\n') }); cur = null; }
      else if (cur !== null) cur.code.push(l);
    });
    if (cur !== null) blocks.push({ ...cur, code: cur.code.join('\n'), unterminated: true });
  }
  const browser = await chromium.launch(); const page = await browser.newPage();
  await page.setContent('<html><body></body></html>'); await page.addScriptTag({ path: MERMAID });
  await page.evaluate(() => window.mermaid.initialize({ startOnLoad: false, securityLevel: 'strict' }));
  let bad = 0;
  for (const b of blocks) {
    const r = b.unterminated ? 'block is not closed' : await page.evaluate(async code => { try { await window.mermaid.parse(code); return null; } catch (e) { return String(e && e.message || e); } }, b.code);
    if (r) { bad++; console.log(`FAIL ${path.basename(b.file)}:${b.line}: ${r.split('\n').slice(0, 4).join(' | ')}`); }
  }
  await browser.close();
  console.log(`${blocks.length} Mermaid block(s) in ${process.argv.length - 2} file(s); ${bad} failed`);
  process.exit(bad ? 1 : 0);
})();
