/* The slide viewer. Without this script the page is a plain list of slides with their text. */
(() => {
  const v = document.querySelector("[data-viewer]");
  if (!v) return;
  const items = [...v.querySelectorAll(".slides>li")], n = items.length, rtl = document.dir === "rtl";
  const $ = (s) => v.querySelector(s), range = $("input"), count = $(".count b"), prev = $(".prev"), next = $(".next");
  const toc = [...document.querySelectorAll(".toc a")];
  let at = 0, shown = null, open = matchMedia("(max-width: 43.99rem)").matches;
  const warm = (i) => { const im = items[i] && items[i].querySelector("img"); if (im && im.loading === "lazy") { im.loading = "eager"; new Image().src = im.src; } };
  const text = (i) => {
    if (shown) { open = shown.open; items[at].append(shown); }
    shown = items[i].querySelector(".tx"); shown.open = open; v.append(shown);
  };
  function go(to, push) {
    const i = Math.max(0, Math.min(n - 1, to - 1)), old = items[at];
    text(i);
    if (i !== at) {
      const d = (i > at ? 1 : -1) * (rtl ? -1 : 1);
      items.forEach((l) => l.classList.remove("out", "in"));
      v.style.setProperty("--d", d);
      old.classList.replace("on", "out");
      old.addEventListener("animationend", () => old.classList.remove("out"), { once: true });
      items[i].classList.add("on", "in");
    }
    at = i; range.value = i + 1; count.textContent = i + 1;
    range.setAttribute("aria-valuetext", (i + 1) + ". " + items[i].querySelector("img").alt);
    prev.disabled = i === 0; next.disabled = i === n - 1;
    items.forEach((l, k) => l.toggleAttribute("inert", k !== i));
    toc.forEach((a, k) => { a.classList.toggle("now", k === i); if (k === i) a.setAttribute("aria-current", "true"); else a.removeAttribute("aria-current"); });
    [i, i + 1, i - 1, i + 2].forEach(warm);
    if (push) history.replaceState(null, "", "#" + (i + 1));
  }
  const step = (k) => go(at + 1 + k, true);
  v.classList.add("on");
  prev.onclick = () => step(-1); next.onclick = () => step(1);
  range.oninput = () => go(+range.value, true);
  const read = () => { const h = +location.hash.slice(1); if (h >= 1 && h <= n) { go(h); return true; } };
  addEventListener("hashchange", read);
  toc.forEach((a) => a.addEventListener("click", (e) => { e.preventDefault(); go(+a.hash.slice(1), true); v.scrollIntoView({ block: "start" }); v.focus({ preventScroll: true }); }));
  document.addEventListener("keydown", (e) => {
    if (e.altKey || e.ctrlKey || e.metaKey || (e.target.closest("input,summary,button,a") && !v.classList.contains("full") && e.target !== v && !v.contains(e.target))) return;
    if (e.target === range && e.key !== "Escape") return;
    const box = v.getBoundingClientRect(), near = v.contains(e.target) || v.classList.contains("full") || (box.top < innerHeight * 0.6 && box.bottom > innerHeight * 0.4);
    if (!near) return;
    const f = { ArrowRight: rtl ? -1 : 1, ArrowLeft: rtl ? 1 : -1, PageDown: 1, PageUp: -1 }[e.key];
    if (f) { if (v.contains(e.target) || e.key.startsWith("Arrow") || v.classList.contains("full")) { e.preventDefault(); step(f); } }
    else if (e.key === "Home" && v.contains(e.target)) { e.preventDefault(); go(1, true); }
    else if (e.key === "End" && v.contains(e.target)) { e.preventDefault(); go(n, true); }
    else if (e.key === "Escape" && v.classList.contains("full")) shut();
  });
  let x = null, y = null;
  $(".slides").addEventListener("pointerdown", (e) => { x = e.clientX; y = e.clientY; });
  addEventListener("pointerup", (e) => {
    if (x === null) return;
    let dx = e.clientX - x, dy = e.clientY - y; x = null;
    if (v.classList.contains("turn")) [dx, dy] = [dy, -dx];
    if (Math.abs(dx) > 44 && Math.abs(dx) > 1.6 * Math.abs(dy)) step((dx < 0) === !rtl ? 1 : -1);
  });
  $(".slides").style.touchAction = "pan-y pinch-zoom";
  $(".slides").addEventListener("dragstart", (e) => e.preventDefault());
  const turn = () => v.classList.toggle("turn", v.classList.contains("full") && innerHeight > innerWidth * 1.15);
  const full = $("button.full"), end = $("button.shut");
  function shut() {
    v.classList.remove("full", "turn"); document.documentElement.classList.remove("showing");
    if (document.fullscreenElement) document.exitFullscreen();
    full.focus({ preventScroll: true });
  }
  full.onclick = async () => {
    v.classList.add("full"); document.documentElement.classList.add("showing"); turn();
    try { await document.documentElement.requestFullscreen(); } catch { /* the fixed layer is enough */ }
    turn(); end.focus({ preventScroll: true });
  };
  end.onclick = shut;
  document.addEventListener("fullscreenchange", () => { if (!document.fullscreenElement && v.classList.contains("full")) shut(); });
  addEventListener("resize", turn);
  if (!read()) go(1);
})();
