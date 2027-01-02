/* Interface behaviour, then the field of dots behind the page.
   The outline of Tunisia is Natural Earth, public domain. No library, no request, no tracking. */
(() => {
  const root = document.documentElement, reduced = matchMedia("(prefers-reduced-motion: reduce)");
  /* Motion stops for people who ask their system for less, and for anyone who presses pause. */
  let paused = false; try { paused = localStorage.getItem("motion") === "off"; } catch { /* storage is off */ }
  const still = { get matches() { return paused || reduced.matches; } };
  const $$ = (s, el = document) => [...el.querySelectorAll(s)];

  /* ---- Interface ---- */
  const knobs = [...document.querySelectorAll(".motion")];
  const label = () => { root.classList.toggle("calm", paused); knobs.forEach((b) => { const t = paused ? b.dataset.playLabel : b.dataset.pause; b.setAttribute("aria-label", t); b.title = t; b.querySelector("span").textContent = t; }); };
  if (reduced.matches) knobs.forEach((b) => { b.hidden = true; });
  knobs.forEach((b) => b.addEventListener("click", () => { paused = !paused; try { localStorage.setItem("motion", paused ? "off" : "on"); } catch { /* storage is off */ } label(); dispatchEvent(new Event("motion")); }));
  label();
  const menu = document.querySelector(".menu");
  if (menu) {
    addEventListener("click", (e) => { if (menu.open && !menu.contains(e.target)) menu.open = false; });
    addEventListener("keydown", (e) => { if (e.key === "Escape" && menu.open) { menu.open = false; menu.firstElementChild.focus(); } });
  }
  $$("[data-copy]").forEach((b) => b.addEventListener("click", async () => {
    const label = b.querySelector("span"), was = label.dataset.was || (label.dataset.was = label.textContent), code = b.parentNode.querySelector("code");
    try { await navigator.clipboard.writeText(code.textContent); label.textContent = b.dataset.done; b.setAttribute("aria-live", "polite"); }
    catch { getSelection().selectAllChildren(code); }
    setTimeout(() => { label.textContent = was; }, 1800);
  }));
  if (!still.matches && "IntersectionObserver" in window) {
    const show = new IntersectionObserver((es) => es.forEach((e) => {
      if (!e.isIntersecting) return;
      show.unobserve(e.target); e.target.classList.add("in"); e.target.classList.remove("wait");
    }), { rootMargin: "0px 0px -12% 0px", threshold: 0.08 });
    const below = (el) => el.getBoundingClientRect().top > innerHeight * 0.9;
    $$("main h2, main .body, main .note, .portal, .fam, .plist li, .six li, .steps li, .cover, .prompts li, .jump li, .big-p, .kv>div, .faq details, .go li, .end .acts, .big>li>.code").forEach((el) => {
      if (!below(el) || el.closest(".hero, .toc, .viewer, .family .note")) return;
      const mates = [...el.parentNode.children].filter((c) => c.tagName === el.tagName);
      el.style.setProperty("--n", Math.min(4, el.matches("li,div,details") ? mates.indexOf(el) % 5 : 0));
      el.classList.add("rv"); show.observe(el);
    });
    $$(".grid tbody tr").forEach((tr, r) => tr.style.setProperty("--r", r));
    $$("[data-play]").forEach((el) => { if (below(el)) { el.classList.add("wait"); show.observe(el); } });
  }
  if (matchMedia("(hover: hover)").matches && !still.matches) $$(".cover").forEach((c) => {
    c.addEventListener("pointermove", (e) => {
      const r = c.getBoundingClientRect();
      c.style.setProperty("--ry", (((e.clientX - r.left) / r.width - 0.5) * 7).toFixed(2));
      c.style.setProperty("--rx", ((0.5 - (e.clientY - r.top) / r.height) * 7).toFixed(2));
    });
    c.addEventListener("pointerleave", () => { c.style.setProperty("--rx", 0); c.style.setProperty("--ry", 0); });
  });

  /* ---- The field ---- */
  const cv = document.getElementById("field");
  if (!cv) return;
  const gl = cv.getContext("webgl", { alpha: true, antialias: false, premultipliedAlpha: true, powerPreference: "low-power" });
  if (!gl) { root.classList.add("nogl"); return; }
  const shader = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); return s; };
  let prog, buf, uView;
  function setup() {
    prog = gl.createProgram();
    gl.attachShader(prog, shader(gl.VERTEX_SHADER, "attribute vec4 a;attribute vec2 b;uniform vec3 v;varying vec3 c;void main(){gl_Position=vec4(a.x/v.x*2.-1.,1.-a.y/v.y*2.,0.,1.);gl_PointSize=max(1.,a.z*v.z);c=vec3(a.w,b);}"));
    gl.attachShader(prog, shader(gl.FRAGMENT_SHADER, "precision mediump float;varying vec3 c;void main(){float r=length(gl_PointCoord-.5)*2.,m;if(c.z<.5)m=1.-smoothstep(.72,1.,r);else if(c.z<1.5)m=pow(max(0.,1.-r),2.2);else m=smoothstep(.93,.955,r)*(1.-smoothstep(.98,1.,r));float k=m*c.x;gl_FragColor=vec4(mix(vec3(.949,.945,.933),vec3(.906,.02,.085),c.y)*k,k);}"));
    gl.linkProgram(prog); gl.useProgram(prog);
    buf = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    const a = gl.getAttribLocation(prog, "a"), b = gl.getAttribLocation(prog, "b");
    gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, 4, gl.FLOAT, false, 24, 0);
    gl.enableVertexAttribArray(b); gl.vertexAttribPointer(b, 2, gl.FLOAT, false, 24, 16);
    uView = gl.getUniformLocation(prog, "v");
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }
  setup();
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) { root.classList.add("nogl"); return; }
  cv.addEventListener("webglcontextlost", (e) => e.preventDefault());
  cv.addEventListener("webglcontextrestored", () => { setup(); size(); });
  root.classList.add("gl");

  /* A repeatable shuffle, so that the picture is the same on each visit. */
  let seed = 7;
  const rnd = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
  const TAU = Math.PI * 2, sin = Math.sin, cos = Math.cos, min = Math.min, max = Math.max;
  const RINGS = [[11.5,33.18,11.51,33.14,11.48,33.04,11.48,32.97,11.46,32.9,11.46,32.8,11.45,32.69,11.45,32.64,11.47,32.6,11.54,32.54,11.56,32.51,11.57,32.47,11.55,32.43,11.51,32.41,11.44,32.37,11.18,32.26,10.87,32.14,10.85,32.11,10.81,32.03,10.77,32.0,10.74,31.99,10.7,31.96,10.65,31.97,10.61,31.95,10.6,31.87,10.59,31.84,10.54,31.81,10.52,31.77,10.5,31.74,10.43,31.72,10.32,31.72,10.27,31.68,10.2,31.58,10.13,31.52,10.12,31.49,10.11,31.43,10.18,31.24,10.21,31.13,10.24,31.08,10.24,31.02,10.24,30.99,10.27,30.91,10.27,30.88,10.25,30.84,10.19,30.73,10.1,30.64,10.0,30.49,9.87,30.35,9.84,30.34,9.77,30.34,9.74,30.33,9.52,30.23,9.49,30.34,9.46,30.45,9.43,30.56,9.41,30.67,9.38,30.78,9.35,30.89,9.32,31.0,9.29,31.11,9.26,31.22,9.24,31.33,9.21,31.44,9.18,31.55,9.15,31.66,9.12,31.77,9.1,31.88,9.07,31.99,9.05,32.07,9.03,32.09,8.85,32.21,8.64,32.34,8.48,32.43,8.36,32.5,8.33,32.53,8.32,32.56,8.31,32.66,8.3,32.8,8.28,32.84,8.18,32.97,8.09,33.09,8.07,33.11,8.04,33.1,8.0,33.11,7.87,33.18,7.84,33.19,7.79,33.2,7.75,33.21,7.72,33.23,7.71,33.28,7.71,33.41,7.69,33.45,7.62,33.57,7.55,33.66,7.54,33.68,7.53,33.74,7.5,33.78,7.49,33.85,7.48,33.89,7.5,33.99,7.5,34.07,7.52,34.09,7.54,34.11,7.58,34.15,7.61,34.18,7.63,34.2,7.67,34.21,7.73,34.22,7.77,34.24,7.81,34.38,7.83,34.41,7.87,34.44,7.96,34.47,8.0,34.49,8.09,34.53,8.15,34.57,8.17,34.59,8.19,34.61,8.23,34.64,8.21,34.68,8.22,34.71,8.26,34.74,8.25,34.86,8.25,34.9,8.26,34.94,8.28,34.99,8.3,35.07,8.31,35.1,8.36,35.15,8.42,35.22,8.43,35.24,8.4,35.26,8.35,35.27,8.32,35.29,8.29,35.33,8.29,35.37,8.29,35.4,8.3,35.44,8.34,35.51,8.34,35.54,8.33,35.62,8.33,35.65,8.31,35.69,8.26,35.75,8.25,35.78,8.24,35.83,8.25,35.91,8.27,35.97,8.27,36.04,8.3,36.11,8.31,36.13,8.31,36.18,8.3,36.2,8.31,36.24,8.35,36.35,8.36,36.41,8.35,36.45,8.31,36.46,8.21,36.48,8.17,36.49,8.17,36.53,8.19,36.55,8.22,36.56,8.29,36.58,8.41,36.64,8.43,36.66,8.45,36.7,8.46,36.73,8.44,36.75,8.41,36.77,8.44,36.8,8.48,36.8,8.52,36.8,8.56,36.8,8.62,36.83,8.64,36.84,8.61,36.89,8.6,36.94,8.62,36.95,8.69,36.97,8.72,36.97,8.8,36.97,8.83,36.98,8.87,37.01,8.9,37.02,8.93,37.04,8.96,37.07,8.99,37.12,9.01,37.13,9.04,37.15,9.08,37.17,9.16,37.19,9.19,37.23,9.34,37.24,9.38,37.25,9.41,37.27,9.46,37.27,9.5,37.28,9.54,37.3,9.57,37.3,9.63,37.32,9.67,37.34,9.71,37.34,9.74,37.35,9.76,37.33,9.86,37.33,9.86,37.27,9.83,37.25,9.79,37.24,9.77,37.21,9.79,37.18,9.81,37.15,9.86,37.15,9.9,37.16,9.91,37.18,9.93,37.2,9.86,37.23,9.82,37.23,9.84,37.25,9.87,37.26,9.98,37.25,10.05,37.27,10.07,37.25,10.15,37.24,10.18,37.21,10.25,37.19,10.23,37.17,10.21,37.16,10.18,37.18,10.15,37.17,10.13,37.16,10.16,37.13,10.21,37.14,10.23,37.12,10.18,37.08,10.18,37.03,10.22,36.98,10.27,36.94,10.3,36.92,10.34,36.89,10.32,36.85,10.31,36.83,10.28,36.82,10.27,36.85,10.22,36.84,10.19,36.81,10.2,36.79,10.23,36.79,10.27,36.82,10.29,36.78,10.32,36.75,10.36,36.73,10.4,36.73,10.44,36.73,10.49,36.75,10.52,36.76,10.54,36.77,10.55,36.8,10.57,36.86,10.59,36.88,10.65,36.88,10.69,36.88,10.73,36.9,10.78,36.92,10.81,36.95,10.83,36.97,10.89,37.01,10.9,37.03,10.92,37.06,10.97,37.06,11.01,37.09,11.05,37.08,11.06,37.05,11.05,37.02,11.06,37.0,11.08,36.97,11.09,36.93,11.1,36.91,11.12,36.89,11.14,36.87,11.12,36.84,11.08,36.83,11.02,36.79,10.99,36.74,10.95,36.69,10.88,36.59,10.83,36.48,10.8,36.45,10.72,36.44,10.62,36.39,10.59,36.4,10.55,36.38,10.52,36.34,10.5,36.3,10.49,36.26,10.48,36.22,10.48,36.16,10.47,36.11,10.48,36.08,10.49,36.04,10.51,36.01,10.52,35.98,10.54,35.95,10.56,35.94,10.58,35.92,10.61,35.86,10.69,35.79,10.74,35.77,10.81,35.79,10.84,35.77,10.83,35.75,10.82,35.73,10.84,35.7,10.88,35.68,10.97,35.65,11.01,35.66,11.04,35.64,11.05,35.61,11.02,35.6,11.01,35.58,11.03,35.53,11.09,35.51,11.06,35.49,11.05,35.46,11.05,35.39,11.04,35.37,11.04,35.33,11.06,35.3,11.1,35.27,11.12,35.25,11.15,35.24,11.16,35.22,11.11,35.21,11.09,35.17,11.06,35.15,11.04,35.11,11.01,35.09,11.02,35.06,11.02,35.03,10.99,35.0,10.95,34.98,10.92,34.96,10.92,34.93,10.92,34.87,10.87,34.85,10.86,34.83,10.87,34.8,10.83,34.78,10.78,34.74,10.76,34.71,10.73,34.68,10.7,34.66,10.63,34.64,10.62,34.62,10.61,34.59,10.6,34.56,10.58,34.53,10.47,34.51,10.43,34.5,10.38,34.42,10.33,34.41,10.31,34.42,10.29,34.41,10.26,34.38,10.23,34.37,10.19,34.35,10.13,34.33,10.1,34.3,10.09,34.27,10.05,34.21,10.03,34.18,10.01,34.15,10.02,34.09,10.04,34.03,10.05,33.98,10.07,33.95,10.16,33.84,10.19,33.82,10.33,33.7,10.37,33.68,10.45,33.66,10.49,33.65,10.56,33.66,10.63,33.67,10.7,33.7,10.74,33.67,10.74,33.6,10.71,33.58,10.68,33.56,10.68,33.53,10.7,33.5,10.72,33.48,10.78,33.48,10.86,33.52,10.89,33.53,10.92,33.55,10.93,33.57,10.91,33.61,10.94,33.64,10.97,33.63,11.04,33.62,11.07,33.59,11.11,33.55,11.12,33.49,11.09,33.45,11.11,33.39,11.1,33.36,11.13,33.37,11.15,33.35,11.17,33.33,11.22,33.32,11.27,33.29,11.3,33.29,11.18,33.31,11.13,33.31,11.12,33.28,11.15,33.26,11.17,33.22,11.2,33.21,11.24,33.22,11.29,33.21,11.37,33.18,11.42,33.18,11.43,33.21,11.39,33.22,11.37,33.25,11.44,33.2,11.5,33.18],[10.99,33.84,11.01,33.83,11.05,33.81,10.99,33.75,10.97,33.73,10.96,33.7,10.94,33.73,10.93,33.7,10.91,33.67,10.89,33.64,10.87,33.67,10.86,33.71,10.83,33.73,10.79,33.72,10.76,33.7,10.73,33.73,10.73,33.76,10.75,33.81,10.74,33.85,10.74,33.89,10.77,33.9,10.86,33.88,10.9,33.88,10.93,33.9,10.96,33.87,10.99,33.84],[11.27,34.77,11.31,34.74,11.2,34.69,11.15,34.67,11.13,34.66,11.12,34.68,11.15,34.71,11.17,34.73,11.17,34.76,11.2,34.74,11.22,34.77,11.23,34.8,11.24,34.82,11.3,34.81,11.28,34.8,11.27,34.77],[10.96,34.66,10.99,34.67,11.1,34.67,11.05,34.62,11.02,34.63,10.98,34.65]];
  const SITES = [[10.13,36.85],[10.17,36.79],[10.76,34.73],[10.64,35.82],[8.58,36.49],[10.76,34.74],[10.32,36.85],[8.79,34.42],[10.88,35.68],[10.64,35.82],[8.72,36.18],[10.38,36.14],[10.38,36.14],[11.1,36.95],[9.21,35.86],[10.73,36.45],[10.32,36.85],[9.12,35.24],[10.06,37.05]];
  const LON = 9.52, LAT = 33.79, KX = cos(LAT * Math.PI / 180), SPAN = 7.2, STEP = 0.1;
  const inside = (x, y) => {
    let odd = false;
    for (const r of RINGS) for (let i = 0, j = r.length - 2; i < r.length; j = i, i += 2) if ((r[i + 1] > y) !== (r[j + 1] > y) && x < (r[j] - r[i]) * (y - r[i + 1]) / (r[j + 1] - r[i + 1]) + r[i]) odd = !odd;
    return odd;
  };
  const shuffle = (a) => { for (let i = a.length - 1; i > 0; i--) { const j = (rnd() * (i + 1)) | 0; [a[i], a[j]] = [a[j], a[i]]; } return a; };
  const land = [];
  for (let row = 0, y = -SPAN / 2; y < SPAN / 2; y += STEP * 0.866, row++) for (let x = -2.6 + (row % 2) * STEP / 2; x < 2.6; x += STEP) if (inside(x / KX + LON, LAT - y)) land.push([x, y]);
  shuffle(land);
  const TUNIS = [(10.18 - LON) * KX, LAT - 36.8];
  const G = land.length, N = max(G + (innerWidth < 700 ? 260 : 620), 1660), EX = 64;
  const h1 = new Float32Array(N), h2 = new Float32Array(N), h3 = new Float32Array(N), out = new Float32Array((N + EX) * 6);
  for (let i = 0; i < N; i++) { h1[i] = rnd(); h2[i] = rnd(); h3[i] = rnd(); }
  const cur = new Float32Array(N * 5), from = new Float32Array(N * 5);

  let W = 0, H = 0, D = 1, sy = 0, stages = [], active = null, began = 0, fromY = 0, age = 0, extra = 0;
  const ptr = { x: -1e4, y: -1e4, tx: 0, ty: 0, rx: 0, ry: 0, f: 0, on: false };
  let wave = null;
  /* One dot's target, in viewport pixels: x, y, diameter, opacity, share of red. */
  let X = 0, Y = 0, Z = 1, A = 0, R = 0;

  const dust = (i, t) => {
    const p = 0.12 + h3[i] * 0.3, y = (h2[i] * (H + 80) - sy * p - t * (2 + h1[i] * 5)) % (H + 80);
    X = h1[i] * W + sin(t * 0.18 + i) * 10; Y = (y < 0 ? y + H + 80 : y) - 40; Z = 1.2 + h3[i] * 1.2; A = 0.05 + h3[i] * h3[i] * 0.22; R = 0;
  };
  const sheet = (x, y, z, b, s) => {
    const cy = cos(ptr.ry), ky = sin(ptr.ry), cx = cos(ptr.rx), kx = sin(ptr.rx);
    const x1 = x * cy + z * ky, z1 = z * cy - x * ky, y1 = y * cx - z1 * kx, z2 = z1 * cx + y * kx, p = 9 / (9 - z2);
    X = b.cx + x1 * s * p; Y = b.cy + y1 * s * p; Z = p; return z2;
  };
  const mapScale = (b) => min(b.h / (SPAN + 0.1), b.w / 4.6);
  const country = (dim) => ({
    at(i, t, b) {
      if (i >= G) return dust(i, t);
      const p = land[i], s = mapScale(b), z = 0.11 * (sin(p[0] * 1.7 + t * 0.9) + sin(p[1] * 1.3 - t * 0.7));
      const dz = sheet(p[0], p[1], z, b, s);
      Z *= max(1.5, s * STEP * 0.44) * (0.86 + h3[i] * 0.3); A = dim * (0.72 + h3[i] * 0.42 + dz * 0.9); R = 0;
    },
    delay(i) { if (i >= G) return h1[i] * 0.5; const p = land[i]; return min(1, Math.hypot(p[0] - TUNIS[0], p[1] - TUNIS[1]) / 6.2) * 0.9 + h3[i] * 0.1; },
  });
  const beacon = (b, s, x, y, t, k, big) => {
    sheet(x, y, 0.05, b, s); const px = X, py = Y;
    if (big) for (let r = 0; r < 3; r++) { const q = (t * 0.32 + r / 3) % 1; put(px, py, 18 + q * s * 1.9, (1 - q) * (1 - q) * 0.75 * k, 1, 2); }
    put(px, py, (big ? 1.1 : 0.62) * s * (0.94 + 0.06 * sin(t * 2.2 + x * 9)), (big ? 0.95 : 0.8) * k, 1, 1);
    put(px, py, (big ? max(11, s * 0.17) : max(6.5, s * 0.095)), k, 1, 0);
  };
  /* The families of the page of sources: how many each holds, and the arc it takes. */
  const COUNT = (document.querySelector("[data-count]")?.dataset.count || "1,1,1,1").split(",").map(Number), ALL = COUNT.reduce((a, n) => a + n, 0), FIRST = COUNT.map((_, f) => COUNT.slice(0, f).reduce((a, n) => a + n, 0)), FAM = COUNT.flatMap((n, f) => Array(n).fill(f));
  const ARC = [TAU * 0.98, TAU * 0.74, TAU * 0.5, TAU * 0.14], START = [0, 0.35, 3.5, TAU * 0.74 + 0.5];
  /* The page of sources: dots and place of each portal's disc (datasets counted in 2026, divided by four); Tunis and
     eight places that record trade with it, on a unit globe, with their angle from Tunis. */
  const DISC = [[738, -0.62, 0], [292, 0.95, 0.28], [82, 0.62, -0.72], [53, 1.27, -0.62], [34, 1.72, -0.42], [20, 0.28, 0.95], [2, 0.5, 1.12]], rtl = root.dir === "rtl";
  const globe = (lon, lat) => { const a = (lon - 14) * Math.PI / 180, e = lat * Math.PI / 180, c = 0.5, y = sin(e), z = cos(e) * cos(a); return [cos(e) * sin(a), -(y * cos(c) - z * sin(c)), z * cos(c) + y * sin(c)]; };
  const HOME = globe(10.2, 36.8), TRADE = [[2.3, 48.9], [-3.7, 40.4], [37.6, 55.8], [77.2, 28.6], [36.8, -1.3], [3.4, 6.5], [-46.6, -23.5], [-74, 40.7]].map((p) => { const v = globe(...p); v.push(Math.acos(v[0] * HOME[0] + v[1] * HOME[1] + v[2] * HOME[2])); return v; });
  const smooth = (a, b, v) => { const k = clamp((v - a) / (b - a)); return k * k * (3 - 2 * k); };
  const scenes = {
    dust: { at: dust, delay: (i) => h1[i] },
    map: Object.assign(country(0.62), { more(b, t, g) { beacon(b, mapScale(b), TUNIS[0], TUNIS[1], t, clamp((g - 1.1) / 0.7), true); } }),
    places: Object.assign(country(0.4), {
      more(b, t, g) { SITES.forEach((p, k) => beacon(b, mapScale(b), (p[0] - LON) * KX, LAT - p[1], t, clamp((g - 1 - k * 0.09) / 0.45), false)); },
    }),
    glyph: {
      at(i, t, b) {
        const g = b.pts || (b.pts = letters(b));
        if (i >= g.length || !g.length) return dust(i, t);
        const p = g[i]; sheet(p[0], p[1], 0.12 * sin(p[0] * 2.2 + t * 1.3) + 0.1 * sin(p[1] * 3 - t), b, b.gs);
        Z *= max(1.6, b.gs * 0.036 * b.fine); A = 0.42 + h3[i] * 0.5; R = p[2];
      },
      delay: (i) => h1[i],
    },
    /* A file: rows and columns of dots, one row lit at a time. */
    file: {
      at(i, t, b) {
        const c = i % 25, q = (i / 25) | 0;
        if (q >= 27 || c === 8 || c === 15) return dust(i, t);
        const s = min(b.w / 3.3, b.h / 3.5), at = (t * 1.1) % 30, lit = max(0, 1 - Math.abs(q - at) * 0.9), end = q > 1 && (c > 5 && c < 8 && h1[q] > 0.5 || c > 12 && c < 15 && h2[q] > 0.55 || c > 21 && h3[q] > 0.4);
        if (end) return dust(i, t);
        sheet((c - 12) * 0.105, (q - 13) * 0.108 + (q > 0 ? 0.05 : 0), 0.12 * sin(c * 0.22 + t * 0.9) + 0.1 * sin(q * 0.2 - t * 0.6) + lit * 0.12, b, s);
        Z *= max(1.6, s * 0.05) * (1 + lit * 0.35); A = q === 0 ? 0.95 : 0.4 + h3[i] * 0.22 + lit * 0.4; R = q === 0 ? 0 : lit;
      },
      delay: (i) => min(1, ((i / 25) | 0) / 27) * 0.8 + h1[i] * 0.2,
    },
    hub: {
      at(i, t, b) {
        const m = b.marks, n = m.length;
        if (h3[i] > 0.8) {
          const a = h1[i] * TAU + t * (0.2 + h2[i] * 0.4), q = b.hub * (0.35 + 0.95 * Math.sqrt(h2[i]));
          X = b.cx + cos(a) * q; Y = b.cy + sin(a) * q; Z = 1.5 + h2[i] * 1.6; A = 0.75 - h2[i] * 0.5; R = h2[i] < 0.35 ? 1 : 0; return;
        }
        if (h3[i] < 0.18) return dust(i, t);
        const e = m[i % n], u = (h1[i] + t * (0.055 + h2[i] * 0.03)) % 1, v = 1 - u, my = e[1] - sy, off = (h2[i] - 0.5) * 26 * sin(u * Math.PI);
        let ax, ay, bx, by;
        if (b.side) { ax = e[0] + (b.cx - e[0]) * 0.36; ay = my; bx = b.cx + (e[0] - b.cx) * 0.7; by = b.cy; }
        else { ax = e[0]; ay = my + (b.cy - my) * 0.55; bx = e[0]; by = b.cy + 30; }
        const c0 = v * v * v, c1 = 3 * v * v * u, c2 = 3 * v * u * u, c3 = u * u * u;
        X = c0 * e[0] + c1 * ax + c2 * bx + c3 * b.cx + (b.side ? 0 : off * 0.3); Y = c0 * my + c1 * ay + c2 * by + c3 * b.cy + (b.side ? off : 0);
        Z = 1.5 + h2[i] * 1.5; A = 0.62 * min(1, u * 12) * min(1, v * 9); R = 0;
      },
      delay: (i) => h1[i],
      more(b, t, g) { const k = clamp((g - 0.5) / 0.7); put(b.cx, b.cy, b.hub * 5, 0.8 * k, 1, 1); put(b.cx, b.cy, 16 + sin(t * 2) * 1.2, k, 1, 0); },
    },
    /* Every source on three orbits around Tunis, grouped by who publishes them. The family in view is lit
       and its data flows in; the page's words say which family that is. */
    atlas: {
      spot(j, t) {
        const f = FAM[j], n = COUNT[f], k = j - FIRST[f], a = START[f] + (k + 0.5) / n * ARC[f] + t * 0.045;
        const r = [0.56, 0.8, 1, 0.8][f]; return [cos(a) * r, sin(a) * r, f];
      },
      scale: (b) => min(b.w, b.h) * 0.47,
      at(i, t, b) {
        const s = scenes.atlas.scale(b), q = h3[i], on = +b.el.dataset.focus;
        if (q < 0.14) return dust(i, t);
        if (q < 0.26) { const a = h1[i] * TAU + t * (0.2 + h2[i] * 0.3), r = 0.04 + 0.12 * Math.sqrt(h2[i]); sheet(cos(a) * r, sin(a) * r, 0, b, s); Z = 1.5 + h2[i] * 1.5; A = 0.85 - h2[i] * 0.5; R = h2[i] < 0.4 ? 1 : 0; return; }
        const j = i % ALL, p = scenes.atlas.spot(j, t), lit = !on || p[2] === on - 1, z = 0.05 * sin(t * 0.8 + j);
        if (q < 0.5) { const a = h1[i] * TAU + t * (h2[i] < 0.5 ? 0.35 : -0.25), r = 0.055 + 0.035 * h2[i] * h2[i]; sheet(p[0] + cos(a) * r, p[1] + sin(a) * r, z, b, s); Z = 1.4 + h2[i] * 1.2; A = lit ? 0.9 : 0.2; R = 0; return; }
        if (q < 0.62) { const a = h1[i] * TAU, r = [0.56, 0.8, 1][i % 3]; sheet(cos(a) * r, sin(a) * r, 0, b, s); Z = 1.2; A = 0.16; R = 0; return; }
        const u = (h1[i] + t * (0.05 + h2[i] * 0.035)) % 1, v = 1 - u, w = sin(u * Math.PI) * (0.16 + (h2[i] - 0.5) * 0.07);
        sheet(p[0] * v - p[1] * w, p[1] * v + p[0] * w, z * v, b, s);
        Z = 1.4 + h2[i] * 1.5; A = (lit ? 0.72 : 0.09) * min(1, u * 9) * min(1, v * 7); R = on && lit && h2[i] > 0.72 ? 1 : 0;
      },
      delay: (i) => (i % ALL) / ALL * 0.6 + h1[i] * 0.4,
      more(b, t, g) {
        const s = scenes.atlas.scale(b), on = +b.el.dataset.focus, k0 = clamp((g - 0.3) / 0.6);
        sheet(0, 0, 0, b, s); const cx = X, cy = Y; put(cx, cy, s * 0.62, 0.8 * k0, 1, 1); put(cx, cy, max(11, s * 0.085) * (1 + 0.05 * sin(t * 2.2)), k0, 1, 0);
        for (let j = 0; j < ALL; j++) {
          const p = scenes.atlas.spot(j, t), lit = !on || p[2] === on - 1, k = clamp((g - 0.5 - j / ALL * 0.765) / 0.4); sheet(p[0], p[1], 0.05 * sin(t * 0.8 + j), b, s);
          const x = X, y = Y; put(x, y, (lit ? max(8, s * 0.06) : max(5, s * 0.035)) * k, (lit ? 1 : 0.4) * k, 0, 0);
          if (on && lit) { const q = (t * 0.3 + j * 0.21) % 1; put(x, y, s * (0.08 + q * 0.24), (1 - q) * 0.7 * k, 1, 2); }
        }
      },
    },
    /* The four kinds of source on the page of sources. Each has its own picture, drawn by the same dots, which fly
       from one picture to the next as the page moves. White is what is published, red is what an answer uses. */
    /* Data portals: one dot for about four datasets, one disc for each portal. A search passes and its finds turn red. */
    seeds: {
      at(i, t, b) {
        let j = 0, k = i; while (j < 7 && k >= DISC[j][0]) k -= DISC[j++][0];
        if (j > 6) return dust(i, t);
        const d = DISC[j], a = k * 2.39996 + t * (j % 2 ? -0.11 : 0.07), r = 0.034 * Math.sqrt(k + 0.6), x = d[1] + cos(a) * r, y = d[2] + sin(a) * r, s = min(b.w / 3.75, b.h / 2.42);
        const far = ((t * 0.62) % 5.4 - 2) - (rtl ? -x : x), hit = h3[i] < 0.085 && far > 0 ? clamp(1 - far / 1.9) : 0, edge = Math.exp(-far * far * 90);
        sheet(x - 0.19, y - 0.05, 0.07 * sin(r * 9 - t * 1.4) + edge * 0.1, b, s);
        Z *= max(1.7, s * 0.0235) * (1 + edge * 0.45 + hit * 0.7); A = 0.56 + h3[i] * 0.25 + edge * 0.4 + hit * 0.5; R = hit > 0 ? min(1, hit * 2.4) : 0;
      },
      delay: (i) => min(1, i / 1221) * 0.55 + h1[i] * 0.45,
    },
    /* Public bodies' own sites: six reports on a turning stand. The one in front sets its words out as a table. */
    pages: {
      at(i, t, b) {
        if (i >= 1152) return dust(i, t);
        const j = i % 6, n = (i / 6) | 0, row = (n / 12) | 0, c = n % 12, q = t / 3.6, turn = q | 0, f = q - turn, go = smooth(0.72, 1, f), a = (j - turn - go) * TAU / 6;
        const here = ((turn % 6) + 6) % 6, m = j === here ? smooth(0.06, 0.36, f) : j === (here + 5) % 6 ? 1 - smooth(0, 0.3, f) : 0, l = row % 6 === 5 ? 0.35 : 0.78 + h1[j * 31 + row] * 0.22;
        const x0 = -0.44 + c / 11 * 0.88 * l, x1 = [-0.44, -0.1, 0.14, 0.38][(c / 3) | 0] + (c % 3) * 0.036, x = x0 + (x1 - x0) * m, y = (row - 7.5) * (0.078 + 0.004 * m), front = clamp((cos(a) + 1) / 2), s = min(b.w / 2.75, b.h / 1.5);
        sheet(x * cos(a) + sin(a) * 1.12, y - 0.02 * sin(t * 0.9 + j), cos(a) * 1.5 - x * sin(a) - 0.7, b, s);
        const pick = m * (row === 9 ? 1 : 0), head = m * (row === 0 ? 1 : 0);
        Z *= max(1.6, s * 0.0255) * (1 + pick * 0.3 + head * 0.15); A = (0.1 + 0.74 * front * front) * (0.8 + h3[i] * 0.3) + head * 0.4 + pick * 0.3; R = pick;
      },
      delay: (i) => (i % 6) / 6 * 0.6 + h1[i] * 0.4,
    },
    /* International bodies: the same trade written down at both ends. What the partner wrote comes back in red. */
    twice: {
      spin: (t) => -0.2 + sin(t * 0.21) * 0.34,
      point(v, t, b, s) { const a = scenes.twice.spin(t), x = v[0] * cos(a) + v[2] * sin(a), z = v[2] * cos(a) - v[0] * sin(a); sheet(x, v[1], z, b, s); return z; },
      at(i, t, b) {
        const s = min(b.w, b.h) * 0.46;
        if (i < 680) {
          const y = 1 - (i + 0.5) / 340, r = Math.sqrt(1 - y * y), a = i * 2.39996, z = scenes.twice.point([cos(a) * r, y, sin(a) * r], t, b, s);
          Z *= max(1.6, s * 0.0135); A = z > 0 ? 0.62 - z * 0.3 : 0.07; R = 0; return;
        }
        if (i >= 1320) return dust(i, t);
        const k = i % TRADE.length, back = h3[i] < 0.5, u = (h1[i] + t * (0.09 + h2[i] * 0.03)) % 1, v = back ? 1 - u : u, e = TRADE[k], w = sin((1 - v) * e[3]) / sin(e[3]), g = sin(v * e[3]) / sin(e[3]), up = 1 + sin(v * Math.PI) * (back ? 0.3 : 0.14) * (0.55 + e[3] * 0.7) + (h2[i] - 0.5) * 0.018;
        const z = scenes.twice.point([(HOME[0] * w + e[0] * g) * up, (HOME[1] * w + e[1] * g) * up, (HOME[2] * w + e[2] * g) * up], t, b, s);
        Z = 1.8 + h2[i] * 1.4; A = (z > -0.15 ? 0.92 : 0.1) * min(1, u * 9) * min(1, (1 - u) * 9); R = back ? 1 : 0;
      },
      delay: (i) => (i < 680 ? i / 680 * 0.5 : 0.35 + h1[i] * 0.65),
      more(b, t, g) {
        const s = min(b.w, b.h) * 0.46, k = clamp((g - 0.9) / 0.6);
        TRADE.forEach((e, j) => { const z = scenes.twice.point(e, t, b, s), x = X, y = Y, a = clamp(z * 4 + 0.6) * k, q = (t * 0.34 + j * 0.37) % 1; put(x, y, max(6, s * 0.034), a, 0, 0); put(x, y, s * (0.04 + q * 0.16), (1 - q) * 0.55 * a, 0, 2); });
        scenes.twice.point(HOME, t, b, s); const x = X, y = Y, q = (t * 0.34) % 1; put(x, y, s * 0.42, 0.85 * k, 1, 1); put(x, y, max(9, s * 0.07), k, 1, 0); put(x, y, s * (0.07 + q * 0.26), (1 - q) * 0.7 * k, 1, 2);
      },
    },
    /* Civil society: each report falls like a drop, and the water around it moves. */
    drops: {
      fall(k, t) { const q = t / 4.6 + k / 5, c = Math.floor(q), r = (n) => { const v = sin(c * 12.9898 + k * 78.233 + n * 37.719) * 43758.5453; return v - Math.floor(v); }; return [(r(1) - 0.5) * 2.1, (r(2) - 0.5) * 1.25, (q - c) * 4.6]; },
      at(i, t, b) {
        if (i >= 1352) return dust(i, t);
        if (b.seen !== t) { b.seen = t; b.fall = [0, 1, 2, 3, 4].map((k) => scenes.drops.fall(k, t)); }
        const c = i % 52, q = (i / 52) | 0, x = (c - 25.5) * 0.058 + (q & 1) * 0.029, y = (q - 12.5) * 0.074; let h = 0.016 * sin(x * 3 + t * 0.8) + 0.014 * sin(y * 4 - t), red = 0;
        for (const d of b.fall) { const a = d[2] - 1.05; if (a < 0) continue; const l = Math.hypot(x - d[0], y - d[1]), e = (l - a * 0.42) / 0.1, v = Math.exp(-e * e) * Math.exp(-a * 0.9); h += v * 0.17; red = max(red, v * clamp(1.25 - l * 1.6)); }
        const s = min(b.w / 3.1, b.h / 1.5); sheet(x, y * 0.52 - h + 0.22, -y * 0.9, b, s);
        Z *= max(1.5, s * 0.019) * (1 + h * 4.5); A = clamp(0.38 + h * 4.6) * (1 - Math.pow(Math.abs(x) / 1.56, 4) * 0.75) * (1 - Math.pow(Math.abs(y) / 1, 4) * 0.5); R = clamp(red * 1.5);
      },
      delay: (i) => min(1, Math.hypot((i % 52) / 26 - 1, ((i / 52) | 0) / 13 - 1) / 1.5) * 0.8 + h1[i] * 0.2,
      more(b, t, g) {
        const s = min(b.w / 3.1, b.h / 1.5), k = clamp((g - 0.8) / 0.6);
        for (const d of b.fall || []) { const a = d[2] / 1.05; if (a > 1) continue; for (let n = 0; n < 4; n++) { const e = a - n * 0.035; if (e < 0) continue; sheet(d[0], d[1] * 0.52 + 0.22 - 1.05 * (1 - e * e), -d[1] * 0.9, b, s); put(X, Y, max(3, s * 0.045) * (1 - n * 0.2), (0.95 - n * 0.24) * k * min(1, a * 5), 1, 0); } }
      },
    },
    bars: {
      at(i, t, b) {
        if (!b.cells) b.cells = columns(b);
        if (i >= b.cells.length) return dust(i, t);
        const c = b.cells[i]; X = c[0]; Y = c[1] - sy; Z = c[2]; A = 0.93; R = 0;
      },
      delay(i, b) { if (!b.cells) b.cells = columns(b); const c = b.cells[i]; return c ? c[3] : h1[i]; },
    },
    sea: {
      at(i, t, b) {
        const C = 62, r = (i / C) | 0, k = r / (N / C), d = 1 + k * 2.6, u = ((i % C) + 0.5 * (r & 1)) / C * 2 - 1, w = sin(u * 5 + t * 0.75 + k * 3) + sin(k * 11 - t * 1.05 + u * 2);
        X = b.cx + u * (b.w > W * 0.9 ? max(W, 760) * 1.5 : b.w * 0.66) / d + ptr.ry * 160 / d; Y = b.y + b.h * (0.04 + 0.92 / d) + w * b.h * 0.055 / d; Z = 4.6 / d; A = (0.2 + 0.16 * w) * min(1, 1.5 / d + 0.2) + 0.12; R = w > 1.55 ? (w - 1.55) * 2.2 : 0;
      },
      delay: (i) => (i / N) * 0.6 + h1[i] * 0.4,
    },
    orbit: {
      at(i, t, b) {
        const s = min(b.w, b.h * 1.5) * 0.5, j = i % 9;
        if (h3[i] < 0.12) return dust(i, t);
        const q = (0.24 + j * 0.088 + (h2[i] - 0.5) * 0.045) * s, a = h1[i] * TAU + t * 0.34 / (0.5 + j * 0.32), ti = 0.36 + ptr.rx, px = cos(a) * q, pz = sin(a) * q, p = 1 / (1 - pz / (s * 4));
        X = b.cx + (px * 0.985 - pz * ti * 0.17) * p; Y = b.cy + (pz * ti + px * 0.17) * p; Z = (1.5 + h2[i] * 1.7) * p; A = clamp(0.42 + pz / s * 0.5) * (1 - j * 0.055); R = 0;
      },
      delay: (i) => (i % 9) / 9 * 0.7 + h1[i] * 0.3,
      more(b, t, g) { const k = clamp((g - 0.4) / 0.8), s = min(b.w, b.h * 1.5); put(b.cx, b.cy, s * 0.62, 0.85 * k, 1, 1); put(b.cx, b.cy, s * (0.088 + 0.003 * sin(t * 2)), k, 1, 0); },
    },
  };
  const clamp = (v) => (v < 0 ? 0 : v > 1 ? 1 : v);

  function letters(b) {
    const c = document.createElement("canvas"), g = c.getContext("2d", { willReadFrequently: true }), text = b.el.dataset.glyph, pts = [];
    const px = min(150, 405 / (text.length * 0.6)), k = b.fine = max(0.72, px / 150); c.width = 420; c.height = 180; g.fillStyle = "#fff"; g.font = "600 " + px + 'px "Geist Mono", monospace'; g.textAlign = "center"; g.textBaseline = "middle"; g.fillText(text, 210, 92);
    const d = g.getImageData(0, 0, 420, 180).data;
    for (let y = 0, r = 0; y < 180; y += 4.4 * k, r++) for (let x = (r % 2) * 2.5 * k; x < 420; x += 5 * k) if (d[((y | 0) * 420 + (x | 0)) * 4 + 3] > 120) pts.push([(x - 210) / 60, (y - 92) / 60, 0]);
    const end = max(...pts.map((p) => p[0])); if (text.endsWith("_")) pts.forEach((p) => { if (p[0] > 0.1 && p[1] > 0.2 && end > 0.1) p[2] = 1; });
    b.gs = min(b.w / (text.length > 4 ? 7 : 4.4), b.h / 2.1); return shuffle(pts);
  }
  /* One dot for each thousand tonnes, piled up inside the bar it stands for. */
  function columns(b) {
    const cells = [], bars = $$("i", b.el).map((e) => e.getBoundingClientRect()), top = max(...bars.map((r) => r.height));
    const w = bars[0].width, k = max(3, Math.round(w / Math.sqrt(w * top / 311))), dx = w / k, dy = top * k / 311;
    bars.forEach((r, j) => { const n = Math.round(r.height / top * 311); for (let q = 0; q < n; q++) cells.push([r.left + (q % k + 0.5) * dx, r.bottom + scrollY - (((q / k) | 0) + 0.5) * dy, min(dx, dy) * 0.8, j * 0.045 + (q / n) * 0.5]); });
    return cells;
  }
  let at = 0;
  function put(x, y, s, a, r, k) { if (at >= (N + EX) * 6 || a <= 0.004) return; out[at] = x; out[at + 1] = y; out[at + 2] = s; out[at + 3] = min(1, a); out[at + 4] = r; out[at + 5] = k; at += 6; }

  function size() {
    W = innerWidth; H = root.clientHeight || innerHeight; if (cv.clientHeight) H = cv.clientHeight;
    D = min(devicePixelRatio || 1, 2); cv.width = Math.round(W * D); cv.height = Math.round(H * D); gl.viewport(0, 0, cv.width, cv.height); measure();
  }
  function measure() {
    sy = scrollY;
    stages = $$("[data-scene]").map((el) => {
      const r = el.getBoundingClientRect(), b = { el, name: el.dataset.scene, pinned: !!el.closest(".tall"), w: r.width, h: r.height, x: r.left, y: r.top, cx: r.left + r.width / 2, cy: r.top + r.height / 2, py: r.top + sy };
      if (b.name === "hub") {
        const m = $$(".mk").map((e) => { const q = e.parentNode.getBoundingClientRect(), o = e.offsetLeft + e.offsetWidth / 2; return [q.left + o, q.top + sy + e.offsetTop + e.offsetHeight / 2]; });
        b.marks = m; b.side = Math.abs(m[0][0] - b.cx) > 60 && innerWidth >= 992; b.hub = min(46, b.h * 0.2);
      }
      return b;
    }).filter((b) => b.w > 0);
    if (active) active = stages.find((b) => b.el === active.el) || active;
  }
  function pick() {
    let best = null, near = 1e9;
    for (const b of stages) {
      if (b.pinned) { const r = b.el.getBoundingClientRect(); b.y = r.top; } else b.y = b.py - sy;
      b.cy = b.y + b.h / 2;
      const seen = min(H, b.y + b.h) - max(0, b.y); let d = Math.abs(b.cy - H / 2);
      if (b.name === "hub") { const l = b.marks[b.marks.length - 1][1] - sy; if (l > H * 0.3 && b.marks[0][1] - sy < H * 0.75) d = min(d, H * 0.2); else if (seen < b.h * 0.3) continue; }
      else if (seen < min(b.h, H) * 0.3) continue;
      if (d < near) { near = d; best = b; }
    }
    return best;
  }
  const DUR = 1.15, LAG = 0.75, NONE = { name: "dust" };
  const PACE = 0.72; /* below 1, everything the dots do takes longer */
  let last = 0, clock = 0, queued = false, first = true;
  function frame(now) {
    queued = false;
    const dt = min(0.05, (now - last) / 1000 || 0.016), calm = still.matches; last = now; clock += dt * PACE; age += dt * PACE;
    const t = calm ? 2 : clock; sy = scrollY;
    const b = pick() || NONE;
    if (!active || b.el !== active.el || b.name !== active.name) {
      from.set(cur); fromY = sy; age = 0; active = b;
      if (first) { for (let i = 0; i < N; i++) { from[i * 5] = (h1[i] * 1.6 - 0.3) * W; from[i * 5 + 1] = (h2[i] * 1.6 - 0.3) * H; from[i * 5 + 2] = 1 + h3[i] * 3; from[i * 5 + 3] = 0; } first = false; }
    } else active = b;
    const sc = scenes[active.name], g = calm ? 99 : age, ease = 1 - Math.pow(0.002, dt * PACE);
    ptr.ry += ((calm ? 0 : ptr.tx * 0.34 + sin(t * 0.32) * 0.1) - ptr.ry) * ease * 0.5; ptr.rx += ((calm ? 0 : ptr.ty * 0.2 + cos(t * 0.27) * 0.05) - ptr.rx) * ease * 0.5; ptr.f += ((ptr.on ? 1 : 0) - ptr.f) * ease * 0.7;
    const wr = wave ? (clock - wave.t) * 780 : 0, wk = wave ? 1 - (clock - wave.t) / 1.3 : 0; if (wk <= 0) wave = null;
    at = 0;
    for (let i = 0; i < N; i++) {
      sc.at(i, t, active);
      let x = X, y = Y, s = Z, a = A, r = R; const o = i * 5;
      if (g < DUR + LAG) {
        const k = clamp((g - sc.delay(i, active) * LAG) / DUR);
        if (k < 1) {
          const e = 1 - Math.pow(1 - k, 4), fx = from[o], fy = from[o + 1] - (sy - fromY), c = sin(e * Math.PI) * (h3[i] - 0.5) * 0.5;
          const dx = x - fx, dy = y - fy; x = fx + dx * e - dy * c; y = fy + dy * e + dx * c;
          s = from[o + 2] + (s - from[o + 2]) * e; a = from[o + 3] + (a - from[o + 3]) * e; r = from[o + 4] + (r - from[o + 4]) * e;
        }
      }
      if (!calm) {
        if (ptr.f > 0.01) { const dx = x - ptr.x, dy = y - ptr.y, q = dx * dx + dy * dy; if (q < 12100 && q > 0.01) { const l = Math.sqrt(q), p = (1 - l / 110) * (1 - l / 110) * 34 * ptr.f; x += dx / l * p; y += dy / l * p; s *= 1 + p * 0.018; } }
        if (wave) { const dx = x - wave.x, dy = y - wave.y, l = Math.hypot(dx, dy) || 1, q = (l - wr) / 46, p = Math.exp(-q * q) * wk; x += dx / l * p * 30; y += dy / l * p * 30; s *= 1 + p * 0.7; a += p * 0.3; }
      }
      cur[o] = x; cur[o + 1] = y; cur[o + 2] = s; cur[o + 3] = a; cur[o + 4] = r;
      if (y > -20 && y < H + 20) put(x, y, s, a, r, 0);
    }
    if (sc.more) sc.more(active, t, g);
    gl.uniform3f(uView, W, H, D); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
    gl.bufferData(gl.ARRAY_BUFFER, out.subarray(0, at), gl.DYNAMIC_DRAW); gl.drawArrays(gl.POINTS, 0, at / 6);
    if (!calm) ask();
  }
  function ask() { if (!queued && !document.hidden) { queued = true; requestAnimationFrame(frame); } }
  addEventListener("scroll", ask, { passive: true });
  document.addEventListener("visibilitychange", ask);
  reduced.addEventListener("change", ask); addEventListener("motion", ask);
  let rw = innerWidth;
  new ResizeObserver(() => { if (innerWidth !== rw || cv.clientHeight !== H) { rw = innerWidth; size(); } else measure(); ask(); }).observe(document.body);
  addEventListener("resize", () => { size(); ask(); });
  if (matchMedia("(hover: hover)").matches) {
    addEventListener("pointermove", (e) => { ptr.x = e.clientX; ptr.y = e.clientY; ptr.tx = e.clientX / W * 2 - 1; ptr.ty = 1 - e.clientY / H * 2; ptr.on = true; }, { passive: true });
    document.addEventListener("pointerleave", () => { ptr.on = false; });
  }
  addEventListener("pointerdown", (e) => { if (!e.target.closest("a,button,summary,input,pre")) wave = { x: e.clientX, y: e.clientY, t: clock }; }, { passive: true });
  size();
  (document.fonts ? Promise.race([document.fonts.load('600 150px "Geist Mono"', ">_0123456789,"), new Promise((r) => setTimeout(r, 900))]) : Promise.resolve()).then(() => { measure(); ask(); });
})();
